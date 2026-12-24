//! MEGA's file format uses AES-CTR and chunk CBC-MAC. AES itself comes from the system or
//! RustCrypto; no third-party program is embedded.
use crate::system_aes::Aes;
use anyhow::{Result, ensure};

pub(super) struct Cipher {
    ecb: Aes,
    cbc: Aes,
    nonce: [u8; 8],
}
impl Cipher {
    pub(super) fn new(key: &[u8; 16], nonce: [u8; 8]) -> Result<Self> {
        Ok(Self {
            ecb: Aes::new(key, false)?,
            cbc: Aes::new(key, true)?,
            nonce,
        })
    }
    pub(super) fn attributes(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        self.cbc.crypt(bytes, Some(&mut [0; 16]), true)
    }
    pub(super) fn ctr(&self, bytes: &mut [u8], offset: u64) -> Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        let skip = (offset % 16) as usize;
        let mut counters = vec![0; (skip + bytes.len()).div_ceil(16) * 16];
        for (i, block) in counters.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            block[..8].copy_from_slice(&self.nonce);
            block[8..].copy_from_slice(&(offset / 16 + i as u64).to_be_bytes());
        }
        let stream = zeroize::Zeroizing::new(self.ecb.crypt(&counters, None, false)?);
        for (byte, mask) in bytes.iter_mut().zip(&stream[skip..]) {
            *byte ^= mask;
        }
        Ok(())
    }
    pub(super) fn chunk_mac(&self, bytes: &[u8]) -> Result<[u8; 16]> {
        ensure!(!bytes.is_empty(), "Invalid empty MEGA MAC chunk");
        let mut padded = zeroize::Zeroizing::new(vec![0; bytes.len().div_ceil(16) * 16]);
        padded[..bytes.len()].copy_from_slice(bytes);
        let mut iv = [0; 16];
        iv[..8].copy_from_slice(&self.nonce);
        iv[8..].copy_from_slice(&self.nonce);
        let encrypted = self.cbc.crypt(&padded, Some(&mut iv), false)?;
        Ok(encrypted[encrypted.len() - 16..]
            .try_into()
            .expect("AES block"))
    }
    pub(super) fn fold_mac(&self, file: &mut [u8; 16], chunk: &[u8; 16]) -> Result<()> {
        for (a, b) in file.iter_mut().zip(chunk) {
            *a ^= b;
        }
        let folded = self.ecb.crypt(file, None, false)?;
        file.copy_from_slice(&folded);
        Ok(())
    }
}
pub(super) fn condense_mac(mac: &[u8; 16]) -> [u8; 8] {
    let mut out = [0; 8];
    for i in 0..4 {
        out[i] = mac[i] ^ mac[i + 4];
        out[i + 4] = mac[i + 8] ^ mac[i + 12];
    }
    out
}
