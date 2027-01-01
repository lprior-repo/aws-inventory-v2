use inventory_core::inventory::Region;
use serde_json::Value;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod arn;
mod decision;
#[cfg(test)]
mod tests;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StackId(String);

#[cfg(inventory_verus)]
verus! {
    impl StackId {
        closed spec fn text(&self) -> Seq<char> { self.0@ }
    }
    impl StackEvidence {
        pub closed spec fn fields(&self) -> (CapturedField, CapturedField) {
            (self.stack_id, self.status)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl StackId {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        (result is Ok) ==> result->Ok_0.text() == value@,
        (result is Ok) == arn::valid_text(value, ""),
        (result is Err) ==> result->Err_0 == StackParseError::MalformedStackId,
    ))]
    pub fn parse(value: &str) -> Result<Self, StackParseError> {
        if !arn::validate(value, "") {
            return Err(StackParseError::MalformedStackId);
        }
        Ok(Self(value.to_owned()))
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.text(),))]
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(value: int))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StackStatus {
    #[cfg_attr(flux, flux::variant(StackStatus[0]))]
    CreateInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[1]))]
    CreateFailed,
    #[cfg_attr(flux, flux::variant(StackStatus[2]))]
    CreateComplete,
    #[cfg_attr(flux, flux::variant(StackStatus[3]))]
    RollbackInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[4]))]
    RollbackFailed,
    #[cfg_attr(flux, flux::variant(StackStatus[5]))]
    RollbackComplete,
    #[cfg_attr(flux, flux::variant(StackStatus[6]))]
    DeleteInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[7]))]
    DeleteFailed,
    #[cfg_attr(flux, flux::variant(StackStatus[8]))]
    DeleteComplete,
    #[cfg_attr(flux, flux::variant(StackStatus[9]))]
    UpdateInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[10]))]
    UpdateCompleteCleanupInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[11]))]
    UpdateComplete,
    #[cfg_attr(flux, flux::variant(StackStatus[12]))]
    UpdateFailed,
    #[cfg_attr(flux, flux::variant(StackStatus[13]))]
    UpdateRollbackInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[14]))]
    UpdateRollbackFailed,
    #[cfg_attr(flux, flux::variant(StackStatus[15]))]
    UpdateRollbackCompleteCleanupInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[16]))]
    UpdateRollbackComplete,
    #[cfg_attr(flux, flux::variant(StackStatus[17]))]
    ReviewInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[18]))]
    ImportInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[19]))]
    ImportComplete,
    #[cfg_attr(flux, flux::variant(StackStatus[20]))]
    ImportRollbackInProgress,
    #[cfg_attr(flux, flux::variant(StackStatus[21]))]
    ImportRollbackFailed,
    #[cfg_attr(flux, flux::variant(StackStatus[22]))]
    ImportRollbackComplete,
    #[cfg_attr(flux, flux::variant((String) -> StackStatus[23]))]
    Unknown(String),
}

