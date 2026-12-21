//! RDS reserved-DB and stopped-retained-capacity policy slice.
//! Pure evaluation only; reservation hygiene is never reported as billing savings.

pub mod consumer;
mod decision;
pub use decision::{
    CheckId, Classification, Evidence, Lifecycle, NotAssessedReason, POLICIES, Policy,
    ReservationScope, ResourceKind, UnpricedReason, classify,
};

/// A policy request bound to a single deployed RDS observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub check: CheckId,
    pub evidence: Evidence,
}

/// Proven observation window shared by RDS and reserved-DB source snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationWindow {
    pub lookback_hours: i128,
    pub observed_hours: i128,
}

/// Deployed RDS DB facts from DescribeDBInstances and their status history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeployedDb {
    pub subject: [u8; 32],
    pub scope: Option<ReservationScope>,
    pub lifecycle: Lifecycle,
    pub status_age_hours: Option<i128>,
    pub continuously_stopped: Option<bool>,
    pub retained_storage_gib: Option<i128>,
    pub deletion_protected: Option<bool>,
    pub backup_retention_blocks_deletion: Option<bool>,
}

/// Reservation-side quantities from DescribeReservedDBInstances and a proven
/// same-scope deployment match. Absence is unknown, not zero capacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReservedDbScope {
    pub scope: ReservationScope,
    pub reserved_units: Option<i128>,
    pub active_matching_units: Option<i128>,
    pub continuously_unmatched: Option<bool>,
}

/// Public consuming boundary binds source records to stable IDs and publishes
/// a fresh result for every request, preventing stale output after rejection.
pub fn assess_deployed(
    deployed: &[DeployedDb],
    reservations: &[ReservedDbScope],
    window: Option<ObservationWindow>,
) -> Assessment {
    let mut inputs = Vec::with_capacity(deployed.len().saturating_mul(2));
    for db in deployed {
        let (lookback_hours, observed_hours) = match window {
            Some(w) => (Some(w.lookback_hours), Some(w.observed_hours)),
            None => (None, None),
        };
        let (reservation, ambiguous_reservation_scope) = match db.scope {
            Some(scope) => {
                let mut exact_candidates = reservations.iter().filter(|r| r.scope == scope);
                let exact = exact_candidates.next();
                let exact_ambiguous = exact_candidates.next().is_some();
                if exact_ambiguous {
                    (None, true)
                } else if exact.is_some() {
                    (exact, false)
                } else {
                    // Concrete nonmatching scopes are ineligible, not ambiguous.
                    // Select by the complete record so input order cannot change the result.
                    let mismatch = reservations
                        .iter()
                        .filter(|r| {
                            r.scope.account == scope.account && r.scope.region == scope.region
                        })
                        .min_by_key(|r| {
                            (
                                r.scope.account,
                                r.scope.region,
                                r.scope.engine,
                                r.scope.db_class,
                                r.scope.multi_az,
                                r.reserved_units,
                                r.active_matching_units,
                                r.continuously_unmatched,
                            )
                        });
                    (mismatch, false)
                }
            }
            None => (None, false),
        };
        let base = Evidence {
            subject: db.subject,
            resource_kind: ResourceKind::RdsDbInstance,
            lifecycle: db.lifecycle,
            scope_complete: db.scope.is_some(),
            lookback_hours,
            observed_hours,
            status_age_hours: db.status_age_hours,
            continuously_stopped: db.continuously_stopped,
            continuously_unmatched: reservation.and_then(|r| r.continuously_unmatched),
            reservation_scope: reservation.map(|r| r.scope),
            deployed_scope: db.scope,
            reserved_units: reservation.and_then(|r| r.reserved_units),
            active_matching_units: reservation.and_then(|r| r.active_matching_units),
            retained_storage_gib: db.retained_storage_gib,
            deletion_protected: db.deletion_protected,
            backup_retention_blocks_deletion: db.backup_retention_blocks_deletion,
        };
        let unmatched = if db.scope.is_none() || ambiguous_reservation_scope {
            Evidence {
                continuously_unmatched: None,
                reservation_scope: None,
                reserved_units: None,
                active_matching_units: None,
                ..base
            }
        } else if reservation.is_some() {
            base
        } else {
            Evidence {
                continuously_unmatched: None,
                reservation_scope: None,
                reserved_units: None,
                active_matching_units: None,
                ..base
            }
        };
        inputs.push(Input {
            check: CheckId::UnmatchedReservedDb,
            evidence: unmatched,
        });
        let stopped = Evidence {
            continuously_unmatched: None,
            reservation_scope: None,
            deployed_scope: db.scope,
            reserved_units: None,
            active_matching_units: None,
            ..base
        };
        inputs.push(Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: stopped,
        });
    }
    let mut assessment = assess(&inputs);
    for (index, db) in deployed.iter().enumerate() {
        if deployed.iter().enumerate().any(|(other_index, other)| {
            other_index != index && other.subject == db.subject && other != db
        }) {
            for item in assessment
                .items
                .iter_mut()
                .filter(|item| item.subject == db.subject)
            {
                item.classification =
                    Classification::NotAssessed(NotAssessedReason::MissingObservation);
                item.cleanup_guidance = if item.check == CheckId::StoppedRetainedCapacity {
                    CleanupGuidance::Blocked
                } else {
                    CleanupGuidance::NotApplicable
                };
            }
        }
    }
    let mut published = Vec::with_capacity(assessment.items.len());
    for item in assessment.items {
        if item.classification != Classification::NotEligible {
            published.push(item);
        }
    }
    assessment.items = published;
    assessment
}

