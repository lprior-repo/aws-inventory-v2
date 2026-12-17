use ciborium::ser::Error as CborError;
use sha2::{Digest, Sha256};
use std::io::Write;

use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportFormat {
    Json,
    Cbor,
}

impl ReportFormat {
    pub fn code(self) -> i16 {
        match self {
            Self::Json => 1,
            Self::Cbor => 2,
        }
    }
    pub fn from_code(code: i16) -> Result<Self> {
        match code {
            1 => Ok(Self::Json),
            2 => Ok(Self::Cbor),
            _ => Err(Error::Protocol("report format")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportHeader {
    pub bytes: u32,
    pub sha256: String,
    pub format: ReportFormat,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConvertedReport {
    pub header: ReportHeader,
    pub bytes: Vec<u8>,
}

pub struct Report {
    bytes: Vec<u8>,
    sha256: [u8; 32],
    format: ReportFormat,
}

impl Report {
    pub fn encode(value: &impl serde::Serialize, maximum: u32) -> Result<Self> {
        let maximum = usize::try_from(maximum).map_err(|_| Error::ReportLimit)?;
        let mut writer = BoundedWriter {
            bytes: Vec::new(),
            maximum,
            exceeded: false,
        };
        let encoded = ciborium::ser::into_writer(value, &mut writer);
        if writer.exceeded {
            return Err(Error::ReportLimit);
        }
        let sha256 = Sha256::digest(&writer.bytes).into();
        match encoded {
            Ok(()) => Ok(Self {
                bytes: writer.bytes,
                sha256,
                format: ReportFormat::Cbor,
            }),
            Err(CborError::Io(error)) => Err(Error::Io(error)),
            Err(CborError::Value(message)) => Err(Error::Cbor(message)),
        }
    }
    pub fn encode_json(value: &impl serde::Serialize, maximum: u32) -> Result<Self> {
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
            format: ReportFormat::Json,
        })
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }
    pub fn format(&self) -> ReportFormat {
        self.format
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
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
