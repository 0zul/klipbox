use crate::logger;
use crate::model::{DownloadJob, DownloadStatus};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TaskbarState {
    None,
    Indeterminate,
    Normal(f32),
    Paused(f32),
    #[allow(dead_code)]
    Error(f32),
}

/// Computes the aggregate taskbar/dock progress state across all queue jobs.
pub fn compute_aggregate_taskbar_state(jobs: &[DownloadJob]) -> TaskbarState {
    let running: Vec<&DownloadJob> = jobs
        .iter()
        .filter(|j| {
            matches!(
                j.status,
                DownloadStatus::Queued | DownloadStatus::Downloading | DownloadStatus::PostProcessing
            )
        })
        .collect();

    if !running.is_empty() {
        let sum: f32 = running.iter().map(|j| j.progress.clamp(0.0, 100.0)).sum();
        let avg = sum / running.len() as f32;
        if avg <= 0.1 {
            return TaskbarState::Indeterminate;
        }
        return TaskbarState::Normal(avg);
    }

    let paused: Vec<&DownloadJob> = jobs
        .iter()
        .filter(|j| matches!(j.status, DownloadStatus::Paused))
        .collect();

    if !paused.is_empty() {
        let sum: f32 = paused.iter().map(|j| j.progress.clamp(0.0, 100.0)).sum();
        let avg = (sum / paused.len() as f32).max(1.0);
        return TaskbarState::Paused(avg);
    }

    TaskbarState::None
}

/// Sends a native OS desktop notification (Windows Toast, macOS Notification Center, Linux libnotify).
pub fn send_desktop_notification(title: impl Into<String>, body: impl Into<String>) {
    let title = title.into();
    let body = body.into();
    std::thread::spawn(move || {
        let res = notify_rust::Notification::new()
            .appname("Klipbox")
            .summary(&title)
            .body(&body)
            .show();
        if let Err(err) = res {
            logger::warn("Notify", format!("Desktop notification failed: {err}"));
        }
    });
}

/// Updates the native Windows taskbar progress bar (`ITaskbarList3`) or macOS Dock badge.
pub fn set_taskbar_progress(state: TaskbarState) {
    #[cfg(target_os = "windows")]
    win_taskbar::send(state);

    #[cfg(target_os = "macos")]
    macos_dock::set(state);

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = state;
}

#[cfg(target_os = "windows")]
mod win_taskbar {
    use super::TaskbarState;
    use std::sync::OnceLock;
    use std::sync::mpsc::{self, Sender};
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        ITaskbarList3, TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED,
        TaskbarList,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };
    use windows::core::BOOL;

    static WORKER_TX: OnceLock<Sender<TaskbarState>> = OnceLock::new();

    pub fn send(state: TaskbarState) {
        let tx = WORKER_TX.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<TaskbarState>();
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let taskbar: Option<ITaskbarList3> =
                    CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok();
                if let Some(ref tb) = taskbar {
                    let _ = tb.HrInit();
                }

                while let Ok(mut next) = rx.recv() {
                    // Drain any queued older updates so rapid progress ticks stay snappy
                    while let Ok(newer) = rx.try_recv() {
                        next = newer;
                    }
                    if let (Some(tb), Some(hwnd)) = (&taskbar, find_main_hwnd()) {
                        apply_state(tb, hwnd, next);
                    }
                }

                drop(taskbar);
                CoUninitialize();
            });
            tx
        });
        let _ = tx.send(state);
    }

    unsafe fn apply_state(tb: &ITaskbarList3, hwnd: HWND, state: TaskbarState) {
        unsafe {
            match state {
                TaskbarState::None => {
                    let _ = tb.SetProgressState(hwnd, TBPF_NOPROGRESS);
                }
                TaskbarState::Indeterminate => {
                    let _ = tb.SetProgressState(hwnd, TBPF_INDETERMINATE);
                }
                TaskbarState::Normal(pct) => {
                    let _ = tb.SetProgressState(hwnd, TBPF_NORMAL);
                    let _ = tb.SetProgressValue(hwnd, (pct.clamp(0.0, 100.0) * 10.0) as u64, 1000);
                }
                TaskbarState::Paused(pct) => {
                    let _ = tb.SetProgressState(hwnd, TBPF_PAUSED);
                    let _ = tb.SetProgressValue(hwnd, (pct.clamp(0.0, 100.0) * 10.0) as u64, 1000);
                }
                TaskbarState::Error(pct) => {
                    let _ = tb.SetProgressState(hwnd, TBPF_ERROR);
                    let _ = tb.SetProgressValue(hwnd, (pct.clamp(0.0, 100.0) * 10.0) as u64, 1000);
                }
            }
        }
    }

    fn find_main_hwnd() -> Option<HWND> {
        struct Search {
            pid: u32,
            found: Option<HWND>,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                let search = &mut *(lparam.0 as *mut Search);
                let mut win_pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
                if win_pid == search.pid && IsWindowVisible(hwnd).as_bool() {
                    search.found = Some(hwnd);
                    return BOOL(0); // stop enumeration
                }
                BOOL(1)
            }
        }

        let mut search = Search {
            pid: std::process::id(),
            found: None,
        };
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut search as *mut Search as isize));
        }
        search.found
    }
}

