use sha2::{Digest, Sha256};
use std::io::Write;

use crate::{Error, Result};

/// JSON is serialized into a checked buffer; its bound is enforced while
/// serializing, before a potentially large allocation has already occurred.
pub struct Report {
    bytes: Vec<u8>,
    sha256: [u8; 32],
}

impl Report {
    pub fn encode(value: &impl serde::Serialize, maximum: u32) -> Result<Self> {
        let maximum = usize::try_from(maximum).map_err(|_| Error::ReportLimit)?;
        let mut writer = BoundedWriter {
            bytes: Vec::new(),
            maximum,
            exceeded: false,
        };
        let encoded = serde_json::to_writer(&mut writer, value);
        if writer.exceeded {
            return Err(Error::ReportLimit);
        }
        encoded?;
        let sha256 = Sha256::digest(&writer.bytes).into();
        Ok(Self {
            bytes: writer.bytes,
            sha256,
        })
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }
}

struct BoundedWriter {
    bytes: Vec<u8>,
    maximum: usize,
    exceeded: bool,
}

impl Write for BoundedWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let length = self.bytes.len().checked_add(bytes.len());
        if length.is_none_or(|length| length > self.maximum) {
            self.exceeded = true;
            return Err(std::io::Error::other("report byte limit"));
        }
        self.bytes
            .try_reserve(bytes.len())
            .map_err(std::io::Error::other)?;
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
