use http::{HeaderMap, Version};
use inventory_core::record::Record;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    pub record: Record,
    pub headers: HeaderMap,
    pub http_version: Option<Version>,
}

impl Page {
    pub fn new(record: Record, headers: HeaderMap, http_version: Option<Version>) -> Self {
        Self {
            record,
            headers,
            http_version,
        }
    }
}
