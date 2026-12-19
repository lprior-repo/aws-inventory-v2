use crate::evidence::edge::ScopeEvidence;
use crate::maps::graph::CanonicalGraph;
use crate::ops::certificate_expiry::CertificateExpiry;
use crate::ops::health_change::ScheduledChange;
use crate::ops::retirement_impact::{
    resolve_retirement_impact, RetirementImpactError, RetirementImpactReport,
    RetirementImpactStatus, ServiceRelationKind, MAX_RETIREMENT_MAPPINGS,
};
use crate::ops::service_retirement::RetirementNotice;
use super::{
    CalendarBuild, CalendarBuildError, CalendarDate, CalendarEntry, CalendarSignalKind,
    LifecycleSignal, build_calendar_entries,
};

pub const MAX_MAINTENANCE_RETIREMENT_NOTICES: usize = 256;

#[derive(Clone, Debug)]
pub struct MaintenanceRetirementFinding<'notice, 'data> {
    pub notice_id: &'notice str,
    pub effective: CalendarDate,
    pub impact: RetirementImpactReport<'data>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaintenanceRetirementCounts {
    pub impacted: usize,
    pub no_impact_within_verified_scope: usize,
    pub incomplete: usize,
    pub unresolved: usize,
    pub ambiguous: usize,
    pub unmapped: usize,
    pub unverified: usize,
}

#[derive(Clone, Debug)]
pub struct MaintenanceRetirementAssessment<'notice, 'data> {
    pub findings: Vec<MaintenanceRetirementFinding<'notice, 'data>>,
    pub counts: MaintenanceRetirementCounts,
}

#[derive(Clone, Debug)]
pub struct MaintenanceCalendarRetirementAssessment<'notice, 'data> {
    pub calendar: CalendarBuild<'notice>,
    pub retirements: MaintenanceRetirementAssessment<'notice, 'data>,
}

