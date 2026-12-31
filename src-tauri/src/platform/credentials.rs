use windows_sys::Win32::Security::Credentials::*;

pub(super) fn with_credentials<T>(
    filter: &[u16],
    inspect: impl FnOnce(&[*mut CREDENTIALW]) -> T,
) -> Result<T, String> {
    let mut count = 0;
    let mut entries = std::ptr::null_mut();
    // Windows owns the directory and its buffers. The allocation remains live
    // for the inspection and is released on return (including closure errors).
    unsafe {
        if CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut entries) == 0 {
            return if std::io::Error::last_os_error().raw_os_error() == Some(1168) {
                Ok(inspect(&[]))
            } else {
                Err("vault_failed".into())
            };
        }
        let entries = CredentialList { entries, count: count as usize };
        if entries.count == 0 || entries.entries.is_null() {
            return Ok(inspect(&[]));
        }
        Ok(inspect(std::slice::from_raw_parts(entries.entries, entries.count)))
    }
}

struct CredentialList {
    entries: *mut *mut CREDENTIALW,
    count: usize,
}

impl Drop for CredentialList {
    fn drop(&mut self) {
        unsafe {
            if self.entries.is_null() { return; }
            for ptr in std::slice::from_raw_parts(self.entries, self.count) {
                let entry = &**ptr;
                if !entry.CredentialBlob.is_null() && entry.CredentialBlobSize <= 2560 {
                    std::ptr::write_bytes(entry.CredentialBlob, 0, entry.CredentialBlobSize as usize);
                }
            }
            CredFree(self.entries.cast());
        }
    }
}

/// Read a Windows-owned NUL-terminated credential field.
unsafe fn field(ptr: *const u16, max: usize) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let len = (0..max).find(|&i| *ptr.add(i) == 0).unwrap_or(max);
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
}

pub(crate) fn metadata(prefix: &str, filter: &[u16]) -> Result<Vec<(String, String, String)>, String> {
    with_credentials(filter, |entries| {
        entries.iter().filter_map(|ptr| unsafe {
            let entry = &**ptr;
            if entry.Type != CRED_TYPE_GENERIC {
                return None;
            }
            let target = field(entry.TargetName, prefix.len() + 65);
            let id = target.strip_prefix(prefix)?;
            if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            Some((id.to_owned(), field(entry.UserName, 513), field(entry.Comment, 257)))
        }).collect()
    })
}

pub(crate) fn delete(target: &[u16]) -> Result<(), String> {
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
        && std::io::Error::last_os_error().raw_os_error() != Some(1168)
    {
        return Err("vault_failed".into());
    }
    Ok(())
}
