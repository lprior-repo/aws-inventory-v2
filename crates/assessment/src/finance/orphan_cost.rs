pub mod decision;

pub use decision::{
    Classification, EvidenceScope, OrphanRow, RowAssessment, SnapshotCompletion, SnapshotEvidence,
    SnapshotOutcome, assess, classify, complete_for, deleted_cost,
};

#[cfg(test)]
mod witness {
    use super::{EvidenceScope, OrphanRow, SnapshotCompletion, SnapshotEvidence, SnapshotOutcome};

    /// Scope shared by the aib06 witness rows, mirrors `AssessmentAib06` DeletedRow scope.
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
        Classification, EvidenceScope, OrphanRow, SnapshotCompletion, SnapshotEvidence,
        SnapshotOutcome, assess, classify, complete_for, deleted_cost,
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
        // i-123 is historical and absent from members => deleted; cost 300.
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
            Some(300)
        );
        let assessments = assess(
            &WITNESS_ROWS,
            WITNESS_SCOPE,
            HISTORICAL_IDS,
            COMPLETE_EVIDENCE,
        );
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
    fn failure_snapshot_is_unknown_not_deleted() {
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
            None
        );
        let assessments = assess(
            &WITNESS_ROWS,
            WITNESS_SCOPE,
            HISTORICAL_IDS,
            FAILED_EVIDENCE,
        );
        assert!(
            assessments
                .iter()
                .all(|a| a.classification == Classification::Unknown)
        );
        assert!(assessments.iter().all(|a| a.deleted_cost_scaled.is_none()));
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
            None
        );
    }

    #[test]
    fn member_present_is_present_not_deleted() {
        // i-789 is in members => present even though not historical.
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
            None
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
            Some(450)
        );
    }

    #[test]
    fn no_deleted_rows_is_zero_not_unknown() {
        let rows = [row("i-789", 100)];
        assert_eq!(
            deleted_cost(&rows, WITNESS_SCOPE, HISTORICAL_IDS, COMPLETE_EVIDENCE),
            Some(0)
        );
    }

    #[test]
    fn cost_overflow_is_reported_not_panicked() {
        let rows = [row("i-123", u64::MAX), row("i-100", u64::MAX)];
        let historical = &["i-123", "i-100"];
        // checked_add overflows => None, never a panic.
        assert_eq!(
            deleted_cost(&rows, WITNESS_SCOPE, historical, COMPLETE_EVIDENCE),
            None
        );
    }
}
