//! Bounded host primitive. AES is provided by the system or RustCrypto, not Lua.
use crate::system_aes::Aes;
use anyhow::{Context, Result, ensure};
use zeroize::Zeroizing;

pub const MAX_CHUNK: usize = 256 * 1024;

pub fn unhex(value: &str) -> Result<Vec<u8>> {
    ensure!(
        value.len() <= 128 && value.len().is_multiple_of(2),
        "Invalid hex length"
    );
    value
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let digit = |v: u8| (v as char).to_digit(16).context("Invalid hex digit");
            Ok(((digit(pair[0])? << 4) | digit(pair[1])?) as u8)
        })
        .collect()
}

/// Bounded AES primitive for modes implemented by the Lua script itself.
/// Uses ECB without padding; `decrypt` selects decryption instead of encryption.
pub fn crypt_blocks(secret: &[u8], blocks: &[u8], decrypt: bool) -> Result<Vec<u8>> {
    ensure!(
        blocks.len() <= MAX_CHUNK + 16,
        "AES block input exceeds limit"
    );
    crypt(&Aes::new(secret, false)?, blocks, decrypt)
}

/// Full 128-bit, big-endian counter. Offset is in input bytes, not blocks.
/// CTR is symmetric and unauthenticated: the host must verify trusted output.
pub fn ctr(secret: &[u8], initial: &[u8; 16], input: &[u8], offset: u64) -> Result<Vec<u8>> {
    ensure!(input.len() <= MAX_CHUNK, "Crypto chunk exceeds 256 KiB");
    let aes = Aes::new(secret, false)?;
    if input.is_empty() {
        return Ok(Vec::new());
    }
    offset
        .checked_add(input.len() as u64)
        .context("Byte offset overflow")?;
    let first = u128::from_be_bytes(*initial)
        .checked_add((offset / 16) as u128)
        .context("AES counter overflow")?;
    let skip = (offset % 16) as usize;
    let count = (input.len() + skip).div_ceil(16);
    first
        .checked_add((count - 1) as u128)
        .context("AES counter overflow")?;
    let mut counters = Vec::with_capacity(count * 16);
    for i in 0..count {
        counters.extend_from_slice(&(first + i as u128).to_be_bytes());
    }
    let stream = Zeroizing::new(crypt(&aes, &counters, false)?);
    Ok(input
        .iter()
        .zip(&stream[skip..])
        .map(|(a, b)| a ^ b)
        .collect())
}

fn crypt(aes: &Aes, input: &[u8], decrypt: bool) -> Result<Vec<u8>> {
    ensure!(
        !input.is_empty() && input.len().is_multiple_of(16),
        "Invalid AES blocks"
    );
    aes.crypt(input, None, decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(text: &str) -> Vec<u8> {
        unhex(text).unwrap()
    }
    #[test]
    fn nist_aes_ecb_and_cbc_vectors_and_invalid_lengths() {
        let key = hex("2b7e151628aed2a6abf7158809cf4f3c");
        let input = hex("6bc1bee22e409f96e93d7e117393172a");
        let aes = Aes::new(&key, false).unwrap();
        let expected = hex("3ad77bb40d7a3660a89ecaf32466ef97");
        assert_eq!(aes.crypt(&input, None, false).unwrap(), expected);
        assert_eq!(aes.crypt(&expected, None, true).unwrap(), input);
        let cbc = Aes::new(&key, true).unwrap();
        let iv: [u8; 16] = hex("000102030405060708090a0b0c0d0e0f").try_into().unwrap();
        let expected = hex("7649abac8119b246cee98e9b12e9197d");
        assert_eq!(
            cbc.crypt(&input, Some(&mut iv.to_owned()), false).unwrap(),
            expected
        );
        assert_eq!(
            cbc.crypt(&expected, Some(&mut iv.to_owned()), true)
                .unwrap(),
            input
        );
        assert!(Aes::new(&[0; 17], false).is_err());
        assert!(aes.crypt(&[0; 15], None, false).is_err());
        assert!(cbc.crypt(&input, None, false).is_err());
    }
}
