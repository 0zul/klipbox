use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskGuardCheck {
    pub available_bytes: u64,
    pub required_bytes: u64,
    pub allowed: bool,
}

/// Resolves the nearest existing ancestor directory so free-space queries work
/// even when the configured output folder has not been created yet.
fn existing_ancestor(path: &Path) -> PathBuf {
    let mut cur = path;
    loop {
        if cur.exists() {
            return cur.to_path_buf();
        }
        match cur.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => cur = parent,
            _ => return PathBuf::from("."),
        }
    }
}

/// Returns free disk space (in bytes) available to the current user at `path`.
#[cfg(target_os = "windows")]
pub fn available_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }

    let target = existing_ancestor(path);
    let wide: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut free_available: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;

    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_available,
            &mut total_bytes,
            &mut total_free,
        )
    };
    if ok != 0 {
        Some(free_available)
    } else {
        None
    }
}

/// Returns free disk space (in bytes) available to the current user at `path`.
#[cfg(not(target_os = "windows"))]
pub fn available_bytes(path: &Path) -> Option<u64> {
    let target = existing_ancestor(path);
    let output = std::process::Command::new("df")
        .arg("-kP")
        .arg(&target)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().nth(1)?;
    // POSIX `df -kP`: Filesystem 1024-blocks Used Available Capacity Mounted-on
    let avail_kb: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    Some(avail_kb.saturating_mul(1024))
}

/// Checks whether `download_dir` has enough free space for a download with an
/// optional estimated size plus a 512 MiB muxing headroom, or at least
/// `min_reserve_gb` GiB free.
pub fn check_download_space(
    download_dir: &Path,
    estimated_bytes: Option<u64>,
    min_reserve_gb: u64,
) -> Option<DiskGuardCheck> {
    let available = available_bytes(download_dir)?;
    Some(evaluate_guard(available, estimated_bytes, min_reserve_gb))
}

/// Pure evaluation helper for unit testing and reuse.
pub fn evaluate_guard(
    available_bytes: u64,
    estimated_bytes: Option<u64>,
    min_reserve_gb: u64,
) -> DiskGuardCheck {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MUX_HEADROOM: u64 = 512 * 1024 * 1024;

    let reserve = min_reserve_gb.saturating_mul(GIB);
    let required_bytes = match estimated_bytes {
        Some(est) if est > 0 => est.saturating_add(MUX_HEADROOM).max(reserve),
        _ => reserve,
    };

    DiskGuardCheck {
        available_bytes,
        required_bytes,
        allowed: available_bytes >= required_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_guard_blocks_when_below_estimate_or_reserve() {
        const GIB: u64 = 1024 * 1024 * 1024;

        // 1.5 GiB free vs 2 GiB reserve -> blocked
        let c1 = evaluate_guard(1536 * 1024 * 1024, None, 2);
        assert!(!c1.allowed);
        assert_eq!(c1.required_bytes, 2 * GIB);

        // 3 GiB free vs 2.8 GiB estimate (+ 0.5 GiB headroom = 3.3 GiB) -> blocked
        let c2 = evaluate_guard(3 * GIB, Some(2800 * 1024 * 1024), 2);
        assert!(!c2.allowed);

        // 10 GiB free vs 2 GiB estimate -> allowed
        let c3 = evaluate_guard(10 * GIB, Some(2 * GIB), 2);
        assert!(c3.allowed);
    }

    #[test]
    fn available_bytes_works_for_current_dir() {
        let free = available_bytes(Path::new("."));
        assert!(free.is_some_and(|b| b > 0));
    }
}
