use super::{CapturedField, StackEvidence, StackId, StackParseError, StackStatus, arn};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct CapturedFields {
    pub(super) id: StackId,
    pub(super) status: StackStatus,
    pub(super) evidence: StackEvidence,
    pub(super) remaining: usize,
}

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[0 < length && length <= 1024]))]
#[cfg_attr(inventory_verus, verus_spec(admissible => ensures admissible == (0 < length <= 1024),))]
fn status_length_admissible(length: usize) -> bool {
    length > 0 && length <= 1024
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (id_present, raw_id, status_present, raw_status) {
        (false, _, _, _) => result == Err(StackParseError::MissingStackId),
        (true, None, _, _) => result == Err(StackParseError::MalformedStackId),
        (true, Some(id), _, _) => {
            if !arn::valid_text(id, region) {
                result == Err(StackParseError::MalformedStackId)
            } else {
                match (status_present, raw_status) {
                    (true, Some(status)) if 0 < status.len() <= 1024 =>
                        if id.len() + status.len() > available {
                            result == Err(StackParseError::TooManyStackSummaries)
                        } else {
                            result is Ok && result->Ok_0.id.text() == id@
                            && result->Ok_0.remaining + id.len() + status.len() == available
                            && result->Ok_0.status.captures(status@)
                            && result->Ok_0.evidence.stack_id == CapturedField::Present
                            && result->Ok_0.evidence.status == CapturedField::Present
                        },
                    _ => result == Err(StackParseError::MissingOrInvalidStatus),
                }
            }
        },
    },
))]
pub(super) fn capture_fields(
    id_present: bool,
    raw_id: Option<&str>,
    status_present: bool,
    raw_status: Option<&str>,
    region: &str,
    available: usize,
) -> Result<CapturedFields, StackParseError> {
    if !id_present {
        return Err(StackParseError::MissingStackId);
    }
    let Some(id) = raw_id else {
        return Err(StackParseError::MalformedStackId);
    };
    if !arn::validate(id, region) {
        return Err(StackParseError::MalformedStackId);
    }
    let (true, Some(status)) = (status_present, raw_status) else {
        return Err(StackParseError::MissingOrInvalidStatus);
    };
    if !status_length_admissible(status.len()) {
        return Err(StackParseError::MissingOrInvalidStatus);
    }
    let Some(after_id) = available.checked_sub(id.len()) else {
        return Err(StackParseError::TooManyStackSummaries);
    };
    let Some(remaining) = after_id.checked_sub(status.len()) else {
        return Err(StackParseError::TooManyStackSummaries);
    };
    Ok(CapturedFields {
        remaining,
        id: StackId(id.to_owned()),
        status: StackStatus::parse(status),
        evidence: StackEvidence {
            stack_id: CapturedField::Present,
            status: CapturedField::Present,
        },
    })
}
