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

fn index() -> Result<PriceIndex, String> {
    index_in_region("us-east-1")
}

fn index_in_region(region: &str) -> Result<PriceIndex, String> {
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
                    "regionCode": region,
                    "servicecode": service,
                    "location": if region == "us-east-2" { "US East (Ohio)" } else { "US East (N. Virginia)" },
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
                        "location": if region == "us-east-2" { "US East (Ohio)" } else { "US East (N. Virginia)" }
                    },
                    "priceDimensions": {
                        (rate_code.clone()): {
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
    .map_err(|error| format!("serialize price fixture: {error}"))?;
    let region =
        Region::parse(region).map_err(|error| format!("parse fixture region: {error:?}"))?;
    ingest_offer_file(Partition::Aws, region, &source)
        .map_err(|error| format!("index price fixture: {error:?}"))
}

fn rates(
    index: &PriceIndex,
    day: i64,
) -> [Option<inventory_assessment::waste::ws308::StorageRate<'_>>; 5] {
    CheckId::ALL.map(|id| resolve_storage_rate(index, id, day))
}

#[test]
fn consumer_prices_with_s3_offer_when_efs_storage_class_is_identical() -> Result<(), String> {
    let price_index = index()?;
    let input = evidence(StorageKind::StandardIa, "bucket-a/key", 29);
    let assessed = assess_batch(std::slice::from_ref(&input), rates(&price_index, 39), currency())
        .map_err(|error| format!("assess batch: {error:?}"))?;
    assert_eq!(assessed.len(), 1);
    let cost = match assessed.first().map(|item| item.result) {
        Some(Assessment::Cost(cost)) => cost,
        _ => return Err("public consumer should price S3 despite same-class EFS offer".to_owned()),
    };
    assert_eq!(cost.check_id, CheckId::StandardIaEarlyDelete);
    assert_eq!(cost.days_short, 1);
    assert_eq!(cost.amount.amount().scaled_units(), 10);

    let report = assess_report(std::slice::from_ref(&input), &price_index, 39, currency())
        .map_err(|error| format!("assess report: {error:?}"))?;
    assert_eq!(report.len(), 1);
    let reported = required(
        report.first(),
        "reporting boundary should return one policy-bound outcome",
    )?;
    assert_eq!(reported.policy().id, reported.check_id());
    assert_eq!(reported.policy().id, CheckId::StandardIaEarlyDelete);
    assert_eq!(reported.subject(), "bucket-a/key");
    assert_eq!(reported.evidence_reference(), "s3-delete-event-17");
    assert_eq!(reported.assessment_period_day(), Some(39));
    assert!(reported.binds_result());
    assert_eq!(reported.result(), Assessment::Cost(cost));
    Ok(())
}

fn currency() -> Currency {
    Currency::USD
}

fn required<T>(value: Option<T>, message: &str) -> Result<T, String> {
    value.ok_or_else(|| message.to_owned())
}

fn item_at<'a, T>(items: &'a [T], index: usize, message: &str) -> Result<&'a T, String> {
    items.get(index).ok_or_else(|| message.to_owned())
}
fn evidence(kind: StorageKind, subject: &'static str, days: i64) -> DeleteEvidence<'static> {
    DeleteEvidence {
        subject,
        evidence_reference: "s3-delete-event-17",
        region: "us-east-1",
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
fn report_resolves_rates_for_each_deletion_period() -> Result<(), String> {
    let price_index = index()?;
    let first = evidence(StorageKind::StandardIa, "bucket-a/key/version-7", 29);
    let second = evidence(StorageKind::StandardIa, "bucket-a/key/version-8", 30);
    let inputs = [first, second];
    let report = assess_report(&inputs, &price_index, 39, currency())
        .map_err(|error| format!("mixed-date report: {error:?}"))?;
    assert_eq!(report.len(), 2);
    for (item, input) in report.iter().zip(inputs) {
        assert_eq!(item.assessment_period_day(), input.deleted_at_day);
        let deletion_day = required(input.deleted_at_day, "deletion day is present")?;
        let single_day = assess_batch(std::slice::from_ref(&input), rates(&price_index, deletion_day), currency())
            .map_err(|error| format!("single-date batch: {error:?}"))?;
        let expected = match single_day.first().map(|item| item.result) {
            Some(Assessment::Cost(cost)) => cost,
            _ => return Err("single-date batch has cost".to_owned()),
        };
        assert_eq!(item.result(), Assessment::Cost(expected));
    }
    Ok(())
}

#[test]
fn public_boundary_isolated_costs_and_immediate_unknown_replacement() -> Result<(), String> {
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
    let price_index = index()?;
    let mismatched_region_index = index_in_region("us-east-2")?;
    for (index, (id, kind, threshold)) in cases.into_iter().enumerate() {
        let input = evidence(kind, "bucket-a/key/version-7", threshold - 1);
        let deleted_at = required(input.deleted_at_day, "deletion day is present")?;
        let rate_set = rates(&price_index, deleted_at);
        let result =
            assess_batch(std::slice::from_ref(&input), rate_set, currency()).map_err(|error| format!("{error:?}"))?;
        assert_eq!(result.len(), 1);
        let entry = required(
            result.first(),
            "one subject and matching check produces one item",
        )?;
        assert_eq!(entry.check_id, Some(id));
        let cost = match entry.result {
            Assessment::Cost(cost) => cost,
            _ => return Err("resolved evidence and rate must produce cost".to_owned()),
        };
        assert_eq!(cost.evidence.subject, "bucket-a/key/version-7");
        assert_eq!(cost.evidence.evidence_reference, "s3-delete-event-17");
        assert_eq!(cost.evidence.deleted_at_day, Some(10 + threshold - 1));
        assert_eq!(cost.days_short, 1);
        assert_eq!(cost.quantity.unit(), Unit::GBMonth);
        assert_eq!(cost.amount.unit(), Unit::GBMonth);
        assert_eq!(cost.amount.amount().scaled_units(), 10);

        let report = assess_report(std::slice::from_ref(&input), &price_index, deleted_at, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(report.len(), 1);
        let reported = required(
            report.first(),
            "consumer boundary publishes one policy outcome",
        )?;
        assert_eq!(reported.policy().id, id);
        assert_eq!(reported.check_id(), id);
        assert_eq!(reported.subject(), input.subject);
        assert_eq!(reported.evidence_reference(), input.evidence_reference);
        assert_eq!(reported.assessment_period_day(), Some(10 + threshold - 1));
        assert!(reported.binds_result());
        assert_eq!(reported.result(), Assessment::Cost(cost));
        assert!(!reported.policy().remediation.contains("delete"));
        let mut missing_subject = input;
        missing_subject.subject = "";
        let missing_subject_batch = assess_batch(std::slice::from_ref(&missing_subject), rate_set, currency())
            .map_err(|error| format!("empty-subject batch: {error:?}"))?;
        assert_eq!(missing_subject_batch.len(), 1);
        assert_eq!(
            required(missing_subject_batch.first(), "empty subject outcome")?.result,
            Assessment::NotAssessed(NotAssessedReason::MissingSubject)
        );
        let missing_subject_report =
            assess_report(std::slice::from_ref(&missing_subject), &price_index, deleted_at, currency())
                .map_err(|error| format!("empty-subject report: {error:?}"))?;
        assert_eq!(missing_subject_report.len(), 1);
        let missing_subject_item = required(
            missing_subject_report.first(),
            "empty subject has consumer outcome",
        )?;
        assert_eq!(missing_subject_item.check_id(), id);
        assert_eq!(missing_subject_item.subject(), "");
        assert_eq!(
            missing_subject_item.result(),
            Assessment::NotAssessed(NotAssessedReason::MissingSubject)
        );
        assert!(missing_subject_item.binds_result());
        let repeat_batch = assess_batch(std::slice::from_ref(&input), rates(&price_index, deleted_at), currency())
            .map_err(|error| format!("repeat batch: {error:?}"))?;
        assert_eq!(repeat_batch.len(), 1);
        let repeated_cost =
            match required(repeat_batch.first(), "repeated batch outcome exists")?.result {
                Assessment::Cost(cost) => cost,
                _ => return Err("repeated valid evidence remains priced".to_owned()),
            };
        assert_eq!(repeated_cost, cost);

        for other in cases
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, case)| case.0)
        {
            let Some(other_index) = CheckId::ALL.iter().position(|check| *check == other) else {
                return Err(format!("missing rate position for {other:?}"));
            };
            let Some(other_rate) = rate_set.get(other_index).cloned().flatten() else {
                return Err(format!("missing indexed rate for {other:?}"));
            };
            assert_eq!(
                inventory_assessment::waste::ws308::assess(
                    other,
                    &input,
                    Some(other_rate),
                    currency(),
                ),
                Assessment::NoMatch
            );
        }

        let mut rejected = input;
        rejected.deleted_at_day = None;
        let missing_deletion = assess_batch(std::slice::from_ref(&rejected), rate_set, currency())
            .map_err(|error| format!("missing deletion batch: {error:?}"))?;
        assert_eq!(missing_deletion.len(), 1);
        assert_eq!(
            required(missing_deletion.first(), "missing deletion outcome")?.result,
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let missing_deletion_report =
            assess_report(std::slice::from_ref(&rejected), &price_index, deleted_at, currency())
                .map_err(|error| format!("missing deletion report: {error:?}"))?;
        assert_eq!(missing_deletion_report.len(), 1);
        let missing_deletion_item = required(
            missing_deletion_report.first(),
            "missing deletion has a consumer report outcome",
        )?;
        assert_eq!(missing_deletion_item.check_id(), id);
        assert_eq!(missing_deletion_item.subject(), input.subject);
        assert_eq!(
            missing_deletion_item.evidence_reference(),
            input.evidence_reference
        );
        assert_eq!(
            missing_deletion_item.result(),
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let valid_before_missing = assess_batch(std::slice::from_ref(&input), rate_set, currency())
            .map_err(|error| format!("valid evidence before missing deletion: {error:?}"))?;
        let valid_cost = match required(
            valid_before_missing.first(),
            "valid outcome before missing date",
        )?
        .result
        {
            Assessment::Cost(cost) => cost,
            _ => return Err("valid evidence before adverse input remains priced".to_owned()),
        };
        let missing_deletion_after_success = assess_batch(std::slice::from_ref(&rejected), rate_set, currency())
            .map_err(|error| format!("missing deletion immediately after valid: {error:?}"))?;
        assert_eq!(missing_deletion_after_success.len(), 1);
        assert_eq!(
            required(
                missing_deletion_after_success.first(),
                "missing-date outcome after valid"
            )?
            .result,
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let recovered_after_missing_deletion = assess_batch(std::slice::from_ref(&input), rate_set, currency())
            .map_err(|error| format!("valid assess_batch recovery after missing deletion: {error:?}"))?;
        assert_eq!(recovered_after_missing_deletion.len(), 1);
        assert_eq!(
            required(recovered_after_missing_deletion.first(), "recovered batch output")?.result,
            Assessment::Cost(valid_cost)
        );

        let mut rejected = input;
        rejected.stored_from_day = None;
        let unknown = assess_batch(std::slice::from_ref(&rejected), rate_set, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(unknown.len(), 1);
        let unknown_item = required(unknown.first(), "unknown evidence retains an outcome")?;
        assert_eq!(
            unknown_item.result,
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert!(!matches!(unknown_item.result, Assessment::Cost(_)));
        let missing_report = assess_report(std::slice::from_ref(&rejected),
            &price_index,
            required(input.deleted_at_day, "deletion day is present")?,
            currency(),
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(missing_report.len(), 1);
        let missing_item = required(
            missing_report.first(),
            "missing evidence has a report outcome",
        )?;
        assert_eq!(missing_item.check_id(), id);
        assert_eq!(
            missing_item.result(),
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(missing_item.subject(), input.subject);
        assert_eq!(missing_item.evidence_reference(), input.evidence_reference);
        assert!(missing_item.binds_result());

        let mut missing_lookback = input;
        missing_lookback.lookback_start_day = None;
        let missing_lookback_inputs = [input, missing_lookback];
        let missing_lookback_sequential =
            assess_batch(&missing_lookback_inputs, rate_set, currency())
                .map_err(|error| format!("sequential valid then missing lookback: {error:?}"))?;
        assert_eq!(missing_lookback_sequential.len(), 2);
        assert!(matches!(
            missing_lookback_sequential.first().map(|item| item.result),
            Some(Assessment::Cost(_))
        ));
        assert_eq!(
            required(
                missing_lookback_sequential.get(1),
                "missing lookback after success is retained"
            )?
            .result,
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let recovered_after_missing = assess_batch(std::slice::from_ref(&input), rate_set, currency())
            .map_err(|error| format!("same-subject recovery: {error:?}"))?;
        assert_eq!(recovered_after_missing.len(), 1);
        assert!(matches!(
            required(recovered_after_missing.first(), "same-subject recovered result")?.result,
            Assessment::Cost(component) if component.check_id == id
                && component.evidence.subject == input.subject
                && component.days_short == 1
        ));

        let missing_lookback_report =
            assess_report(std::slice::from_ref(&missing_lookback), &price_index, deleted_at, currency())
                .map_err(|error| format!("missing-lookback report: {error:?}"))?;
        assert_eq!(missing_lookback_report.len(), 1);
        let missing_lookback_report_item = required(
            missing_lookback_report.first(),
            "missing lookback has a report outcome",
        )?;
        assert_eq!(missing_lookback_report_item.check_id(), id);
        assert_eq!(missing_lookback_report_item.subject(), input.subject);
        assert_eq!(
            missing_lookback_report_item.evidence_reference(),
            input.evidence_reference
        );
        assert_eq!(
            missing_lookback_report_item.result(),
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );

        let mut wrong_region = input;
        wrong_region.region = "us-east-2";
        let wrong_region_rates = rates(&price_index, deleted_at);
        let wrong_region_batch = assess_batch(std::slice::from_ref(&wrong_region), wrong_region_rates, currency())
            .map_err(|error| format!("wrong-region batch: {error:?}"))?;
        assert_eq!(wrong_region_batch.len(), 1);
        assert_eq!(
            required(
                wrong_region_batch.first(),
                "wrong-region batch outcome exists"
            )?
            .result,
            Assessment::NotAssessed(NotAssessedReason::RateMismatch)
        );
        let matching_region_batch = assess_batch(std::slice::from_ref(&wrong_region),
            rates(&mismatched_region_index, deleted_at),
            currency(),
        )
        .map_err(|error| format!("matching-region batch: {error:?}"))?;
        assert!(matches!(
            required(
                matching_region_batch.first(),
                "matching-region outcome exists"
            )?
            .result,
            Assessment::Cost(_)
        ));
        let mismatched_region =
            assess_report(std::slice::from_ref(&wrong_region), &price_index, deleted_at, currency())
                .map_err(|error| format!("wrong-region report: {error:?}"))?;
        assert_eq!(mismatched_region.len(), 1);
        let mismatched_region_item = required(
            mismatched_region.first(),
            "wrong-region price has an outcome",
        )?;
        assert_eq!(mismatched_region_item.check_id(), id);
        assert_eq!(
            mismatched_region_item.result(),
            Assessment::NotAssessed(NotAssessedReason::RateMismatch)
        );

        let mut invalid_interval = input;
        invalid_interval.stored_from_day =
            Some(required(input.deleted_at_day, "deletion day is present")? + 1);
        let interval_result = assess_batch(std::slice::from_ref(&invalid_interval), rate_set, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(interval_result.len(), 1);
        let interval_item = required(interval_result.first(), "invalid interval has an outcome")?;
        assert_eq!(interval_item.check_id, Some(id));
        assert_eq!(
            interval_item.result,
            Assessment::NotAssessed(NotAssessedReason::InvalidObservationInterval)
        );
        assert!(!matches!(interval_item.result, Assessment::Cost(_)));
        let invalid_interval_inputs = [invalid_interval];
        let interval_report = assess_report(
            &invalid_interval_inputs,
            &price_index,
            required(input.deleted_at_day, "deletion day is present")?,
            currency(),
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(interval_report.len(), 1);
        let interval_report_item =
            required(interval_report.first(), "invalid interval has a report")?;
        assert_eq!(interval_report_item.check_id(), id);
        assert_eq!(
            interval_report_item.result(),
            Assessment::NotAssessed(NotAssessedReason::InvalidObservationInterval)
        );
        let mut incomplete_scope = input;
        incomplete_scope.dependency_scope_complete = false;
        let scope_unknown = assess_batch(std::slice::from_ref(&incomplete_scope), rate_set, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(scope_unknown.len(), 1);
        let scope_item = required(scope_unknown.first(), "incomplete scope has an outcome")?;
        assert_eq!(scope_item.check_id, Some(id));
        assert_eq!(
            scope_item.result,
            Assessment::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(!matches!(scope_item.result, Assessment::Cost(_)));

        let recovered =
            assess_batch(std::slice::from_ref(&input), rate_set, currency()).map_err(|error| format!("{error:?}"))?;
        assert_eq!(recovered, result);

        let valid_report = assess_report(std::slice::from_ref(&input),
            &price_index,
            required(input.deleted_at_day, "deletion day is present")?,
            currency(),
        )
        .map_err(|error| format!("{error:?}"))?;
        let mut rejected_scope = input;
        rejected_scope.dependency_scope_complete = false;
        let rejected_scope_inputs = [rejected_scope];
        let rejected_report = assess_report(
            &rejected_scope_inputs,
            &price_index,
            required(input.deleted_at_day, "deletion day is present")?,
            currency(),
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(rejected_report.len(), 1);
        let rejected_item = required(rejected_report.first(), "incomplete scope has a report")?;
        assert_eq!(rejected_item.check_id(), id);
        assert_eq!(rejected_item.subject(), input.subject);
        assert_eq!(rejected_item.evidence_reference(), input.evidence_reference);
        assert_eq!(
            rejected_item.assessment_period_day(),
            Some(required(input.deleted_at_day, "deletion day is present")?)
        );
        assert_eq!(
            rejected_item.result(),
            Assessment::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(!matches!(rejected_item.result(), Assessment::Cost(_)));
        let recovered_report = assess_report(std::slice::from_ref(&input),
            &price_index,
            required(input.deleted_at_day, "deletion day is present")?,
            currency(),
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(recovered_report, valid_report);

        let mut protected = input;
        protected.protected_or_retained = true;
        let protected_result = assess_batch(std::slice::from_ref(&protected), rate_set, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(protected_result.len(), 1);
        let protected_item = required(protected_result.first(), "protected input has an outcome")?;
        assert_eq!(protected_item.check_id, Some(id));
        assert_eq!(
            protected_item.result,
            Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
        );
        let protected_report = assess_report(std::slice::from_ref(&protected),
            &price_index,
            required(protected.deleted_at_day, "deletion day is present")?,
            currency(),
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(protected_report.len(), 1);
        let protected_report_item =
            required(protected_report.first(), "protected input has a report")?;
        assert_eq!(protected_report_item.check_id(), id);
        assert_eq!(
            protected_report_item.result(),
            Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
        );
        assert!(
            !protected_report_item
                .policy()
                .remediation
                .contains("delete")
        );

        for days in [threshold, threshold + 1] {
            let boundary = evidence(kind, "bucket-a/boundary/version-9", days);
            let boundary_rates = rates(
                &price_index,
                required(boundary.deleted_at_day, "deletion day is present")?,
            );
            let boundary_result = assess_batch(std::slice::from_ref(&boundary), boundary_rates, currency())
                .map_err(|error| format!("{error:?}"))?;
            assert_eq!(boundary_result.len(), 1);
            let boundary_item = required(boundary_result.first(), "boundary has an outcome")?;
            assert_eq!(boundary_item.check_id, Some(id));
            assert_eq!(boundary_item.result, Assessment::NoMatch);
            let boundary_report = assess_report(std::slice::from_ref(&boundary),
                &price_index,
                required(boundary.deleted_at_day, "deletion day is present")?,
                currency(),
            )
            .map_err(|error| format!("{error:?}"))?;
            assert_eq!(boundary_report.len(), 1);
            let boundary_report_item = required(boundary_report.first(), "boundary has a report")?;
            assert_eq!(boundary_report_item.check_id(), id);
            assert_eq!(boundary_report_item.result(), Assessment::NoMatch);
        }

        let duplicate_inputs = [input, input];
        let duplicates = assess_batch(&duplicate_inputs, rate_set, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(duplicates.len(), 1);
        let duplicate_item = required(duplicates.first(), "duplicate evidence has an outcome")?;
        assert_eq!(duplicate_item.check_id, Some(id));
        assert_eq!(
            duplicate_item.result,
            Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
        );
        let duplicate_report_inputs = [input, input];
        let duplicate_report = assess_report(
            &duplicate_report_inputs,
            &price_index,
            required(input.deleted_at_day, "deletion day is present")?,
            currency(),
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(duplicate_report.len(), 1);
        let duplicate_item =
            required(duplicate_report.first(), "duplicate report has one outcome")?;
        assert_eq!(duplicate_item.check_id(), id);
        assert_eq!(duplicate_item.subject(), input.subject);
        assert_eq!(
            duplicate_item.evidence_reference(),
            input.evidence_reference
        );
        assert_eq!(
            duplicate_item.assessment_period_day(),
            Some(required(input.deleted_at_day, "deletion day is present")?)
        );
        assert_eq!(
            duplicate_item.result(),
            Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
        );
    }
    Ok(())
}

#[test]
fn public_boundary_bridges_exact_maximum_shortfall_witnesses() -> Result<(), String> {
    let cases = [
        (
            CheckId::StandardIaEarlyDelete,
            StorageKind::StandardIa,
            29_u32,
            29_000_000_000_i128,
            290_i128,
        ),
        (
            CheckId::OneZoneIaEarlyDelete,
            StorageKind::OneZoneIa,
            29_u32,
            29_000_000_000_i128,
            290_i128,
        ),
        (
            CheckId::GlacierInstantRetrievalEarlyDelete,
            StorageKind::GlacierInstantRetrieval,
            89_u32,
            89_000_000_000_i128,
            890_i128,
        ),
        (
            CheckId::GlacierFlexibleRetrievalEarlyDelete,
            StorageKind::GlacierFlexibleRetrieval,
            89_u32,
            89_000_000_000_i128,
            890_i128,
        ),
        (
            CheckId::GlacierDeepArchiveEarlyDelete,
            StorageKind::GlacierDeepArchive,
            179_u32,
            179_000_000_000_i128,
            1_790_i128,
        ),
    ];
    let price_index = index()?;
    for (id, kind, days_short, expected_quantity, expected_amount) in cases {
        let input = evidence(kind, "bucket-a/maximum-shortfall/version-7", 1);
        let deleted_at = required(input.deleted_at_day, "deletion day is present")?;
        assert_eq!(deleted_at, 11);
        let rate_set = rates(&price_index, deleted_at);
        let valid =
            assess_batch(std::slice::from_ref(&input), rate_set, currency()).map_err(|error| format!("{error:?}"))?;
        assert_eq!(valid.len(), 1);
        let valid_item = required(valid.first(), "valid witness has an outcome")?;
        assert_eq!(valid_item.check_id, Some(id));
        let cost = match valid_item.result {
            Assessment::Cost(cost) => cost,
            _ => return Err(format!("{id:?} witness must be priced")),
        };
        assert_eq!(cost.check_id, id);
        assert_eq!(cost.evidence, &input);
        assert_eq!(cost.evidence.deleted_at_day, Some(deleted_at));
        assert_eq!(cost.days_short, days_short);
        assert_eq!(cost.quantity.unit(), Unit::GBMonth);
        assert_eq!(cost.quantity.amount().scaled_units(), expected_quantity);
        assert_eq!(cost.amount.unit(), Unit::GBMonth);
        assert_eq!(cost.amount.amount().scaled_units(), expected_amount);
        assert_eq!(cost.amount.amount().currency(), currency());

        for (position, other) in CheckId::ALL.into_iter().enumerate() {
            if other == id {
                continue;
            }
            let other_rate = rate_set
                .get(position)
                .copied()
                .flatten()
                .ok_or_else(|| format!("missing indexed rate for {other:?}"))?;
            assert_eq!(
                inventory_assessment::waste::ws308::assess(
                    other,
                    &input,
                    Some(other_rate),
                    currency(),
                ),
                Assessment::NoMatch
            );
        }

        let repeated =
            assess_batch(std::slice::from_ref(&input), rate_set, currency()).map_err(|error| format!("{error:?}"))?;
        assert_eq!(repeated, valid);
        let report = assess_report(std::slice::from_ref(&input), &price_index, deleted_at, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(report.len(), 1);
        let reported = required(report.first(), "valid witness has a report")?;
        assert_eq!(reported.policy().id, id);
        assert_eq!(reported.check_id(), id);
        assert_eq!(reported.subject(), input.subject);
        assert_eq!(reported.evidence_reference(), input.evidence_reference);
        assert_eq!(reported.assessment_period_day(), Some(deleted_at));
        assert!(reported.binds_result());
        let Assessment::Cost(projected) = reported.result() else {
            return Err(format!("{id:?} report lost priced witness"));
        };
        assert_eq!(projected, cost);

        let mut rejected = input;
        rejected.stored_from_day = None;
        let rejected_batch = assess_batch(std::slice::from_ref(&rejected), rate_set, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(rejected_batch.len(), 1);
        let rejected_item = required(rejected_batch.first(), "rejected witness has an outcome")?;
        assert_eq!(rejected_item.check_id, Some(id));
        assert_eq!(
            rejected_item.result,
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let rejected_report = assess_report(std::slice::from_ref(&rejected), &price_index, deleted_at, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(rejected_report.len(), 1);
        let rejected_report_item =
            required(rejected_report.first(), "rejected witness has a report")?;
        assert_eq!(rejected_report_item.check_id(), id);
        assert_eq!(rejected_report_item.subject(), input.subject);
        assert_eq!(
            rejected_report_item.evidence_reference(),
            input.evidence_reference
        );
        assert_eq!(
            rejected_report_item.assessment_period_day(),
            Some(deleted_at)
        );
        assert_eq!(
            rejected_report_item.result(),
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );

        let recovered =
            assess_batch(std::slice::from_ref(&input), rate_set, currency()).map_err(|error| format!("{error:?}"))?;
        assert_eq!(recovered, valid);
        let recovered_report = assess_report(std::slice::from_ref(&input), &price_index, deleted_at, currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(recovered_report, report);
    }
    Ok(())
}

#[test]
fn pricing_failure_and_observed_absence_do_not_retain_costs_for_any_policy() -> Result<(), String> {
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
    let price_index = index()?;
    for (id, kind, threshold) in cases {
        let accepted = evidence(kind, "bucket-a/key/version-7", threshold - 1);
        let indexed_rates = rates(
            &price_index,
            required(accepted.deleted_at_day, "deletion day is present")?,
        );
        let valid = assess_batch(std::slice::from_ref(&accepted), indexed_rates, currency())
            .map_err(|error| format!("{error:?}"))?;
        let valid_item = required(valid.first(), "valid assessment has an outcome")?;
        assert!(matches!(valid_item.result, Assessment::Cost(cost) if cost.check_id == id));

        let mut unpriceable = accepted;
        unpriceable.object_size_bytes = 6_291_456;
        let failed = assess_batch(std::slice::from_ref(&unpriceable), indexed_rates, currency())
            .map_err(|error| format!("{error:?}"))?;
        let failed_item = required(failed.first(), "unpriceable assessment has an outcome")?;
        assert_eq!(failed_item.check_id, Some(id));
        assert_eq!(
            failed_item.result,
            Assessment::NotAssessed(NotAssessedReason::Price(PriceError::InexactAmount))
        );
        assert!(!matches!(failed_item.result, Assessment::Cost(_)));

        let unpriced = assess_batch(std::slice::from_ref(&accepted), [None; 5], currency())
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(
            unpriced.as_slice(),
            &[inventory_assessment::waste::ws308::BatchItem {
                check_id: Some(id),
                result: Assessment::NotAssessed(NotAssessedReason::MissingRate),
            }]
        );

        let stale = accepted;
        let stale_rates = rates(
            &price_index,
            required(accepted.deleted_at_day, "deletion day is present")? - 1,
        );
        let stale_result = assess_batch(std::slice::from_ref(&stale), stale_rates, currency())
            .map_err(|error| format!("{error:?}"))?;
        let stale_item = required(stale_result.first(), "stale assessment has an outcome")?;
        assert_eq!(
            stale_item.result,
            Assessment::NotAssessed(NotAssessedReason::StaleRate)
        );
        let recovered = assess_batch(std::slice::from_ref(&accepted), indexed_rates, currency())
            .map_err(|error| format!("{error:?}"))?;
        let recovered_item = required(recovered.first(), "recovered assessment has an outcome")?;
        assert!(matches!(recovered_item.result, Assessment::Cost(_)));

        let mut absent = accepted;
        absent.delete_observation = DeleteObservation::NotObserved;
        let no_match = assess_batch(std::slice::from_ref(&absent), indexed_rates, currency())
            .map_err(|error| format!("{error:?}"))?;
        let no_match_item = required(no_match.first(), "absent observation has an outcome")?;
        assert_eq!(no_match_item.check_id, Some(id));
        assert_eq!(no_match_item.result, Assessment::NoMatch);

        assert_eq!(
            assess_batch(std::slice::from_ref(&accepted), indexed_rates, currency())
                .map_err(|error| format!("{error:?}"))?,
            valid
        );
    }
    Ok(())
}

#[test]
fn boundary_duplicate_protection_and_bounded_batch_are_explicit() -> Result<(), String> {
    let price_index = index()?;
    let item = evidence(StorageKind::StandardIa, "bucket-a/key", 29);
    let one_zone = evidence(StorageKind::OneZoneIa, "bucket-a/one-zone-key", 29);
    let duplicate_inputs = [item, item, one_zone, one_zone];
    let duplicate = assess_batch(
        &duplicate_inputs,
        rates(&price_index, 39),
        currency(),
    )
    .map_err(|error| format!("{error:?}"))?;
    let duplicate_first = item_at(&duplicate, 0, "first duplicate result is present")?;
    let duplicate_second = item_at(&duplicate, 1, "second duplicate result is present")?;
    assert_eq!(duplicate.len(), 2);
    assert_eq!(
        duplicate_first.result,
        Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    assert_eq!(
        duplicate_first.check_id,
        Some(CheckId::StandardIaEarlyDelete)
    );
    assert_eq!(
        duplicate_second.result,
        Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
    );
    assert_eq!(
        duplicate_second.check_id,
        Some(CheckId::OneZoneIaEarlyDelete)
    );
    let reported_duplicate_inputs = [item, item, one_zone, one_zone];
    let reported_duplicates = assess_report(
        &reported_duplicate_inputs,
        &price_index,
        39,
        currency(),
    )
    .map_err(|error| format!("{error:?}"))?;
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
    assert!(
        reported_duplicates
            .iter()
            .all(|entry| entry.assessment_period_day() == Some(39))
    );
    let recovered_one_zone = assess_batch(std::slice::from_ref(&one_zone), rates(&price_index, 39), currency())
        .map_err(|error| format!("{error:?}"))?;
    let recovered_one_zone_item = item_at(
        &recovered_one_zone,
        0,
        "recovered one-zone outcome is present",
    )?;
    assert!(matches!(
        recovered_one_zone_item.result,
        Assessment::Cost(cost) if cost.check_id == CheckId::OneZoneIaEarlyDelete
    ));
    let mut protected = item;
    protected.protected_or_retained = true;
    let protected_result = assess_batch(std::slice::from_ref(&protected), rates(&price_index, 39), currency())
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        required(
            protected_result.first(),
            "protected evidence outcome is present"
        )?
        .result,
        Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
    );
    let at_threshold = evidence(StorageKind::StandardIa, "bucket-a/key-2", 30);
    let threshold_result = assess_batch(std::slice::from_ref(&at_threshold), rates(&price_index, 40), currency())
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        required(threshold_result.first(), "threshold result is present")?.result,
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
    Ok(())
}
