use self::decision::{admit_milestone, admit_version};
use super::calendar::{CalendarDate, LifecycleInputError, parse_date};

mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EksVersion {
    minor: u16,
}

impl EksVersion {
    pub fn minor(self) -> u16 {
        self.minor
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct StandardSupportEnd(CalendarDate);

impl StandardSupportEnd {
    pub fn date(&self) -> &CalendarDate {
        &self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ExtendedSupportEnd(CalendarDate);

impl ExtendedSupportEnd {
    pub fn date(&self) -> &CalendarDate {
        &self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct EksMilestone {
    version: EksVersion,
    standard_end: StandardSupportEnd,
    extended_end: Option<ExtendedSupportEnd>,
}

impl EksMilestone {
    pub fn version(&self) -> EksVersion {
        self.version
    }

    pub fn standard_end(&self) -> &StandardSupportEnd {
        &self.standard_end
    }

    pub fn extended_end(&self) -> Option<&ExtendedSupportEnd> {
        self.extended_end.as_ref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EksCalendarRow<'a> {
    pub version: &'a str,
    pub standard_support_end: &'a str,
    pub extended_support_end: Option<&'a str>,
}

pub fn parse_eks_milestone(row: &EksCalendarRow<'_>) -> Result<EksMilestone, LifecycleInputError> {
    let (minor, standard, extended) = admit_milestone(
        parse_version(row.version),
        parse_date(row.standard_support_end),
        row.extended_support_end.map(parse_date),
    )?;
    Ok(EksMilestone {
        version: EksVersion { minor },
        standard_end: StandardSupportEnd(standard),
        extended_end: extended.map(ExtendedSupportEnd),
    })
}

fn parse_version(text: &str) -> Result<u16, LifecycleInputError> {
    let minor_text = text.strip_prefix("1.");
    admit_version(
        text.starts_with("1."),
        minor_text.map_or(0, str::len),
        minor_text.and_then(canonical_minor),
    )
    .ok_or(LifecycleInputError::InvalidEksVersion)
}

fn canonical_minor(text: &str) -> Option<u16> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let canonical = text == "0" || !text.starts_with('0');
    if digits && canonical {
        text.parse().ok()
    } else {
        None
    }
}