#[cfg(target_os = "macos")]
mod macos_dock {
    use super::TaskbarState;
    use std::ffi::{CString, c_char, c_void};

    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    pub fn set(state: TaskbarState) {
        let label = match state {
            TaskbarState::None => String::new(),
            TaskbarState::Indeterminate => "…".to_string(),
            TaskbarState::Normal(pct) => format!("{:.0}%", pct.clamp(0.0, 100.0)),
            TaskbarState::Paused(_) => "⏸".to_string(),
            TaskbarState::Error(_) => "!".to_string(),
        };

        unsafe {
            let send_id: extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let send_str: extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let send_void_id: extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
                std::mem::transmute(objc_msgSend as *const ());

            let ns_app_cls = objc_getClass(c"NSApplication".as_ptr());
            let ns_str_cls = objc_getClass(c"NSString".as_ptr());
            if ns_app_cls.is_null() || ns_str_cls.is_null() {
                return;
            }
            let shared_app = send_id(ns_app_cls, sel_registerName(c"sharedApplication".as_ptr()));
            if shared_app.is_null() {
                return;
            }
            let dock_tile = send_id(shared_app, sel_registerName(c"dockTile".as_ptr()));
            if dock_tile.is_null() {
                return;
            }
            if let Ok(c_label) = CString::new(label) {
                let ns_label = send_str(
                    ns_str_cls,
                    sel_registerName(c"stringWithUTF8String:".as_ptr()),
                    c_label.as_ptr(),
                );
                if !ns_label.is_null() {
                    send_void_id(
                        dock_tile,
                        sel_registerName(c"setBadgeLabel:".as_ptr()),
                        ns_label,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        AudioFormat, BrowserCookies, LiveStatus, MediaMode, Platform, VerticalExport,
        VideoContainer,
    };
    use chrono::Utc;
    use std::path::PathBuf;
    use uuid::Uuid;

    fn sample_job(status: DownloadStatus, progress: f32) -> DownloadJob {
        DownloadJob {
            id: Uuid::new_v4(),
            url: "https://youtube.com/watch?v=test".into(),
            platform: Platform::YouTube,
            title: "Test".into(),
            uploader: "Creator".into(),
            thumbnail_path: None,
            mode: MediaMode::Video,
            video_container: VideoContainer::Mp4,
            audio_format: AudioFormat::Mp3,
            quality_label: "1080p".into(),
            format_selector: "best".into(),
            trim: None,
            duration_secs: None,
            output_dir: PathBuf::from("."),
            staging_dir: PathBuf::from("."),
            output_path: None,
            tracked_files: Vec::new(),
            embed_thumbnail: true,
            embed_metadata: true,
            concurrent_fragments: 8,
            cookies_browser: BrowserCookies::None,
            vertical_export: VerticalExport::Off,
            is_live: false,
            live_status: LiveStatus::NotLive,
            progress,
            speed: "—".into(),
            eta: "—".into(),
            total_size: "—".into(),
            status,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn computes_aggregate_taskbar_states() {
        assert_eq!(compute_aggregate_taskbar_state(&[]), TaskbarState::None);
        assert_eq!(
            compute_aggregate_taskbar_state(&[sample_job(DownloadStatus::Downloading, 0.0)]),
            TaskbarState::Indeterminate
        );
        assert_eq!(
            compute_aggregate_taskbar_state(&[
                sample_job(DownloadStatus::Downloading, 40.0),
                sample_job(DownloadStatus::Downloading, 80.0),
            ]),
            TaskbarState::Normal(60.0)
        );
        assert_eq!(
            compute_aggregate_taskbar_state(&[sample_job(DownloadStatus::Paused, 55.0)]),
            TaskbarState::Paused(55.0)
        );
        assert_eq!(
            compute_aggregate_taskbar_state(&[sample_job(DownloadStatus::Completed, 100.0)]),
            TaskbarState::None
        );
    }
}
