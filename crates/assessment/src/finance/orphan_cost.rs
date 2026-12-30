pub mod decision;

pub use decision::{
    Classification, EvidenceScope, OrphanCostError, OrphanRow, RowAssessment, SnapshotCompletion,
    SnapshotEvidence, SnapshotOutcome, assess, classify, complete_for, deleted_cost,
};

#[cfg(test)]
mod witness {
    use super::{EvidenceScope, OrphanRow, SnapshotCompletion, SnapshotEvidence, SnapshotOutcome};

    pub(super) const WITNESS_SCOPE: EvidenceScope<'static> = EvidenceScope {
        account: "210987654321",
        region: "us-east-1",
        service: "AmazonEC2",
    };

    pub(super) const WITNESS_ROWS: [OrphanRow<'static>; 3] = [
        OrphanRow {
            resource_id: "i-123",
            scope: WITNESS_SCOPE,
            amount_scaled: 300,
        },
        OrphanRow {
            resource_id: "i-456",
            scope: WITNESS_SCOPE,
            amount_scaled: 200,
        },
        OrphanRow {
            resource_id: "i-789",
            scope: WITNESS_SCOPE,
            amount_scaled: 100,
        },
    ];

    pub(super) const HISTORICAL_IDS: &[&str] = &["i-123"];

    pub(super) const COMPLETE_EVIDENCE: SnapshotEvidence<'static> = SnapshotEvidence {
        completion: SnapshotCompletion::Complete,
        outcome: SnapshotOutcome::Complete,
        scope: WITNESS_SCOPE,
        members: &["i-789"],
    };

    pub(super) const FAILED_EVIDENCE: SnapshotEvidence<'static> = SnapshotEvidence {
        completion: SnapshotCompletion::Complete,
        outcome: SnapshotOutcome::Failed,
        scope: WITNESS_SCOPE,
        members: &[],
    };

    pub(super) const UNSERVED_EVIDENCE: SnapshotEvidence<'static> = SnapshotEvidence {
        completion: SnapshotCompletion::Complete,
        outcome: SnapshotOutcome::Unobserved,
        scope: WITNESS_SCOPE,
        members: &[],
    };
}

#[cfg(test)]
mod tests {
    use super::decision::{
        Classification, EvidenceScope, OrphanCostError, OrphanRow, SnapshotCompletion,
        SnapshotEvidence, SnapshotOutcome, assess, classify, complete_for, deleted_cost,
    };
    use super::witness::{
        COMPLETE_EVIDENCE, FAILED_EVIDENCE, HISTORICAL_IDS, UNSERVED_EVIDENCE, WITNESS_ROWS,
        WITNESS_SCOPE,
    };

