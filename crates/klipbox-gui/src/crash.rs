use crate::{engine, logger, runtime};
use chrono::Local;
use std::backtrace::Backtrace;
use std::path::PathBuf;

/// Installs both:
/// 1. A native OS unhandled exception filter (Windows `SetUnhandledExceptionFilter`
///    + `MiniDumpWriteDump` with comprehensive diagnostic flags)
/// 2. A Rust panic hook that writes a rich `.dmp` minidump + human-readable
///    `.crash.txt` report with full backtrace and terminates active child processes.
pub fn install() {
    #[cfg(target_os = "windows")]
    win_dump::install_exception_filter();

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let timestamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let crashes_dir = runtime::crashes_dir();
        let dmp_path = crashes_dir.join(format!("klipbox_crash_{timestamp}.dmp"));
        let txt_path = crashes_dir.join(format!("klipbox_crash_{timestamp}.crash.txt"));

        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".into());

        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".into()
        };

        let backtrace = Backtrace::force_capture();
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");

        let report = format!(
            "Klipbox Crash Report\n\
             ====================\n\
             Timestamp : {timestamp}\n\
             Version   : {} ({})\n\
             OS / Arch : {} / {}\n\
             Thread    : {thread_name}\n\
             Location  : {location}\n\
             Message   : {payload}\n\
             Log File  : {}\n\
             Minidump  : {}\n\n\
             Backtrace:\n\
             {backtrace}\n",
            env!("CARGO_PKG_VERSION"),
            env!("KLIPBOX_GIT_HASH"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            logger::log_file_path().display(),
            dmp_path.display(),
        );

        let _ = std::fs::write(&txt_path, report);

        #[cfg(target_os = "windows")]
        let dump_ok = win_dump::write_minidump(&dmp_path, std::ptr::null_mut());
        #[cfg(not(target_os = "windows"))]
        let dump_ok = false;

        logger::error(
            "Crash",
            format!(
                "Panic at {location}: {payload} | report: {} | minidump: {} (ok={dump_ok})",
                txt_path.display(),
                dmp_path.display()
            ),
        );

        // Ensure no yt-dlp / ffmpeg child processes are orphaned on crash
        engine::kill_all_active_processes();

        prev_hook(info);
    }));

    logger::info(
        "Crash",
        format!(
            "Crash dump handler initialized (dir: {})",
            runtime::crashes_dir().display()
        ),
    );
}

pub fn crashes_dir() -> PathBuf {
    runtime::crashes_dir()
}

