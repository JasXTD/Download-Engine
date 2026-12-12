//! Windows package identity and stable entry points. Ordinary installations and
//! portable copies keep their existing paths; no folder-name heuristic is used.
use anyhow::Result;

pub const STARTUP_TASK: &str = "DownloadEngineStartup";
pub fn open_store_updates() -> Result<()> {
    use anyhow::Context;
    open_system_page("ms-windows-store://downloadsandupdates")
        .context("Cannot open Microsoft Store")
}

/// Callers supply a fixed OS page or a validated HTTPS page. ShellExecute returns a
/// status, not an owned handle; the terminated URI stays live throughout the call.
#[cfg(windows)]
pub(crate) fn open_system_page(uri: &str) -> Result<()> {
    anyhow::ensure!(!uri.contains('\0'), "Invalid page address");
    let uri: Vec<u16> = uri.encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    } as isize;
    anyhow::ensure!(
        result > 32,
        "Windows could not open the page (code {result})"
    );
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn open_system_page(_: &str) -> Result<()> {
    anyhow::bail!("Windows integration is only available on Windows")
}

#[cfg(windows)]
pub fn family_name() -> Result<Option<String>> {
    use windows_sys::Win32::{
        Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_SUCCESS},
        Storage::Packaging::Appx::GetCurrentPackageFamilyName,
    };
    // PACKAGE_FAMILY_NAME_MAX_LENGTH is 65. Keep room for future OS extensions;
    // the API receives the actual capacity and cannot overrun this buffer.
    let mut buffer = [0u16; 256];
    let mut length = buffer.len() as u32;
    let code = unsafe { GetCurrentPackageFamilyName(&mut length, buffer.as_mut_ptr()) };
    if code == APPMODEL_ERROR_NO_PACKAGE {
        return Ok(None);
    }
    anyhow::ensure!(
        code == ERROR_SUCCESS,
        "Cannot read Windows package identity (code {code})"
    );
    anyhow::ensure!(
        length > 1 && length as usize <= buffer.len(),
        "Invalid Windows package identity"
    );
    let family = String::from_utf16(&buffer[..length as usize - 1])?;
    anyhow::ensure!(
        family
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)),
        "Invalid Windows package family name"
    );
    Ok(Some(family))
}

#[cfg(not(windows))]
pub fn family_name() -> Result<Option<String>> {
    Ok(None)
}

pub fn is_packaged() -> bool {
    // Fail closed for update/registration UI: an unexpected identity API error
    // must not offer the unpackaged installer or rewrite external associations.
    !matches!(family_name(), Ok(None))
}

#[cfg(test)]
mod tests {
    #[test]
    fn unpackaged_test_binary_has_no_package_identity() {
        assert_eq!(super::family_name().unwrap(), None);
        assert!(!super::is_packaged());
    }
}