    fn row(resource_id: &'static str, amount: u64) -> OrphanRow<'static> {
        OrphanRow {
            resource_id,
            scope: WITNESS_SCOPE,
            amount_scaled: amount,
        }
    }

    #[test]
    fn happy_complete_snapshot_classifies_deleted_and_sums_cost() {
        assert_eq!(
            classify(row("i-123", 300), HISTORICAL_IDS, COMPLETE_EVIDENCE),
            Classification::Deleted
        );
        assert_eq!(
            deleted_cost(
                &WITNESS_ROWS,
                WITNESS_SCOPE,
                HISTORICAL_IDS,
                COMPLETE_EVIDENCE
            ),
            Ok(Some(300))
        );
        let assessments = assess(
            &WITNESS_ROWS,
            WITNESS_SCOPE,
            HISTORICAL_IDS,
            COMPLETE_EVIDENCE,
        )
        .unwrap_or_default();
        assert_eq!(
            assessments.first().map(|a| a.classification),
            Some(Classification::Deleted)
        );
        assert_eq!(
            assessments.get(1).map(|a| a.classification),
            Some(Classification::NeverSeen)
        );
        assert_eq!(
            assessments.get(2).map(|a| a.classification),
            Some(Classification::Present)
        );
        assert_eq!(
            assessments.first().and_then(|a| a.deleted_cost_scaled),
            Some(300)
        );
    }

    #[test]
    fn failure_snapshot_is_unknown_not_deleted() -> Result<(), OrphanCostError> {
        assert_eq!(
            classify(row("i-123", 300), HISTORICAL_IDS, FAILED_EVIDENCE),
            Classification::Unknown
        );
        assert_eq!(
            deleted_cost(
                &WITNESS_ROWS,
                WITNESS_SCOPE,
                HISTORICAL_IDS,
                FAILED_EVIDENCE
            ),
            Ok(None)
        );
        let assessments = assess(
            &WITNESS_ROWS,
            WITNESS_SCOPE,
            HISTORICAL_IDS,
            FAILED_EVIDENCE,
        )?;
        assert_eq!(assessments.len(), WITNESS_ROWS.len());
        assert!(
            assessments
                .iter()
                .all(|a| a.classification == Classification::Unknown)
        );
        assert!(assessments.iter().all(|a| a.deleted_cost_scaled.is_none()));
        Ok(())
    }

    #[test]
    fn unobserved_snapshot_is_unknown() {
        assert_eq!(
            classify(row("i-123", 300), HISTORICAL_IDS, UNSERVED_EVIDENCE),
            Classification::Unknown
        );
        assert_eq!(
            deleted_cost(
                &WITNESS_ROWS,
                WITNESS_SCOPE,
                HISTORICAL_IDS,
                UNSERVED_EVIDENCE
            ),
            Ok(None)
        );
    }

    #[test]
    fn member_present_is_present_not_deleted() {
        assert_eq!(
            classify(row("i-789", 100), HISTORICAL_IDS, COMPLETE_EVIDENCE),
            Classification::Present
        );
    }

    #[test]
    fn non_historical_non_member_is_never_seen() {
        assert_eq!(
            classify(row("i-456", 200), HISTORICAL_IDS, COMPLETE_EVIDENCE),
            Classification::NeverSeen
        );
    }

    #[test]
    fn scope_mismatch_is_unknown() {
        let wrong_region = SnapshotEvidence {
            completion: SnapshotCompletion::Complete,
            outcome: SnapshotOutcome::Complete,
            scope: EvidenceScope {
                account: "210987654321",
                region: "us-west-2",
                service: "AmazonEC2",
            },
            members: &["i-789"],
        };
        assert!(!complete_for(WITNESS_SCOPE, wrong_region));
        assert_eq!(
            classify(row("i-123", 300), HISTORICAL_IDS, wrong_region),
            Classification::Unknown
        );
        assert_eq!(
            deleted_cost(&WITNESS_ROWS, WITNESS_SCOPE, HISTORICAL_IDS, wrong_region),
            Ok(None)
        );
    }

    #[test]
    fn incomplete_completion_is_unknown() {
        let incomplete = SnapshotEvidence {
            completion: SnapshotCompletion::Incomplete,
            outcome: SnapshotOutcome::Complete,
            scope: WITNESS_SCOPE,
            members: &["i-789"],
        };
        assert!(!complete_for(WITNESS_SCOPE, incomplete));
        assert_eq!(
            classify(row("i-123", 300), HISTORICAL_IDS, incomplete),
            Classification::Unknown
        );
    }

    #[test]
    fn multiple_deleted_rows_sum() {
        let rows = [row("i-123", 300), row("i-100", 150)];
        let historical = &["i-123", "i-100"];
        assert_eq!(
            deleted_cost(&rows, WITNESS_SCOPE, historical, COMPLETE_EVIDENCE),
            Ok(Some(450))
        );
    }

    #[test]
    fn no_deleted_rows_is_zero_not_unknown() {
        let rows = [row("i-789", 100)];
        assert_eq!(
            deleted_cost(&rows, WITNESS_SCOPE, HISTORICAL_IDS, COMPLETE_EVIDENCE),
            Ok(Some(0))
        );
    }

    #[test]
    fn cost_overflow_is_reported_not_panicked() {
        let rows = [row("i-123", u64::MAX), row("i-100", u64::MAX)];
        let historical = &["i-123", "i-100"];
        assert_eq!(
            deleted_cost(&rows, WITNESS_SCOPE, historical, COMPLETE_EVIDENCE),
            Ok(None)
        );
    }
    #[test]
    fn unverified_deleted_scope_is_all_unknown_even_when_row_scope_is_complete() {
        let other_scope = EvidenceScope {
            account: "210987654321",
            region: "eu-west-1",
            service: "AmazonEC2",
        };
        let assessments = assess(
            &WITNESS_ROWS,
            other_scope,
            HISTORICAL_IDS,
            COMPLETE_EVIDENCE,
        )
        .unwrap_or_default();
        assert_eq!(assessments.len(), WITNESS_ROWS.len());
        assert!(
            assessments
                .iter()
                .all(|a| a.classification == Classification::Unknown)
        );
        assert!(assessments.iter().all(|a| a.deleted_cost_scaled.is_none()));
    }

    #[test]
    fn unknown_row_never_carries_a_cost_in_a_verified_snapshot() {
        let off_scope_row = OrphanRow {
            resource_id: "i-123",
            scope: EvidenceScope {
                account: "210987654321",
                region: "us-west-2",
                service: "AmazonEC2",
            },
            amount_scaled: 50,
        };
        let rows = [row("i-123", 300), off_scope_row];
        let assessments =
            assess(&rows, WITNESS_SCOPE, HISTORICAL_IDS, COMPLETE_EVIDENCE).unwrap_or_default();
        assert_eq!(
            assessments
                .first()
                .map(|a| (a.classification, a.deleted_cost_scaled)),
            Some((Classification::Deleted, Some(300)))
        );
        assert_eq!(
            assessments
                .get(1)
                .map(|a| (a.classification, a.deleted_cost_scaled)),
            Some((Classification::Unknown, None))
        );
    }

    #[test]
    fn assess_agrees_with_classify_and_deleted_cost() {
        let rows = [
            row("i-123", 300),
            row("i-456", 200),
            row("i-789", 100),
            row("i-100", 7),
        ];
        let historical = &["i-123", "i-100"];
        for ev in [COMPLETE_EVIDENCE, FAILED_EVIDENCE, UNSERVED_EVIDENCE] {
            let assessments = assess(&rows, WITNESS_SCOPE, historical, ev).unwrap_or_default();
            assert_eq!(assessments.len(), rows.len());
            let cost = deleted_cost(&rows, WITNESS_SCOPE, historical, ev);
            for (r, a) in rows.iter().zip(&assessments) {
                assert_eq!(a.classification, classify(*r, historical, ev));
                let expected_cost = if a.classification == Classification::Unknown {
                    None
                } else {
                    cost.unwrap_or(None)
                };
                assert_eq!(a.deleted_cost_scaled, expected_cost);
            }
        }
    }

    #[test]
    fn duplicate_ids_do_not_double_count() {
        let historical = &["i-123", "i-123"];
        let ev = SnapshotEvidence {
            members: &["i-789", "i-789"],
            ..COMPLETE_EVIDENCE
        };
        assert_eq!(
            deleted_cost(&WITNESS_ROWS, WITNESS_SCOPE, historical, ev),
            Ok(Some(300))
        );
    }

    #[test]
    fn assess_preserves_exact_max_and_withholds_overflowing_total() -> Result<(), super::OrphanCostError> {
        let historical = &["i-123", "i-100", "i-101"];
        for (first, second, expected) in [
            (u64::MAX - 1, 1, Some(u64::MAX)),
            (u64::MAX, 1, None),
            (1, u64::MAX, None),
        ] {
            let rows = [
                row("i-123", first),
                row("i-100", second),
                row("i-101", 0),
                row("i-789", 100),
                row("i-456", 200),
            ];
            let assessments = assess(&rows, WITNESS_SCOPE, historical, COMPLETE_EVIDENCE)?;
            assert_eq!(assessments.len(), rows.len());
            assert_eq!(
                deleted_cost(&rows, WITNESS_SCOPE, historical, COMPLETE_EVIDENCE)?,
                expected
            );
            for (assessment, classification) in assessments.iter().zip([
                Classification::Deleted,
                Classification::Deleted,
                Classification::Deleted,
                Classification::Present,
                Classification::NeverSeen,
            ]) {
                assert_eq!(assessment.classification, classification);
                assert_eq!(assessment.deleted_cost_scaled, expected);
            }
        }
        Ok(())
    }
}
