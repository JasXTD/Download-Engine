//! Native Unix builds use RustCrypto; `windows_crypto` uses CNG behind the same interface.
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};
use anyhow::{Result, ensure};

enum Key {
    Aes128(aes::Aes128),
    Aes192(aes::Aes192),
    Aes256(aes::Aes256),
}

pub(crate) struct Aes {
    key: Key,
    cbc: bool,
}
impl Aes {
    pub(crate) fn new(secret: &[u8], cbc: bool) -> Result<Self> {
        let key = match secret.len() {
            16 => Key::Aes128(aes::Aes128::new_from_slice(secret)?),
            24 => Key::Aes192(aes::Aes192::new_from_slice(secret)?),
            32 => Key::Aes256(aes::Aes256::new_from_slice(secret)?),
            _ => anyhow::bail!("AES key must be 16, 24 or 32 bytes"),
        };
        Ok(Self { key, cbc })
    }

    pub(crate) fn crypt(
        &self,
        input: &[u8],
        iv: Option<&mut [u8; 16]>,
        decrypt: bool,
    ) -> Result<Vec<u8>> {
        ensure!(input.len().is_multiple_of(16), "Invalid AES blocks");
        ensure!(
            self.cbc == iv.is_some(),
            "Invalid AES initialization vector"
        );
        let mut chain = iv.as_deref().copied().unwrap_or([0; 16]);
        let mut output = Vec::with_capacity(input.len());
        for original in input.as_chunks::<16>().0 {
            let mut block = GenericArray::clone_from_slice(original);
            if self.cbc && !decrypt {
                for (byte, previous) in block.iter_mut().zip(chain) {
                    *byte ^= previous;
                }
            }
            macro_rules! crypt {
                ($key:expr) => {
                    if decrypt {
                        $key.decrypt_block(&mut block);
                    } else {
                        $key.encrypt_block(&mut block);
                    }
                };
            }
            match &self.key {
                Key::Aes128(key) => crypt!(key),
                Key::Aes192(key) => crypt!(key),
                Key::Aes256(key) => crypt!(key),
            }
            if self.cbc {
                if decrypt {
                    for (byte, previous) in block.iter_mut().zip(chain) {
                        *byte ^= previous;
                    }
                    chain = *original;
                } else {
                    chain.copy_from_slice(&block);
                }
            }
            output.extend_from_slice(&block);
        }
        if let Some(iv) = iv {
            *iv = chain;
        }
        Ok(output)
    }
}
