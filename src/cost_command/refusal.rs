//! Refusal reasons of `aws-inventory cost` (`reason` in specs/tla/cost_command).

/// Why a run refused. Every refusal exits non-zero and writes nothing to
/// standard output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    NoManifest,
    AmbiguousManifest,
    BadManifest,
    UnsupportedFormat,
    BadDataFile,
    DuplicatePart,
    TooManyParts,
    TooManyRows,
    PartMissing,
    UnreadablePart,
    MissingColumn,
    BadColumnType,
    WrongPeriod,
    Nonfinite,
    OutOfRange,
    RowCountMismatch,
    EmptyPeriod,
    InvalidLine,
    DbUnavailable,
    Overflow,
}

impl Reason {
    /// The stable reason code printed on standard error.
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoManifest => "no_manifest",
            Self::AmbiguousManifest => "ambiguous_manifest",
            Self::BadManifest => "bad_manifest",
            Self::UnsupportedFormat => "unsupported_format",
            Self::BadDataFile => "bad_data_file",
            Self::DuplicatePart => "duplicate_part",
            Self::TooManyParts => "too_many_parts",
            Self::TooManyRows => "too_many_rows",
            Self::PartMissing => "part_missing",
            Self::UnreadablePart => "unreadable_part",
            Self::MissingColumn => "missing_column",
            Self::BadColumnType => "bad_column_type",
            Self::WrongPeriod => "wrong_period",
            Self::Nonfinite => "nonfinite",
            Self::OutOfRange => "out_of_range",
            Self::RowCountMismatch => "row_count_mismatch",
            Self::EmptyPeriod => "empty_period",
            Self::InvalidLine => "invalid_line",
            Self::DbUnavailable => "db_unavailable",
            Self::Overflow => "overflow",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("cost refused ({}): {detail}", reason.code())]
pub struct Refusal {
    pub reason: Reason,
    pub detail: String,
}

pub fn refuse(reason: Reason, detail: impl Into<String>) -> Refusal {
    Refusal {
        reason,
        detail: detail.into(),
    }
}
