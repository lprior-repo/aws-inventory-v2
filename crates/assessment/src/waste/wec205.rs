//! EC2 capacity waste checks for unused Capacity Reservations and ASG floors.
//!
//! Classification consumes caller-provided inventory and historical observations;
//! it does not collect AWS data. Qualifying excess is unit evidence only because
//! this check has no authoritative quote input, and scope recovery never creates
//! pricing authority.
mod decision;

pub use decision::COMPLETE_30_DAY_COVERAGE;

/// Stable identifiers for the two independently evaluated EC2 waste checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyId {
    UnusedCapacityReservation,
    OverprovisionedAsgFloor,
}

impl PolicyId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnusedCapacityReservation => "ec2.unused_capacity_reservation",
            Self::OverprovisionedAsgFloor => "ec2.overprovisioned_asg_floor",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EligibleKind {
    CapacityReservation,
    AutoScalingGroup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
    ScheduledReserve,
    FailoverReserve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: PolicyId,
    pub eligible_kind: EligibleKind,
    pub aws_source: &'static str,
    pub evidenced_signal: &'static str,
    pub signal_units: &'static str,
    pub threshold_units: i128,
    pub required_lookback_days: i128,
    pub exclusions: &'static [Exclusion],
    pub remediation: &'static str,
}

const CLEANUP_EXCLUSIONS: &[Exclusion] = &[
    Exclusion::Protection,
    Exclusion::Retention,
    Exclusion::ScheduledReserve,
    Exclusion::FailoverReserve,
];

const UNUSED_RESERVATION_POLICY: Policy = Policy {
    id: PolicyId::UnusedCapacityReservation,
    eligible_kind: EligibleKind::CapacityReservation,
    aws_source: "ec2:DescribeCapacityReservations/DescribeInstances; complete 30-day reservation usage",
    evidenced_signal: "zero reserved-capacity usage on every day of the complete 30-day lookback",
    signal_units: "reserved instance capacity units",
    threshold_units: 1,
    required_lookback_days: decision::REQUIRED_LOOKBACK_DAYS,
    exclusions: CLEANUP_EXCLUSIONS,
    remediation: "release only the proven unused reservation capacity",
};

const OVERPROVISIONED_ASG_POLICY: Policy = Policy {
    id: PolicyId::OverprovisionedAsgFloor,
    eligible_kind: EligibleKind::AutoScalingGroup,
    aws_source: "autoscaling:DescribeAutoScalingGroups/DescribeScheduledActions; demand and health",
    evidenced_signal: "minimum size is at least 4 and scheduled demand is at most 2 on every scheduled day",
    signal_units: "instances above the evidenced scheduled-demand floor",
    threshold_units: 1,
    required_lookback_days: decision::REQUIRED_LOOKBACK_DAYS,
    exclusions: CLEANUP_EXCLUSIONS,
    remediation: "lower min-size only to the evidenced scheduled-demand floor, preserving health and failover reserves",
};

