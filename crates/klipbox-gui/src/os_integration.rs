use crate::logger;
use crate::model::{DownloadJob, DownloadStatus};

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowWindow,
    HideWindow,
    PauseAll,
    ResumeAll,
    Quit,
}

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

/// Formats a concise tray hover tooltip reflecting active queue progress.
pub fn format_tray_tooltip(jobs: &[DownloadJob]) -> String {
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
        return format!(
            "Klipbox — Downloading {} item(s) · {:.0}%",
            running.len(),
            avg
        );
    }
    let paused_count = jobs
        .iter()
        .filter(|j| matches!(j.status, DownloadStatus::Paused))
        .count();
    if paused_count > 0 {
        return format!("Klipbox — {paused_count} paused download(s)");
    }
    "Klipbox — Media Studio".to_string()
}

/// Starts the native System Tray icon & menu (Windows) and returns a receiver for tray actions.
pub fn init_system_tray(enabled: bool) -> tokio::sync::mpsc::UnboundedReceiver<TrayAction> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    #[cfg(target_os = "windows")]
    win_tray::init(enabled, tx);
    #[cfg(not(target_os = "windows"))]
    let _ = (enabled, tx);
    rx
}

pub fn set_system_tray_enabled(enabled: bool) {
    #[cfg(target_os = "windows")]
    win_tray::set_enabled(enabled);
    #[cfg(not(target_os = "windows"))]
    let _ = enabled;
}

pub fn update_tray_tooltip(text: &str) {
    #[cfg(target_os = "windows")]
    win_tray::set_tooltip(text);
    #[cfg(not(target_os = "windows"))]
    let _ = text;
}

pub fn hide_main_window_to_tray() {
    #[cfg(target_os = "windows")]
    win_tray::hide_main_window();
}

pub fn show_main_window_from_tray() {
    #[cfg(target_os = "windows")]
    win_tray::show_main_window();
}

