use inventory_assessment::{
    prices::{
        p01::{Currency, PriceError, Unit},
        p02::{PriceIndex, ingest_offer_file},
    },
    waste::ws308::{
        Assessment, CheckId, DeleteEvidence, DeleteObservation, MAX_DELETE_EVIDENCE,
        NotAssessedReason, StorageKind, assess_batch, assess_report, resolve_storage_rate,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

fn index() -> PriceIndex {
    let classes = [
        ("STANDARD", "AmazonS3", "Infrequent Access"),
        ("ONEZONE", "AmazonS3", "One Zone - Infrequent Access"),
        ("INSTANT", "AmazonS3", "Glacier Instant Retrieval"),
        ("FLEXIBLE", "AmazonS3", "Glacier Flexible Retrieval"),
        ("DEEP", "AmazonS3", "Glacier Deep Archive"),
        ("EFS-STANDARD", "AmazonEFS", "Infrequent Access"),
    ];
    let mut products = serde_json::Map::new();
    let mut sku_terms = serde_json::Map::new();
    for (suffix, service, class) in classes {
        let sku = format!("{service}-{suffix}");
        let rate_code = format!("{sku}.OD.gb");
        let term_code = format!("{sku}.OD");
        products.insert(
            sku.clone(),
            serde_json::json!({
                "sku": sku,
                "productFamily": "Storage",
                "attributes": {
                    "regionCode": "us-east-1",
                    "servicecode": service,
                    "location": "US East (N. Virginia)",
                    "storageClass": class
                }
            }),
        );
        sku_terms.insert(
            sku.clone(),
            serde_json::json!({
                (term_code): {
                    "sku": sku,
                    "offerTermCode": "OD",
                    "effectiveDate": "1970-01-01",
                    "termAttributes": {
                        "storageClass": class,
                        "location": "US East (N. Virginia)"
                    },
                    "priceDimensions": {
                        (rate_code): {
                            "rateCode": rate_code,
                            "description": "Storage",
                            "unit": "GB-Mo",
                            "beginRange": "0",
                            "endRange": "Inf",
                            "appliesTo": [],
                            "pricePerUnit": {"USD": "0.00000001"}
                        }
                    }
                }
            }),
        );
    }
    let source = serde_json::to_vec(&serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "1970-02-01T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": sku_terms}
    }))
    .unwrap();
    ingest_offer_file(Partition::Aws, Region::parse("us-east-1").unwrap(), &source).unwrap()
}

fn rates(
    index: &PriceIndex,
    day: i64,
) -> [Option<inventory_assessment::waste::ws308::StorageRate>; 5] {
    CheckId::ALL.map(|id| resolve_storage_rate(index, id, day))
}

#[test]
fn consumer_prices_with_s3_offer_when_efs_storage_class_is_identical() {
    let price_index = index();
    let input = evidence(StorageKind::StandardIa, "bucket-a/key", 29);
    let assessed = assess_batch(&[input], rates(&price_index, 39), currency()).unwrap();
    let Assessment::Cost(cost) = assessed[0].result else {
        panic!("public consumer should price S3 despite same-class EFS offer")
    };
    assert_eq!(cost.check_id, CheckId::StandardIaEarlyDelete);
    assert_eq!(cost.days_short, 1);
    assert_eq!(cost.amount.amount().scaled_units(), 10);

    let report = assess_report(&[input], &price_index, 39, currency()).unwrap();
    let [reported] = report.as_slice() else {
        panic!("reporting boundary should return one policy-bound outcome")
    };
    assert_eq!(reported.policy().id, reported.check_id());
    assert_eq!(reported.policy().id, CheckId::StandardIaEarlyDelete);
    assert_eq!(reported.subject(), "bucket-a/key");
    assert_eq!(reported.evidence_reference(), "s3-delete-event-17");
    assert_eq!(reported.assessment_period_day(), Some(39));
    assert!(reported.binds_result());
    assert!(matches!(reported.result(), Assessment::Cost(cost) if cost.check_id == reported.check_id()));
}