/// Authoritative metadata table, kept in stable policy-ID order.
pub const POLICIES: [Policy; 2] = [UNUSED_RESERVATION_POLICY, OVERPROVISIONED_ASG_POLICY];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    CapacityReservation,
    AutoScalingGroup,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    pub lookback_days: Option<i128>,
    pub covered_days: Option<u32>,
    pub dependency_scope_complete: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReservationSignal {
    pub reserved_units: Option<i128>,
    pub peak_used_units: Option<i128>,
    pub usage_coverage: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsgSignal {
    pub min_size: Option<i128>,
    pub peak_scheduled_demand: Option<i128>,
    pub schedule_coverage: Option<u32>,
    pub health_policy_complete: bool,
    pub failover_reserve: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SubjectId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub subject_id: SubjectId,
    pub kind: SubjectKind,
    pub observation: Option<Observation>,
    pub reservation: Option<ReservationSignal>,
    pub asg: Option<AsgSignal>,
    pub exclusion: Option<Exclusion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingObservation,
    ShortObservation,
    IncompleteDependencyScope,
    MissingSignal,
    MissingHealthPolicy,
    InvalidQuantity,
    ArithmeticOverflow,
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalEvidence {
    UnusedReservation {
        reserved_units: i128,
        peak_used_units: i128,
        lookback_days: i128,
    },
    OverprovisionedAsg {
        min_size: i128,
        peak_scheduled_demand: i128,
        lookback_days: i128,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    NoMatch,
    Unpriced {
        evidence: SignalEvidence,
        excess_units: i128,
        reason: UnpricedReason,
    },
    NotAssessed(NotAssessedReason),
    NotEligible,
    Excluded(Exclusion),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NoAuthoritativeQuote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub subject_id: SubjectId,
    pub id: PolicyId,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportState {
    Unpriced,
    NotAssessed,
    NoMatch,
    NotEligible,
    Excluded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportEvidence {
    pub subject_id: SubjectId,
    pub policy_id: PolicyId,
    pub state: ReportState,
    pub signal: Option<SignalEvidence>,
    pub excess_units: Option<i128>,
    pub unpriced_reason: Option<UnpricedReason>,
    pub not_assessed_reason: Option<NotAssessedReason>,
    pub exclusion: Option<Exclusion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentReport {
    rows: Vec<ReportEvidence>,
}

impl AssessmentReport {
    pub fn rows(&self) -> &[ReportEvidence] {
        &self.rows
    }
}

/// Total metadata lookup for the closed set of policy identifiers.
pub const fn policy(id: PolicyId) -> &'static Policy {
    match id {
        PolicyId::UnusedCapacityReservation => &UNUSED_RESERVATION_POLICY,
        PolicyId::OverprovisionedAsgFloor => &OVERPROVISIONED_ASG_POLICY,
    }
}

/// Classify one subject against one policy using the production decision core.
pub fn assess(id: PolicyId, evidence: Evidence) -> Assessment {
    let policy = policy(id);
    let (check, kind) = match id {
        PolicyId::UnusedCapacityReservation => (
            decision::Check::Reservation,
            match evidence.kind {
                SubjectKind::CapacityReservation => decision::Kind::Reservation,
                SubjectKind::AutoScalingGroup => decision::Kind::Asg,
                SubjectKind::Other => decision::Kind::Other,
            },
        ),
        PolicyId::OverprovisionedAsgFloor => (
            decision::Check::Asg,
            match evidence.kind {
                SubjectKind::CapacityReservation => decision::Kind::Reservation,
                SubjectKind::AutoScalingGroup => decision::Kind::Asg,
                SubjectKind::Other => decision::Kind::Other,
            },
        ),
    };
    let input = decision::Input {
        check,
        kind,
        lookback_days: evidence
            .observation
            .and_then(|observation| observation.lookback_days),
        covered_days: evidence
            .observation
            .and_then(|observation| observation.covered_days),
        usage_coverage: evidence
            .reservation
            .and_then(|signal| signal.usage_coverage),
        schedule_coverage: evidence.asg.and_then(|signal| signal.schedule_coverage),
        dependency_scope_complete: evidence
            .observation
            .is_some_and(|observation| observation.dependency_scope_complete),
        reserved_units: evidence
            .reservation
            .and_then(|signal| signal.reserved_units),
        peak_used_units: evidence
            .reservation
            .and_then(|signal| signal.peak_used_units),
        min_size: evidence.asg.and_then(|signal| signal.min_size),
        peak_scheduled_demand: evidence.asg.and_then(|signal| signal.peak_scheduled_demand),
        health_policy_complete: evidence
            .asg
            .is_some_and(|signal| signal.health_policy_complete),
        failover_reserve: evidence.asg.and_then(|signal| signal.failover_reserve),
        exclusion: match evidence.exclusion {
            Some(Exclusion::Protection) => Some(decision::Exclusion::Protection),
            Some(Exclusion::Retention) => Some(decision::Exclusion::Retention),
            Some(Exclusion::ScheduledReserve) => Some(decision::Exclusion::ScheduledReserve),
            Some(Exclusion::FailoverReserve) => Some(decision::Exclusion::FailoverReserve),
            None => None,
        },
        threshold_units: policy.threshold_units,
    };
    match decision::classify(input) {
        decision::Outcome::NoMatch => result(evidence.subject_id, id, Outcome::NoMatch),
        decision::Outcome::NotEligible => result(evidence.subject_id, id, Outcome::NotEligible),
        decision::Outcome::Excluded(exclusion) => result(
            evidence.subject_id,
            id,
            Outcome::Excluded(match exclusion {
                decision::Exclusion::Protection => Exclusion::Protection,
                decision::Exclusion::Retention => Exclusion::Retention,
                decision::Exclusion::ScheduledReserve => Exclusion::ScheduledReserve,
                decision::Exclusion::FailoverReserve => Exclusion::FailoverReserve,
            }),
        ),
        decision::Outcome::NotAssessed(reason) => result(
            evidence.subject_id,
            id,
            Outcome::NotAssessed(match reason {
                decision::Reason::MissingObservation => NotAssessedReason::MissingObservation,
                decision::Reason::ShortObservation => NotAssessedReason::ShortObservation,
                decision::Reason::IncompleteDependencyScope => {
                    NotAssessedReason::IncompleteDependencyScope
                }
                decision::Reason::MissingSignal => NotAssessedReason::MissingSignal,
                decision::Reason::MissingHealthPolicy => NotAssessedReason::MissingHealthPolicy,
                decision::Reason::InvalidQuantity => NotAssessedReason::InvalidQuantity,
                decision::Reason::ArithmeticOverflow => NotAssessedReason::ArithmeticOverflow,
            }),
        ),
        decision::Outcome::ReservationExcess {
            reserved_units,
            peak_used_units,
            lookback_days,
            excess_units,
        } => classify_unpriced(
            evidence.subject_id,
            id,
            SignalEvidence::UnusedReservation {
                reserved_units,
                peak_used_units,
                lookback_days,
            },
            excess_units,
        ),
        decision::Outcome::AsgExcess {
            min_size,
            peak_scheduled_demand,
            lookback_days,
            excess_units,
        } => classify_unpriced(
            evidence.subject_id,
            id,
            SignalEvidence::OverprovisionedAsg {
                min_size,
                peak_scheduled_demand,
                lookback_days,
            },
            excess_units,
        ),
    }
}

fn eligible(id: PolicyId, kind: SubjectKind) -> bool {
    matches!(
        (policy(id).eligible_kind, kind),
        (
            EligibleKind::CapacityReservation,
            SubjectKind::CapacityReservation
        ) | (
            EligibleKind::AutoScalingGroup,
            SubjectKind::AutoScalingGroup
        )
    )
}

/// Preserve qualifying unit evidence without inventing quote authority or savings.
/// No authoritative quote is available, so this projection cannot claim savings.
fn classify_unpriced(
    subject_id: SubjectId,
    id: PolicyId,
    signal_evidence: SignalEvidence,
    excess: i128,
) -> Assessment {
    result(
        subject_id,
        id,
        Outcome::Unpriced {
            evidence: signal_evidence,
            excess_units: excess,
            reason: UnpricedReason::NoAuthoritativeQuote,
        },
    )
}

/// Convenience adapter for callers that need only one policy result.
/// It evaluates only the requested ID and has no access to quote authority.
pub fn consume(id: PolicyId, evidence: Evidence) -> Assessment {
    assess(id, evidence)
}

/// Evaluate both registered policy IDs once, in metadata-table order.
/// Each result remains bound to its own policy ID and evidence.
pub fn assess_all(evidence: Evidence) -> [Assessment; 2] {
    [
        consume(PolicyId::UnusedCapacityReservation, evidence),
        consume(PolicyId::OverprovisionedAsgFloor, evidence),
    ]
}

/// Project deterministic per-subject assessments into report rows.
/// Only qualifying unit evidence is carried; no amount is emitted without a quote.
pub fn consume_report(rows: &[Evidence]) -> AssessmentReport {
    let assessments = consume_subjects(rows);
    let rows = assessments
        .into_iter()
        .map(project_report_evidence)
        .collect();
    AssessmentReport { rows }
}

fn project_report_evidence(assessment: Assessment) -> ReportEvidence {
    let (state, signal, excess_units, unpriced_reason, not_assessed_reason, exclusion) =
        match assessment.outcome {
            Outcome::Unpriced {
                evidence,
                excess_units,
                reason,
            } => (
                ReportState::Unpriced,
                Some(evidence),
                Some(excess_units),
                Some(reason),
                None,
                None,
            ),
            Outcome::NotAssessed(reason) => (
                ReportState::NotAssessed,
                None,
                None,
                None,
                Some(reason),
                None,
            ),
            Outcome::NoMatch => (ReportState::NoMatch, None, None, None, None, None),
            Outcome::NotEligible => (ReportState::NotEligible, None, None, None, None, None),
            Outcome::Excluded(reason) => {
                (ReportState::Excluded, None, None, None, None, Some(reason))
            }
        };
    ReportEvidence {
        subject_id: assessment.subject_id,
        policy_id: assessment.id,
        state,
        signal,
        excess_units,
        unpriced_reason,
        not_assessed_reason,
        exclusion,
    }
}

/// Evaluate each subject/policy pair once; duplicate rows collapse and conflicting
/// evidence is withheld for that subject and policy only, never across policies.
pub fn consume_subjects(rows: &[Evidence]) -> Vec<Assessment> {
    use std::collections::BTreeMap;

    let mut subjects = BTreeMap::<SubjectId, [Option<(Evidence, bool)>; POLICIES.len()]>::new();
    for &row in rows {
        let policies = subjects
            .entry(row.subject_id)
            .or_insert([None; POLICIES.len()]);
        for (policy, slot) in POLICIES.iter().zip(policies.iter_mut()) {
            if !eligible(policy.id, row.kind) {
                continue;
            }
            match *slot {
                Some((first, _)) if first != row => *slot = Some((first, true)),
                Some(_) => {}
                None => *slot = Some((row, false)),
            }
        }
    }

    let mut results = Vec::with_capacity(subjects.len().saturating_mul(POLICIES.len()));
    for (subject_id, policies) in subjects {
        for (policy, slot) in POLICIES.iter().zip(policies) {
            results.push(match slot {
                Some((evidence, false)) => consume(policy.id, evidence),
                Some((_, true)) => result(
                    subject_id,
                    policy.id,
                    Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence),
                ),
                None => result(subject_id, policy.id, Outcome::NotEligible),
            });
        }
    }
    results
}

const fn result(subject_id: SubjectId, id: PolicyId, outcome: Outcome) -> Assessment {
    Assessment {
        subject_id,
        id,
        outcome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reservation() -> Evidence {
        Evidence {
            subject_id: SubjectId(101),
            kind: SubjectKind::CapacityReservation,
            observation: Some(Observation {
                lookback_days: Some(30),
                covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                dependency_scope_complete: true,
            }),
            reservation: Some(ReservationSignal {
                reserved_units: Some(4),
                peak_used_units: Some(0),
                usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            }),
            asg: None,
            exclusion: None,
        }
    }
    #[test]
    fn reservation_scope_recovery_remains_unpriced_without_authoritative_quote() {
        let invalid = Evidence {
            observation: Some(Observation {
                lookback_days: Some(30),
                covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                dependency_scope_complete: false,
            }),
            ..reservation()
        };
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, invalid).outcome,
            Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
        );
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, reservation()).outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::UnusedReservation {
                    reserved_units: 4,
                    peak_used_units: 0,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
    }

    #[test]
    fn asg_scope_recovery_remains_unpriced_without_authoritative_quote() {
        let invalid = Evidence {
            observation: Some(Observation {
                lookback_days: Some(30),
                covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                dependency_scope_complete: false,
            }),
            ..asg()
        };
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, invalid).outcome,
            Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
        );
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, asg()).outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::OverprovisionedAsg {
                    min_size: 6,
                    peak_scheduled_demand: 2,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
    }

    fn asg() -> Evidence {
        Evidence {
            subject_id: SubjectId(202),
            kind: SubjectKind::AutoScalingGroup,
            observation: Some(Observation {
                lookback_days: Some(30),
                covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                dependency_scope_complete: true,
            }),
            reservation: None,
            asg: Some(AsgSignal {
                min_size: Some(6),
                peak_scheduled_demand: Some(2),
                schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                health_policy_complete: true,
                failover_reserve: Some(false),
            }),
            exclusion: None,
        }
    }

    #[test]
    fn stable_table_metadata_and_ids_are_distinct() {
        assert_eq!(POLICIES.len(), 2);
        assert_eq!(
            PolicyId::UnusedCapacityReservation.as_str(),
            "ec2.unused_capacity_reservation"
        );
        assert_eq!(
            PolicyId::OverprovisionedAsgFloor.as_str(),
            "ec2.overprovisioned_asg_floor"
        );

        let reservation = policy(PolicyId::UnusedCapacityReservation);
        assert_eq!(reservation.eligible_kind, EligibleKind::CapacityReservation);
        assert_eq!(
            reservation.aws_source,
            "ec2:DescribeCapacityReservations/DescribeInstances; complete 30-day reservation usage"
        );
        assert_eq!(reservation.signal_units, "reserved instance capacity units");
        assert_eq!(reservation.threshold_units, 1);
        assert_eq!(reservation.required_lookback_days, 30);
        assert_eq!(reservation.exclusions, CLEANUP_EXCLUSIONS);
        assert_eq!(
            reservation.remediation,
            "release only the proven unused reservation capacity"
        );

        let asg = policy(PolicyId::OverprovisionedAsgFloor);
        assert_ne!(reservation.evidenced_signal, asg.evidenced_signal);
        assert_eq!(asg.eligible_kind, EligibleKind::AutoScalingGroup);
        assert_eq!(
            asg.aws_source,
            "autoscaling:DescribeAutoScalingGroups/DescribeScheduledActions; demand and health"
        );
        assert_eq!(
            asg.signal_units,
            "instances above the evidenced scheduled-demand floor"
        );
        assert_eq!(asg.threshold_units, 1);
        assert_eq!(asg.required_lookback_days, 30);
        assert_eq!(asg.exclusions, CLEANUP_EXCLUSIONS);
        assert_eq!(
            asg.remediation,
            "lower min-size only to the evidenced scheduled-demand floor, preserving health and failover reserves"
        );
    }

    #[test]
    fn isolated_reservation_and_asg_examples_report_only_their_own_id() {
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, reservation()),
            Assessment {
                subject_id: SubjectId(101),
                id: PolicyId::UnusedCapacityReservation,
                outcome: Outcome::Unpriced {
                    evidence: SignalEvidence::UnusedReservation {
                        reserved_units: 4,
                        peak_used_units: 0,
                        lookback_days: 30
                    },
                    excess_units: 4,
                    reason: UnpricedReason::NoAuthoritativeQuote
                },
            }
        );
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, reservation()).outcome,
            Outcome::NotEligible
        );
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, asg()),
            Assessment {
                subject_id: SubjectId(202),
                id: PolicyId::OverprovisionedAsgFloor,
                outcome: Outcome::Unpriced {
                    evidence: SignalEvidence::OverprovisionedAsg {
                        min_size: 6,
                        peak_scheduled_demand: 2,
                        lookback_days: 30
                    },
                    excess_units: 4,
                    reason: UnpricedReason::NoAuthoritativeQuote
                },
            }
        );
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, asg()).outcome,
            Outcome::NotEligible
        );
    }

    #[test]
    fn valid_then_rejected_call_has_no_stale_component() {
        let valid = consume(PolicyId::UnusedCapacityReservation, reservation());
        let invalid = consume(
            PolicyId::UnusedCapacityReservation,
            Evidence {
                reservation: Some(ReservationSignal {
                    reserved_units: Some(4),
                    peak_used_units: None,
                    usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                }),
                ..reservation()
            },
        );
        assert_eq!(
            valid.outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::UnusedReservation {
                    reserved_units: 4,
                    peak_used_units: 0,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
        assert_eq!(
            invalid.outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn absent_authoritative_quote_keeps_evidenced_excess_unpriced() {
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, reservation()).outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::UnusedReservation {
                    reserved_units: 4,
                    peak_used_units: 0,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
    }

    #[test]
    fn all_policy_results_remain_bound_to_exact_ids() {
        let [reservation_result, asg_result] = assess_all(reservation());
        assert_eq!(reservation_result.subject_id, SubjectId(101));
        assert_eq!(reservation_result.id, PolicyId::UnusedCapacityReservation);
        assert_eq!(
            reservation_result.outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::UnusedReservation {
                    reserved_units: 4,
                    peak_used_units: 0,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
        assert_eq!(
            asg_result,
            Assessment {
                subject_id: SubjectId(101),
                id: PolicyId::OverprovisionedAsgFloor,
                outcome: Outcome::NotEligible
            }
        );
    }

    #[test]
    fn threshold_is_inclusive_and_active_counterexample_is_not_a_match() {
        let exact = Evidence {
            reservation: Some(ReservationSignal {
                reserved_units: Some(1),
                peak_used_units: Some(0),
                usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            }),
            ..reservation()
        };
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, exact).outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::UnusedReservation {
                    reserved_units: 1,
                    peak_used_units: 0,
                    lookback_days: 30
                },
                excess_units: 1,
                reason: UnpricedReason::NoAuthoritativeQuote
            }
        );
        let below = Evidence {
            reservation: Some(ReservationSignal {
                reserved_units: Some(1),
                peak_used_units: Some(1),
                usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            }),
            ..reservation()
        };
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, below).outcome,
            Outcome::NoMatch
        );
        let active = Evidence {
            reservation: Some(ReservationSignal {
                reserved_units: Some(4),
                peak_used_units: Some(1),
                usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            }),
            ..reservation()
        };
        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, active).outcome,
            Outcome::NoMatch
        );
        let floor = Evidence {
            asg: Some(AsgSignal {
                min_size: Some(3),
                peak_scheduled_demand: Some(2),
                schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                health_policy_complete: true,
                failover_reserve: Some(false),
            }),
            ..asg()
        };
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, floor).outcome,
            Outcome::NoMatch
        );
    }

    #[test]
    fn asg_threshold_either_side_and_duplicate_evidence_are_deterministic() {
        let exact = Evidence {
            asg: Some(AsgSignal {
                min_size: Some(4),
                peak_scheduled_demand: Some(2),
                schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                health_policy_complete: true,
                failover_reserve: Some(false),
            }),
            ..asg()
        };
        let one_below = Evidence {
            asg: Some(AsgSignal {
                min_size: Some(3),
                peak_scheduled_demand: Some(2),
                schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                health_policy_complete: true,
                failover_reserve: Some(false),
            }),
            ..asg()
        };
        let one_above = Evidence {
            asg: Some(AsgSignal {
                min_size: Some(5),
                peak_scheduled_demand: Some(2),
                schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                health_policy_complete: true,
                failover_reserve: Some(false),
            }),
            ..asg()
        };
        let first = consume(PolicyId::OverprovisionedAsgFloor, exact);
        let duplicate = consume(PolicyId::OverprovisionedAsgFloor, exact);
        assert_eq!(first, duplicate);
        assert_eq!(
            first.outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::OverprovisionedAsg {
                    min_size: 4,
                    peak_scheduled_demand: 2,
                    lookback_days: 30
                },
                excess_units: 2,
                reason: UnpricedReason::NoAuthoritativeQuote
            }
        );
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, one_below).outcome,
            Outcome::NoMatch
        );
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, one_above).outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::OverprovisionedAsg {
                    min_size: 5,
                    peak_scheduled_demand: 2,
                    lookback_days: 30
                },
                excess_units: 3,
                reason: UnpricedReason::NoAuthoritativeQuote
            }
        );

        let batch = consume_subjects(&[exact, exact]);
        assert_eq!(batch.len(), 2);
        let reservation_result = batch
            .iter()
            .find(|result| result.id == PolicyId::UnusedCapacityReservation)
            .map(|result| &result.outcome);
        assert_eq!(reservation_result, Some(&Outcome::NotEligible));
        let asg_result = batch
            .iter()
            .find(|result| result.id == PolicyId::OverprovisionedAsgFloor)
            .map(|result| &result.outcome);
        assert_eq!(
            asg_result,
            Some(&Outcome::Unpriced {
                evidence: SignalEvidence::OverprovisionedAsg {
                    min_size: 4,
                    peak_scheduled_demand: 2,
                    lookback_days: 30
                },
                excess_units: 2,
                reason: UnpricedReason::NoAuthoritativeQuote,
            })
        );
    }

    #[test]
    fn missing_interval_or_scope_never_becomes_savings_and_no_quote_stays_unpriced() {
        let unknown_cases = [
            (
                PolicyId::UnusedCapacityReservation,
                Evidence {
                    observation: None,
                    ..reservation()
                },
                NotAssessedReason::MissingObservation,
            ),
            (
                PolicyId::UnusedCapacityReservation,
                Evidence {
                    observation: Some(Observation {
                        lookback_days: None,
                        covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                        dependency_scope_complete: true,
                    }),
                    ..reservation()
                },
                NotAssessedReason::MissingObservation,
            ),
            (
                PolicyId::UnusedCapacityReservation,
                Evidence {
                    observation: Some(Observation {
                        lookback_days: Some(30),
                        covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                        dependency_scope_complete: false,
                    }),
                    ..reservation()
                },
                NotAssessedReason::IncompleteDependencyScope,
            ),
            (
                PolicyId::UnusedCapacityReservation,
                Evidence {
                    reservation: None,
                    ..reservation()
                },
                NotAssessedReason::MissingSignal,
            ),
            (
                PolicyId::OverprovisionedAsgFloor,
                Evidence {
                    observation: None,
                    ..asg()
                },
                NotAssessedReason::MissingObservation,
            ),
            (
                PolicyId::OverprovisionedAsgFloor,
                Evidence {
                    observation: Some(Observation {
                        lookback_days: None,
                        covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                        dependency_scope_complete: true,
                    }),
                    ..asg()
                },
                NotAssessedReason::MissingObservation,
            ),
            (
                PolicyId::OverprovisionedAsgFloor,
                Evidence {
                    observation: Some(Observation {
                        lookback_days: Some(30),
                        covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                        dependency_scope_complete: false,
                    }),
                    ..asg()
                },
                NotAssessedReason::IncompleteDependencyScope,
            ),
            (
                PolicyId::OverprovisionedAsgFloor,
                Evidence { asg: None, ..asg() },
                NotAssessedReason::MissingSignal,
            ),
        ];
        for (id, evidence, reason) in unknown_cases {
            assert_eq!(
                consume(id, evidence),
                Assessment {
                    subject_id: evidence.subject_id,
                    id,
                    outcome: Outcome::NotAssessed(reason),
                }
            );
        }

        assert_eq!(
            consume(PolicyId::UnusedCapacityReservation, reservation()).outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::UnusedReservation {
                    reserved_units: 4,
                    peak_used_units: 0,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, asg()).outcome,
            Outcome::Unpriced {
                evidence: SignalEvidence::OverprovisionedAsg {
                    min_size: 6,
                    peak_scheduled_demand: 2,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
    }

    #[test]
    fn asg_protection_policy_matches_only_the_declared_exclusions() {
        let protected = Evidence {
            exclusion: Some(Exclusion::Protection),
            ..asg()
        };
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, protected).outcome,
            Outcome::Excluded(Exclusion::Protection)
        );
        let retained = Evidence {
            exclusion: Some(Exclusion::Retention),
            ..asg()
        };
        assert_eq!(
            consume(PolicyId::OverprovisionedAsgFloor, retained).outcome,
            Outcome::Excluded(Exclusion::Retention)
        );
    }

    #[test]
    fn short_interval_and_protection_block_guidance() {
        let short_cases = [
            (
                PolicyId::UnusedCapacityReservation,
                Evidence {
                    observation: Some(Observation {
                        lookback_days: Some(13),
                        covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                        dependency_scope_complete: true,
                    }),
                    ..reservation()
                },
            ),
            (
                PolicyId::OverprovisionedAsgFloor,
                Evidence {
                    observation: Some(Observation {
                        lookback_days: Some(13),
                        covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                        dependency_scope_complete: true,
                    }),
                    ..asg()
                },
            ),
        ];
        for (id, evidence) in short_cases {
            assert_eq!(
                consume(id, evidence).outcome,
                Outcome::NotAssessed(NotAssessedReason::ShortObservation)
            );
        }

        let exclusion_cases = [
            (
                PolicyId::UnusedCapacityReservation,
                Evidence {
                    exclusion: Some(Exclusion::Protection),
                    ..reservation()
                },
                Exclusion::Protection,
            ),
            (
                PolicyId::UnusedCapacityReservation,
                Evidence {
                    exclusion: Some(Exclusion::Retention),
                    ..reservation()
                },
                Exclusion::Retention,
            ),
            (
                PolicyId::OverprovisionedAsgFloor,
                Evidence {
                    exclusion: Some(Exclusion::Protection),
                    ..asg()
                },
                Exclusion::Protection,
            ),
            (
                PolicyId::OverprovisionedAsgFloor,
                Evidence {
                    exclusion: Some(Exclusion::Retention),
                    ..asg()
                },
                Exclusion::Retention,
            ),
        ];
        for (id, evidence, exclusion) in exclusion_cases {
            assert_eq!(
                consume(id, evidence),
                Assessment {
                    subject_id: evidence.subject_id,
                    id,
                    outcome: Outcome::Excluded(exclusion),
                }
            );
        }
    }
}
