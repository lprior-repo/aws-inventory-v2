#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(crate) mod decision;

use crate::evidence::view::{AssessmentView, SectionStatus};
use decision::{add_encoded_bytes, byte_limit_fits, chunk_fits, file_limit_fits};
use std::ops::Range;

pub const MAX_DELIVERY_BYTES: u128 = 1_099_511_627_776;
pub const MAX_DELIVERY_FILES: usize = 64;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(max_bytes: u128, max_files: usize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputLimits {
    #[cfg_attr(flux, flux::field(u128[max_bytes]))]
    max_bytes: u128,
    #[cfg_attr(flux, flux::field(usize[max_files]))]
    max_files: usize,
}

impl OutputLimits {
    #[cfg_attr(flux, flux::sig(fn(max_bytes: u128, max_files: usize) -> OutputLimits[max_bytes, max_files]))]
    pub const fn new(max_bytes: u128, max_files: usize) -> Self {
        Self {
            max_bytes,
            max_files,
        }
    }

    pub const fn max_bytes(self) -> u128 {
        self.max_bytes
    }

    pub const fn max_files(self) -> usize {
        self.max_files
    }

    fn allocation_limit(self) -> usize {
        match usize::try_from(self.max_bytes) {
            Ok(limit) => limit,
            Err(_) => usize::MAX,
        }
    }

    pub fn validate(self) -> Result<Self, BoundsError> {
        if self.max_bytes > MAX_DELIVERY_BYTES || self.max_files > MAX_DELIVERY_FILES {
            Err(BoundsError::InvalidLimits)
        } else {
            Ok(self)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(expected_bytes: u128, file_count: usize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeliveryPlan {
    #[cfg_attr(flux, flux::field(u128[expected_bytes]))]
    expected_bytes: u128,
    #[cfg_attr(flux, flux::field(usize[file_count]))]
    file_count: usize,
}

impl DeliveryPlan {
    pub const fn expected_bytes(self) -> u128 {
        self.expected_bytes
    }

    pub const fn file_count(self) -> usize {
        self.file_count
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundsError {
    #[cfg_attr(
        not(inventory_verus),
        error("output has {actual} files, exceeding the limit of {limit}")
    )]
    FileLimitExceeded { actual: usize, limit: usize },
    #[cfg_attr(
        not(inventory_verus),
        error("output has {actual} bytes, exceeding the limit of {limit}")
    )]
    ByteLimitExceeded { actual: u128, limit: u128 },
    #[cfg_attr(not(inventory_verus), error("output byte total cannot be represented"))]
    SizeOverflow,
    #[cfg_attr(not(inventory_verus), error("could not reserve bounded report output"))]
    AllocationFailed,
    #[cfg_attr(not(inventory_verus), error("a report file is already open"))]
    FileAlreadyOpen,
    #[cfg_attr(not(inventory_verus), error("no report file is open"))]
    NoOpenFile,
    #[cfg_attr(not(inventory_verus), error("report file was not completed"))]
    IncompleteFile,
    #[cfg_attr(not(inventory_verus), error("report output was aborted"))]
    Aborted,
    #[cfg_attr(
        not(inventory_verus),
        error("configured report output limits exceed supported maxima")
    )]
    InvalidLimits,
}

#[cfg_attr(flux, flux::sig(fn(
    encoded_files: &[&[u8]][@file_count],
    limits: OutputLimits[@bounds],
) -> Result<DeliveryPlan{plan:
    plan.file_count == file_count
        && plan.expected_bytes <= bounds.max_bytes
        && plan.file_count <= bounds.max_files
}, BoundsError>{result:
    (result is Ok) => (bounds.max_bytes <= MAX_DELIVERY_BYTES
        && bounds.max_files <= MAX_DELIVERY_FILES
        && file_count <= bounds.max_files
        && result->Ok_0.expected_bytes <= bounds.max_bytes
        && result->Ok_0.file_count == file_count)
    && (bounds.max_bytes > MAX_DELIVERY_BYTES || bounds.max_files > MAX_DELIVERY_FILES) => (result is Err)
    && (bounds.max_bytes <= MAX_DELIVERY_BYTES && bounds.max_files <= MAX_DELIVERY_FILES
        && file_count > bounds.max_files) => (result is Err)
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==
        (limits.max_bytes() as int <= MAX_DELIVERY_BYTES as int
            && limits.max_files() as int <= MAX_DELIVERY_FILES as int
            && encoded_files.len() as int <= limits.max_files() as int
            && decision::encoded_bytes_from(encoded_files@, 0) <= limits.max_bytes() as int),
    (result is Ok) ==>
        result->Ok_0.expected_bytes as int == decision::encoded_bytes_from(encoded_files@, 0),
    (result is Ok) ==> result->Ok_0.file_count == encoded_files.len(),
    (result is Err) && (limits.max_bytes() as int > MAX_DELIVERY_BYTES as int
        || limits.max_files() as int > MAX_DELIVERY_FILES as int) ==>
        result->Err_0 == BoundsError::InvalidLimits,
    (result is Err) && (limits.max_bytes() as int <= MAX_DELIVERY_BYTES as int
        && limits.max_files() as int <= MAX_DELIVERY_FILES as int
        && encoded_files.len() as int > limits.max_files() as int) ==>
        result->Err_0 == BoundsError::FileLimitExceeded {
            actual: encoded_files.len(),
            limit: limits.max_files(),
        },
    (result is Err) && (limits.max_bytes() as int <= MAX_DELIVERY_BYTES as int
        && limits.max_files() as int <= MAX_DELIVERY_FILES as int
        && encoded_files.len() as int <= limits.max_files() as int
        && decision::encoded_bytes_from(encoded_files@, 0) <= u128::MAX as int
        && decision::encoded_bytes_from(encoded_files@, 0) > limits.max_bytes() as int) ==>
        result->Err_0 == BoundsError::ByteLimitExceeded {
            actual: decision::encoded_bytes_from(encoded_files@, 0) as u128,
            limit: limits.max_bytes(),
        },
    (result is Err) && (limits.max_bytes() as int <= MAX_DELIVERY_BYTES as int
        && limits.max_files() as int <= MAX_DELIVERY_FILES as int
        && encoded_files.len() as int <= limits.max_files() as int
        && decision::encoded_bytes_from(encoded_files@, 0) > u128::MAX as int) ==>
        result->Err_0 == BoundsError::SizeOverflow,
    (limits.max_bytes() as int > MAX_DELIVERY_BYTES as int
        || limits.max_files() as int > MAX_DELIVERY_FILES as int) ==>
        result == Err(BoundsError::InvalidLimits),
    (limits.max_bytes() as int <= MAX_DELIVERY_BYTES as int
        && limits.max_files() as int <= MAX_DELIVERY_FILES as int
        && encoded_files.len() as int > limits.max_files() as int) ==>
        result == Err(BoundsError::FileLimitExceeded {
            actual: encoded_files.len(),
            limit: limits.max_files(),
        }),
    (limits.max_bytes() as int <= MAX_DELIVERY_BYTES as int
        && limits.max_files() as int <= MAX_DELIVERY_FILES as int
        && encoded_files.len() as int <= limits.max_files() as int
        && decision::encoded_bytes_from(encoded_files@, 0) > u128::MAX as int) ==>
        result == Err(BoundsError::SizeOverflow),
    (limits.max_bytes() as int <= MAX_DELIVERY_BYTES as int
        && limits.max_files() as int <= MAX_DELIVERY_FILES as int
        && encoded_files.len() as int <= limits.max_files() as int
        && decision::encoded_bytes_from(encoded_files@, 0) <= u128::MAX as int
        && decision::encoded_bytes_from(encoded_files@, 0) > limits.max_bytes() as int) ==>
        result == Err(BoundsError::ByteLimitExceeded {
            actual: decision::encoded_bytes_from(encoded_files@, 0) as u128,
            limit: limits.max_bytes(),
        }),
))]
pub fn plan_delivery(
    encoded_files: &[&[u8]],
    limits: OutputLimits,
) -> Result<DeliveryPlan, BoundsError> {
    let limits = limits.validate()?;
    let file_count = encoded_files.len();
    if !file_limit_fits(file_count, limits.max_files) {
        return Err(BoundsError::FileLimitExceeded {
            actual: file_count,
            limit: limits.max_files,
        });
    }
    let mut expected_bytes = 0_u128;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= encoded_files.len(),
            expected_bytes as int
                + decision::encoded_bytes_from(encoded_files@, index as int)
                == decision::encoded_bytes_from(encoded_files@, 0),
            decision::encoded_bytes_from(encoded_files@, index as int) >= 0,
        decreases encoded_files.len() - index,
    ))]
    while index < encoded_files.len() {
        let Some(encoded_file) = encoded_files.get(index) else {
            return Err(BoundsError::SizeOverflow);
        };
        let size = match u128::try_from(encoded_file.len()) {
            Ok(size) => size,
            Err(_) => return Err(BoundsError::SizeOverflow),
        };
        let Some(next_total) = add_encoded_bytes(expected_bytes, size) else {
            #[cfg(inventory_verus)]
            proof! {
                assert(decision::encoded_bytes_from(encoded_files@, index as int)
                    == size as int
                        + decision::encoded_bytes_from(encoded_files@, index as int + 1));
                decision::encoded_bytes_from_nonnegative(
                    encoded_files@,
                    index as int + 1,
                );
                assert(decision::encoded_bytes_from(encoded_files@, 0)
                    == expected_bytes as int + size as int
                        + decision::encoded_bytes_from(encoded_files@, index as int + 1));
                assert(decision::encoded_bytes_from(encoded_files@, 0) > u128::MAX as int);
            }
            return Err(BoundsError::SizeOverflow);
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(decision::encoded_bytes_from(encoded_files@, index as int)
                == size as int
                    + decision::encoded_bytes_from(encoded_files@, index as int + 1));
            assert(next_total as int == expected_bytes as int + size as int);
        }
        expected_bytes = next_total;
        let Some(next_index) = index.checked_add(1) else {
            return Err(BoundsError::SizeOverflow);
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(next_index as int == index as int + 1);
        }
        index = next_index;
    }

    #[cfg(inventory_verus)]
    proof! {
        assert(decision::encoded_bytes_from(encoded_files@, encoded_files.len() as int) == 0);
        assert(expected_bytes as int == decision::encoded_bytes_from(encoded_files@, 0));
    }

    if !byte_limit_fits(expected_bytes, limits.max_bytes) {
        return Err(BoundsError::ByteLimitExceeded {
            actual: expected_bytes,
            limit: limits.max_bytes,
        });
    }
    Ok(DeliveryPlan {
        expected_bytes,
        file_count,
    })
}

