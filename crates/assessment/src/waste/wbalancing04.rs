mod decision;
#[cfg(test)]
mod tests;

pub use decision::{
    AwsSource, BlockedReason, CheckId, DECIMAL_SCALE, Decision, DependencyScope, EligibleKind,
    Environment, Evidence, Exclusions, Interval, Kind, NoMatchReason, POLICIES, Policy,
    PriceAmount, PriceUnit, PricedComponent, Protection, Provenance, Remediation, Retention,
    Signal, SignalKind, SignalUnit, UnknownReason, UnpricedReason, duration_matches, policy,
    signal, within_threshold,
};

pub(crate) use decision::{PriceQuote, decide_from_signal};

use crate::prices::p01::{Currency, Rate};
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
    pub interval: Option<decision::Interval>,

    pub requests_per_hour: Option<i128>,
    pub healthy_targets: Option<u64>,
    pub dependency_scope: Option<DependencyScope>,
    pub protection: Protection,
    pub retention: Retention,
    pub off_hours: Option<bool>,
    pub off_hours_total_requests_across_hourly_buckets_scaled_1e10: Option<i128>,
    pub active_counterexample: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceRequest {
    NotRequested,
    Rate(Rate),
    RateFor(Rate, Currency),
    Unavailable(UnpricedReason),
    Unknown(UnknownReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WasteItem {
    pub check: CheckId,
    pub id: &'static str,
    pub subject: String,
    pub evidence_id: String,
    pub provenance: Provenance,
    pub interval: decision::Interval,
    pub source: AwsSource,
    pub unit: SignalUnit,
    pub observed_requests_per_hour: i128,
    pub price_hours: Option<i128>,
    pub priced: Option<PricedComponent>,
    pub decision: Decision,
    pub remediation: Option<Remediation>,
}

impl WasteItem {
    pub const fn amount(&self) -> Option<PriceAmount> {
        match self.priced {
            Some(PricedComponent::Priced(amount)) => Some(amount),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub check: CheckId,
    pub decision: Decision,
    pub item: Option<WasteItem>,
}

impl Assessment {
    pub const fn is_match(&self) -> bool {
        matches!(self.decision, Decision::Match(_))
    }

    fn unknown(check: CheckId, reason: UnknownReason) -> Self {
        Self {
            check,
            decision: Decision::Unknown(reason),
            item: None,
        }
    }
}

pub fn assess(observation: &Observation, price: PriceRequest) -> Assessment {
    let evidence = core_evidence(observation);
    let signal_value = signal(observation.check, &evidence);

    let quote = if signal_value == Signal::Match {
        price_quote(observation, price)
    } else {
        PriceQuote::NotRequested
    };
    let mut decision_value = decide_from_signal(signal_value, evidence.interval, quote);
    let item = match decision_value {
        Decision::Match(_) | Decision::Blocked(_) => match bind_item(observation, decision_value) {
            Ok(item) => Some(item),
            Err(reason) => {
                decision_value = Decision::Unknown(reason);
                None
            }
        },
        Decision::NoMatch(_) | Decision::Unknown(_) => None,
    };
    Assessment {
        check: observation.check,
        decision: decision_value,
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
        requests_per_hour: observation.requests_per_hour,
        healthy_targets: observation.healthy_targets,
        dependency_scope: observation.dependency_scope,
        protection: observation.protection,
        retention: observation.retention,
        off_hours: observation.off_hours,
        off_hours_total_requests_across_hourly_buckets_scaled_1e10: observation
            .off_hours_total_requests_across_hourly_buckets_scaled_1e10,
        active_counterexample: observation.active_counterexample,
    }
}

fn price_quote(_observation: &Observation, request: PriceRequest) -> PriceQuote {
    match request {
        PriceRequest::NotRequested => PriceQuote::NotRequested,
        PriceRequest::Unknown(reason) => PriceQuote::Unknown(reason),
        PriceRequest::Unavailable(reason) => PriceQuote::Unpriced(reason),

        PriceRequest::Rate(_) | PriceRequest::RateFor(_, _) => decision::unverified_rate_quote(),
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
    let observed_requests_per_hour = observation
        .requests_per_hour
        .ok_or(UnknownReason::MissingRequests)?;
    let policy = policy(observation.check);
    let (priced, remediation) = match decision {
        Decision::Match(component) => (Some(component), Some(policy.remediation)),
        Decision::Blocked(_) => (None, None),
        _ => return Err(UnknownReason::ConflictingEvidence),
    };
    Ok(WasteItem {
        check: observation.check,
        id: observation.check.as_str(),
        subject,
        evidence_id,
        provenance,
        interval,
        source,
        unit: policy.unit,
        observed_requests_per_hour,

        price_hours: Some(i128::from(interval.buckets)),
        priced,
        decision,
        remediation,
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

    pub fn priced_totals(&self) -> Result<BTreeMap<[u8; 3], i128>, UnknownReason> {
        let mut totals = BTreeMap::new();
        for item in self.items() {
            let Some(amount) = item.amount() else {
                continue;
            };
            let total = totals.entry(amount.currency).or_insert(0_i128);
            *total = total
                .checked_add(amount.minor_units)
                .ok_or(UnknownReason::InvalidPrice)?;
        }
        Ok(totals)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackError {
    TooManyObservations,
    AllocationFailed,
}

#[derive(Clone)]
struct Group {
    first: Observation,
    identity_conflict: bool,
    shared_evidence_conflict: bool,
}

type SubjectKey = (CheckId, String);

pub fn assess_pack(observations: &[Observation], price: PriceRequest) -> Result<Pack, PackError> {
    if observations.len() > MAX_PACK_OBSERVATIONS {
        return Err(PackError::TooManyObservations);
    }
    let (groups, evidence_identities, exact_duplicates) = collect_groups(observations);
    let mut conflicted = groups;
    for identities in evidence_identities.values() {
        if identities.len() > 1 {
            for (check, subject) in identities {
                if let Some(group) = conflicted.get_mut(&(*check, subject.clone())) {
                    group.shared_evidence_conflict = true;
                }
            }
        }
    }
    let mut assessments = Vec::new();
    assessments
        .try_reserve_exact(observations.len())
        .map_err(|_| PackError::AllocationFailed)?;
    for ((check, _), group) in &conflicted {
        if group.identity_conflict {
            assessments.push(Assessment::unknown(
                *check,
                UnknownReason::ConflictingEvidence,
            ));
            continue;
        }
        let assessment = assess(&group.first, price);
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
            observation.requests_per_hour,
            observation.off_hours_total_requests_across_hourly_buckets_scaled_1e10,
            observation.active_counterexample,
        )
    });
    for observation in ungrouped {
        assessments.push(assess(observation, price));
    }
    Ok(Pack {
        assessments,
        exact_duplicates,
    })
}

fn collect_groups(
    observations: &[Observation],
) -> (
    BTreeMap<SubjectKey, Group>,
    BTreeMap<String, BTreeSet<SubjectKey>>,
    usize,
) {
    let mut groups: BTreeMap<SubjectKey, Group> = BTreeMap::new();
    let mut evidence_identities: BTreeMap<String, BTreeSet<SubjectKey>> = BTreeMap::new();
    let mut exact_duplicates = 0;
    for observation in observations {
        let Some(subject) = usable(observation.subject.as_ref()) else {
            continue;
        };
        let key = (observation.check, subject.to_owned());
        if let Some(group) = groups.get_mut(&key) {
            if group.first == *observation {
                exact_duplicates += 1;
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
    (groups, evidence_identities, exact_duplicates)
}

fn usable(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|value| !value.is_empty())
}
