use super::core::CheckId;
use crate::evidence::fact::{Finding, FindingLog, ObservationKey};
use crate::evidence::view::{AssessmentView, FindingView};
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum IdentityError {
    #[error("observation identity has no exact finding")]
    FindingNotFound,
    #[error("observation identity has ambiguous view or log findings")]
    AmbiguousFinding,
    #[error("observation identity period does not match the current finding")]
    PeriodMismatch,
    #[error("observation identity subject does not match the original finding")]
    SubjectMismatch,
    #[error("assessment view finding does not exactly match the finding log")]
    LogMismatch,
    #[error("current finding evidence or provenance replaced the original observation")]
    EvidenceMismatch,
    #[error("finding resource does not match the original networking evidence resource")]
    ResourceMismatch,
    #[error("finding rule does not match the observed check")]
    CheckMismatch,
}

pub(super) struct CurrentFinding<'a> {
    finding: FindingView<'a>,
}

impl<'a> CurrentFinding<'a> {
    pub(super) fn into_finding(self) -> FindingView<'a> {
        self.finding
    }
}

/// Resolve one current view finding and one exact log entry for the original
/// observation identity. Multiple current identities or exact log entries are
/// ambiguous; another period is not a substitute for the original observation.
pub(super) fn current_finding<'a>(
    view: &AssessmentView<'a>,
    log: &FindingLog,
    key: ObservationKey,
) -> Result<CurrentFinding<'a>, IdentityError> {
    let identity = key.stable_id();
    let mut view_matches = view
        .findings()
        .filter(|finding| finding.finding().observation_key().stable_id() == identity);
    let finding = view_matches.next().ok_or(IdentityError::FindingNotFound)?;
    if view_matches.next().is_some() {
        return Err(IdentityError::AmbiguousFinding);
    }
    if finding.finding().observation_key() != key {
        return Err(IdentityError::PeriodMismatch);
    }

    let mut log_matches = log
        .entries()
        .iter()
        .filter(|entry| entry.observation_key() == key);
    let logged = match log_matches.next() {
        Some(logged) => logged,
        None => {
            return if log
                .entries()
                .iter()
                .any(|entry| entry.observation_key().stable_id() == identity)
            {
                Err(IdentityError::PeriodMismatch)
            } else {
                Err(IdentityError::FindingNotFound)
            };
        }
    };
    if log_matches.next().is_some() {
        return Err(IdentityError::AmbiguousFinding);
    }
    if finding.finding() != logged {
        return Err(IdentityError::LogMismatch);
    }
    Ok(CurrentFinding { finding })
}

/// Require the current view/log finding to be the original observation itself,
/// including its period, selected evidence reference and complete provenance.
pub(super) fn require_original(
    current: &CurrentFinding<'_>,
    original: &Finding,
    resource: &ResourceKey,
    id: CheckId,
) -> Result<(), IdentityError> {
    let finding = current.finding.finding();
    if finding.rule_id() != id.as_str().as_bytes() {
        return Err(IdentityError::CheckMismatch);
    }
    if current.finding.resource() != resource {
        return Err(IdentityError::ResourceMismatch);
    }
    if finding.observation_key().stable_id() != original.observation_key().stable_id() {
        return Err(IdentityError::SubjectMismatch);
    }
    if finding.period() != original.period() {
        return Err(IdentityError::PeriodMismatch);
    }
    if finding.selected_provenance().evidence_reference()
        != original.selected_provenance().evidence_reference()
        || finding != original
    {
        return Err(IdentityError::EvidenceMismatch);
    }
    Ok(())
}
