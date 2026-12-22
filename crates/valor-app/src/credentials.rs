use windows::{
    core::{w, PWSTR},
    Win32::Security::Credentials::*,
};
pub fn read() -> String {
    let mut ptr = std::ptr::null_mut();
    // SAFETY: the credential buffer belongs to CredReadW until CredFree.
    unsafe {
        if CredReadW(w!("PersonalCinema/TMDB"), CRED_TYPE_GENERIC, 0, &mut ptr).is_err() {
            return String::new();
        }
        let record = &*ptr;
        let token = if record.CredentialBlobSize > 0 && !record.CredentialBlob.is_null() {
            String::from_utf8_lossy(std::slice::from_raw_parts(
                record.CredentialBlob,
                record.CredentialBlobSize as usize,
            ))
            .into_owned()
        } else {
            String::new()
        };
        CredFree(ptr.cast());
        token
    }
}
pub fn save(value: &str) -> bool {
    let mut target: Vec<_> = "PersonalCinema/TMDB\0".encode_utf16().collect();
    let mut user: Vec<_> = "TMDB\0".encode_utf16().collect();
    let mut bytes = value.trim().as_bytes().to_vec();
    if bytes.is_empty() {
        return read().is_empty()
            || unsafe { CredDeleteW(w!("PersonalCinema/TMDB"), CRED_TYPE_GENERIC, 0).is_ok() };
    }
    if bytes.len() > 2560 || !bytes.iter().all(u8::is_ascii_graphic) {
        return false;
    }
    let record = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: all backing buffers outlive this synchronous call.
    unsafe { CredWriteW(&record, 0).is_ok() }
}