impl<'notice, 'data> MaintenanceCalendarRetirementAssessment<'notice, 'data> {
    pub fn retirement_notices(&self) -> impl Iterator<Item = &CalendarEntry<'notice>> {
        self.calendar
            .dated()
            .iter()
            .filter(|entry| entry.kind == CalendarSignalKind::Retirement)
    }

    pub fn retirement_notice_entry(
        &self,
        notice_id: &str,
    ) -> Option<&CalendarEntry<'notice>> {
        self.calendar
            .dated()
            .iter()
            .find(|entry| {
                entry.source_id == notice_id && entry.kind == CalendarSignalKind::Retirement
            })
    }

    pub fn retirement_impact(
        &self,
        notice_id: &str,
    ) -> Option<&RetirementImpactReport<'data>> {
        self.retirements
            .findings
            .iter()
            .find(|finding| finding.notice_id == notice_id)
            .map(|finding| &finding.impact)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MaintenanceCalendarRetirementError {
    #[error(transparent)]
    Calendar(#[from] CalendarBuildError),
    #[error(transparent)]
    Retirement(#[from] MaintenanceRetirementError),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MaintenanceRetirementError {
    #[error("maintenance retirement notice count {actual} exceeds limit {limit}")]
    NoticeLimitExceeded { actual: usize, limit: usize },
    #[error("maintenance retirement notice identifiers must be unique")]
    DuplicateNoticeId,
    #[error("maintenance retirement mapping count {actual} exceeds limit {limit}")]
    MappingLimitExceeded { actual: usize, limit: usize },
    #[error("maintenance retirement status count overflow")]
    CountOverflow,
    #[error("maintenance retirement assessment allocation failed")]
    Allocation,
    #[error(transparent)]
    Impact(#[from] RetirementImpactError),
}

fn validate_maintenance_inputs(
    notices: &[RetirementNotice],
    mappings: &[ServiceRelationKind<'_>],
) -> Result<(), MaintenanceRetirementError> {
    let notice_limit = MAX_MAINTENANCE_RETIREMENT_NOTICES;
    if notices.len() > notice_limit {
        return Err(MaintenanceRetirementError::NoticeLimitExceeded {
            actual: notices.len(),
            limit: notice_limit,
        });
    }
    if mappings.len() > MAX_RETIREMENT_MAPPINGS {
        return Err(MaintenanceRetirementError::MappingLimitExceeded {
            actual: mappings.len(),
            limit: MAX_RETIREMENT_MAPPINGS,
        });
    }
    for (index, notice) in notices.iter().enumerate() {
        if notices.get(..index).is_some_and(|earlier| {
            earlier
                .iter()
                .any(|candidate| candidate.notice_id().as_str() == notice.notice_id().as_str())
        }) {
            return Err(MaintenanceRetirementError::DuplicateNoticeId);
        }
    }
    Ok(())
}

fn assess_validated_retirements<'notice, 'data>(
    notices: &'notice [RetirementNotice],
    mappings: &[ServiceRelationKind<'_>],
    graph: &CanonicalGraph<'data>,
    scopes: &[ScopeEvidence<'_, 'data>],
) -> Result<MaintenanceRetirementAssessment<'notice, 'data>, MaintenanceRetirementError> {
    let mut findings = Vec::new();
    findings
        .try_reserve_exact(notices.len())
        .map_err(|_| MaintenanceRetirementError::Allocation)?;
    let mut counts = MaintenanceRetirementCounts::default();
    for notice in notices {
        let impact = resolve_retirement_impact(notice, mappings, graph, scopes)?;
        record_status(&mut counts, impact.status)?;
        findings.push(MaintenanceRetirementFinding {
            notice_id: notice.notice_id().as_str(),
            effective: *notice.effective(),
            impact,
        });
    }
    Ok(MaintenanceRetirementAssessment { findings, counts })
}

fn increment_count(count: &mut usize) -> Result<(), MaintenanceRetirementError> {
    *count = count
        .checked_add(1)
        .ok_or(MaintenanceRetirementError::CountOverflow)?;
    Ok(())
}

fn record_status(
    counts: &mut MaintenanceRetirementCounts,
    status: RetirementImpactStatus,
) -> Result<(), MaintenanceRetirementError> {
    match status {
        RetirementImpactStatus::Impacted => increment_count(&mut counts.impacted),
        RetirementImpactStatus::NoImpactWithinVerifiedScope => {
            increment_count(&mut counts.no_impact_within_verified_scope)
        }
        RetirementImpactStatus::Incomplete => increment_count(&mut counts.incomplete),
        RetirementImpactStatus::Unresolved => increment_count(&mut counts.unresolved),
        RetirementImpactStatus::Ambiguous => increment_count(&mut counts.ambiguous),
        RetirementImpactStatus::Unmapped => increment_count(&mut counts.unmapped),
        RetirementImpactStatus::Unverified => increment_count(&mut counts.unverified),
    }
}

pub fn assess_maintenance_retirements<'notice, 'data>(
    notices: &'notice [RetirementNotice],
    mappings: &[ServiceRelationKind<'_>],
    graph: &CanonicalGraph<'data>,
    scopes: &[ScopeEvidence<'_, 'data>],
) -> Result<MaintenanceRetirementAssessment<'notice, 'data>, MaintenanceRetirementError> {
    validate_maintenance_inputs(notices, mappings)?;
    assess_validated_retirements(notices, mappings, graph, scopes)
}

pub fn build_maintenance_calendar_with_retirement_impacts<'notice, 'data>(
    changes: &'notice [ScheduledChange],
    lifecycle: &'notice [LifecycleSignal<'notice>],
    expiries: &'notice [CertificateExpiry],
    retirements: &'notice [RetirementNotice],
    mappings: &[ServiceRelationKind<'_>],
    graph: &CanonicalGraph<'data>,
    scopes: &[ScopeEvidence<'_, 'data>],
) -> Result<
    MaintenanceCalendarRetirementAssessment<'notice, 'data>,
    MaintenanceCalendarRetirementError,
> {
    validate_maintenance_inputs(retirements, mappings)?;
    let calendar = build_calendar_entries(changes, lifecycle, expiries, retirements)?;
    let retirement = assess_validated_retirements(retirements, mappings, graph, scopes)?;
    Ok(MaintenanceCalendarRetirementAssessment {
        calendar,
        retirements: retirement,
    })
}
