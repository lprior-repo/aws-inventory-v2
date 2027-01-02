#[path = "s14/decision.rs"]
pub mod decision;
#[cfg(kani)]
pub mod proofs;

#[cfg(test)]
use loom::sync::{Arc, Mutex, MutexGuard};
use std::future::Future;
use std::pin::Pin;
#[cfg(not(test))]
use std::sync::{Arc, Mutex, MutexGuard};

pub const MAX_ACTIVE_PAGES: usize = 1_000;
pub const MAX_ACTIVE_BYTES: usize = inventory_core::inventory::page_charge::MAX_PAGE_PAYLOAD_BYTES;

pub use decision::{AdmissionError, PageUsage};

#[derive(Debug, PartialEq, Eq)]
pub enum StageError<E> {
    Admission(AdmissionError),
    Stage(E),
    Incomplete { initialized: usize, expected: usize },
    Allocation,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StageBufferError {
    TooLong { attempted: usize, remaining: usize },
    InvalidState,
}

#[derive(Debug)]
pub struct StageWriter<'a> {
    bytes: &'a mut [u8],
    initialized: &'a mut usize,
}

impl std::fmt::Display for StageBufferError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLong {
                attempted,
                remaining,
            } => write!(
                formatter,
                "payload length {attempted} exceeds {remaining} remaining bytes",
            ),
            Self::InvalidState => formatter.write_str("page staging buffer has invalid progress"),
        }
    }
}

impl std::error::Error for StageBufferError {}

impl StageWriter<'_> {
    #[must_use]
    pub fn initialized_len(&self) -> usize {
        *self.initialized
    }

    #[must_use]
    pub fn expected_len(&self) -> usize {
        self.bytes.len()
    }

    pub fn write(&mut self, payload: &[u8]) -> Result<(), StageBufferError> {
        let remaining = self
            .bytes
            .len()
            .checked_sub(*self.initialized)
            .ok_or(StageBufferError::InvalidState)?;
        if payload.len() > remaining {
            return Err(StageBufferError::TooLong {
                attempted: payload.len(),
                remaining,
            });
        }
        let end = self
            .initialized
            .checked_add(payload.len())
            .ok_or(StageBufferError::InvalidState)?;
        let target = self
            .bytes
            .get_mut(*self.initialized..end)
            .ok_or(StageBufferError::InvalidState)?;
        target.copy_from_slice(payload);
        *self.initialized = end;
        Ok(())
    }

    pub fn fill(&mut self, byte: u8) -> Result<(), StageBufferError> {
        let expected = self.bytes.len();
        let target = self
            .bytes
            .get_mut(*self.initialized..expected)
            .ok_or(StageBufferError::InvalidState)?;
        target.fill(byte);
        *self.initialized = expected;
        Ok(())
    }
}

