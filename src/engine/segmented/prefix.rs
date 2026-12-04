use crate::{download_file, model::RangePrefix};
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Default)]
pub(super) struct Prefix {
    pub(super) len: u64,
    hash: Sha256,
}

impl Prefix {
    pub(super) fn update(&mut self, bytes: &[u8]) {
        self.hash.update(bytes);
        self.len += bytes.len() as u64;
    }

    pub(super) fn receipt(&self) -> Option<RangePrefix> {
        (self.len > 0).then(|| RangePrefix {
            len: self.len,
            sha256: format!("{:x}", self.hash.clone().finalize()),
        })
    }

    /// Rebuild the running digest only from bytes that match a previous receipt.
    /// A crash may leave a longer file than the last database checkpoint.
    pub(super) async fn restore(
        path: &Path,
        disk_len: u64,
        saved: Option<&RangePrefix>,
        cancel: &CancellationToken,
    ) -> Result<Option<Self>> {
        let mut prefix = Self::default();
        if disk_len == 0 {
            return Ok(Some(prefix));
        }
        let mut file = download_file::read_write_part(path, false).await?;
        if let Some(saved) = saved.filter(|saved| saved.len <= disk_len) {
            let mut buffer = vec![0; 256 * 1024];
            while prefix.len < saved.len {
                if cancel.is_cancelled() {
                    return Ok(None);
                }
                let n = (saved.len - prefix.len).min(buffer.len() as u64) as usize;
                file.read_exact(&mut buffer[..n]).await?;
                prefix.update(&buffer[..n]);
            }
            if !saved
                .sha256
                .eq_ignore_ascii_case(&format!("{:x}", prefix.hash.clone().finalize()))
            {
                prefix = Self::default();
            }
        }
        if cancel.is_cancelled() {
            return Ok(None);
        }
        if prefix.len != disk_len {
            file.set_len(prefix.len).await?;
            file.sync_all().await?;
        }
        Ok(Some(prefix))
    }
}
