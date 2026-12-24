//! AES from Windows CNG. Other systems use `unix_crypto`, which has the same interface.
use anyhow::{Result, ensure};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Security::Cryptography::*;

pub(crate) struct Aes {
    algorithm: BCRYPT_ALG_HANDLE,
    key: BCRYPT_KEY_HANDLE,
    cbc: bool,
}

fn checked(status: i32) -> Result<()> {
    ensure!(
        status >= 0,
        "Windows AES operation failed (0x{:08X})",
        status as u32
    );
    Ok(())
}

impl Aes {
    pub(crate) fn new(secret: &[u8], cbc: bool) -> Result<Self> {
        ensure!(
            matches!(secret.len(), 16 | 24 | 32),
            "AES key must be 16, 24 or 32 bytes"
        );
        let mut aes = Self {
            algorithm: null_mut(),
            key: null_mut(),
            cbc,
        };
        let mode: Vec<u16> = if cbc {
            "ChainingModeCBC"
        } else {
            "ChainingModeECB"
        }
        .encode_utf16()
        .chain(Some(0))
        .collect();
        // CNG copies the secret and allocates its key object. Both owning handles are
        // closed on every success/error path by Drop.
        unsafe {
            checked(BCryptOpenAlgorithmProvider(
                &mut aes.algorithm,
                BCRYPT_AES_ALGORITHM,
                null(),
                0,
            ))?;
            checked(BCryptSetProperty(
                aes.algorithm,
                BCRYPT_CHAINING_MODE,
                mode.as_ptr().cast(),
                (mode.len() * 2) as u32,
                0,
            ))?;
            checked(BCryptGenerateSymmetricKey(
                aes.algorithm,
                &mut aes.key,
                null_mut(),
                0,
                secret.as_ptr(),
                secret.len() as u32,
                0,
            ))?;
        }
        Ok(aes)
    }

    pub(crate) fn crypt(
        &self,
        input: &[u8],
        iv: Option<&mut [u8; 16]>,
        decrypt: bool,
    ) -> Result<Vec<u8>> {
        ensure!(
            !input.is_empty() && input.len().is_multiple_of(16) && input.len() <= u32::MAX as usize,
            "Invalid AES blocks"
        );
        ensure!(
            self.cbc == iv.is_some(),
            "Invalid AES initialization vector"
        );
        let mut output = vec![0; input.len()];
        let (iv, iv_len) = iv.map_or((null_mut(), 0), |v| (v.as_mut_ptr(), 16));
        let mut written = 0;
        // Buffers remain live for the synchronous call; no padding and no
        // overlapping input/output. CBC may mutate only its supplied IV.
        checked(unsafe {
            let function = if decrypt {
                BCryptDecrypt
            } else {
                BCryptEncrypt
            };
            function(
                self.key,
                input.as_ptr(),
                input.len() as u32,
                null(),
                iv,
                iv_len,
                output.as_mut_ptr(),
                output.len() as u32,
                &mut written,
                0,
            )
        })?;
        ensure!(
            written as usize == output.len(),
            "Windows AES returned an unexpected size"
        );
        Ok(output)
    }
}

impl Drop for Aes {
    fn drop(&mut self) {
        // A key must be destroyed before its algorithm provider.
        unsafe {
            if !self.key.is_null() {
                BCryptDestroyKey(self.key);
            }
            if !self.algorithm.is_null() {
                BCryptCloseAlgorithmProvider(self.algorithm, 0);
            }
        }
    }
}