impl<E: std::fmt::Display> std::fmt::Display for StageError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Admission(error) => std::fmt::Display::fmt(error, formatter),
            Self::Stage(error) => write!(formatter, "page staging failed: {error}"),
            Self::Incomplete {
                initialized,
                expected,
            } => write!(
                formatter,
                "page staging completed with {initialized} of {expected} bytes",
            ),
            Self::Allocation => formatter.write_str("could not allocate the admitted page buffer"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for StageError<E> {}

#[derive(Debug)]
struct SharedState {
    usage: PageUsage,
}

#[derive(Debug)]
struct Inner {
    max_pages: usize,
    max_bytes: usize,
    state: Mutex<SharedState>,
}

#[derive(Clone, Debug)]
pub struct PageAdmission {
    inner: Arc<Inner>,
}

#[derive(Debug)]
pub(super) struct PagePermit {
    inner: Arc<Inner>,
    bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageBytes(usize);
#[derive(Debug)]
pub struct ChargedPage {
    bytes: Box<[u8]>,
    _permit: PagePermit,
}

impl Default for PageAdmission {
    fn default() -> Self {
        Self::with_limits(MAX_ACTIVE_PAGES, MAX_ACTIVE_BYTES)
    }
}

impl PageAdmission {
    pub fn new(max_pages: usize, max_bytes: usize) -> Result<Self, AdmissionError> {
        if !(1..=MAX_ACTIVE_PAGES).contains(&max_pages)
            || !(1..=MAX_ACTIVE_BYTES).contains(&max_bytes)
        {
            return Err(AdmissionError::InvalidLimits {
                pages: max_pages,
                bytes: max_bytes,
            });
        }
        Ok(Self::with_limits(max_pages, max_bytes))
    }

    fn with_limits(max_pages: usize, max_bytes: usize) -> Self {
        Self {
            inner: Arc::new(Inner {
                max_pages,
                max_bytes,
                state: Mutex::new(SharedState {
                    usage: PageUsage { pages: 0, bytes: 0 },
                }),
            }),
        }
    }

    #[must_use]
    pub fn usage(&self) -> PageUsage {
        self.inner.lock().usage
    }

    pub(super) fn try_reserve(&self, page_bytes: usize) -> Result<PagePermit, AdmissionError> {
        let mut state = self.inner.lock();
        state.usage = match decision::reserve(
            state.usage,
            self.inner.max_pages,
            self.inner.max_bytes,
            page_bytes,
        ) {
            decision::ReserveResult::Reserved(usage) => usage,
            decision::ReserveResult::Oversized { requested, limit } => {
                return Err(AdmissionError::OversizedPage { requested, limit });
            }
            decision::ReserveResult::PagesFull { limit } => {
                return Err(AdmissionError::PageCapacity { limit });
            }
            decision::ReserveResult::BytesFull { limit } => {
                return Err(AdmissionError::ByteCapacity { limit });
            }
        };
        Ok(PagePermit {
            inner: Arc::clone(&self.inner),
            bytes: page_bytes,
        })
    }

    pub fn checked_page_bytes(&self, bytes: usize) -> Result<PageBytes, AdmissionError> {
        if bytes > self.inner.max_bytes {
            return Err(AdmissionError::OversizedPage {
                requested: bytes,
                limit: self.inner.max_bytes,
            });
        }
        Ok(PageBytes(bytes))
    }

    pub(super) fn stage_typed(
        &self,
        expected: PageBytes,
        write: impl FnOnce(&mut StageWriter<'_>) -> Result<(), StageBufferError>,
    ) -> Result<ChargedPage, StageError<StageBufferError>> {
        let permit = self
            .try_reserve(expected.0)
            .map_err(StageError::Admission)?;
        let mut buffer = crate::try_vec_exact(expected.0, StageError::Allocation)?;
        buffer.resize(expected.0, 0);
        let mut bytes = buffer.into_boxed_slice();
        let mut initialized = 0;
        let mut writer = StageWriter {
            bytes: &mut bytes,
            initialized: &mut initialized,
        };
        write(&mut writer).map_err(StageError::Stage)?;
        if initialized != expected.0 {
            return Err(StageError::Incomplete {
                initialized,
                expected: expected.0,
            });
        }
        Ok(ChargedPage {
            bytes,
            _permit: permit,
        })
    }

    pub async fn stage_async<E, F>(
        &self,
        expected: PageBytes,
        stage: F,
    ) -> Result<ChargedPage, StageError<E>>
    where
        E: Send,
        F: for<'a> FnOnce(
                StageWriter<'a>,
            ) -> Pin<Box<dyn Future<Output = Result<(), E>> + Send + 'a>>
            + Send,
    {
        let permit = self
            .try_reserve(expected.0)
            .map_err(StageError::Admission)?;
        let mut buffer = crate::try_vec_exact(expected.0, StageError::Allocation)?;
        buffer.resize(expected.0, 0);
        let mut bytes = buffer.into_boxed_slice();
        let mut initialized = 0;
        stage(StageWriter {
            bytes: &mut bytes,
            initialized: &mut initialized,
        })
        .await
        .map_err(StageError::Stage)?;
        if initialized != expected.0 {
            return Err(StageError::Incomplete {
                initialized,
                expected: expected.0,
            });
        }
        Ok(ChargedPage {
            bytes,
            _permit: permit,
        })
    }
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, SharedState> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl ChargedPage {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    pub(super) fn matches_admission(&self, admission: &PageAdmission, bytes: usize) -> bool {
        self.bytes.len() == bytes
            && self._permit.bytes == bytes
            && Arc::ptr_eq(&self._permit.inner, &admission.inner)
    }

    pub fn consume<T>(self, reader: impl FnOnce(&[u8]) -> T) -> T {
        reader(&self.bytes)
    }
}

impl Drop for PagePermit {
    fn drop(&mut self) {
        let mut state = self.inner.lock();
        if let Some(usage) = decision::release(state.usage, self.bytes) {
            state.usage = usage;
        }
    }
}

#[cfg(test)]
mod loom_tests {
    use super::{AdmissionError, PageAdmission, PageUsage};
    use loom::{model, thread};

    #[test]
    fn concurrent_reservations_share_real_admission_synchronization() {
        model(|| {
            let admission = PageAdmission::new(2, 100).unwrap();
            let left = admission.clone();
            let right = admission.clone();
            let first = thread::spawn(move || left.try_reserve(50));
            let second = thread::spawn(move || right.try_reserve(50));
            let inner_first = first.join().unwrap().unwrap();
            let inner_second = second.join().unwrap().unwrap();
            assert_eq!(
                admission.usage(),
                PageUsage {
                    pages: 2,
                    bytes: 100
                }
            );
            drop((inner_first, inner_second));
            assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
        });

        model(|| {
            let admission = PageAdmission::new(2, 100).unwrap();
            let left = admission.clone();
            let right = admission.clone();
            let first = thread::spawn(move || left.try_reserve(60));
            let second = thread::spawn(move || right.try_reserve(60));
            let inner_first = first.join().unwrap();
            let inner_second = second.join().unwrap();
            assert_eq!(
                usize::from(inner_first.is_ok()) + usize::from(inner_second.is_ok()),
                1
            );
            assert!(
                matches!(
                    inner_first,
                    Err(AdmissionError::ByteCapacity { limit: 100 })
                ) || matches!(
                    inner_second,
                    Err(AdmissionError::ByteCapacity { limit: 100 })
                )
            );
            assert_eq!(
                admission.usage(),
                PageUsage {
                    pages: 1,
                    bytes: 60
                }
            );
            drop((inner_first, inner_second));
            assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
        });

        model(|| {
            let admission = PageAdmission::new(1, 100).unwrap();
            let held = admission.try_reserve(100).unwrap();
            let release = thread::spawn(move || drop(held));
            let reserve = admission.clone();
            let attempt = thread::spawn(move || reserve.try_reserve(1));
            release.join().unwrap();
            match attempt.join().unwrap() {
                Ok(permit) => drop(permit),
                Err(AdmissionError::PageCapacity { limit: 1 }) => {}
                result => panic!("unexpected admission result: {result:?}"),
            }
            assert_eq!(admission.usage(), PageUsage { pages: 0, bytes: 0 });
        });
    }
}