pub fn shutdown_system_tray() {
    #[cfg(target_os = "windows")]
    win_tray::shutdown();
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

#[cfg(target_os = "windows")]
mod win_tray {
    use super::TrayAction;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use tokio::sync::mpsc::UnboundedSender;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DispatchMessageW, EnumWindows, GetCursorPos, GetMessageW, GetWindowThreadProcessId,
        HICON, HWND_MESSAGE, IDI_APPLICATION, IsWindowVisible, LoadIconW, MF_SEPARATOR, MF_STRING,
        MSG, PostMessageW, RegisterClassW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow,
        ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu,
        TranslateMessage, WM_APP, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };
    use windows::core::{BOOL, PCWSTR, w};

    const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
    const WM_TRAY_CMD: u32 = WM_APP + 2;

    const CMD_SHOW: usize = 1001;
    const CMD_HIDE: usize = 1002;
    const CMD_PAUSE_ALL: usize = 1003;
    const CMD_RESUME_ALL: usize = 1004;
    const CMD_QUIT: usize = 1005;

    const ACTION_UPDATE_TIP: usize = 1;
    const ACTION_ENABLE: usize = 2;
    const ACTION_DISABLE: usize = 3;
    const ACTION_SHUTDOWN: usize = 4;

    static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
    static MAIN_HWND_CACHE: AtomicIsize = AtomicIsize::new(0);
    static TRAY_VISIBLE: AtomicBool = AtomicBool::new(false);
    static ACTION_TX: OnceLock<UnboundedSender<TrayAction>> = OnceLock::new();
    static TOOLTIP_TEXT: OnceLock<Mutex<String>> = OnceLock::new();

    pub fn init(enabled: bool, tx: UnboundedSender<TrayAction>) {
        let _ = ACTION_TX.set(tx);
        let _ = TOOLTIP_TEXT.set(Mutex::new("Klipbox — Media Studio".to_string()));

        std::thread::spawn(move || unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let class_name = w!("KlipboxTrayHiddenClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let Ok(hwnd) = CreateWindowExW(
                Default::default(),
                class_name,
                w!("KlipboxTray"),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(hinst.into()),
                None,
            ) else {
                return;
            };

            TRAY_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

            if enabled {
                add_icon(hwnd);
            }

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            remove_icon(hwnd);
        });
    }

    pub fn set_enabled(enabled: bool) {
        let raw = TRAY_HWND.load(Ordering::SeqCst);
        if raw != 0 {
            let cmd = if enabled { ACTION_ENABLE } else { ACTION_DISABLE };
            unsafe {
                let _ = PostMessageW(Some(HWND(raw as _)), WM_TRAY_CMD, WPARAM(cmd), LPARAM(0));
            }
        }
    }

    pub fn set_tooltip(text: &str) {
        if let Some(lock) = TOOLTIP_TEXT.get()
            && let Ok(mut guard) = lock.lock()
        {
            *guard = text.to_string();
        }
        let raw = TRAY_HWND.load(Ordering::SeqCst);
        if raw != 0 && TRAY_VISIBLE.load(Ordering::Relaxed) {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as _)),
                    WM_TRAY_CMD,
                    WPARAM(ACTION_UPDATE_TIP),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn hide_main_window() {
        if let Some(hwnd) = find_or_cached_main_hwnd() {
            MAIN_HWND_CACHE.store(hwnd.0 as isize, Ordering::SeqCst);
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    pub fn show_main_window() {
        if let Some(hwnd) = find_or_cached_main_hwnd() {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn shutdown() {
        let raw = TRAY_HWND.load(Ordering::SeqCst);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as _)),
                    WM_TRAY_CMD,
                    WPARAM(ACTION_SHUTDOWN),
                    LPARAM(0),
                );
            }
        }
    }

    fn find_or_cached_main_hwnd() -> Option<HWND> {
        struct Search {
            pid: u32,
            tray_hwnd: isize,
            found: Option<HWND>,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                let s = &mut *(lparam.0 as *mut Search);
                if hwnd.0 as isize == s.tray_hwnd {
                    return BOOL(1);
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == s.pid && IsWindowVisible(hwnd).as_bool() {
                    s.found = Some(hwnd);
                    return BOOL(0);
                }
                BOOL(1)
            }
        }

        let mut search = Search {
            pid: std::process::id(),
            tray_hwnd: TRAY_HWND.load(Ordering::SeqCst),
            found: None,
        };
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut search as *mut Search as isize));
        }
        if let Some(h) = search.found {
            MAIN_HWND_CACHE.store(h.0 as isize, Ordering::SeqCst);
            return Some(h);
        }
        let cached = MAIN_HWND_CACHE.load(Ordering::SeqCst);
        if cached != 0 {
            Some(HWND(cached as _))
        } else {
            None
        }
    }

    unsafe fn build_nid(hwnd: HWND) -> NOTIFYICONDATAW {
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let icon: HICON = LoadIconW(Some(hinst.into()), PCWSTR(1usize as *const u16))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default();

            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAY_CALLBACK,
                hIcon: icon,
                ..Default::default()
            };

            let tip = TOOLTIP_TEXT
                .get()
                .and_then(|m| m.lock().ok())
                .map(|g| g.clone())
                .unwrap_or_else(|| "Klipbox — Media Studio".to_string());
            let encoded: Vec<u16> = tip.encode_utf16().take(127).collect();
            for (i, ch) in encoded.into_iter().enumerate() {
                nid.szTip[i] = ch;
            }
            nid
        }
    }

    unsafe fn add_icon(hwnd: HWND) {
        if TRAY_VISIBLE.swap(true, Ordering::SeqCst) {
            return;
        }
        unsafe {
            let nid = build_nid(hwnd);
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }

    unsafe fn modify_icon_tip(hwnd: HWND) {
        if !TRAY_VISIBLE.load(Ordering::Relaxed) {
            return;
        }
        unsafe {
            let nid = build_nid(hwnd);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    unsafe fn remove_icon(hwnd: HWND) {
        if !TRAY_VISIBLE.swap(false, Ordering::SeqCst) {
            return;
        }
        unsafe {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    unsafe fn show_context_menu(hwnd: HWND) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW, w!("Open Klipbox"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_HIDE, w!("Hide to Tray"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_PAUSE_ALL, w!("Pause All Downloads"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_RESUME_ALL, w!("Resume All Downloads"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Quit Klipbox"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                Some(0),
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);

            let action = match cmd.0 as usize {
                CMD_SHOW => {
                    show_main_window();
                    Some(TrayAction::ShowWindow)
                }
                CMD_HIDE => {
                    hide_main_window();
                    Some(TrayAction::HideWindow)
                }
                CMD_PAUSE_ALL => Some(TrayAction::PauseAll),
                CMD_RESUME_ALL => Some(TrayAction::ResumeAll),
                CMD_QUIT => Some(TrayAction::Quit),
                _ => None,
            };
            if let Some(act) = action
                && let Some(tx) = ACTION_TX.get()
            {
                let _ = tx.send(act);
            }
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            match msg {
                WM_TRAY_CALLBACK => {
                    let event = (lparam.0 & 0xFFFF) as u32;
                    match event {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                            show_main_window();
                            if let Some(tx) = ACTION_TX.get() {
                                let _ = tx.send(TrayAction::ShowWindow);
                            }
                        }
                        WM_RBUTTONUP => {
                            show_context_menu(hwnd);
                        }
                        _ => {}
                    }
                    LRESULT(0)
                }
                WM_TRAY_CMD => {
                    match wparam.0 {
                        ACTION_UPDATE_TIP => modify_icon_tip(hwnd),
                        ACTION_ENABLE => add_icon(hwnd),
                        ACTION_DISABLE => remove_icon(hwnd),
                        ACTION_SHUTDOWN => {
                            remove_icon(hwnd);
                            windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
                        }
                        _ => {}
                    }
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_dock {
    use super::TaskbarState;
    use std::ffi::{CString, c_char, c_void};

    #[link(name = "objc")]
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
            filename_template: "%(title)s.%(ext)s".into(),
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