#[cfg(inventory_verus)]
verus! {
    impl StackStatus {
        closed spec fn known(value: Seq<char>) -> Option<Self> {
            if value == "CREATE_IN_PROGRESS"@ { Some(Self::CreateInProgress) }
            else if value == "CREATE_FAILED"@ { Some(Self::CreateFailed) }
            else if value == "CREATE_COMPLETE"@ { Some(Self::CreateComplete) }
            else if value == "ROLLBACK_IN_PROGRESS"@ { Some(Self::RollbackInProgress) }
            else if value == "ROLLBACK_FAILED"@ { Some(Self::RollbackFailed) }
            else if value == "ROLLBACK_COMPLETE"@ { Some(Self::RollbackComplete) }
            else if value == "DELETE_IN_PROGRESS"@ { Some(Self::DeleteInProgress) }
            else if value == "DELETE_FAILED"@ { Some(Self::DeleteFailed) }
            else if value == "DELETE_COMPLETE"@ { Some(Self::DeleteComplete) }
            else if value == "UPDATE_IN_PROGRESS"@ { Some(Self::UpdateInProgress) }
            else if value == "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS"@ { Some(Self::UpdateCompleteCleanupInProgress) }
            else if value == "UPDATE_COMPLETE"@ { Some(Self::UpdateComplete) }
            else if value == "UPDATE_FAILED"@ { Some(Self::UpdateFailed) }
            else if value == "UPDATE_ROLLBACK_IN_PROGRESS"@ { Some(Self::UpdateRollbackInProgress) }
            else if value == "UPDATE_ROLLBACK_FAILED"@ { Some(Self::UpdateRollbackFailed) }
            else if value == "UPDATE_ROLLBACK_COMPLETE_CLEANUP_IN_PROGRESS"@ { Some(Self::UpdateRollbackCompleteCleanupInProgress) }
            else if value == "UPDATE_ROLLBACK_COMPLETE"@ { Some(Self::UpdateRollbackComplete) }
            else if value == "REVIEW_IN_PROGRESS"@ { Some(Self::ReviewInProgress) }
            else if value == "IMPORT_IN_PROGRESS"@ { Some(Self::ImportInProgress) }
            else if value == "IMPORT_COMPLETE"@ { Some(Self::ImportComplete) }
            else if value == "IMPORT_ROLLBACK_IN_PROGRESS"@ { Some(Self::ImportRollbackInProgress) }
            else if value == "IMPORT_ROLLBACK_FAILED"@ { Some(Self::ImportRollbackFailed) }
            else if value == "IMPORT_ROLLBACK_COMPLETE"@ { Some(Self::ImportRollbackComplete) }
            else { None }
        }

        closed spec fn captures(&self, value: Seq<char>) -> bool {
            match Self::known(value) {
                Some(known) => *self == known,
                None => match self {
                    Self::Unknown(text) => text@ == value,
                    _ => false,
                },
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl StackStatus {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result.captures(value@),))]
    fn parse(value: &str) -> Self {
        if value == "CREATE_IN_PROGRESS" {
            Self::CreateInProgress
        } else if value == "CREATE_FAILED" {
            Self::CreateFailed
        } else if value == "CREATE_COMPLETE" {
            Self::CreateComplete
        } else if value == "ROLLBACK_IN_PROGRESS" {
            Self::RollbackInProgress
        } else if value == "ROLLBACK_FAILED" {
            Self::RollbackFailed
        } else if value == "ROLLBACK_COMPLETE" {
            Self::RollbackComplete
        } else if value == "DELETE_IN_PROGRESS" {
            Self::DeleteInProgress
        } else if value == "DELETE_FAILED" {
            Self::DeleteFailed
        } else if value == "DELETE_COMPLETE" {
            Self::DeleteComplete
        } else if value == "UPDATE_IN_PROGRESS" {
            Self::UpdateInProgress
        } else if value == "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS" {
            Self::UpdateCompleteCleanupInProgress
        } else if value == "UPDATE_COMPLETE" {
            Self::UpdateComplete
        } else if value == "UPDATE_FAILED" {
            Self::UpdateFailed
        } else if value == "UPDATE_ROLLBACK_IN_PROGRESS" {
            Self::UpdateRollbackInProgress
        } else if value == "UPDATE_ROLLBACK_FAILED" {
            Self::UpdateRollbackFailed
        } else if value == "UPDATE_ROLLBACK_COMPLETE_CLEANUP_IN_PROGRESS" {
            Self::UpdateRollbackCompleteCleanupInProgress
        } else if value == "UPDATE_ROLLBACK_COMPLETE" {
            Self::UpdateRollbackComplete
        } else if value == "REVIEW_IN_PROGRESS" {
            Self::ReviewInProgress
        } else if value == "IMPORT_IN_PROGRESS" {
            Self::ImportInProgress
        } else if value == "IMPORT_COMPLETE" {
            Self::ImportComplete
        } else if value == "IMPORT_ROLLBACK_IN_PROGRESS" {
            Self::ImportRollbackInProgress
        } else if value == "IMPORT_ROLLBACK_FAILED" {
            Self::ImportRollbackFailed
        } else if value == "IMPORT_ROLLBACK_COMPLETE" {
            Self::ImportRollbackComplete
        } else {
            Self::Unknown(value.to_owned())
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackEvidence {
    #[cfg_attr(flux, flux::field(CapturedField[0]))]
    stack_id: CapturedField,
    #[cfg_attr(flux, flux::field(CapturedField[0]))]
    status: CapturedField,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl StackEvidence {
    #[cfg_attr(flux, flux::sig(fn(&Self) -> CapturedField[0]))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.fields().0,))]
    #[must_use]
    pub fn stack_id(&self) -> CapturedField {
        self.stack_id
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.fields().1,))]
    #[cfg_attr(flux, flux::sig(fn(&Self) -> CapturedField[0]))]
    #[must_use]
    pub fn status(&self) -> CapturedField {
        self.status
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(value: int))]
#[cfg_attr(flux, flux::invariant(value == 0))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturedField {
    #[cfg_attr(flux, flux::variant(CapturedField[0]))]
    Present,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackRecord<R = Region> {
    stack_id: StackId,
    region: R,
    status: StackStatus,
    evidence: StackEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<R> StackRecord<R> {
    #[cfg_attr(inventory_verus, verus_spec(record => ensures
        record.region == region,
        record.stack_id == fields.id,
        record.status == fields.status,
        record.evidence == fields.evidence,
    ))]
    fn from_fields(fields: decision::CapturedFields, region: R) -> Self {
        Self {
            stack_id: fields.id,
            region,
            status: fields.status,
            evidence: fields.evidence,
        }
    }
}

impl StackRecord {
    #[cfg_attr(flux, flux::sig(fn(&Self) -> &StackId))]
    #[must_use]
    pub fn stack_id(&self) -> &StackId {
        &self.stack_id
    }

    #[cfg_attr(flux, flux::sig(fn(&Self) -> &Region))]
    #[must_use]
    pub fn region(&self) -> &Region {
        &self.region
    }

    #[cfg_attr(flux, flux::sig(fn(&Self) -> &StackStatus))]
    #[must_use]
    pub fn status(&self) -> &StackStatus {
        &self.status
    }

    #[cfg_attr(flux, flux::sig(fn(&Self) -> &StackEvidence))]
    #[must_use]
    pub fn evidence(&self) -> &StackEvidence {
        &self.evidence
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackListPage {
    records: Vec<StackRecord>,
    next_token: Option<String>,
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn stack_record_matches_summary(
        summary: &Value,
        region: &Region,
        record: &StackRecord,
    ) -> bool {
        match summary {
            Value::Object(object) => match (object.get("StackId"), object.get("StackStatus")) {
                (Some(Value::String(stack_id)), Some(Value::String(status))) =>
                    record.stack_id.text() == stack_id@
                        && record.status.captures(status@)
                        && &record.region == region
                        && record.evidence.stack_id == CapturedField::Present
                        && record.evidence.status == CapturedField::Present,
                _ => false,
            },
            _ => false,
        }
    }

    pub(super) open spec fn stack_page_matches_response(
        response: &Value,
        region: &Region,
        page: &StackListPage,
    ) -> bool {
        match response {
            Value::Object(object) => match object.get("StackSummaries") {
                Some(Value::Array(summaries)) =>
                    page.records@.len() == summaries@.len()
                        && forall |i:int| 0 <= i < summaries@.len()
                            ==> stack_record_matches_summary(
                                &summaries[i], region, &page.records@[i],
                            )
                        && match (object.get("NextToken"), page.next_token.as_ref()) {
                            (None, None) | (Some(Value::Null), None) => true,
                            (Some(Value::String(response_token)), Some(page_token)) =>
                                response_token@ == page_token@,
                            _ => false,
                        },
                _ => false,
            },
            _ => false,
        }
    }
}

pub(super) fn valid_capture_region(region: &Region) -> bool {
    arn::valid_capture_region(region.as_str())
}

impl StackListPage {
    pub(super) fn into_parts(self) -> (Vec<StackRecord>, Option<String>) {
        (self.records, self.next_token)
    }

    #[must_use]
    pub fn records(&self) -> &[StackRecord] {
        &self.records
    }

    #[must_use]
    pub fn next_token(&self) -> Option<&str> {
        self.next_token.as_deref()
    }
}

const MAX_SUMMARY_BYTES: usize = 1 << 20;
const MIN_SUMMARY_BYTES: usize =
    "arn:aws:cloudformation:us-east-1:000000000000:stack/a/b".len() + 1;
pub const MAX_STACKS_PER_RESPONSE: usize = MAX_SUMMARY_BYTES / MIN_SUMMARY_BYTES;
const MAX_NEXT_TOKEN_CHARS: usize = 1024;
const MAX_NEXT_TOKEN_BYTES: usize = 4 * MAX_NEXT_TOKEN_CHARS;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> match (value, result->Ok_0) {
        (None, None) | (Some(Value::Null), None) => true,
        (Some(Value::String(raw)), Some(parsed)) => raw@ == parsed@,
        _ => false,
    },
))]
pub(super) fn parse_next_token(value: Option<&Value>) -> Result<Option<&str>, StackParseError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(token))
            if !token.is_empty()
                && token.len() <= MAX_NEXT_TOKEN_BYTES
                && (token.len() <= MAX_NEXT_TOKEN_CHARS
                    || token.chars().count() <= MAX_NEXT_TOKEN_CHARS) =>
        {
            Ok(Some(token.as_str()))
        }
        Some(_) => Err(StackParseError::InvalidNextToken),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum StackParseError {
    #[error("stack record is not a JSON object")]
    NotObject,
    #[error("stack ID is absent")]
    MissingStackId,
    #[error("stack ID is malformed")]
    MalformedStackId,
    #[error("stack status is absent or is not a string, or exceeds the capture limit")]
    MissingOrInvalidStatus,
    #[error("stack summaries are absent or are not an array")]
    MissingOrInvalidStackSummaries,
    #[error("stack summaries exceed the capture byte limit")]
    TooManyStackSummaries,
    #[error("stack list capture requires a regional AWS scope")]
    InvalidCaptureRegion,
    #[error("next token is malformed or exceeds the capture limit")]
    InvalidNextToken,
}

