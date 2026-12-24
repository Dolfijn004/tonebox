//! Noninteractive child processes shared by the GUI player and installer.
//! A piped stdout or PowerShell's -WindowStyle Hidden alone does not prevent
//! Windows from allocating and briefly showing a new console at process startup.
use std::{ffi::OsStr, process::Command};

pub(crate) fn command(program: impl AsRef<OsStr>) -> Command {
    let cmd = Command::new(program);
    #[cfg(windows)]
    let cmd = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = cmd;
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    };
    cmd
}

#[cfg(windows)]
pub(crate) fn powershell(script: &str) -> Command {
    let mut cmd = command("powershell.exe");
    cmd.args([
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ]);
    cmd
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    const PROBE_ENV: &str = "TONEBOX_TEST_WINDOWS_CONSOLE_PROBE";

    // This test re-runs inside a real child launched by the production helper.
    // Ask Windows about the child's console; MainWindowHandle of PowerShell
    // would miss a console belonging to conhost.
    #[test]
    fn native_console_child_probe() {
        let Ok(target) = std::env::var(PROBE_ENV) else {
            return;
        };
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> *mut std::ffi::c_void;
            fn FreeConsole() -> i32;
            fn AttachConsole(pid: u32) -> i32;
        }
        // Only this disposable helper detaches. The target is our own, still
        // live test PowerShell child. ERROR_INVALID_HANDLE = it has no console.
        if target != "own" {
            let pid = target.parse::<u32>().unwrap();
            unsafe { FreeConsole() };
            if unsafe { AttachConsole(pid) } == 0 {
                assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(6));
                println!("TONEBOX_PROBE_NO_VISIBLE_CONSOLE target has no console");
                return;
            }
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn IsWindowVisible(hwnd: *mut std::ffi::c_void) -> i32;
        }
        let hwnd = unsafe { GetConsoleWindow() };
        let visible = !hwnd.is_null() && unsafe { IsWindowVisible(hwnd) } != 0;
        assert!(!visible, "the native child got a visible console");
        println!("TONEBOX_PROBE_NO_VISIBLE_CONSOLE handle={hwnd:p}");
    }

    #[test]
    fn native_helper_has_no_visible_console_and_keeps_stdout() {
        let out = command(std::env::current_exe().unwrap())
            .args(["native_console_child_probe", "--nocapture"])
            .env(PROBE_ENV, "own")
            .output()
            .expect("start the probe");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("TONEBOX_PROBE_NO_VISIBLE_CONSOLE"));
    }

    #[test]
    fn actual_powershell_keeps_stdout_stderr_and_exit_code() {
        use std::{
            io::{BufRead, BufReader, Write},
            process::Stdio,
        };
        let mut ps = powershell("[Console]::Out.WriteLine('ready'); [Console]::Out.Flush(); $null = [Console]::In.ReadLine(); [Console]::Out.Write('tb-stdout'); [Console]::Error.Write('tb-stderr'); exit 17")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().expect("Windows PowerShell");
        let mut ready = String::new();
        BufReader::new(ps.stdout.as_mut().unwrap())
            .read_line(&mut ready)
            .unwrap();
        assert_eq!(ready.trim_end(), "ready");
        let checked = command(std::env::current_exe().unwrap())
            .args(["native_console_child_probe", "--nocapture"])
            .env(PROBE_ENV, ps.id().to_string())
            .output()
            .unwrap();
        ps.stdin.take().unwrap().write_all(b"go\r\n").unwrap();
        let out = ps.wait_with_output().unwrap();
        assert!(
            checked.status.success(),
            "{}",
            String::from_utf8_lossy(&checked.stdout)
        );
        assert!(
            String::from_utf8_lossy(&checked.stdout).contains("TONEBOX_PROBE_NO_VISIBLE_CONSOLE")
        );
        assert_eq!(out.status.code(), Some(17));
        assert_eq!(out.stdout, b"tb-stdout");
        assert_eq!(out.stderr, b"tb-stderr");
    }
}

#[cfg(all(test, unix))]
#[test]
fn posix_background_commands_keep_their_normal_status_and_output() {
    let out = command("sh")
        .args(["-c", "printf tb-out; printf tb-err >&2; exit 17"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(17));
    assert_eq!(out.stdout, b"tb-out");
    assert_eq!(out.stderr, b"tb-err");
}