/// One subject/ID result. Results preserve explicit unknown and ineligible cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultItem {
    pub check: CheckId,
    pub subject: [u8; 32],
    pub evidence: Evidence,
    pub classification: Classification,
    /// Cleanup is actionable only for classifier-admitted stopped storage;
    /// ineligible results are not applicable and unknown results are blocked.
    pub cleanup_guidance: CleanupGuidance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupGuidance {
    Blocked,
    NotApplicable,
    ReviewOnly,
}

/// Complete immutable assessment result. This policy slice emits no monetary
/// amounts until a typed retained-storage quote is bound to the observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub items: Vec<ResultItem>,
}

fn cleanup_guidance(
    check: CheckId,
    evidence: Evidence,
    classification: Classification,
) -> CleanupGuidance {
    if check != CheckId::StoppedRetainedCapacity {
        return CleanupGuidance::NotApplicable;
    }
    match (
        classification,
        evidence.deletion_protected,
        evidence.backup_retention_blocks_deletion,
    ) {
        (
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound,
            },
            Some(false),
            Some(false),
        ) => CleanupGuidance::ReviewOnly,
        (Classification::NotEligible, _, _) => CleanupGuidance::NotApplicable,
        _ => CleanupGuidance::Blocked,
    }
}

/// Evaluate deterministic fixture/live evidence. Duplicate evidence for the
/// same subject and ID produces one item; conflicting duplicates fail closed as
/// unknown. Each call builds fresh outputs, so a rejected call cannot inherit a
/// prior successful publication.
pub fn assess(inputs: &[Input]) -> Assessment {
    let mut items: Vec<ResultItem> = Vec::new();
    let mut conflicts: Vec<bool> = Vec::new();
    for input in inputs {
        let classification = classify(input.check, input.evidence);
        let item = ResultItem {
            check: input.check,
            subject: input.evidence.subject,
            evidence: input.evidence,
            classification,
            cleanup_guidance: cleanup_guidance(input.check, input.evidence, classification),
        };
        if let Some((existing, conflict)) = items
            .iter_mut()
            .zip(conflicts.iter_mut())
            .find(|(existing, _)| existing.check == item.check && existing.subject == item.subject)
        {
            if existing.evidence != item.evidence
                || existing.classification != item.classification
                || existing.cleanup_guidance != item.cleanup_guidance
            {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::MissingObservation);
                existing.cleanup_guidance = if existing.check == CheckId::StoppedRetainedCapacity {
                    CleanupGuidance::Blocked
                } else {
                    CleanupGuidance::NotApplicable
                };
                *conflict = true;
            }
            if *conflict {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::MissingObservation);
            }
            continue;
        }
        items.push(item);
        conflicts.push(false);
    }
    Assessment { items }
}

#[cfg(test)]
mod tests {
    use super::decision::STOPPED_THRESHOLD_HOURS;
    use super::*;

    fn cleanup_evidence() -> Evidence {
        Evidence {
            subject: [9; 32],
            resource_kind: ResourceKind::RdsDbInstance,
            lifecycle: Lifecycle::Stopped,
            scope_complete: true,
            lookback_hours: Some(720),
            observed_hours: Some(720),
            status_age_hours: Some(720),
            continuously_stopped: Some(true),
            continuously_unmatched: None,
            reservation_scope: Some(ReservationScope {
                account: 7,
                region: 2,
                engine: 3,
                db_class: 4,
                multi_az: false,
            }),
            deployed_scope: Some(ReservationScope {
                account: 7,
                region: 2,
                engine: 3,
                db_class: 4,
                multi_az: false,
            }),
            reserved_units: Some(2),
            active_matching_units: Some(1),
            retained_storage_gib: Some(100),
            deletion_protected: Some(true),
            backup_retention_blocks_deletion: Some(true),
        }
    }