pub fn parse_stack(record: &Value, region: Region) -> Result<StackRecord, StackParseError> {
    let mut remaining = MAX_SUMMARY_BYTES;
    parse_summary(record, region, &mut remaining)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> stack_record_matches_summary(record, &region, &result->Ok_0),
))]
fn parse_summary(
    record: &Value,
    region: Region,
    remaining: &mut usize,
) -> Result<StackRecord, StackParseError> {
    let Value::Object(object) = record else {
        return Err(StackParseError::NotObject);
    };
    let (stack_id_present, raw_stack_id) = match object.get("StackId") {
        None => (false, None),
        Some(Value::String(value)) => (true, Some(value.as_str())),
        Some(_) => (true, None),
    };
    let (status_present, raw_status) = match object.get("StackStatus") {
        None => (false, None),
        Some(Value::String(value)) => (true, Some(value.as_str())),
        Some(_) => (true, None),
    };
    parse_stack_fields(
        remaining,
        stack_id_present,
        raw_stack_id,
        status_present,
        raw_status,
        region,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> stack_page_matches_response(response, &region, &result->Ok_0),
))]
pub fn parse_stack_list_response(
    response: &Value,
    region: Region,
) -> Result<StackListPage, StackParseError> {
    parse_stack_list_with_budget(response, &region, MAX_STACKS_PER_RESPONSE)?
        .ok_or(StackParseError::TooManyStackSummaries)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok && result->Ok_0 is Some ==>
        stack_page_matches_response(response, region, &result->Ok_0->Some_0),
))]
pub(super) fn parse_stack_list_with_budget(
    response: &Value,
    region: &Region,
    available: usize,
) -> Result<Option<StackListPage>, StackParseError> {
    let Value::Object(object) = response else {
        return Err(StackParseError::NotObject);
    };
    let Some(Value::Array(summaries)) = object.get("StackSummaries") else {
        return Err(StackParseError::MissingOrInvalidStackSummaries);
    };
    if summaries.len() > MAX_STACKS_PER_RESPONSE {
        return Err(StackParseError::TooManyStackSummaries);
    }
    if summaries.len() > available {
        return Ok(None);
    }
    if summaries.is_empty() && !valid_capture_region(region) {
        return Err(StackParseError::InvalidCaptureRegion);
    }
    let next_token = parse_next_token(object.get("NextToken"))?;
    let mut remaining = MAX_SUMMARY_BYTES;
    let mut records = Vec::new();
    records
        .try_reserve_exact(summaries.len())
        .map_err(|_| StackParseError::TooManyStackSummaries)?;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant records@.len() <= summaries@.len(),
            forall|i:int| 0 <= i < records@.len()
                ==> stack_record_matches_summary(
                    &summaries[i], region, &records@[i],
                ),
        decreases summaries@.len() - records@.len(),
    ))]
    while let Some(summary) = summaries.get(records.len()) {
        let record = parse_summary(summary, region.clone(), &mut remaining)?;
        records.push(record);
    }
    Ok(Some(StackListPage {
        records,
        next_token: next_token.map(str::to_owned),
    }))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> raw_stack_id is Some && raw_status is Some
        && result->Ok_0.stack_id.text() == raw_stack_id->Some_0@
        && result->Ok_0.status.captures(raw_status->Some_0@)
        && result->Ok_0.region == region
        && result->Ok_0.evidence.stack_id == CapturedField::Present
        && result->Ok_0.evidence.status == CapturedField::Present,
))]
fn parse_stack_fields(
    remaining: &mut usize,
    stack_id_present: bool,
    raw_stack_id: Option<&str>,
    status_present: bool,
    raw_status: Option<&str>,
    region: Region,
) -> Result<StackRecord, StackParseError> {
    let fields = decision::capture_fields(
        stack_id_present,
        raw_stack_id,
        status_present,
        raw_status,
        region.as_str(),
        *remaining,
    )?;
    *remaining = fields.remaining;
    Ok(StackRecord::from_fields(fields, region))
}