pub struct BoundedReport {
    limits: OutputLimits,
    bytes: Vec<u8>,
    files: Vec<Range<usize>>,
    open_file: Option<usize>,
    failed: Option<BoundsError>,
    aborted: bool,
}

impl BoundedReport {
    pub fn new(limits: OutputLimits) -> Self {
        Self {
            limits,
            bytes: Vec::new(),
            files: Vec::new(),
            open_file: None,
            failed: None,
            aborted: false,
        }
    }

    fn current_error(&self) -> Option<BoundsError> {
        if self.aborted {
            Some(BoundsError::Aborted)
        } else {
            self.failed
        }
    }

    fn recorded_error(&self) -> Option<BoundsError> {
        self.failed
    }

    pub fn reserve_file(&mut self) -> Result<(), BoundsError> {
        if let Some(error) = self.current_error() {
            return Err(error);
        }
        if self.limits.validate().is_err() {
            return self.fail(BoundsError::InvalidLimits);
        }
        if self.open_file.is_some() {
            return self.fail(BoundsError::FileAlreadyOpen);
        }
        let actual = match self.files.len().checked_add(1) {
            Some(actual) => actual,
            None => return self.fail(BoundsError::SizeOverflow),
        };
        if !file_limit_fits(actual, self.limits.max_files) {
            return self.fail(BoundsError::FileLimitExceeded {
                actual,
                limit: self.limits.max_files,
            });
        }
        if self.files.try_reserve_exact(1).is_err() {
            return self.fail(BoundsError::AllocationFailed);
        }
        self.open_file = Some(self.bytes.len());
        Ok(())
    }

