mod decision;
#[cfg(not(inventory_verus))]
mod log;
#[cfg(test)]
mod tests;

#[cfg(not(inventory_verus))]
pub use log::{BalancingLog, LogError};

pub use decision::{
    AwsSource, BlockedReason, CheckId, Decision, DependencyScope, Environment, Evidence, Interval,
    Kind, NoMatchReason, POLICIES, Policy, Protection, Provenance, Retention, Signal,
    UnknownReason, decide, interval_matches, policy, schedule_qualifies, signal,
};

use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PACK_OBSERVATIONS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub check: CheckId,
    pub subject: Option<String>,
    pub evidence_id: Option<String>,
    pub provenance: Option<Provenance>,
    pub kind: Option<Kind>,
    pub environment: Option<Environment>,
    pub source: Option<AwsSource>,
    pub interval: Option<Interval>,
    pub registered_targets: Option<u64>,
    pub dns_service_references: Option<u64>,
    pub dependency_scope: Option<DependencyScope>,
    pub protection: Protection,
    pub retention: Retention,
    pub schedule_off_hours_per_day: Option<[u8; 30]>,
    pub health_check_only: bool,
    pub standby: bool,
    pub ha_dr_exception: bool,
    pub business_hours_exception: bool,
    pub active_counterexample: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    NoEconomicClaim(NoEconomicClaimReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    HygieneOnly,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WasteItem {
    pub check: CheckId,
    pub id: &'static str,
    pub subject: String,
    pub evidence_id: String,
    pub provenance: Provenance,
    pub interval: Interval,
    pub source: AwsSource,
    pub decision: Decision,
    pub remediation: Option<&'static str>,
    pub economic_effect: EconomicEffect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub check: CheckId,
    pub decision: Decision,
    pub item: Option<WasteItem>,
}

impl Assessment {
    #[must_use]
    pub const fn is_match(&self) -> bool {
        matches!(self.decision, Decision::Match)
    }

    fn unknown(check: CheckId, reason: UnknownReason) -> Self {
        Self {
            check,
            decision: Decision::Unknown(reason),
            item: None,
        }
    }
}

#[must_use]
pub fn assess(observation: &Observation) -> Assessment {
    let evidence = core_evidence(observation);
    let signal_value = decision::signal(observation.check, &evidence);
    let decision_value = decision::decide_from_signal(signal_value);
    let (inner_decision_value, item) = match decision_value {
        Decision::Match | Decision::Blocked(_) => match bind_item(observation, decision_value) {
            Ok(item) => (decision_value, Some(item)),
            Err(reason) => (Decision::Unknown(reason), None),
        },
        decision @ (Decision::NoMatch(_) | Decision::Unknown(_)) => (decision, None),
    };
    Assessment {
        check: observation.check,
        decision: inner_decision_value,
        item,
    }
}

fn core_evidence(observation: &Observation) -> Evidence {
    Evidence {
        subject_present: observation.subject.as_ref().is_some_and(|s| !s.is_empty()),
        evidence_id_present: observation
            .evidence_id
            .as_ref()
            .is_some_and(|s| !s.is_empty()),
        provenance: observation.provenance,
        kind: observation.kind.unwrap_or(Kind::Unknown),
        environment: observation.environment,
        source: observation.source,
        interval: observation.interval,
        registered_targets: observation.registered_targets,
        dns_service_references: observation.dns_service_references,
        dependency_scope: observation.dependency_scope,
        protection: observation.protection,
        retention: observation.retention,
        schedule_off_hours_per_day: observation.schedule_off_hours_per_day,
        health_check_only: observation.health_check_only,
        standby: observation.standby,
        ha_dr_exception: observation.ha_dr_exception,
        business_hours_exception: observation.business_hours_exception,
        active_counterexample: observation.active_counterexample,
    }
}

fn bind_item(observation: &Observation, decision: Decision) -> Result<WasteItem, UnknownReason> {
    let subject = observation
        .subject
        .clone()
        .filter(|s| !s.is_empty())
        .ok_or(UnknownReason::MissingSubject)?;
    let evidence_id = observation
        .evidence_id
        .clone()
        .filter(|s| !s.is_empty())
        .ok_or(UnknownReason::MissingEvidenceId)?;
    let provenance = observation
        .provenance
        .ok_or(UnknownReason::MissingProvenance)?;
    let interval = observation.interval.ok_or(UnknownReason::MissingInterval)?;
    let source = observation.source.ok_or(UnknownReason::MissingSource)?;
    let remediation = match decision {
        Decision::Match => Some(match observation.check {
            CheckId::OrphanedClassicLb => "confirm ownership and references before removal",
            CheckId::NonprodOffHoursLb => "confirm nonproduction schedule before stopping",
        }),
        Decision::Blocked(_) => None,
        Decision::NoMatch(_) | Decision::Unknown(_) => {
            return Err(UnknownReason::ConflictingEvidence);
        }
    };
    Ok(WasteItem {
        check: observation.check,
        id: observation.check.as_str(),
        subject,
        evidence_id,
        provenance,
        interval,
        source,
        decision,
        remediation,
        economic_effect: EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub assessments: Vec<Assessment>,
    pub exact_duplicates: usize,
}

impl Pack {
    pub fn items(&self) -> impl Iterator<Item = &WasteItem> {
        self.assessments
            .iter()
            .filter_map(|assessment| assessment.item.as_ref())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackError {
    TooManyObservations,
    AllocationFailed,
    CountOverflow,
}

#[derive(Clone)]
struct Group {
    first: Observation,
    identity_conflict: bool,
    shared_evidence_conflict: bool,
}

type SubjectKey = (CheckId, String);

struct GroupCollection {
    groups: BTreeMap<SubjectKey, Group>,
    evidence_identities: BTreeMap<String, BTreeSet<SubjectKey>>,
    exact_duplicates: usize,
}

pub fn assess_pack(observations: &[Observation]) -> Result<Pack, PackError> {
    if observations.len() > MAX_PACK_OBSERVATIONS {
        return Err(PackError::TooManyObservations);
    }
    let collected = collect_groups(observations)?;
    let mut conflicted = collected.groups;
    for identities in collected.evidence_identities.values() {
        if identities.len() > 1 {
            for (check, subject) in identities {
                if let Some(group) = conflicted.get_mut(&(*check, subject.clone())) {
                    group.shared_evidence_conflict = true;
                }
            }
        }
    }
    let mut assessments = crate::try_vec_exact(observations.len(), PackError::AllocationFailed)?;
    for ((check, _), group) in &conflicted {
        if group.identity_conflict {
            assessments.push(Assessment::unknown(
                *check,
                UnknownReason::ConflictingEvidence,
            ));
            continue;
        }
        let assessment = assess(&group.first);
        if group.shared_evidence_conflict
            && !matches!(
                assessment.decision,
                Decision::NoMatch(_) | Decision::Unknown(_)
            )
        {
            assessments.push(Assessment::unknown(
                *check,
                UnknownReason::ConflictingEvidence,
            ));
        } else {
            assessments.push(assessment);
        }
    }
    let mut ungrouped: Vec<&Observation> = observations
        .iter()
        .filter(|observation| usable(observation.subject.as_ref()).is_none())
        .collect();
    ungrouped.sort_by_key(|observation| {
        (
            observation.check,
            observation.evidence_id.clone(),
            observation.registered_targets,
            observation.dns_service_references,
            observation.schedule_off_hours_per_day,
        )
    });
    for observation in ungrouped {
        assessments.push(assess(observation));
    }
    Ok(Pack {
        assessments,
        exact_duplicates: collected.exact_duplicates,
    })
}

fn collect_groups(observations: &[Observation]) -> Result<GroupCollection, PackError> {
    let mut groups: BTreeMap<SubjectKey, Group> = BTreeMap::new();
    let mut evidence_identities: BTreeMap<String, BTreeSet<SubjectKey>> = BTreeMap::new();
    let mut exact_duplicates = 0usize;
    for observation in observations {
        let Some(subject) = usable(observation.subject.as_ref()) else {
            continue;
        };
        let key = (observation.check, subject.to_owned());
        if let Some(group) = groups.get_mut(&key) {
            if group.first == *observation {
                exact_duplicates = exact_duplicates
                    .checked_add(1)
                    .ok_or(PackError::CountOverflow)?;
            } else {
                group.identity_conflict = true;
            }
        } else {
            groups.insert(
                key,
                Group {
                    first: observation.clone(),
                    identity_conflict: false,
                    shared_evidence_conflict: false,
                },
            );
        }
        if let Some(evidence_id) = usable(observation.evidence_id.as_ref()) {
            evidence_identities
                .entry(evidence_id.to_owned())
                .or_default()
                .insert((observation.check, subject.to_owned()));
        }
    }
    Ok(GroupCollection {
        groups,
        evidence_identities,
        exact_duplicates,
    })
}

fn usable(value: Option<&String>) -> Option<&str> {
    value
        .map(String::as_str)
        .filter(|item_value| !item_value.is_empty())
}
