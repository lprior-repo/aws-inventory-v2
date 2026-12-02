use crate::SdkServiceError;
use http::{HeaderMap, Version};
use inventory_core::record::Record;
use std::{future::Future, pin::Pin};

/// Type-erased future of one generated SDK operation. Dispatch boxes every
/// operation behind this type so callers' futures stay small and the `Send`
/// proof for each SDK future is checked once, in its own generated module.
pub type InvokeFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Page, SdkServiceError>> + Send + 'a>>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    pub record: Record,
    pub headers: HeaderMap,
    pub http_version: Option<Version>,
    decode_ns: Option<u64>,
}

impl Page {
    pub fn new(record: Record, headers: HeaderMap, http_version: Option<Version>) -> Self {
        Self {
            record,
            headers,
            http_version,
            decode_ns: None,
        }
    }

    pub fn decode_ns(&self) -> Option<u64> {
        self.decode_ns
    }

    pub fn with_decode_ns(mut self, decode_ns: Option<u64>) -> Self {
        self.decode_ns = decode_ns;
        self
    }
}