    pub fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), BoundsError> {
        if let Some(error) = self.current_error() {
            return Err(error);
        }
        if self.limits.validate().is_err() {
            return self.fail(BoundsError::InvalidLimits);
        }
        if self.open_file.is_none() {
            return self.fail(BoundsError::NoOpenFile);
        }
        let limit = self.limits.allocation_limit();
        if !chunk_fits(self.bytes.len(), chunk.len(), limit) {
            let incoming = match u128::try_from(chunk.len()) {
                Ok(incoming) => incoming,
                Err(_) => return self.fail(BoundsError::SizeOverflow),
            };
            let current = match u128::try_from(self.bytes.len()) {
                Ok(current) => current,
                Err(_) => return self.fail(BoundsError::SizeOverflow),
            };
            let Some(actual) = current.checked_add(incoming) else {
                return self.fail(BoundsError::SizeOverflow);
            };
            if !byte_limit_fits(actual, self.limits.max_bytes) {
                return self.fail(BoundsError::ByteLimitExceeded {
                    actual,
                    limit: self.limits.max_bytes,
                });
            }
            return self.fail(BoundsError::SizeOverflow);
        }
        if self.bytes.try_reserve_exact(chunk.len()).is_err() {
            return self.fail(BoundsError::AllocationFailed);
        }
        self.bytes.extend_from_slice(chunk);
        Ok(())
    }

    pub fn finish_file(&mut self) -> Result<(), BoundsError> {
        if let Some(error) = self.current_error() {
            return Err(error);
        }
        let Some(start) = self.open_file else {
            return self.fail(BoundsError::NoOpenFile);
        };
        self.files.push(start..self.bytes.len());
        self.open_file = None;
        Ok(())
    }

    pub fn abort(&mut self) {
        self.bytes = Vec::new();
        self.files = Vec::new();
        self.open_file = None;
        self.failed = None;
        self.aborted = true;
    }

    fn fail<T>(&mut self, error: BoundsError) -> Result<T, BoundsError> {
        self.failed = Some(error);
        Err(error)
    }

    pub fn finish(self) -> Result<PreparedReport, BoundsError> {
        if self.aborted {
            return Err(BoundsError::Aborted);
        }
        if self.limits.validate().is_err() {
            return Err(BoundsError::InvalidLimits);
        }
        if let Some(error) = self.failed {
            return Err(error);
        }
        if self.open_file.is_some() {
            return Err(BoundsError::IncompleteFile);
        }
        let actual = u128::try_from(self.bytes.len()).map_err(|_| BoundsError::SizeOverflow)?;
        if !byte_limit_fits(actual, self.limits.max_bytes) {
            return Err(BoundsError::ByteLimitExceeded {
                actual,
                limit: self.limits.max_bytes,
            });
        }
        let file_count = self.files.len();
        if !file_limit_fits(file_count, self.limits.max_files) {
            return Err(BoundsError::FileLimitExceeded {
                actual: file_count,
                limit: self.limits.max_files,
            });
        }
        Ok(PreparedReport {
            bytes: self.bytes,
            files: self.files,
            plan: DeliveryPlan {
                expected_bytes: actual,
                file_count,
            },
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct PreparedReport {
    bytes: Vec<u8>,
    files: Vec<Range<usize>>,
    plan: DeliveryPlan,
}

impl PreparedReport {
    pub const fn plan(&self) -> DeliveryPlan {
        self.plan
    }

    pub fn file(&self, index: usize) -> Option<&[u8]> {
        let range = self.files.get(index)?;
        self.bytes.get(range.clone())
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum RenderError<E> {
    #[error(transparent)]
    Bounds(#[from] BoundsError),
    #[error("report renderer failed")]
    Renderer(E),
}

pub fn prepare_view_summary(
    view: &AssessmentView<'_>,
    limits: OutputLimits,
) -> Result<PreparedReport, BoundsError> {
    let mut output = BoundedReport::new(limits);
    if let Err(error) = render_view_summary(view, &mut output) {
        output.abort();
        return Err(error);
    }
    output.finish()
}

fn render_view_summary(
    view: &AssessmentView<'_>,
    output: &mut BoundedReport,
) -> Result<(), BoundsError> {
    output.reserve_file()?;
    output.write_chunk(b"Assessment summary\nSections: ")?;
    let mut count = [0_u8; 64];
    let count = format_usize(view.sections().len(), &mut count)?;
    output.write_chunk(count)?;
    output.write_chunk(b"\nStatus: ")?;
    if view.sections().is_empty() {
        output.write_chunk(b"unknown (no sections reported)\n")?;
    } else if view.is_green() {
        output.write_chunk(b"complete\n")?;
    } else {
        output.write_chunk(b"incomplete or unknown\n")?;
    }
    for section in view.sections() {
        output.write_chunk(b"Section: ")?;
        output.write_chunk(section.id().as_bytes())?;
        output.write_chunk(b" [")?;
        output.write_chunk(section_status_label(section.status()).as_bytes())?;
        output.write_chunk(b"]\n")?;
    }
    output.finish_file()
}

fn format_usize(mut value: usize, bytes: &mut [u8]) -> Result<&[u8], BoundsError> {
    let mut index = bytes.len();
    loop {
        index = index.checked_sub(1).ok_or(BoundsError::SizeOverflow)?;
        let digit = u8::try_from(value % 10).map_err(|_| BoundsError::SizeOverflow)?;
        let slot = bytes.get_mut(index).ok_or(BoundsError::SizeOverflow)?;
        *slot = digit.checked_add(b'0').ok_or(BoundsError::SizeOverflow)?;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    bytes.get(index..).ok_or(BoundsError::SizeOverflow)
}

fn section_status_label(status: SectionStatus) -> &'static str {
    match status {
        SectionStatus::Unknown => "unknown",
        SectionStatus::Complete => "complete",
        SectionStatus::Partial => "partial",
        SectionStatus::Unavailable => "unavailable",
    }
}

pub fn render_bounded<E>(
    view: &AssessmentView<'_>,
    limits: OutputLimits,
    render: impl FnOnce(&AssessmentView<'_>, &mut BoundedReport) -> Result<(), E>,
) -> Result<PreparedReport, RenderError<E>> {
    let mut output = BoundedReport::new(limits);
    if let Err(error) = render(view, &mut output) {
        let recorded_error = output.recorded_error();
        output.abort();
        if let Some(bounds_error) = recorded_error {
            return Err(RenderError::Bounds(bounds_error));
        }
        return Err(RenderError::Renderer(error));
    }
    Ok(output.finish()?)
}

#[cfg(test)]
mod tests {
    use super::{BoundedReport, BoundsError, OutputLimits};

    #[test]
    fn over_limit_write_keeps_valid_prefix_until_explicit_abort() {
        let mut output = BoundedReport::new(OutputLimits::new(3, 1));
        assert_eq!(output.reserve_file(), Ok(()));
        assert_eq!(output.write_chunk(b"abc"), Ok(()));
        let capacity_before = output.bytes.capacity();

        assert_eq!(
            output.write_chunk(b"d"),
            Err(BoundsError::ByteLimitExceeded {
                actual: 4,
                limit: 3,
            })
        );
        assert_eq!(output.bytes.as_slice(), b"abc");
        assert_eq!(output.bytes.len(), 3);
        assert_eq!(output.bytes.capacity(), capacity_before);
        assert_eq!(
            output.failed,
            Some(BoundsError::ByteLimitExceeded {
                actual: 4,
                limit: 3,
            })
        );
        assert_eq!(
            output.write_chunk(b"e"),
            Err(BoundsError::ByteLimitExceeded {
                actual: 4,
                limit: 3,
            })
        );
        assert_eq!(output.bytes.as_slice(), b"abc");
        assert_eq!(output.bytes.len(), 3);
        assert_eq!(output.bytes.capacity(), capacity_before);

        output.abort();
        assert!(output.bytes.is_empty());
        assert!(output.files.is_empty());
        assert_eq!(output.finish(), Err(BoundsError::Aborted));

        let mut failed_finish = BoundedReport::new(OutputLimits::new(3, 1));
        assert_eq!(failed_finish.reserve_file(), Ok(()));
        assert_eq!(failed_finish.write_chunk(b"abc"), Ok(()));
        assert_eq!(
            failed_finish.write_chunk(b"d"),
            Err(BoundsError::ByteLimitExceeded {
                actual: 4,
                limit: 3,
            })
        );
        assert_eq!(
            failed_finish.finish(),
            Err(BoundsError::ByteLimitExceeded {
                actual: 4,
                limit: 3,
            })
        );
    }
}
