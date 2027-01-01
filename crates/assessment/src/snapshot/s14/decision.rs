#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PageUsage {
    pub pages: usize,
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionError {
    InvalidLimits { pages: usize, bytes: usize },
    OversizedPage { requested: usize, limit: usize },
    PageCapacity { limit: usize },
    ByteCapacity { limit: usize },
}

impl std::fmt::Display for AdmissionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidLimits { pages, bytes } => {
                write!(
                    formatter,
                    "invalid page admission limits: {pages} pages, {bytes} bytes"
                )
            }
            Self::OversizedPage { requested, limit } => {
                write!(
                    formatter,
                    "page size {requested} exceeds byte limit {limit}"
                )
            }
            Self::PageCapacity { limit } => {
                write!(formatter, "page capacity {limit} is exhausted")
            }
            Self::ByteCapacity { limit } => {
                write!(formatter, "byte capacity {limit} is exhausted")
            }
        }
    }
}

impl std::error::Error for AdmissionError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum ReserveResult {
    Reserved(PageUsage),
    Oversized { requested: usize, limit: usize },
    PagesFull { limit: usize },
    BytesFull { limit: usize },
}

#[cfg_attr(
    flux,
    flux::sig(fn(pages: usize, bytes: usize, max_pages: usize, max_bytes: usize) -> bool[pages <= max_pages && bytes <= max_bytes])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (pages <= max_pages && bytes <= max_bytes),
    )
)]
fn within_capacity(pages: usize, bytes: usize, max_pages: usize, max_bytes: usize) -> bool {
    pages <= max_pages && bytes <= max_bytes
}

#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == if requested > max_bytes {
            ReserveResult::Oversized { requested, limit: max_bytes }
        } else if usage.pages >= max_pages {
            ReserveResult::PagesFull { limit: max_pages }
        } else if usage.bytes > max_bytes || requested > max_bytes - usage.bytes {
            ReserveResult::BytesFull { limit: max_bytes }
        } else {
            ReserveResult::Reserved(PageUsage { pages: (usage.pages + 1) as usize, bytes: (usage.bytes + requested) as usize })
        },
        match result {
            ReserveResult::Reserved(next) => next.pages <= max_pages && next.bytes <= max_bytes,
            _ => true,
        },
    )
)]
#[must_use]
pub fn reserve(
    usage: PageUsage,
    max_pages: usize,
    max_bytes: usize,
    requested: usize,
) -> ReserveResult {
    if requested > max_bytes {
        return ReserveResult::Oversized {
            requested,
            limit: max_bytes,
        };
    }
    let Some(pages) = usage.pages.checked_add(1) else {
        return ReserveResult::PagesFull { limit: max_pages };
    };
    if pages > max_pages {
        return ReserveResult::PagesFull { limit: max_pages };
    }
    let Some(bytes) = usage.bytes.checked_add(requested) else {
        return ReserveResult::BytesFull { limit: max_bytes };
    };
    if !within_capacity(pages, bytes, max_pages, max_bytes) {
        return ReserveResult::BytesFull { limit: max_bytes };
    }
    ReserveResult::Reserved(PageUsage { pages, bytes })
}

#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result.is_some() == (usage.pages > 0 && usage.bytes >= reserved_bytes && (usage.pages > 1 || usage.bytes == reserved_bytes)),
        result.is_some() ==> result.unwrap().pages + 1 == usage.pages,
        result.is_some() ==> result.unwrap().bytes + reserved_bytes == usage.bytes,
        result.is_some() ==> (result.unwrap().pages > 0 || result.unwrap().bytes == 0),
    )
)]
#[must_use]
pub fn release(usage: PageUsage, reserved_bytes: usize) -> Option<PageUsage> {
    if usage.pages == 1 && usage.bytes != reserved_bytes {
        return None;
    }
    Some(PageUsage {
        pages: usage.pages.checked_sub(1)?,
        bytes: usage.bytes.checked_sub(reserved_bytes)?,
    })
}