    fn scope() -> ReservationScope {
        ReservationScope {
            account: 7,
            region: 2,
            engine: 3,
            db_class: 4,
            multi_az: false,
        }
    }

    fn evidence(subject: u8, lifecycle: Lifecycle) -> Evidence {
        Evidence {
            subject: [subject; 32],
            resource_kind: ResourceKind::RdsDbInstance,
            lifecycle,
            scope_complete: true,
            lookback_hours: Some(720),
            observed_hours: Some(720),
            status_age_hours: Some(720),
            continuously_stopped: Some(true),
            continuously_unmatched: Some(true),
            reservation_scope: Some(scope()),
            deployed_scope: Some(scope()),
            reserved_units: Some(2),
            active_matching_units: Some(1),
            retained_storage_gib: Some(100),
            deletion_protected: Some(false),
            backup_retention_blocks_deletion: Some(false),
        }
    }

    fn item_at(assessment: &Assessment, index: usize) -> Result<&ResultItem, &'static str> {
        assessment.items.get(index).ok_or("expected result item")
    }

    fn stopped_item(assessment: &Assessment) -> Result<&ResultItem, &'static str> {
        assessment
            .items
            .iter()
            .find(|item| item.check == CheckId::StoppedRetainedCapacity)
            .ok_or("stopped result item missing")
    }

    #[test]
    fn boundary_keeps_ids_isolated_and_duplicate_subjects_once()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut before = evidence(3, Lifecycle::Stopped);
        before.status_age_hours = Some(23);
        let rejected = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: before,
        }]);
        assert_eq!(
            item_at(&rejected, 0)?.classification,
            Classification::NotEligible
        );
        let reserved = evidence(1, Lifecycle::Available);
        let stopped = evidence(2, Lifecycle::Stopped);
        let result = assess(&[
            Input {
                check: CheckId::UnmatchedReservedDb,
                evidence: reserved,
            },
            Input {
                check: CheckId::StoppedRetainedCapacity,
                evidence: stopped,
            },
            Input {
                check: CheckId::StoppedRetainedCapacity,
                evidence: stopped,
            },
        ]);
        assert_eq!(result.items.len(), 2);
        assert_eq!(
            item_at(&result, 0)?.check.as_str(),
            "wrds07.unmatched_reserved_db"
        );
        assert_eq!(
            item_at(&result, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        assert_eq!(
            item_at(&result, 1)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
        assert_eq!(
            item_at(&result, 1)?.cleanup_guidance,
            CleanupGuidance::ReviewOnly
        );
        assert_eq!(
            item_at(&result, 0)?.cleanup_guidance,
            CleanupGuidance::NotApplicable
        );

        let mut near = reserved;
        near.lookback_hours = Some(23);
        near.observed_hours = Some(23);
        let denied = assess(&[Input {
            check: CheckId::UnmatchedReservedDb,
            evidence: near,
        }]);
        assert_eq!(
            item_at(&denied, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
        let mut exact = reserved;
        exact.lookback_hours = Some(24);
        exact.observed_hours = Some(24);
        let accepted = assess(&[Input {
            check: CheckId::UnmatchedReservedDb,
            evidence: exact,
        }]);
        assert_eq!(
            item_at(&accepted, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        let mut wrong_scope = exact;
        wrong_scope.deployed_scope = Some(ReservationScope {
            account: 8,
            ..scope()
        });
        let scope_rejected = assess(&[Input {
            check: CheckId::UnmatchedReservedDb,
            evidence: wrong_scope,
        }]);
        assert_eq!(
            item_at(&scope_rejected, 0)?.classification,
            Classification::NotEligible
        );
        Ok(())
    }

    #[test]
    fn cleanup_uses_classifier_status_evidence_and_recovers()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut absent = evidence(7, Lifecycle::Stopped);
        absent.lookback_hours = Some(STOPPED_THRESHOLD_HOURS);
        absent.observed_hours = Some(STOPPED_THRESHOLD_HOURS);
        absent.status_age_hours = None;
        let absent_result = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: absent,
        }]);
        assert_eq!(
            item_at(&absent_result, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            item_at(&absent_result, 0)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );

        let mut invalid = absent;
        invalid.status_age_hours = Some(-1);
        let invalid_result = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: invalid,
        }]);
        assert_eq!(
            item_at(&invalid_result, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        );
        assert_eq!(
            item_at(&invalid_result, 0)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );

        let mut ineligible = invalid;
        ineligible.status_age_hours = Some(STOPPED_THRESHOLD_HOURS - 1);
        let ineligible_result = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: ineligible,
        }]);
        assert_eq!(
            item_at(&ineligible_result, 0)?.classification,
            Classification::NotEligible
        );
        assert_eq!(
            item_at(&ineligible_result, 0)?.cleanup_guidance,
            CleanupGuidance::NotApplicable
        );

        let mut recovered = ineligible;
        recovered.status_age_hours = Some(STOPPED_THRESHOLD_HOURS);
        let recovered_result = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: recovered,
        }]);
        assert_eq!(
            item_at(&recovered_result, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
        assert_eq!(
            item_at(&recovered_result, 0)?.cleanup_guidance,
            CleanupGuidance::ReviewOnly
        );
        Ok(())
    }

    #[test]
    fn deployed_boundary_binds_reservation_scope_and_replays_rejection_without_stale_success()
    -> Result<(), Box<dyn std::error::Error>> {
        let db = DeployedDb {
            subject: [5; 32],
            scope: Some(scope()),
            lifecycle: Lifecycle::Available,
            status_age_hours: Some(24),
            continuously_stopped: Some(false),
            retained_storage_gib: Some(100),
            deletion_protected: Some(false),
            backup_retention_blocks_deletion: Some(false),
        };
        let reservation = ReservedDbScope {
            scope: scope(),
            reserved_units: Some(2),
            active_matching_units: Some(1),
            continuously_unmatched: Some(true),
        };
        let window = Some(ObservationWindow {
            lookback_hours: 24,
            observed_hours: 24,
        });
        let unknown_scope = DeployedDb { scope: None, ..db };
        let unknown_scope_result = assess_deployed(&[unknown_scope], &[reservation], window);
        assert_eq!(
            item_at(&unknown_scope_result, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingScope)
        );
        let wrong_account = ReservedDbScope {
            scope: ReservationScope {
                account: 8,
                ..scope()
            },
            ..reservation
        };
        let missing_reservation = assess_deployed(&[db], &[wrong_account], window);
        assert_eq!(
            item_at(&missing_reservation, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let accepted = assess_deployed(&[db], &[reservation], window);
        assert_eq!(accepted.items.len(), 1);
        let no_cleanup_dependencies = DeployedDb {
            deletion_protected: None,
            backup_retention_blocks_deletion: None,
            ..db
        };
        let without_cleanup = assess_deployed(&[no_cleanup_dependencies], &[reservation], window);
        assert_eq!(without_cleanup.items.len(), 1);
        assert_eq!(
            item_at(&without_cleanup, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        assert_eq!(
            item_at(&without_cleanup, 0)?.cleanup_guidance,
            CleanupGuidance::NotApplicable
        );
        let stopped_without_dependencies = DeployedDb {
            lifecycle: Lifecycle::Stopped,
            continuously_stopped: Some(true),
            ..no_cleanup_dependencies
        };
        let stopped_unknown =
            assess_deployed(&[stopped_without_dependencies], &[reservation], window);
        assert_eq!(
            stopped_item(&stopped_unknown)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            stopped_item(&stopped_unknown)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        assert_eq!(item_at(&accepted, 0)?.check, CheckId::UnmatchedReservedDb);
        assert_eq!(item_at(&accepted, 0)?.subject, db.subject);
        assert_eq!(
            item_at(&accepted, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        let accepted_stopped = DeployedDb {
            lifecycle: Lifecycle::Stopped,
            continuously_stopped: Some(true),
            ..db
        };
        let stopped_result = assess_deployed(&[accepted_stopped], &[reservation], window);
        assert_eq!(stopped_result.items.len(), 1);
        assert_eq!(
            item_at(&stopped_result, 0)?.check,
            CheckId::StoppedRetainedCapacity
        );
        assert_eq!(
            item_at(&stopped_result, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
        assert_eq!(
            item_at(&stopped_result, 0)?.cleanup_guidance,
            CleanupGuidance::ReviewOnly
        );
        let stopped_missing_status = DeployedDb {
            status_age_hours: None,
            ..accepted_stopped
        };
        let missing_status_result =
            assess_deployed(&[stopped_missing_status], &[reservation], window);
        assert_eq!(
            stopped_item(&missing_status_result)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            stopped_item(&missing_status_result)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let stopped_invalid_status = DeployedDb {
            status_age_hours: Some(-1),
            ..accepted_stopped
        };
        let invalid_status_result =
            assess_deployed(&[stopped_invalid_status], &[reservation], window);
        assert_eq!(
            stopped_item(&invalid_status_result)?.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        );
        assert_eq!(
            stopped_item(&invalid_status_result)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let recovered_status = assess_deployed(&[accepted_stopped], &[reservation], window);
        assert_eq!(recovered_status.items, stopped_result.items);
        let stopped_missing_window = assess_deployed(&[accepted_stopped], &[reservation], None);
        assert_eq!(
            stopped_item(&stopped_missing_window)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            stopped_item(&stopped_missing_window)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let zero_window = Some(ObservationWindow {
            lookback_hours: 0,
            observed_hours: STOPPED_THRESHOLD_HOURS,
        });
        let stopped_zero_window = assess_deployed(&[accepted_stopped], &[reservation], zero_window);
        assert_eq!(
            stopped_item(&stopped_zero_window)?.classification,
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
        assert_eq!(
            stopped_item(&stopped_zero_window)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let insufficient_window = Some(ObservationWindow {
            lookback_hours: STOPPED_THRESHOLD_HOURS - 1,
            observed_hours: STOPPED_THRESHOLD_HOURS,
        });
        let stopped_insufficient_window =
            assess_deployed(&[accepted_stopped], &[reservation], insufficient_window);
        assert_eq!(
            stopped_item(&stopped_insufficient_window)?.classification,
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
        assert_eq!(
            stopped_item(&stopped_insufficient_window)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let negative_window = Some(ObservationWindow {
            lookback_hours: -1,
            observed_hours: STOPPED_THRESHOLD_HOURS,
        });
        let stopped_negative_window =
            assess_deployed(&[accepted_stopped], &[reservation], negative_window);
        assert_eq!(
            stopped_item(&stopped_negative_window)?.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        );
        assert_eq!(
            stopped_item(&stopped_negative_window)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let recovered_stopped = assess_deployed(&[accepted_stopped], &[reservation], window);
        assert_eq!(recovered_stopped.items, stopped_result.items);
        let stopped_unknown_scope = DeployedDb {
            scope: None,
            ..accepted_stopped
        };
        let stopped_unknown_scope_result =
            assess_deployed(&[stopped_unknown_scope], &[reservation], window);
        assert_eq!(
            stopped_item(&stopped_unknown_scope_result)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingScope)
        );
        assert_eq!(
            stopped_item(&stopped_unknown_scope_result)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let protected_stopped = DeployedDb {
            deletion_protected: Some(true),
            ..accepted_stopped
        };
        let protected_result = assess_deployed(&[protected_stopped], &[reservation], window);
        assert_eq!(
            item_at(&protected_result, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
        assert_eq!(
            item_at(&protected_result, 0)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );
        let retained_stopped = DeployedDb {
            backup_retention_blocks_deletion: Some(true),
            ..accepted_stopped
        };
        let retained_result = assess_deployed(&[retained_stopped], &[reservation], window);
        assert_eq!(
            item_at(&retained_result, 0)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );

        let wrong_engine = ReservedDbScope {
            scope: ReservationScope {
                engine: 9,
                ..scope()
            },
            ..reservation
        };
        let other_wrong_engine = ReservedDbScope {
            scope: ReservationScope {
                engine: 10,
                ..scope()
            },
            ..reservation
        };
        let mismatched = assess_deployed(&[db], &[wrong_engine], window);
        assert!(mismatched.items.is_empty());
        let mismatched_forward =
            assess_deployed(&[db], &[wrong_engine, other_wrong_engine], window);
        let mismatched_reverse =
            assess_deployed(&[db], &[other_wrong_engine, wrong_engine], window);
        assert!(mismatched_forward.items.is_empty());
        assert!(mismatched_reverse.items.is_empty());
        let recovered = assess_deployed(
            &[db],
            &[wrong_engine, other_wrong_engine, reservation],
            window,
        );
        assert_eq!(recovered.items, accepted.items);
        let ambiguous = assess_deployed(&[db], &[reservation, reservation], window);
        assert_eq!(
            item_at(&ambiguous, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let recovered_after_ambiguity = assess_deployed(&[db], &[reservation], window);
        assert_eq!(recovered_after_ambiguity.items, accepted.items);
        let duplicates = assess_deployed(&[db, db], &[reservation], window);
        assert_eq!(duplicates.items.len(), 1);
        assert_eq!(
            item_at(&duplicates, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        let mut conflicting_db = db;
        conflicting_db.retained_storage_gib = Some(200);
        let conflict = assess_deployed(&[db, conflicting_db], &[reservation], window);
        assert_eq!(conflict.items.len(), 2);
        assert!(conflict.items.iter().all(|item| item.classification
            == Classification::NotAssessed(NotAssessedReason::MissingObservation)));
        assert!(
            conflict
                .items
                .iter()
                .all(|item| item.cleanup_guidance == CleanupGuidance::Blocked
                    || item.cleanup_guidance == CleanupGuidance::NotApplicable)
        );
        let invalid_window = Some(ObservationWindow {
            lookback_hours: -1,
            observed_hours: 24,
        });
        let invalid_interval = assess_deployed(&[db], &[reservation], invalid_window);
        assert_eq!(
            item_at(&invalid_interval, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        );
        let rejected = assess_deployed(&[db], &[reservation], None);
        assert_eq!(
            item_at(&rejected, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let accepted_again = assess_deployed(&[db], &[reservation], window);
        assert_eq!(accepted_again.items, accepted.items);
        let matched_reservation = ReservedDbScope {
            continuously_unmatched: Some(false),
            ..reservation
        };
        let matched = assess_deployed(&[db], &[matched_reservation], window);
        assert!(matched.items.is_empty());
        assert_eq!(item_at(&rejected, 0)?.subject, db.subject);
        assert_eq!(
            item_at(&accepted, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        Ok(())
    }

    #[test]
    fn exact_threshold_is_eligible_but_missing_storage_is_not_assessed()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut exact = evidence(4, Lifecycle::Stopped);
        exact.status_age_hours = Some(24);
        exact.lookback_hours = Some(24);
        exact.observed_hours = Some(24);
        let accepted = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: exact,
        }]);
        assert_eq!(
            item_at(&accepted, 0)?.check.as_str(),
            "wrds07.stopped_retained_capacity"
        );
        assert_eq!(
            item_at(&accepted, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
        let mut missing = exact;
        missing.retained_storage_gib = None;
        let rejected = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: missing,
        }]);
        assert_eq!(
            item_at(&rejected, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity)
        );
        Ok(())
    }

    #[test]
    fn rejected_after_success_is_unknown_without_stale_publication()
    -> Result<(), Box<dyn std::error::Error>> {
        let accepted = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: evidence(1, Lifecycle::Stopped),
        }]);
        assert_eq!(
            item_at(&accepted, 0)?.classification,
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
        let mut missing = evidence(1, Lifecycle::Stopped);
        missing.lookback_hours = None;
        let rejected = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: missing,
        }]);
        assert_eq!(
            item_at(&rejected, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        Ok(())
    }

    #[test]
    fn current_report_batch_is_id_bound_unpriced_and_recovers_after_rejection()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer::tests::current_report_batch_is_id_bound_unpriced_and_recovers_after_rejection()
    }

    #[test]
    fn stale_or_conflicting_report_binding_is_rejected_without_partial_output()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer::tests::stale_or_conflicting_report_binding_is_rejected_without_partial_output()
    }

    #[test]
    fn conflicting_duplicates_and_active_counterexamples_fail_closed()
    -> Result<(), Box<dyn std::error::Error>> {
        let stopped = evidence(1, Lifecycle::Stopped);
        let mut changed = stopped;
        changed.retained_storage_gib = Some(200);
        let conflict = assess(&[
            Input {
                check: CheckId::StoppedRetainedCapacity,
                evidence: stopped,
            },
            Input {
                check: CheckId::StoppedRetainedCapacity,
                evidence: changed,
            },
        ]);
        assert_eq!(conflict.items.len(), 1);
        assert_eq!(
            item_at(&conflict, 0)?.classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            item_at(&conflict, 0)?.cleanup_guidance,
            CleanupGuidance::Blocked
        );

        let mut active = stopped;
        active.lifecycle = Lifecycle::Available;
        let rejected = assess(&[Input {
            check: CheckId::StoppedRetainedCapacity,
            evidence: active,
        }]);
        assert_eq!(
            item_at(&rejected, 0)?.classification,
            Classification::NotEligible
        );
        assert_eq!(
            item_at(&rejected, 0)?.cleanup_guidance,
            CleanupGuidance::NotApplicable
        );
        Ok(())
    }
}
