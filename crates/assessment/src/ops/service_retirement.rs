use self::decision::{NoticeAdmission, admit_notice, admits_scope, admits_text};
use super::calendar::{CalendarDate, LifecycleInputError, parse_date};
use super::maintenance_calendar::MAX_RETIREMENT_KEY_BYTES;

mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeId(String);

impl NoticeId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceName(String);

impl ServiceName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureVersion(String);

impl FeatureVersion {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceSelector(String);

impl ResourceSelector {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetirementNoticeRecord<'a> {
    pub notice_id: &'a str,
    pub service: &'a str,
    pub feature_version: &'a str,
    pub resource: Option<&'a str>,
    pub effective: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetirementNotice {
    notice_id: NoticeId,
    service: ServiceName,
    feature_version: FeatureVersion,
    resource: Option<ResourceSelector>,
    effective: CalendarDate,
}

impl RetirementNotice {
    pub fn notice_id(&self) -> &NoticeId {
        &self.notice_id
    }

    pub fn service(&self) -> &ServiceName {
        &self.service
    }

    pub fn feature_version(&self) -> &FeatureVersion {
        &self.feature_version
    }

    pub fn resource(&self) -> Option<&ResourceSelector> {
        self.resource.as_ref()
    }

    pub fn effective(&self) -> &CalendarDate {
        &self.effective
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RetirementInputError {
    #[error("retirement notice is missing a required identity, service, or feature field")]
    IncompleteNotice,
    #[error("retirement notice has no published effective date")]
    MissingEffectiveDate,
    #[error("could not allocate retirement notice fields")]
    Allocation,
    #[error("retirement comparison keys exceed the {limit}-byte limit")]
    ComparisonLimitExceeded { limit: usize },
    #[error(transparent)]
    Date(#[from] LifecycleInputError),
}

pub(crate) fn admit_retirement_notice(
    input: &RetirementNoticeRecord<'_>,
) -> Result<Option<CalendarDate>, RetirementInputError> {
    let identity_ok = admits_text(content_presence(input.notice_id))
        && admits_text(content_presence(input.service))
        && admits_text(content_presence(input.feature_version));
    let scope_ok = admits_scope(
        input.resource.is_some(),
        input.resource.map_or(0, content_presence),
    );
    match admit_notice(identity_ok, scope_ok, input.effective.map(parse_date)) {
        NoticeAdmission::Incomplete => Err(RetirementInputError::IncompleteNotice),
        NoticeAdmission::Undated => Ok(None),
        NoticeAdmission::Malformed(error) => Err(RetirementInputError::Date(error)),
        NoticeAdmission::Dated(effective) => Ok(Some(effective)),
    }
}

pub fn parse_retirement_notice(
    input: &RetirementNoticeRecord<'_>,
) -> Result<RetirementNotice, RetirementInputError> {
    let limit = MAX_RETIREMENT_KEY_BYTES;
    input
        .notice_id
        .len()
        .checked_add(input.service.len())
        .and_then(|bytes| bytes.checked_add(input.feature_version.len()))
        .and_then(|bytes| bytes.checked_add(input.resource.map_or(0, str::len)))
        .filter(|&bytes| bytes <= limit)
        .ok_or(RetirementInputError::ComparisonLimitExceeded { limit })?;
    let effective =
        admit_retirement_notice(input)?.ok_or(RetirementInputError::MissingEffectiveDate)?;
    Ok(RetirementNotice {
        notice_id: NoticeId(owned_key(input.notice_id)?),
        service: ServiceName(owned_key(input.service)?),
        feature_version: FeatureVersion(owned_key(input.feature_version)?),
        resource: input
            .resource
            .map(owned_key)
            .transpose()?
            .map(ResourceSelector),
        effective,
    })
}

fn owned_key(text: &str) -> Result<String, RetirementInputError> {
    let mut key = String::new();
    key.try_reserve_exact(text.len())
        .map_err(|_| RetirementInputError::Allocation)?;
    key.push_str(text);
    Ok(key)
}

fn content_presence(text: &str) -> usize {
    usize::from(text.chars().any(|c| !c.is_whitespace()))
}

#[cfg(test)]
#[test]
fn owned_retirement_keys_obey_the_raw_byte_limit() -> Result<(), Box<dyn std::error::Error>> {
    const KEY_CHARS: usize = MAX_RETIREMENT_KEY_BYTES / 8;
    const KEY_WITH_SPACE_BYTES: usize = MAX_RETIREMENT_KEY_BYTES / 4 + 1;
    let mut key_with_space = String::with_capacity(KEY_WITH_SPACE_BYTES);
    key_with_space.extend(std::iter::repeat_n('é', KEY_CHARS));
    key_with_space.push(' ');
    let key = key_with_space
        .strip_suffix(' ')
        .ok_or("missing trailing space")?;
    let at_limit = RetirementNoticeRecord {
        notice_id: key,
        service: key,
        feature_version: key,
        resource: Some(key),
        effective: Some("2031-04-05"),
    };
    let notice = parse_retirement_notice(&at_limit)?;
    assert!(notice.notice_id().as_str() == key);
    assert!(notice.service().as_str() == key);
    assert!(notice.feature_version().as_str() == key);
    assert!(notice.resource().map(ResourceSelector::as_str) == Some(key));

    let over_limit = RetirementNoticeRecord {
        resource: Some(&key_with_space),
        ..at_limit
    };
    assert!(matches!(
        parse_retirement_notice(&over_limit),
        Err(RetirementInputError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES,
        })
    ));
    Ok(())
}
