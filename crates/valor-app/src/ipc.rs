pub fn get_user_identifier() -> String {
    #[cfg(windows)]
    {
        std::env::var("USERNAME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .map(|u| format!("{:x}", md5_hash(u.as_bytes())))
            .unwrap_or_else(|_| "default_user".to_string())
    }
    #[cfg(not(windows))]
    {
        std::env::var("USER")
            .map(|u| format!("{:x}", md5_hash(u.as_bytes())))
            .unwrap_or_else(|_| "default_user".to_string())
    }
}

fn md5_hash(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: windows::Win32::Foundation::HANDLE,
    #[cfg(not(windows))]
    _private: (),
}

impl SingleInstanceGuard {
    /// Claim the single-instance mutex. `Ok(Some(guard))` = this
    /// process is the primary. `Ok(None)` = another instance already
    /// holds it (caller should forward and exit). `Err` = the mutex
    /// could not be created at all (caller should proceed anyway
    /// rather than refuse to start).
    pub fn try_acquire() -> std::result::Result<Option<Self>, String> {
        #[cfg(windows)]
        {
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            use windows::Win32::Foundation::CloseHandle;
            use windows::Win32::System::Threading::CreateMutexW;

            let name = format!(
                r"Local\PersonalCinemaSingleInstance-{}",
                get_user_identifier()
            );
            let wide: Vec<u16> = OsStr::new(&name)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            // SAFETY: wide is NUL-terminated and stays alive throughout the call.
            match unsafe { CreateMutexW(None, false, windows::core::PCWSTR(wide.as_ptr())) } {
                Ok(handle) => {
                    let already = unsafe {
                        windows::Win32::Foundation::GetLastError()
                            == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
                    };
                    if already {
                        let _ = unsafe { CloseHandle(handle) };
                        Ok(None)
                    } else {
                        Ok(Some(Self { handle }))
                    }
                }
                Err(e) => Err(format!("CreateMutexW failed: {e}")),
            }
        }
        #[cfg(not(windows))]
        {
            Ok(Some(Self { _private: () }))
        }
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.handle) };
    }
}