fn currency() -> Currency {
    Currency::parse("USD").unwrap()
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
    let price_index = index();
    for (index, (id, kind, threshold)) in cases.into_iter().enumerate() {
        let input = evidence(kind, "bucket-a/key/version-7", threshold - 1);
        let rate_set = rates(&price_index, input.deleted_at_day.unwrap());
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

        let report = assess_report(&[input], &price_index, input.deleted_at_day.unwrap(), currency())
            .unwrap();
        let [reported] = report.as_slice() else {
            panic!("consumer boundary must publish exactly one outcome for the subject and ID")
        };
        assert_eq!(reported.policy().id, id);
        assert_eq!(reported.check_id(), id);
        assert_eq!(reported.subject(), input.subject);
        assert_eq!(reported.evidence_reference(), input.evidence_reference);
        assert_eq!(reported.assessment_period_day(), Some(10 + threshold - 1));
        assert!(reported.binds_result());
        assert!(matches!(reported.result(), Assessment::Cost(component)
            if component.check_id == id && component.subject == input.subject));
        assert!(!reported.policy().remediation.contains("delete"));

        for other in cases
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, case)| case.0)
        {
            assert_eq!(
                inventory_assessment::waste::ws308::assess(
                    other,
                    input,
                    rate_set[CheckId::ALL
                        .iter()
                        .position(|check| *check == other)
                        .unwrap()],
                    currency(),
                ),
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
        let missing_report =
            assess_report(&[rejected], &price_index, input.deleted_at_day.unwrap(), currency())
                .unwrap();
        assert_eq!(missing_report.len(), 1);
        assert_eq!(missing_report[0].check_id(), id);
        assert_eq!(
            missing_report[0].result(),
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );

        let mut invalid_interval = input;
        invalid_interval.stored_from_day = Some(input.deleted_at_day.unwrap() + 1);
        let interval_result = assess_batch(&[invalid_interval], rate_set, currency()).unwrap();
        assert_eq!(interval_result[0].check_id, Some(id));
        assert_eq!(
            interval_result[0].result,
            Assessment::NotAssessed(NotAssessedReason::InvalidObservationInterval)
        );
        assert!(!matches!(interval_result[0].result, Assessment::Cost(_)));
        let interval_report =
            assess_report(&[invalid_interval], &price_index, input.deleted_at_day.unwrap(), currency())
                .unwrap();
        assert_eq!(interval_report.len(), 1);
        assert_eq!(interval_report[0].check_id(), id);
        assert_eq!(
            interval_report[0].result(),
            Assessment::NotAssessed(NotAssessedReason::InvalidObservationInterval)
        );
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

        let valid_report = assess_report(&[input], &price_index, input.deleted_at_day.unwrap(), currency())
            .unwrap();
        let mut rejected_scope = input;
        rejected_scope.dependency_scope_complete = false;
        let rejected_report =
            assess_report(&[rejected_scope], &price_index, input.deleted_at_day.unwrap(), currency())
                .unwrap();
        assert_eq!(rejected_report.len(), 1);
        assert_eq!(rejected_report[0].check_id(), id);
        assert_eq!(rejected_report[0].subject(), input.subject);
        assert_eq!(rejected_report[0].evidence_reference(), input.evidence_reference);
        assert_eq!(rejected_report[0].assessment_period_day(), Some(input.deleted_at_day.unwrap()));
        assert_eq!(
            rejected_report[0].result(),
            Assessment::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(!matches!(rejected_report[0].result(), Assessment::Cost(_)));
        let recovered_report =
            assess_report(&[input], &price_index, input.deleted_at_day.unwrap(), currency()).unwrap();
        assert_eq!(recovered_report, valid_report);

        let mut protected = input;
        protected.protected_or_retained = true;
        let protected_result = assess_batch(&[protected], rate_set, currency()).unwrap();
        assert_eq!(protected_result[0].check_id, Some(id));
        assert_eq!(
            protected_result[0].result,
            Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
        );
        let protected_report =
            assess_report(&[protected], &price_index, protected.deleted_at_day.unwrap(), currency())
                .unwrap();
        assert_eq!(protected_report.len(), 1);
        assert_eq!(protected_report[0].check_id(), id);
        assert_eq!(
            protected_report[0].result(),
            Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
        );
        assert!(!protected_report[0].policy().remediation.contains("delete"));

        for days in [threshold, threshold + 1] {
            let boundary = evidence(kind, "bucket-a/boundary/version-9", days);
            let boundary_rates = rates(&price_index, boundary.deleted_at_day.unwrap());
            let boundary_result = assess_batch(&[boundary], boundary_rates, currency()).unwrap();
            assert_eq!(boundary_result[0].check_id, Some(id));
            assert_eq!(boundary_result[0].result, Assessment::NoMatch);
            let boundary_report =
                assess_report(&[boundary], &price_index, boundary.deleted_at_day.unwrap(), currency())
                    .unwrap();
            assert_eq!(boundary_report.len(), 1);
            assert_eq!(boundary_report[0].check_id(), id);
            assert_eq!(boundary_report[0].result(), Assessment::NoMatch);
        }

        let duplicates = assess_batch(&[input, input], rate_set, currency()).unwrap();
        assert_eq!(duplicates.len(), 1);
        assert_eq!(duplicates[0].check_id, Some(id));
        assert_eq!(
            duplicates[0].result,
            Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
        );
        let duplicate_report =
            assess_report(&[input, input], &price_index, input.deleted_at_day.unwrap(), currency())
                .unwrap();
        let [duplicate_item] = duplicate_report.as_slice() else {
            panic!("consumer boundary must publish one duplicate outcome per subject and ID")
        };
        assert_eq!(duplicate_item.check_id(), id);
        assert_eq!(duplicate_item.subject(), input.subject);
        assert_eq!(duplicate_item.evidence_reference(), input.evidence_reference);
        assert_eq!(duplicate_item.assessment_period_day(), Some(input.deleted_at_day.unwrap()));
        assert_eq!(
            duplicate_item.result(),
            Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
        );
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
    let price_index = index();
    for (id, kind, threshold) in cases {
        let accepted = evidence(kind, "bucket-a/key/version-7", threshold - 1);
        let indexed_rates = rates(&price_index, accepted.deleted_at_day.unwrap());
        let valid = assess_batch(&[accepted], indexed_rates, currency()).unwrap();
        assert!(matches!(valid[0].result, Assessment::Cost(cost) if cost.check_id == id));

        let mut unpriceable = accepted;
        unpriceable.object_size_bytes = 6_291_456;
        let failed = assess_batch(&[unpriceable], indexed_rates, currency()).unwrap();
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

        let stale = accepted;
        let stale_rates = rates(&price_index, accepted.deleted_at_day.unwrap() - 1);
        let stale_result = assess_batch(&[stale], stale_rates, currency()).unwrap();
        assert_eq!(
            stale_result[0].result,
            Assessment::NotAssessed(NotAssessedReason::StaleRate)
        );
        let recovered = assess_batch(&[accepted], indexed_rates, currency()).unwrap();
        assert!(matches!(recovered[0].result, Assessment::Cost(_)));

        let mut absent = accepted;
        absent.delete_observation = DeleteObservation::NotObserved;
        let no_match = assess_batch(&[absent], indexed_rates, currency()).unwrap();
        assert_eq!(no_match[0].check_id, Some(id));
        assert_eq!(no_match[0].result, Assessment::NoMatch);

        assert_eq!(
            assess_batch(&[accepted], indexed_rates, currency()).unwrap(),
            valid
        );
    }
}

#[test]
fn boundary_duplicate_protection_and_bounded_batch_are_explicit() {
    let price_index = index();
    let item = evidence(StorageKind::StandardIa, "bucket-a/key", 29);
    let one_zone = evidence(StorageKind::OneZoneIa, "bucket-a/one-zone-key", 29);
    let duplicate = assess_batch(
        &[item, item, one_zone, one_zone],
        rates(&price_index, 39),
        currency(),
    )
    .unwrap();
    assert_eq!(duplicate.len(), 2);
    assert_eq!(
        duplicate[0].result,
        Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    assert_eq!(duplicate[0].check_id, Some(CheckId::StandardIaEarlyDelete));
    assert_eq!(
        duplicate[1].result,
        Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    assert_eq!(duplicate[1].check_id, Some(CheckId::OneZoneIaEarlyDelete));
    assert_eq!(duplicate[0].result, Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence));
    assert_eq!(duplicate[1].result, Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence));
    let reported_duplicates =
        assess_report(&[item, item, one_zone, one_zone], &price_index, 39, currency()).unwrap();
    assert_eq!(reported_duplicates.len(), 2);
    assert_eq!(
        reported_duplicates
            .iter()
            .map(|entry| {
                (
                    entry.check_id(),
                    entry.policy().id,
                    entry.subject(),
                    entry.evidence_reference(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (
                CheckId::StandardIaEarlyDelete,
                CheckId::StandardIaEarlyDelete,
                "bucket-a/key",
                "s3-delete-event-17",
            ),
            (
                CheckId::OneZoneIaEarlyDelete,
                CheckId::OneZoneIaEarlyDelete,
                "bucket-a/one-zone-key",
                "s3-delete-event-17",
            ),
        ]
    );
    assert!(reported_duplicates.iter().all(|entry| entry.binds_result()));
    assert!(reported_duplicates
        .iter()
        .all(|entry| entry.assessment_period_day() == Some(39)));
    let recovered_one_zone =
        assess_batch(&[one_zone], rates(&price_index, 39), currency()).unwrap();
    assert!(matches!(
        recovered_one_zone[0].result,
        Assessment::Cost(cost) if cost.check_id == CheckId::OneZoneIaEarlyDelete
    ));
    let mut protected = item;
    protected.protected_or_retained = true;
    assert_eq!(
        assess_batch(&[protected], rates(&price_index, 39), currency()).unwrap()[0].result,
        Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
    );
    let at_threshold = evidence(StorageKind::StandardIa, "bucket-a/key-2", 30);
    assert_eq!(
        assess_batch(&[at_threshold], rates(&price_index, 40), currency()).unwrap()[0].result,
        Assessment::NoMatch
    );
    assert_eq!(
        assess_batch(
            &vec![item; MAX_DELETE_EVIDENCE + 1],
            rates(&price_index, 39),
            currency()
        ),
        Err(inventory_assessment::waste::ws308::BatchError::TooManyEvidence)
    );
}