#[cfg(kani)]
mod proofs {
    use super::{CapturedField, StackId, StackParseError, StackStatus, parse_stack_fields};
    use inventory_core::inventory::Region;

    const MINIMAL_VALID_ARN: &str = "arn:aws:cloudformation:us-east-1:000000000000:stack/a/b";

    #[kani::proof]
    #[kani::unwind(64)]
    fn stack_fields_preserve_bounded_terminal_and_adjacent_statuses() {
        let region = Region::parse("us-east-1");
        assert!(region.is_ok());
        let Ok(region) = region else { return };
        let status_case: u8 = kani::any();
        let (status_present, raw_status) = match status_case {
            0 => (true, Some("DELETE_COMPLETE")),
            1 => (true, Some("DELETE_IN_PROGRESS")),
            2 => (true, Some("DELETE_FAILED")),
            3 => (true, Some("FUTURE_STATUS")),
            4 => (false, None),
            5 => (true, None),
            6 => (true, Some("")),
            _ => (true, None),
        };
        kani::cover!(status_case == 0, "terminal delete status is reachable");
        kani::cover!(
            status_case == 1,
            "adjacent delete-in-progress status is reachable"
        );
        kani::cover!(
            status_case == 2,
            "adjacent delete-failed status is reachable"
        );
        kani::cover!(status_case == 3, "unrecognized status is reachable");
        kani::cover!(status_case == 4, "absent status is reachable");
        kani::cover!(status_case == 5, "non-string status is reachable");
        kani::cover!(status_case == 6, "empty status is reachable");
        let parsed = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some(MINIMAL_VALID_ARN),
            status_present,
            raw_status,
            region,
        );
        match status_case {
            0 => assert_eq!(
                parsed.map(|record| record.status),
                Ok(StackStatus::DeleteComplete)
            ),
            1 => assert_eq!(
                parsed.map(|record| record.status),
                Ok(StackStatus::DeleteInProgress)
            ),
            2 => assert_eq!(
                parsed.map(|record| record.status),
                Ok(StackStatus::DeleteFailed)
            ),
            3 => assert_eq!(
                parsed.map(|record| record.status),
                Ok(StackStatus::Unknown("FUTURE_STATUS".to_owned()))
            ),
            _ => assert_eq!(parsed, Err(StackParseError::MissingOrInvalidStatus)),
        }
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn stack_fields_distinguish_terminal_from_all_ascii_last_bytes() {
        let region = Region::parse("us-east-1");
        assert!(region.is_ok());
        let Ok(region) = region else { return };
        let last = kani::any::<u8>() & 0x7f;
        let mut bytes = *b"DELETE_COMPLETE";
        let Some(slot) = bytes.last_mut() else { return };
        *slot = last;
        let status = std::str::from_utf8(&bytes);
        assert!(status.is_ok());
        let Ok(status) = status else { return };
        let expected = if last == b'E' {
            StackStatus::DeleteComplete
        } else {
            StackStatus::Unknown(status.to_owned())
        };
        let parsed = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some(MINIMAL_VALID_ARN),
            true,
            Some(status),
            region,
        );
        kani::cover!(last == b'E' && parsed.is_ok(), "terminal status accepted");
        kani::cover!(
            last == b'F' && parsed.is_ok(),
            "one-byte unknown status accepted"
        );
        kani::cover!(
            last == 0 && parsed.is_ok(),
            "nonempty unrecognized string retained"
        );
        assert_eq!(
            parsed.as_ref().map(|record| (
                record.stack_id().as_str(),
                record.region().as_str(),
                record.status(),
                record.evidence().stack_id(),
                record.evidence().status(),
            )),
            Ok((
                MINIMAL_VALID_ARN,
                "us-east-1",
                &expected,
                CapturedField::Present,
                CapturedField::Present,
            )),
        );
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn commercial_partition_rejects_unknown_area_for_matching_region() {
        let commercial = Region::parse("us-east-1");
        assert!(commercial.is_ok());
        let Ok(commercial) = commercial else { return };
        let accepted = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some(MINIMAL_VALID_ARN),
            true,
            Some("DELETE_COMPLETE"),
            commercial,
        );
        kani::cover!(accepted.is_ok(), "commercial region accepted");
        assert_eq!(
            accepted.as_ref().map(|record| record.stack_id().as_str()),
            Ok(MINIMAL_VALID_ARN),
        );
        let unknown = Region::parse("zz-east-1");
        assert!(unknown.is_ok());
        let Ok(unknown) = unknown else { return };
        let rejected = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some("arn:aws:cloudformation:zz-east-1:000000000000:stack/a/b"),
            true,
            Some("DELETE_COMPLETE"),
            unknown,
        );
        kani::cover!(
            rejected.is_err(),
            "unknown area rejected despite region match"
        );
        assert_eq!(rejected, Err(StackParseError::MalformedStackId));
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn stack_fields_preserve_valid_then_missing_id_rejection() {
        let region = Region::parse("us-east-1");
        assert!(region.is_ok());
        let Ok(region) = region else { return };
        let accepted = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some(MINIMAL_VALID_ARN),
            true,
            Some("CREATE_COMPLETE"),
            region.clone(),
        );
        assert!(accepted.is_ok());
        let rejected = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            false,
            None,
            true,
            Some("CREATE_COMPLETE"),
            region,
        );
        kani::cover!(
            rejected == Err(StackParseError::MissingStackId),
            "missing ID rejection follows an accepted record"
        );
        assert_eq!(rejected, Err(StackParseError::MissingStackId));
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn stack_fields_reject_a_wildcard_id_after_a_valid_record() {
        let region = Region::parse("us-east-1");
        assert!(region.is_ok());
        let Ok(region) = region else { return };
        let accepted = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some(MINIMAL_VALID_ARN),
            true,
            Some("CREATE_COMPLETE"),
            region.clone(),
        );
        assert!(accepted.is_ok());
        let rejected = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some("arn:aws:cloudformation:us-east-1:000000000000:stack/a/*"),
            true,
            Some("CREATE_COMPLETE"),
            region.clone(),
        );
        kani::cover!(
            rejected == Err(StackParseError::MalformedStackId),
            "wildcard stack IDs are rejected after a valid record"
        );
        assert_eq!(rejected, Err(StackParseError::MalformedStackId));
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn parse_stack_fields_accept_minimal_valid_arn_and_terminal_status() {
        let region = Region::parse("us-east-1");
        assert!(region.is_ok());
        let Ok(region) = region else { return };
        let parsed = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some(MINIMAL_VALID_ARN),
            true,
            Some("DELETE_COMPLETE"),
            region,
        );
        kani::cover!(parsed.is_ok(), "minimal valid stack record is reachable");
        assert_eq!(
            parsed.as_ref().map(|record| (
                record.stack_id.as_str(),
                record.region.as_str(),
                &record.status,
            )),
            Ok((MINIMAL_VALID_ARN, "us-east-1", &StackStatus::DeleteComplete,))
        );
    }

    #[kani::proof]
    #[kani::unwind(1)]
    fn stack_fields_reject_a_missing_id() {
        let parsed = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            false,
            None,
            true,
            Some("CREATE_COMPLETE"),
            Region::Global,
        );
        kani::cover!(
            parsed == Err(StackParseError::MissingStackId),
            "missing stack ID rejection is reachable"
        );
        assert_eq!(parsed, Err(StackParseError::MissingStackId));
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn stack_fields_reject_a_minimal_malformed_id() {
        let parsed = parse_stack_fields(
            &mut { super::MAX_SUMMARY_BYTES },
            true,
            Some("a"),
            true,
            Some("CREATE_COMPLETE"),
            Region::Global,
        );
        kani::cover!(
            parsed == Err(StackParseError::MalformedStackId),
            "malformed stack ID rejection is reachable"
        );
        assert_eq!(parsed, Err(StackParseError::MalformedStackId));
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn stack_id_parser_rejects_an_invalid_region_shape() {
        let valid = StackId::parse(MINIMAL_VALID_ARN);
        kani::cover!(
            valid.is_ok(),
            "valid ID is accepted before malformed ID check"
        );
        assert_eq!(
            valid.map(|id| id.as_str().to_owned()),
            Ok(MINIMAL_VALID_ARN.to_owned()),
        );
        let parsed = StackId::parse("arn:aws:cloudformation:us-east-foo:000000000000:stack/a/b");
        kani::cover!(
            parsed == Err(StackParseError::MalformedStackId),
            "invalid inventory region is rejected by the public constructor"
        );
        assert_eq!(parsed, Err(StackParseError::MalformedStackId));
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn stack_id_parser_rejects_a_minimal_malformed_value() {
        let parsed = StackId::parse("a");
        kani::cover!(
            parsed == Err(StackParseError::MalformedStackId),
            "public stack ID rejection is reachable"
        );
        assert_eq!(parsed, Err(StackParseError::MalformedStackId));
    }
}
