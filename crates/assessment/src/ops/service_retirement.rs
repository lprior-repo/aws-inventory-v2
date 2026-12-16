use self::decision::admits_notice;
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
    let fields = present(input.notice_id)
        && present(input.service)
        && present(input.feature_version)
        && input.resource.is_none_or(present);
    let effective_text = match input.effective {
        Some(text) if admits_notice(fields, true) => text,
        _ if fields => return Err(RetirementInputError::MissingEffectiveDate),
        _ => return Err(RetirementInputError::IncompleteNotice),
    };
    let effective = parse_date(effective_text)?;
    Ok(RetirementNotice {
        notice_id: NoticeId(input.notice_id.to_owned()),
        service: ServiceName(input.service.to_owned()),
        feature_version: FeatureVersion(input.feature_version.to_owned()),
        resource: input.resource.map(|text| ResourceSelector(text.to_owned())),
        effective,
    })
}

fn present(text: &str) -> bool {
    !text.is_empty()
}
