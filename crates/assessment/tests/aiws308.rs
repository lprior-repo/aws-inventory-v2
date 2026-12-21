use inventory_assessment::{
    prices::p01::{Currency, Money, PriceDate, PriceError, Rate, Unit},
    waste::ws308::{
        Assessment, CheckId, DeleteEvidence, DeleteObservation, MAX_DELETE_EVIDENCE,
        NotAssessedReason, StorageKind, assess_batch,
    },
};

fn currency() -> Currency {
    Currency::parse("USD").unwrap()
}
fn rate() -> Rate {
    Rate::new(
        Money::new(100, currency()),
        Unit::GBMonth,
        PriceDate::new(2026, 1, 1).unwrap(),
    )
}
fn evidence(kind: StorageKind, subject: &'static str, days: i64) -> DeleteEvidence<'static> {
    DeleteEvidence {
        subject,
        evidence_reference: "s3-delete-event-17",
        storage_kind: kind,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(10 + days),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    }
}

#[test]
fn public_boundary_isolated_costs_and_immediate_unknown_replacement() {
    let cases = [
        (CheckId::StandardIaEarlyDelete, StorageKind::StandardIa, 30),
        (CheckId::OneZoneIaEarlyDelete, StorageKind::OneZoneIa, 30),
        (
            CheckId::GlacierInstantRetrievalEarlyDelete,
            StorageKind::GlacierInstantRetrieval,
            90,
        ),
        (
            CheckId::GlacierFlexibleRetrievalEarlyDelete,
            StorageKind::GlacierFlexibleRetrieval,
            90,
        ),
        (
            CheckId::GlacierDeepArchiveEarlyDelete,
            StorageKind::GlacierDeepArchive,
            180,
        ),
    ];
    let rate_set = [Some(rate()); 5];
    for (index, (id, kind, threshold)) in cases.into_iter().enumerate() {
        let input = evidence(kind, "bucket-a/key/version-7", threshold - 1);
        let result = assess_batch(&[input], rate_set, currency()).unwrap();
        let [entry] = result.as_slice() else {
            panic!("one subject and matching check produce one item")
        };
        assert_eq!(entry.check_id, Some(id));
        let Assessment::Cost(cost) = entry.result else {
            panic!("resolved evidence and rate must produce cost")
        };
        assert_eq!(cost.subject, "bucket-a/key/version-7");
        assert_eq!(cost.evidence.evidence_reference, "s3-delete-event-17");
        assert_eq!(cost.assessment_period_day, 10 + threshold - 1);
        assert_eq!(cost.days_short, 1);
        assert_eq!(cost.quantity.unit(), Unit::GBMonth);
        assert_eq!(cost.amount.unit(), Unit::GBMonth);
        assert_eq!(cost.amount.amount().scaled_units(), 10);
        for other in cases
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, case)| case.0)
        {
            assert_eq!(
                inventory_assessment::waste::ws308::assess(other, input, Some(rate()), currency()),
                Assessment::NoMatch
            );
        }

        let mut rejected = input;
        rejected.stored_from_day = None;
        let unknown = assess_batch(&[rejected], rate_set, currency()).unwrap();
        assert_eq!(
            unknown[0].result,
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert!(!matches!(unknown[0].result, Assessment::Cost(_)));

        let mut incomplete_scope = input;
        incomplete_scope.dependency_scope_complete = false;
        let scope_unknown = assess_batch(&[incomplete_scope], rate_set, currency()).unwrap();
        assert_eq!(scope_unknown[0].check_id, Some(id));
        assert_eq!(
            scope_unknown[0].result,
            Assessment::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(!matches!(scope_unknown[0].result, Assessment::Cost(_)));

        let recovered = assess_batch(&[input], rate_set, currency()).unwrap();
        assert_eq!(recovered, result);
    }
}

#[test]
fn pricing_failure_and_observed_absence_do_not_retain_costs_for_any_policy() {
    let cases = [
        (CheckId::StandardIaEarlyDelete, StorageKind::StandardIa, 30),
        (CheckId::OneZoneIaEarlyDelete, StorageKind::OneZoneIa, 30),
        (
            CheckId::GlacierInstantRetrievalEarlyDelete,
            StorageKind::GlacierInstantRetrieval,
            90,
        ),
        (
            CheckId::GlacierFlexibleRetrievalEarlyDelete,
            StorageKind::GlacierFlexibleRetrieval,
            90,
        ),
        (
            CheckId::GlacierDeepArchiveEarlyDelete,
            StorageKind::GlacierDeepArchive,
            180,
        ),
    ];
    let rates = [Some(rate()); 5];
    for (id, kind, threshold) in cases {
        let accepted = evidence(kind, "bucket-a/key/version-7", threshold - 1);
        let valid = assess_batch(&[accepted], rates, currency()).unwrap();
        assert!(matches!(valid[0].result, Assessment::Cost(cost) if cost.check_id == id));

        let mut unpriceable = accepted;
        unpriceable.object_size_bytes = 6_291_456;
        let failed = assess_batch(&[unpriceable], rates, currency()).unwrap();
        assert_eq!(failed[0].check_id, Some(id));
        assert_eq!(
            failed[0].result,
            Assessment::NotAssessed(NotAssessedReason::Price(PriceError::InexactAmount))
        );
        assert!(!matches!(failed[0].result, Assessment::Cost(_)));

        let unpriced = assess_batch(&[accepted], [None; 5], currency()).unwrap();
        assert_eq!(
            unpriced.as_slice(),
            &[inventory_assessment::waste::ws308::BatchItem {
                check_id: Some(id),
                result: Assessment::NotAssessed(NotAssessedReason::MissingRate),
            }]
        );

        let mut absent = accepted;
        absent.delete_observation = DeleteObservation::NotObserved;
        let no_match = assess_batch(&[absent], rates, currency()).unwrap();
        assert_eq!(no_match[0].check_id, Some(id));
        assert_eq!(no_match[0].result, Assessment::NoMatch);

        assert_eq!(assess_batch(&[accepted], rates, currency()).unwrap(), valid);
    }
}

#[test]
fn boundary_duplicate_protection_and_bounded_batch_are_explicit() {
    let item = evidence(StorageKind::StandardIa, "bucket-a/key", 29);
    let duplicate = assess_batch(&[item, item], [Some(rate()); 5], currency()).unwrap();
    assert_eq!(duplicate.len(), 1);
    assert_eq!(
        duplicate[0].result,
        Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    let mut protected = item;
    protected.protected_or_retained = true;
    assert_eq!(
        assess_batch(&[protected], [Some(rate()); 5], currency()).unwrap()[0].result,
        Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
    );
    let at_threshold = evidence(StorageKind::StandardIa, "bucket-a/key-2", 30);
    assert_eq!(
        assess_batch(&[at_threshold], [Some(rate()); 5], currency()).unwrap()[0].result,
        Assessment::NoMatch
    );
    assert_eq!(
        assess_batch(
            &vec![item; MAX_DELETE_EVIDENCE + 1],
            [Some(rate()); 5],
            currency()
        ),
        Err(inventory_assessment::waste::ws308::BatchError::TooManyEvidence)
    );
}
