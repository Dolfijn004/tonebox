use super::{wide, win};
use std::path::Path;

const KEY: &str = r"Software\Classes\tonebox";
fn read(path: &str, name: &str) -> Result<Option<String>, String> {
    read_in(win::HKCU, path, name)
}
fn read_in(root: win::Hkey, path: &str, name: &str) -> Result<Option<String>, String> {
    let mut size = 0u32;
    unsafe {
        // RRF_RT_REG_SZ: never expand environment variables or accept arbitrary types.
        let mut rc = win::RegGetValueW(
            root,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            2,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        );
        if matches!(rc, 2 | 3) {
            return Ok(None);
        }
        if rc != 0 || size > 64 * 1024 {
            return Err(format!("Couldn't read protocol registration ({rc})."));
        }
        let mut value = vec![0u16; (size as usize).div_ceil(2)];
        rc = win::RegGetValueW(
            root,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            2,
            std::ptr::null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        );
        if rc != 0 {
            return Err(format!("Couldn't verify protocol registration ({rc})."));
        }
        while value.last() == Some(&0) {
            value.pop();
        }
        Ok(Some(
            String::from_utf16(&value).map_err(|_| "Invalid registration".to_string())?,
        ))
    }
}
fn set(path: &str, name: &str, value: &str) -> Result<(), String> {
    unsafe {
        let mut key = std::ptr::null_mut();
        let rc = win::RegCreateKeyExW(
            win::HKCU,
            wide(path).as_ptr(),
            0,
            std::ptr::null(),
            0,
            0x20006,
            std::ptr::null_mut(),
            &mut key,
            std::ptr::null_mut(),
        );
        if rc != 0 {
            return Err(format!("Couldn't register ToneBox links ({rc})."));
        }
        let value = wide(value);
        let rc = win::RegSetValueExW(
            key,
            wide(name).as_ptr(),
            0,
            1,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        );
        win::RegCloseKey(key);
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("Couldn't register ToneBox link settings ({rc})."))
        }
    }
}
fn command(exe: &Path) -> String {
    format!(r#""{}" --open-link "%1""#, exe.display())
}
const FOREIGN: &str =
    "The tonebox: link scheme belongs to another or delegated application; it was left unchanged.";
fn exists(root: win::Hkey, key: &str) -> Result<bool, String> {
    let mut h = std::ptr::null_mut();
    let rc = unsafe { win::RegOpenKeyExW(root, wide(key).as_ptr(), 0, 1, &mut h) };
    match rc {
        0 => {
            unsafe { win::RegCloseKey(h) };
            Ok(true)
        }
        2 | 3 => Ok(false),
        _ => Err(format!("Could not inspect Windows link ownership ({rc}).")),
    }
}
#[derive(Copy, Clone, PartialEq, Debug)]
enum Owner {
    Empty,
    Ours,
    Foreign,
}
fn inspect(root: win::Hkey, key: &str, exe: &Path) -> Result<Owner, String> {
    if !exists(root, key)? {
        return Ok(Owner::Empty);
    }
    let shell = format!(r"{key}\shell");
    let verb = format!(r"{shell}\open");
    let open = format!(r"{verb}\command");
    let ours = read_in(root, &open, "")?.is_some_and(|s| s.eq_ignore_ascii_case(&command(exe)));
    // A delegate may coexist with a command, and a different default verb wins over "open".
    if !ours
        || read_in(root, &open, "DelegateExecute")?.is_some()
        || read_in(root, &verb, "ExplorerCommandHandler")?.is_some()
        || exists(root, &format!(r"{verb}\DropTarget"))?
        || read_in(root, &shell, "")?
            .is_some_and(|s| !s.is_empty() && !s.eq_ignore_ascii_case("open"))
    {
        return Ok(Owner::Foreign);
    }
    Ok(Owner::Ours)
}
fn fill(key: &str, exe: &Path) -> Result<(), String> {
    set(key, "", "URL:ToneBox track")?;
    set(key, "URL Protocol", "")?;
    set(
        &format!(r"{key}\DefaultIcon"),
        "",
        &format!(r#""{}",0"#, exe.display()),
    )?;
    set(&format!(r"{key}\shell\open\command"), "", &command(exe))
}
fn stage_then_publish(
    key: &str,
    fill: impl FnOnce(&str) -> Result<(), String>,
    recheck: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let (_, leaf) = key.rsplit_once('\\').ok_or("Invalid scheme location")?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let stage = format!("{key}-staging-{}-{nonce}", std::process::id());
    let mut h = std::ptr::null_mut();
    let mut disp = 0u32;
    let rc = unsafe {
        win::RegCreateKeyExW(
            win::HKCU,
            wide(&stage).as_ptr(),
            0,
            std::ptr::null(),
            0,
            0x10000 | 0x2001f,
            std::ptr::null_mut(),
            &mut h,
            &mut disp,
        )
    };
    if rc != 0 {
        return Err(format!(
            "Couldn't stage ToneBox's own link registration ({rc})."
        ));
    }
    struct Staging {
        h: win::Hkey,
        path: String,
        owned: bool,
    }
    impl Drop for Staging {
        fn drop(&mut self) {
            unsafe {
                win::RegCloseKey(self.h);
                if self.owned {
                    win::RegDeleteTreeW(win::HKCU, wide(&self.path).as_ptr());
                }
            }
        }
    }
    let mut stage = Staging {
        h,
        path: stage,
        owned: disp == 1,
    };
    if !stage.owned {
        return Err("Could not reserve a unique staging key.".into());
    }
    fill(&stage.path)?;
    recheck()?;
    // One registry rename exposes the complete tree. An existing sibling is never replaced.
    let rc = unsafe { win::RegRenameKey(stage.h, std::ptr::null(), wide(leaf).as_ptr()) };
    if rc != 0 {
        return Err(format!(
            "Couldn't finish the ToneBox link registration ({rc})."
        ));
    }
    stage.owned = false;
    Ok(())
}
fn register_at_view(
    key: &str,
    exe: &Path,
    view: impl Fn() -> Result<Owner, String>,
) -> Result<(), String> {
    match view()? {
        Owner::Foreign => return Err(FOREIGN.into()),
        Owner::Ours => return Ok(()),
        Owner::Empty => {}
    }
    stage_then_publish(
        key,
        |tmp| fill(tmp, exe),
        || {
            if view()? == Owner::Empty {
                Ok(())
            } else {
                Err(FOREIGN.into())
            }
        },
    )
}
#[cfg(test)]
fn register_at(key: &str, exe: &Path) -> Result<(), String> {
    register_at_view(key, exe, || inspect(win::HKCU, key, exe))
}
fn unregister_at(key: &str, exe: &Path) -> Result<(), String> {
    if inspect(win::HKCU, key, exe)? == Owner::Ours {
        let rc = unsafe { win::RegDeleteTreeW(win::HKCU, wide(key).as_ptr()) };
        if !matches!(rc, 0 | 2 | 3) {
            return Err(format!("Couldn't remove ToneBox link registration ({rc})."));
        }
    }
    Ok(())
}
pub(super) fn install(exe: &Path) -> Result<(), String> {
    // HKCR is Windows' merged view, including machine-wide handlers. UserChoice is read-only.
    register_at_view(KEY, exe, || {
        let selected = read(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\tonebox\UserChoice",
            "ProgId",
        )?;
        if selected.is_some_and(|s| {
            !s.eq_ignore_ascii_case("tonebox")
                && !s.eq_ignore_ascii_case(r"Applications\Tonebox.exe")
        }) {
            return Ok(Owner::Foreign);
        }
        inspect(win::HKCR, "tonebox", exe)
    })
}
pub(super) fn uninstall(exe: &Path) -> Result<(), String> {
    unregister_at(KEY, exe)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_ownership_and_uninstall_round_trip() {
        let key = format!(r"Software\ToneBox-Test-Link-{}", std::process::id());
        let exe = Path::new(r"C:\ToneBox Test\Tonebox.exe");
        register_at(&key, exe).unwrap();
        register_at(&key, exe).unwrap();
        assert_eq!(read(&key, "URL Protocol").unwrap().as_deref(), Some(""));
        let open = format!(r"{key}\shell\open\command");
        assert_eq!(
            read(&open, "").unwrap().as_deref(),
            Some(r#""C:\ToneBox Test\Tonebox.exe" --open-link "%1""#)
        );
        let other = Path::new(r"C:\Other\Player.exe");
        assert!(register_at(&key, other).is_err());
        unregister_at(&key, other).unwrap();
        assert!(read(&open, "").unwrap().is_some());
        unregister_at(&key, exe).unwrap();
        assert!(read(&open, "").unwrap().is_none());
    }
}
#[cfg(test)]
mod shell_integration {
    use super::*;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            verb: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    // Real Windows Shell resolution, with an isolated scheme and a tiny noninteractive application.
    // The test never registers tonebox: or starts ToneBox, Spotify or a browser.
    #[test]
    fn os_shell_dispatches_a_quoted_exe_and_one_whole_uri() {
        let id = std::process::id();
        let scheme = format!("tonebox-qa-{id}");
        let key = format!(r"Software\Classes\{scheme}");
        let uri = format!("{scheme}://play/track/0123456789abcdefghijAB");
        let dir = std::env::temp_dir().join(format!("ToneBox link fixture {id}"));
        std::fs::create_dir(&dir).unwrap();
        let exe = dir.join("ToneBox fixture.exe");
        let source = dir.join("probe.rs");
        let out = dir.join("received");
        struct Cleanup {
            key: String,
            exe: std::path::PathBuf,
            dir: std::path::PathBuf,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = unregister_at(&self.key, &self.exe);
                for name in [
                    "probe.rs",
                    "ToneBox fixture.exe",
                    "ToneBox fixture.pdb",
                    "received",
                ] {
                    let _ = std::fs::remove_file(self.dir.join(name));
                }
                let _ = std::fs::remove_dir(&self.dir);
            }
        }
        let _cleanup = Cleanup {
            key: key.clone(),
            exe: exe.clone(),
            dir: dir.clone(),
        };
        let program = r#"#![windows_subsystem="windows"]
        fn main(){let args:Vec<_>=std::env::args().skip(1).collect();assert_eq!(args.len(),2);assert_eq!(args[0],"--open-link");
        std::fs::write(std::env::current_exe().unwrap().parent().unwrap().join("received"),args[1].as_bytes()).unwrap();}"#;
        std::fs::write(&source, program).unwrap();
        assert!(
            std::process::Command::new("rustc")
                .arg(&source)
                .arg("-o")
                .arg(&exe)
                .status()
                .unwrap()
                .success()
        );
        register_at(&key, &exe).unwrap();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                wide("open").as_ptr(),
                wide(&uri).as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        assert!(result > 32, "Windows shell resolution failed ({result})");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while !out.exists() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        assert_eq!(std::fs::read_to_string(out).unwrap(), uri);
    }
}
#[cfg(test)]
mod atomic_tests {
    use super::*;
    #[test]
    fn delegated_and_effective_machine_handlers_are_not_shadowed() {
        let scheme = format!("tonebox-qa-view-{}", std::process::id());
        let key = format!(r"Software\Classes\{scheme}");
        let exe = Path::new(r"C:\ToneBox Test\Tonebox.exe");
        // Fake a lower-priority ownership source: an empty HKCU destination is never created.
        let lower = || Ok(Owner::Foreign);
        assert!(register_at_view(&key, exe, lower).is_err());
        assert!(!exists(win::HKCU, &key).unwrap());
        // The real merged HKCR view sees this disposable class. A matching command plus COM delegate is foreign.
        register_at(&key, exe).unwrap();
        assert_eq!(inspect(win::HKCR, &scheme, exe).unwrap(), Owner::Ours);
        set(
            &format!(r"{key}\shell\open\command"),
            "DelegateExecute",
            "{fixture}",
        )
        .unwrap();
        assert_eq!(inspect(win::HKCR, &scheme, exe).unwrap(), Owner::Foreign);
        assert!(register_at_view(&key, exe, || inspect(win::HKCR, &scheme, exe)).is_err());
        unregister_at(&key, exe).unwrap();
        assert_eq!(
            read(&format!(r"{key}\shell\open\command"), "DelegateExecute")
                .unwrap()
                .as_deref(),
            Some("{fixture}")
        );
        // Test-created disposable handler only.
        unsafe {
            win::RegDeleteTreeW(win::HKCU, wide(&key).as_ptr());
        }
    }
    #[test]
    fn failed_staged_write_and_late_conflict_leave_no_partial_handler() {
        let key = format!(r"Software\ToneBox-Test-Failure-{}", std::process::id());
        let mut observed = String::new();
        let err = stage_then_publish(
            &key,
            |tmp| {
                observed = tmp.to_owned();
                set(tmp, "", "partial fixture")?;
                Err("injected midway failure".into())
            },
            || Ok(()),
        );
        assert!(err.is_err());
        assert!(!exists(win::HKCU, &key).unwrap());
        assert!(!exists(win::HKCU, &observed).unwrap());
        let err = stage_then_publish(
            &key,
            |tmp| {
                observed = tmp.to_owned();
                set(tmp, "", "complete")
            },
            || {
                set(&key, "", "new foreign owner")?;
                Err("new competing handler".into())
            },
        );
        assert!(err.is_err());
        assert!(!exists(win::HKCU, &observed).unwrap());
        assert_eq!(
            read(&key, "").unwrap().as_deref(),
            Some("new foreign owner")
        );
        unsafe {
            win::RegDeleteTreeW(win::HKCU, wide(&key).as_ptr());
        }
    }
}
