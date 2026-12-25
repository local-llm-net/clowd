//! Windows probes and file handling, independent of the desktop runtime.
use std::io;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::OnceLock;

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        window: *mut std::ffi::c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> isize;
}

pub fn open_release_page() -> io::Result<()> {
    use std::ptr::{null, null_mut};
    let url: Vec<u16> = "https://github.com/local-llm-net/clowd/releases/latest\0"
        .encode_utf16()
        .collect();
    // SAFETY: the fixed URL is NUL terminated. Use the user's default HTTPS
    // handler with no arguments, custom verb or elevation.
    let result = unsafe { ShellExecuteW(null_mut(), null(), url.as_ptr(), null(), null(), 1) };
    if result <= 32 {
        return Err(io::Error::other(format!(
            "Could not open the default browser (ShellExecute: {result})."
        )));
    }
    Ok(())
}

pub fn newer_version(installed: &str, available: &str) -> Option<bool> {
    fn parse(version: &str) -> Option<[u32; 3]> {
        let mut parts = version.split('.');
        let mut result = [0; 3];
        for value in &mut result {
            let part = parts.next()?;
            if !part.bytes().all(|b| b.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
            {
                return None;
            }
            *value = part.parse().ok()?;
        }
        parts.next().is_none().then_some(result)
    }
    Some(parse(available)? > parse(installed)?)
}

#[repr(C)]
#[derive(Default)]
struct PowerStatus {
    ac: u8,
    battery: u8,
    percent: u8,
    saver: u8,
    remaining: u32,
    lifetime: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(status: *mut PowerStatus) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmGetColorizationColor(color: *mut u32, opaque: *mut i32) -> i32;
}

pub fn conserve_power() -> bool {
    let mut status = PowerStatus::default();
    // SAFETY: writable SYSTEM_POWER_STATUS with the Win32 layout.
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    ok != 0 && (status.ac == 0 || status.saver == 1)
}

pub fn auto_threads(physical: i32, conserve: bool) -> i32 {
    if conserve {
        (physical / 2).max(1)
    } else {
        (physical - 1).max(1)
    }
}

pub fn accent() -> Option<[u8; 3]> {
    let (mut color, mut opaque) = (0, 0);
    // SAFETY: both out parameters are valid for the duration of the call.
    let result = unsafe { DwmGetColorizationColor(&mut color, &mut opaque) };
    let [_, red, green, blue] = color.to_be_bytes();
    (result == 0).then_some([red, green, blue])
}

pub fn powershell(script: &str) -> io::Result<String> {
    let system =
        std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing SystemRoot"))?;
    let output = Command::new(
        std::path::PathBuf::from(system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    )
    .creation_flags(0x08000000) // CREATE_NO_WINDOW
    .args(["-NoProfile", "-NonInteractive", "-Command", script])
    .env("CLOWD_PROGRAM", std::env::current_exe()?)
    .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub fn adapters() -> &'static str {
    static NAMES: OnceLock<String> = OnceLock::new();
    NAMES.get_or_init(|| {
        // Include render-only adapters on hybrid laptops.
        let query = r#"[Console]::OutputEncoding = [Text.Encoding]::UTF8
            (Get-CimInstance Win32_VideoController -Property Name -OperationTimeoutSec 5 -ErrorAction Stop | Select-Object -ExpandProperty Name -Unique) -join ', '"#;
        powershell(query).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "Unknown".into())
    })
}

pub fn retry_locked<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for delay in [25, 50, 100, 200] {
        match op() {
            Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            result => return result,
        }
    }
    op()
}

pub fn file_error(error: io::Error) -> io::Error {
    let hint = match error.raw_os_error() {
        Some(32 | 33) => "Close other programs using this file and retry.",
        Some(5) => "Check folder permissions and Windows Controlled folder access.",
        Some(112) => "Free space on the drive and retry.",
        _ => return error,
    };
    io::Error::new(error.kind(), format!("{error}. {hint}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_stable_versions_are_offered() {
        assert_eq!(newer_version("0.9.9", "0.10.0"), Some(true));
        assert_eq!(newer_version("0.2.0", "0.2.0"), Some(false));
        assert_eq!(newer_version("1.0.0", "0.9.9"), Some(false));
        for bad in ["1.2", "1.2.3.4", "1.2.3-beta", "v1.2.3", "01.2.3", "1.2.+3"] {
            assert_eq!(newer_version("0.2.0", bad), None);
        }
    }

    #[test]
    fn reserves_capacity_and_keeps_one_worker() {
        assert_eq!(auto_threads(6, false), 5);
        assert_eq!(auto_threads(6, true), 3);
        for n in [1, 2] {
            assert_eq!(auto_threads(n, true), 1);
            assert_eq!(auto_threads(n, false), 1);
        }
    }

    #[test]
    fn transient_locks_retry_but_access_denied_does_not() {
        for code in [32, 33, 5] {
            let mut attempts = 0;
            let result = retry_locked(|| {
                attempts += 1;
                if attempts == 1 {
                    Err(io::Error::from_raw_os_error(code))
                } else {
                    Ok(())
                }
            });
            assert_eq!(result.is_ok(), code != 5);
            assert_eq!(attempts, if code == 5 { 1 } else { 2 });
        }
    }

    #[test]
    fn persistent_lock_has_a_bounded_retry_and_actionable_message() {
        let mut attempts = 0;
        let error = retry_locked::<()>(|| {
            attempts += 1;
            Err(io::Error::from_raw_os_error(32))
        })
        .unwrap_err();
        assert_eq!(attempts, 5);
        assert!(file_error(error)
            .to_string()
            .contains("Close other programs"));
    }

    #[test]
    fn desktop_probes() {
        assert_eq!(std::mem::size_of::<PowerStatus>(), 12);
        println!(
            "Power saving: {}, accent: {:?}, GPU: {}",
            conserve_power(),
            accent(),
            adapters()
        );
        assert!(!adapters().is_empty());
    }
}