#[cfg(target_os = "windows")]
mod win_dump {
    use crate::{engine, runtime};
    use chrono::Local;
    use std::ffi::{CString, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    type Handle = *mut c_void;
    type HModule = *mut c_void;
    type Dword = u32;
    type Bool = i32;

    const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;
    const GENERIC_WRITE: Dword = 0x4000_0000;
    const CREATE_ALWAYS: Dword = 2;
    const FILE_ATTRIBUTE_NORMAL: Dword = 0x0000_0080;
    const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

    // Comprehensive diagnostic minidump flags:
    // DataSegs | HandleData | UnloadedModules | IndirectlyReferencedMemory
    // | ProcessThreadData | PrivateReadWriteMemory | FullMemoryInfo
    // | ThreadInfo | CodeSegs
    const RICH_MINIDUMP_FLAGS: Dword =
        0x0000_0001 // MiniDumpWithDataSegs
        | 0x0000_0004 // MiniDumpWithHandleData
        | 0x0000_0020 // MiniDumpWithUnloadedModules
        | 0x0000_0040 // MiniDumpWithIndirectlyReferencedMemory
        | 0x0000_0100 // MiniDumpWithProcessThreadData
        | 0x0000_0200 // MiniDumpWithPrivateReadWriteMemory
        | 0x0000_0800 // MiniDumpWithFullMemoryInfo
        | 0x0000_1000 // MiniDumpWithThreadInfo
        | 0x0000_2000; // MiniDumpWithCodeSegs

    // Fallback lighter flags if the OS refuses private RW memory under low-memory pressure
    const FALLBACK_MINIDUMP_FLAGS: Dword =
        0x0000_0001 | 0x0000_0004 | 0x0000_0020 | 0x0000_0040 | 0x0000_0100 | 0x0000_1000;

    #[repr(C, packed(4))]
    struct MinidumpExceptionInformation {
        thread_id: Dword,
        exception_pointers: *mut c_void,
        client_pointers: Bool,
    }

    type MiniDumpWriteDumpFn = unsafe extern "system" fn(
        h_process: Handle,
        process_id: Dword,
        h_file: Handle,
        dump_type: Dword,
        exception_param: *const MinidumpExceptionInformation,
        user_stream_param: *const c_void,
        callback_param: *const c_void,
    ) -> Bool;

    type ExceptionFilterFn = unsafe extern "system" fn(*mut c_void) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Handle;
        fn GetCurrentProcessId() -> Dword;
        fn GetCurrentThreadId() -> Dword;
        fn LoadLibraryA(lp_lib_file_name: *const i8) -> HModule;
        fn GetProcAddress(h_module: HModule, lp_proc_name: *const i8) -> *const c_void;
        fn CreateFileW(
            lp_file_name: *const u16,
            dw_desired_access: Dword,
            dw_share_mode: Dword,
            lp_security_attributes: *mut c_void,
            dw_creation_disposition: Dword,
            dw_flags_and_attributes: Dword,
            h_template_file: Handle,
        ) -> Handle;
        fn CloseHandle(h_object: Handle) -> Bool;
        fn SetUnhandledExceptionFilter(lp_top_level_exception_filter: ExceptionFilterFn) -> *mut c_void;
    }

    pub fn install_exception_filter() {
        unsafe {
            SetUnhandledExceptionFilter(unhandled_exception_filter);
        }
    }

    unsafe extern "system" fn unhandled_exception_filter(exception_pointers: *mut c_void) -> i32 {
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
        let path = runtime::crashes_dir().join(format!("klipbox_exception_{stamp}.dmp"));
        write_minidump(&path, exception_pointers);
        engine::kill_all_active_processes();
        EXCEPTION_CONTINUE_SEARCH
    }

    pub fn write_minidump(path: &Path, exception_pointers: *mut c_void) -> bool {
        unsafe {
            let dll_name = CString::new("dbghelp.dll").unwrap();
            let module = LoadLibraryA(dll_name.as_ptr());
            if module.is_null() {
                return false;
            }
            let fn_name = CString::new("MiniDumpWriteDump").unwrap();
            let proc = GetProcAddress(module, fn_name.as_ptr());
            if proc.is_null() {
                return false;
            }
            let write_dump: MiniDumpWriteDumpFn = std::mem::transmute(proc);

            let wide_path: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            let file_handle = CreateFileW(
                wide_path.as_ptr(),
                GENERIC_WRITE,
                0,
                std::ptr::null_mut(),
                CREATE_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            );
            if file_handle == INVALID_HANDLE_VALUE || file_handle.is_null() {
                return false;
            }

            let exc_info = MinidumpExceptionInformation {
                thread_id: GetCurrentThreadId(),
                exception_pointers,
                client_pointers: 0,
            };
            let exc_ptr = if exception_pointers.is_null() {
                std::ptr::null()
            } else {
                &exc_info as *const _
            };

            let mut ok = write_dump(
                GetCurrentProcess(),
                GetCurrentProcessId(),
                file_handle,
                RICH_MINIDUMP_FLAGS,
                exc_ptr,
                std::ptr::null(),
                std::ptr::null(),
            );

            if ok == 0 {
                ok = write_dump(
                    GetCurrentProcess(),
                    GetCurrentProcessId(),
                    file_handle,
                    FALLBACK_MINIDUMP_FLAGS,
                    exc_ptr,
                    std::ptr::null(),
                    std::ptr::null(),
                );
            }

            CloseHandle(file_handle);
            ok != 0
        }
    }
}
