use self::decision::{NoticeAdmission, admit_notice, admits_scope, admits_text};
use super::calendar::{CalendarDate, LifecycleInputError, parse_date};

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
    #[error(transparent)]
    Date(#[from] LifecycleInputError),
}

pub fn parse_retirement_notice(
    input: &RetirementNoticeRecord<'_>,
) -> Result<RetirementNotice, RetirementInputError> {
    let identity_ok = admits_text(content_chars(input.notice_id))
        && admits_text(content_chars(input.service))
        && admits_text(content_chars(input.feature_version));
    let scope_ok = admits_scope(
        input.resource.is_some(),
        input.resource.map_or(0, content_chars),
    );
    match admit_notice(identity_ok, scope_ok, input.effective.map(parse_date)) {
        NoticeAdmission::Incomplete => Err(RetirementInputError::IncompleteNotice),
        NoticeAdmission::Undated => Err(RetirementInputError::MissingEffectiveDate),
        NoticeAdmission::Malformed(error) => Err(RetirementInputError::Date(error)),
        NoticeAdmission::Dated(effective) => Ok(RetirementNotice {
            notice_id: NoticeId(input.notice_id.to_owned()),
            service: ServiceName(input.service.to_owned()),
            feature_version: FeatureVersion(input.feature_version.to_owned()),
            resource: input.resource.map(|text| ResourceSelector(text.to_owned())),
            effective,
        }),
    }
}

fn content_chars(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}
