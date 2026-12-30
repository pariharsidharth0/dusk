use crate::models::PowerAction;

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::ptr;

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows_sys::Win32::System::Power::SetSuspendState;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
    };
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
        INFINITE,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION;

    use super::PowerAction;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "Dusk";
    const INSTANCE_MUTEX_NAME: &str = r"Local\DuskPowerWidgetMutex";
    const SHOW_EVENT_NAME: &str = r"Local\DuskPowerWidgetShowEvent";

    pub struct InstanceGuard {
        mutex: HANDLE,
        show_event: HANDLE,
    }

    unsafe impl Send for InstanceGuard {}

    impl InstanceGuard {
        pub fn show_event_raw(&self) -> isize {
            self.show_event as isize
        }
    }

    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            unsafe {
                if !self.show_event.is_null() {
                    CloseHandle(self.show_event);
                }
                if !self.mutex.is_null() {
                    CloseHandle(self.mutex);
                }
            }
        }
    }

    pub enum SingleInstanceResult {
        Primary(InstanceGuard),
        AlreadyRunning,
    }

    pub fn acquire_single_instance() -> SingleInstanceResult {
        let mutex_name = to_wide(INSTANCE_MUTEX_NAME);
        let event_name = to_wide(SHOW_EVENT_NAME);
        unsafe {
            let mutex = CreateMutexW(ptr::null(), 0, mutex_name.as_ptr());
            let already_exists = GetLastError() == ERROR_ALREADY_EXISTS;
            if already_exists {
                if !mutex.is_null() {
                    CloseHandle(mutex);
                }
                let evt = OpenEventW(EVENT_MODIFY_STATE, 0, event_name.as_ptr());
                if !evt.is_null() {
                    let _ = SetEvent(evt);
                    CloseHandle(evt);
                }
                return SingleInstanceResult::AlreadyRunning;
            }
            let show_event = CreateEventW(ptr::null(), 0, 0, event_name.as_ptr());
            SingleInstanceResult::Primary(InstanceGuard { mutex, show_event })
        }
    }

    pub fn spawn_show_listener(event_raw: isize, on_show: impl Fn() + Send + 'static) {
        if event_raw == 0 {
            return;
        }
        std::thread::spawn(move || {
            let handle = event_raw as HANDLE;
            loop {
                let res = unsafe { WaitForSingleObject(handle, INFINITE) };
                if res == WAIT_OBJECT_0 {
                    on_show();
                } else {
                    break;
                }
            }
        });
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn get_idle_seconds() -> u64 {
        unsafe {
            let mut lii = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut lii) == 0 {
                return 0;
            }
            let now = GetTickCount();
            let elapsed_ms = now.wrapping_sub(lii.dwTime);
            (elapsed_ms / 1000) as u64
        }
    }

    pub fn execute_action(action: PowerAction, force: bool) -> Result<(), String> {
        match action {
            PowerAction::Shutdown => {
                let mut cmd = Command::new("shutdown.exe");
                cmd.arg("/s");
                if force {
                    cmd.arg("/f");
                }
                cmd.args(["/t", "0"]).creation_flags(CREATE_NO_WINDOW);
                let out = cmd
                    .output()
                    .map_err(|e| format!("Failed to invoke shutdown.exe: {e}"))?;
                if out.status.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "shutdown.exe exited with code {:?}",
                        out.status.code()
                    ))
                }
            }
            PowerAction::Restart => {
                let mut cmd = Command::new("shutdown.exe");
                cmd.arg("/r");
                if force {
                    cmd.arg("/f");
                }
                cmd.args(["/t", "0"]).creation_flags(CREATE_NO_WINDOW);
                let out = cmd
                    .output()
                    .map_err(|e| format!("Failed to invoke shutdown.exe: {e}"))?;
                if out.status.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "shutdown.exe exited with code {:?}",
                        out.status.code()
                    ))
                }
            }
            PowerAction::Sleep => unsafe {
                if SetSuspendState(0, 0, 0) == 0 {
                    Err("Windows could not enter Sleep mode.".to_string())
                } else {
                    Ok(())
                }
            },
            PowerAction::Hibernate => unsafe {
                if SetSuspendState(1, 0, 0) == 0 {
                    Err("Windows could not hibernate (hibernation may be disabled).".to_string())
                } else {
                    Ok(())
                }
            },
            PowerAction::Lock => unsafe {
                if LockWorkStation() == 0 {
                    Err("Windows could not lock the workstation.".to_string())
                } else {
                    Ok(())
                }
            },
        }
    }

    pub fn abort_external_shutdown() {
        let _ = Command::new("shutdown.exe")
            .arg("/a")
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    pub fn play_warning_beep() {
        unsafe {
            let _ = MessageBeep(MB_ICONEXCLAMATION);
        }
    }

    pub fn is_autostart_enabled() -> bool {
        let subkey = to_wide(RUN_KEY);
        let value = to_wide(VALUE_NAME);
        let mut hkey: HKEY = ptr::null_mut();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey)
                != ERROR_SUCCESS
            {
                return false;
            }
            let mut size: u32 = 0;
            let status = RegQueryValueExW(
                hkey,
                value.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                &mut size,
            );
            RegCloseKey(hkey);
            status == ERROR_SUCCESS && size > 0
        }
    }

    pub fn set_autostart(enabled: bool, start_in_background: bool) -> Result<(), String> {
        let subkey = to_wide(RUN_KEY);
        let value = to_wide(VALUE_NAME);
        let mut hkey: HKEY = ptr::null_mut();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey)
                != ERROR_SUCCESS
            {
                return Err("Could not open Windows startup registry key.".to_string());
            }
            let result = if enabled {
                let exe = std::env::current_exe()
                    .map_err(|e| format!("Failed to resolve executable path: {e}"))?;
                let cmd = if start_in_background {
                    format!("\"{}\" --background", exe.to_string_lossy())
                } else {
                    format!("\"{}\"", exe.to_string_lossy())
                };
                let data = to_wide(&cmd);
                let byte_len = (data.len() * std::mem::size_of::<u16>()) as u32;
                let st = RegSetValueExW(
                    hkey,
                    value.as_ptr(),
                    0,
                    REG_SZ,
                    data.as_ptr() as *const u8,
                    byte_len,
                );
                if st == ERROR_SUCCESS {
                    Ok(())
                } else {
                    Err(format!("Failed to write startup entry (code {st})."))
                }
            } else {
                let st = RegDeleteValueW(hkey, value.as_ptr());
                // ERROR_FILE_NOT_FOUND (2) is fine when already removed
                if st == ERROR_SUCCESS || st == 2 {
                    Ok(())
                } else {
                    Err(format!("Failed to remove startup entry (code {st})."))
                }
            };
            RegCloseKey(hkey);
            result
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::PowerAction;
    pub struct InstanceGuard;
    impl InstanceGuard {
        pub fn show_event_raw(&self) -> isize {
            0
        }
    }
    pub enum SingleInstanceResult {
        Primary(InstanceGuard),
        AlreadyRunning,
    }
    pub fn acquire_single_instance() -> SingleInstanceResult {
        SingleInstanceResult::Primary(InstanceGuard)
    }
    pub fn spawn_show_listener(_event_raw: isize, _on_show: impl Fn() + Send + 'static) {}
    pub fn get_idle_seconds() -> u64 {
        0
    }
    pub fn execute_action(_action: PowerAction, _force: bool) -> Result<(), String> {
        Err("Power actions are only supported on Windows.".to_string())
    }
    pub fn abort_external_shutdown() {}
    pub fn play_warning_beep() {}
    pub fn is_autostart_enabled() -> bool {
        false
    }
    pub fn set_autostart(_enabled: bool, _start_in_background: bool) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::SingleInstanceResult;

pub fn acquire_single_instance() -> SingleInstanceResult {
    imp::acquire_single_instance()
}

pub fn spawn_show_listener(event_raw: isize, on_show: impl Fn() + Send + 'static) {
    imp::spawn_show_listener(event_raw, on_show);
}

pub fn get_idle_seconds() -> u64 {
    imp::get_idle_seconds()
}

pub fn execute_action(action: PowerAction, force: bool) -> Result<(), String> {
    imp::execute_action(action, force)
}

pub fn abort_external_shutdown() {
    imp::abort_external_shutdown()
}

pub fn play_warning_beep() {
    imp::play_warning_beep()
}

pub fn is_autostart_enabled() -> bool {
    imp::is_autostart_enabled()
}

pub fn set_autostart(enabled: bool, start_in_background: bool) -> Result<(), String> {
    imp::set_autostart(enabled, start_in_background)
}
