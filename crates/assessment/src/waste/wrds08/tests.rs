use super::*;
#[cfg(not(inventory_verus))]
use proptest::prelude::*;
#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};

const SUBJECT: [u8; 32] = [7; 32];
const BASE_TIME: i64 = 1_800_000_000;

fn test_some<T>(value: Option<T>) -> T {
    assert!(value.is_some());
    match value {
        Some(value) => value,
        None => std::process::abort(),
    }
}

fn test_ok<T, E>(value: Result<T, E>) -> T {
    assert!(value.is_ok());
    match value {
        Ok(value) => value,
        Err(_) => std::process::abort(),
    }
}

fn test_ref<T>(value: Option<&T>) -> &T {
    assert!(value.is_some());
    match value {
        Some(value) => value,
        None => std::process::abort(),
    }
}

trait CheckedFirst {
    type Item;
    fn checked_first(&self) -> &Self::Item;
    fn checked_get(&self, index: usize) -> &Self::Item;
}

impl<T> CheckedFirst for [T] {
    type Item = T;

    fn checked_first(&self) -> &Self::Item {
        assert!(!self.is_empty());
        test_some(<[T]>::first(self))
    }

    fn checked_get(&self, index: usize) -> &Self::Item {
        assert!(index < self.len());
        test_some(self.get(index))
    }
}

#[cfg(not(inventory_verus))]
fn resolved_consumer(
    input: AssessmentInput,
    currency: crate::prices::p01::Currency,
) -> ConsumerAssessment {
    use crate::prices::p01::PriceDate;
    use crate::prices::p02::{PriceInstant, ingest_offer_file};
    use crate::prices::rate::{RateQuery, resolve_rate};
    use inventory_fleet_core::Partition;
    let region = test_ok(inventory_core::inventory::Region::parse("us-east-1"));
    let date = test_ok(PriceDate::parse("2026-03-01"));
    let source = serde_json::json!({
        "formatVersion":"v1.0", "publicationDate":"2026-03-01T00:00:00Z",
        "products":{"S":{"sku":"S","productFamily":"Database Storage","attributes":{
            "regionCode":"us-east-1","usagetype":"RDS:GP3-Storage",
            "databaseEngine":"MySQL","deploymentOption":"Single-AZ"}}},
        "terms":{"OnDemand":{"S":{"S.ondemand":{"sku":"S","offerTermCode":"ondemand",
            "effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.dim":{
                "rateCode":"S.dim","description":"DB storage","unit":"GB-Mo",
                "beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0","EUR":"0.8"}}}}}}}
    });
    let bytes = test_ok(serde_json::to_vec(&source));
    let index = test_ok(ingest_offer_file(Partition::Aws, region.clone(), &bytes));
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("usagetype", "RDS:GP3-Storage"),
        ("databaseEngine", "MySQL"),
        ("deploymentOption", "Single-AZ"),
    ];
    let resolved = test_ok(resolve_rate(
        &index,
        RateQuery {
            region: &region,
            sku: "S",
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: "S.dim",
            currency,
            at: PriceInstant::midnight(date),
            tier: 0,
        },
    ));
    assess_resolved_observation(input.evidence, &region, Some(resolved))
}

#[cfg(not(inventory_verus))]
fn evidence_only() -> AssessmentInput {
    let input = AssessmentInput {
        evidence: RdsEvidence {
            kind: ResourceKind::TemporaryRdsClone,
            resource_digest: Some(SUBJECT),
            region_digest: Some(Sha256::digest("us-east-1".as_bytes()).into()),
            state: Some(DbState::Available),
            clone_marker: Some(CloneMarker {
                source: CloneMarkerSource::TemporaryCloneTag,
                is_temporary_clone: true,
            }),
            expiry: Some(ExpiryEvidence {
                expires_at: BASE_TIME,
                observed_at: BASE_TIME,
                observed_through: BASE_TIME
                    + POLICY.lookback_seconds
                    + POLICY.expiry_threshold_seconds,
                source: ExpirySource::TemporaryCloneExpiresAtTag,
            }),
            observation: Some(ObservationInterval {
                started_at: BASE_TIME,
                ended_at: BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds,
                complete: true,
            }),
            dependency_scope: Some(DependencyScope {
                resource_digest: SUBJECT,
                scope_digest: [10; 32],
                observed_through: BASE_TIME
                    + POLICY.lookback_seconds
                    + POLICY.expiry_threshold_seconds,
                complete: true,
                dependent_count: 0,
            }),
            allocated_storage_gib: Some(10),
            storage_type: Some(StorageType::Gp3),
            database_engine: Some(DatabaseEngine::MySql),
            deployment: Some(Deployment::Instance),
            deletion_protection: Some(false),
            retention_until: Some(0),
        },
        price: None,
    };
    input
}

#[cfg(not(inventory_verus))]
fn valid() -> AssessmentInput {
    evidence_only()
}

fn priced_valid() -> AssessmentInput {
    let input = evidence_only();
    let result = resolved_consumer(input, crate::prices::p01::Currency::USD);
    assert_eq!(result.publication().len(), 1);
    AssessmentInput {
        evidence: input.evidence,
        price: Some(test_ref(result.items().checked_first().price.as_ref()).to_owned()),
    }
}

fn priced() -> Classification {
    Classification::Priced {
        monthly_savings_micros: POLICY.monthly_threshold_micros,
        guidance: Guidance::ReviewAndCleanupEligible,
    }
}

#[test]
fn public_boundary_prices_only_the_expired_clone_and_repeats_stably() {
    let accepted = priced_valid();
    assert_eq!(classify(accepted.evidence, accepted.price), priced());
    let quote = test_some(accepted.price);
    assert_ne!(quote.source_digest(), [0; 32]);
    let first = assess_batch(&[accepted]);
    let second = assess_batch(&[accepted]);
    assert_eq!(first, second);
    assert_eq!(first.len(), 1);
    assert_eq!(first.checked_first().check, CheckId::ExpiredTemporaryClone);
    assert_eq!(first.checked_first().subject_digest, Some(SUBJECT));
    assert_eq!(first.checked_first().evidence, Some(accepted.evidence));
    assert_eq!(first.checked_first().price, accepted.price);
    assert_eq!(first.checked_first().classification, priced());
    let consumer = project_consumer(&[accepted]);
    assert_eq!(consumer.items().len(), 1);
    assert_eq!(consumer.publication().len(), 1);
    assert_eq!(
        consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        consumer.publication().checked_first().subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        consumer.publication().checked_first().evidence,
        Some(accepted.evidence)
    );
    assert_eq!(consumer.publication().checked_first().price, accepted.price);
    assert_eq!(
        consumer.publication().checked_first().classification,
        priced()
    );
    assert_eq!(
        CheckId::ExpiredTemporaryClone.as_str(),
        "wrds08.expired_temporary_clone"
    );
    assert_eq!(POLICIES.len(), 1);
    let policy = &POLICIES.checked_first();
    assert_eq!(policy.id, CheckId::ExpiredTemporaryClone);
    assert_eq!(policy.eligible_kind, ResourceKind::TemporaryRdsClone);
    assert_eq!(
        policy.aws_source,
        "rds:DescribeDBInstances + rds:ListTagsForResource + complete dependency scope"
    );
    assert_eq!(policy.quantity_unit, "GB-month");
    assert_eq!(
        policy.evidenced_signal,
        "temporary-clone-expires-at tag is at least 30 days old"
    );
    assert_eq!(policy.expiry_threshold_seconds, EXPIRY_THRESHOLD_SECONDS);
    assert_eq!(policy.lookback_seconds, LOOKBACK_SECONDS);
    assert_eq!(
        policy.exclusions,
        "active/not-yet-expired clone, dependent resources, protected DB, active retention"
    );
    assert_eq!(
        policy.remediation,
        "review the clone and dependencies, then remove only if unprotected and retention has ended"
    );
    assert_eq!(EXPIRY_TAG_NAME, "temporary-clone-expires-at");
}

#[test]
fn missing_required_facts_are_unknown_and_active_examples_do_not_match() {
    let accepted = priced_valid();
    let mut missing_marker = accepted;
    missing_marker.evidence.clone_marker = None;
    assert_eq!(
        classify(missing_marker.evidence, missing_marker.price),
        Classification::NotAssessed(NotAssessedReason::MissingCloneMarker)
    );
    let missing_marker_consumer = project_consumer(&[missing_marker]);
    assert_eq!(missing_marker_consumer.items().len(), 1);
    assert_eq!(
        missing_marker_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        missing_marker_consumer
            .items()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert!(missing_marker_consumer.publication().is_empty());
    assert_eq!(
        missing_marker_consumer.items().checked_first().evidence,
        Some(missing_marker.evidence)
    );
    assert_eq!(
        missing_marker_consumer
            .items()
            .checked_first()
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingCloneMarker)
    );
    let mut incomplete_interval_input = accepted;
    test_some(incomplete_interval_input.evidence.observation.as_mut()).complete = false;
    let incomplete_interval_consumer = project_consumer(&[incomplete_interval_input]);
    assert_eq!(incomplete_interval_consumer.items().len(), 1);
    assert_eq!(
        incomplete_interval_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        incomplete_interval_consumer
            .items()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        incomplete_interval_consumer
            .items()
            .checked_first()
            .evidence,
        Some(incomplete_interval_input.evidence)
    );
    assert!(incomplete_interval_consumer.publication().is_empty());
    assert_eq!(
        incomplete_interval_consumer
            .items()
            .checked_first()
            .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval)
    );
    let mut incomplete_interval = accepted.evidence;
    let mut future_source = test_some(accepted.price);
    future_source.source_date = (2030, 1, 1);
    assert_eq!(
        classify(accepted.evidence, Some(future_source)),
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );
    if let Some(interval) = incomplete_interval.observation.as_mut() {
        interval.complete = false;
    }
    assert_eq!(
        classify(incomplete_interval, accepted.price),
        Classification::NotAssessed(NotAssessedReason::InvalidObservationInterval)
    );
    let mut missing_interval_input = accepted;
    missing_interval_input.evidence.observation = None;
    let missing_interval_consumer = project_consumer(&[missing_interval_input]);
    assert_eq!(missing_interval_consumer.items().len(), 1);
    assert_eq!(
        missing_interval_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        missing_interval_consumer
            .items()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        missing_interval_consumer.items().checked_first().evidence,
        Some(missing_interval_input.evidence)
    );
    assert!(missing_interval_consumer.publication().is_empty());
    assert_eq!(
        missing_interval_consumer
            .items()
            .checked_first()
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    let mut missing_interval = accepted.evidence;
    missing_interval.observation = None;
    assert_eq!(
        classify(missing_interval, accepted.price),
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    let mut missing_scope_input = accepted;
    missing_scope_input.evidence.dependency_scope = None;
    let missing_scope_consumer = project_consumer(&[missing_scope_input]);
    assert_eq!(missing_scope_consumer.items().len(), 1);
    assert_eq!(
        missing_scope_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        missing_scope_consumer
            .items()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        missing_scope_consumer.items().checked_first().evidence,
        Some(missing_scope_input.evidence)
    );
    assert!(missing_scope_consumer.publication().is_empty());
    assert_eq!(
        missing_scope_consumer
            .items()
            .checked_first()
            .classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    let mut missing_scope = accepted.evidence;
    missing_scope.dependency_scope = None;
    assert_eq!(
        classify(missing_scope, accepted.price),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    let mut active = accepted.evidence;
    active.expiry = Some(ExpiryEvidence {
        expires_at: BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds,
        observed_at: BASE_TIME,
        observed_through: BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds,
        source: ExpirySource::TemporaryCloneExpiresAtTag,
    });
    assert_eq!(
        classify(active, accepted.price),
        Classification::NotEligible
    );
    let mut active_input = accepted;
    active_input.evidence.expiry = Some(ExpiryEvidence {
        expires_at: BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds,
        observed_at: BASE_TIME,
        observed_through: BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds,
        source: ExpirySource::TemporaryCloneExpiresAtTag,
    });
    let active_consumer = project_consumer(&[active_input]);
    assert_eq!(active_consumer.items().len(), 1);
    assert_eq!(
        active_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        active_consumer.items().checked_first().subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        active_consumer.items().checked_first().evidence,
        Some(active_input.evidence)
    );
    assert!(active_consumer.publication().is_empty());
    assert_eq!(
        active_consumer.items().checked_first().classification,
        Classification::NotEligible
    );
    let mut non_temporary = accepted.evidence;
    non_temporary.clone_marker = Some(CloneMarker {
        source: CloneMarkerSource::TemporaryCloneTag,
        is_temporary_clone: false,
    });
    assert_eq!(
        classify(non_temporary, accepted.price),
        Classification::NotEligible
    );
    let mut active_state = accepted.evidence;
    active_state.state = Some(DbState::Modifying);
    assert_eq!(
        classify(active_state, accepted.price),
        Classification::NotEligible
    );
    let mut active_state_input = accepted;
    active_state_input.evidence.state = Some(DbState::Modifying);
    let active_state_consumer = project_consumer(&[active_state_input]);
    assert_eq!(active_state_consumer.items().len(), 1);
    assert_eq!(
        active_state_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        active_state_consumer.items().checked_first().subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        active_state_consumer.items().checked_first().evidence,
        Some(active_state_input.evidence)
    );
    assert!(active_state_consumer.publication().is_empty());
    assert_eq!(
        active_state_consumer.items().checked_first().classification,
        Classification::NotEligible
    );
}

#[test]
fn adverse_case_after_success_cannot_reuse_a_prior_publication() {
    let accepted = priced_valid();
    assert_eq!(
        assess_batch(&[accepted]).checked_first().classification,
        priced()
    );
    let mut missing = accepted;
    missing.evidence.dependency_scope = None;
    let result = assess_batch(&[missing]);
    assert_eq!(result.len(), 1);
    assert_eq!(result.checked_first().check, CheckId::ExpiredTemporaryClone);
    assert_eq!(result.checked_first().subject_digest, Some(SUBJECT));
    assert_eq!(result.checked_first().evidence, Some(missing.evidence));
    assert_eq!(result.checked_first().price, missing.price);
    assert_eq!(
        result.checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
}

#[test]
fn each_missing_policy_fact_fails_closed_without_publication() {
    let accepted = valid();
    let cases = [
        (
            RdsEvidence {
                resource_digest: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingResourceIdentity,
        ),
        (
            RdsEvidence {
                region_digest: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingRegion,
        ),
        (
            RdsEvidence {
                state: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingLifecycle,
        ),
        (
            RdsEvidence {
                expiry: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingExpiry,
        ),
        (
            RdsEvidence {
                allocated_storage_gib: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingStorageQuantity,
        ),
        (
            RdsEvidence {
                storage_type: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingStorageType,
        ),
        (
            RdsEvidence {
                database_engine: None,
                ..accepted.evidence
            },
            NotAssessedReason::PriceBindingMismatch,
        ),
        (
            RdsEvidence {
                deployment: None,
                ..accepted.evidence
            },
            NotAssessedReason::PriceBindingMismatch,
        ),
        (
            RdsEvidence {
                deletion_protection: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingProtectionObservation,
        ),
        (
            RdsEvidence {
                retention_until: None,
                ..accepted.evidence
            },
            NotAssessedReason::MissingRetentionObservation,
        ),
    ];
    for (evidence, reason) in cases {
        let result = project_consumer(&[AssessmentInput {
            evidence,
            price: accepted.price,
        }]);
        assert!(result.publication().is_empty());
        assert_eq!(
            result.items().checked_first().classification,
            Classification::NotAssessed(reason)
        );
    }
}

#[test]
fn future_intraday_index_publication_is_rejected_at_same_date() {
    let mut input = evidence_only();
    test_some(input.evidence.observation.as_mut()).ended_at = 1_805_158_800;
    test_some(input.evidence.expiry.as_mut()).observed_through = 1_805_158_800;
    test_some(input.evidence.dependency_scope.as_mut()).observed_through = 1_805_158_800;
    let region = test_ok(inventory_core::inventory::Region::parse("us-east-1"));
    use crate::prices::p01::PriceDate;
    use crate::prices::p02::{PriceInstant, ingest_offer_file};
    use crate::prices::rate::{RateQuery, resolve_rate};
    use inventory_fleet_core::Partition;

    let quote = resolved_consumer(input, crate::prices::p01::Currency::USD);
    assert_eq!(quote.publication().len(), 1);

    let publication = serde_json::json!({
        "formatVersion":"v1.0", "publicationDate":"2027-03-16T23:00:00Z",
        "products":{"S":{"sku":"S","productFamily":"Database Storage","attributes":{
            "regionCode":"us-east-1","usagetype":"RDS:GP3-Storage",
            "databaseEngine":"MySQL","deploymentOption":"Single-AZ"}}},
        "terms":{"OnDemand":{"S":{"S.ondemand":{"sku":"S","offerTermCode":"ondemand",
            "effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.dim":{
                "rateCode":"S.dim","description":"DB storage","unit":"GB-Mo",
                "beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.0"}}}}}}}
    });
    let bytes = test_ok(serde_json::to_vec(&publication));
    let index = test_ok(ingest_offer_file(Partition::Aws, region.clone(), &bytes));
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("usagetype", "RDS:GP3-Storage"),
        ("databaseEngine", "MySQL"),
        ("deploymentOption", "Single-AZ"),
    ];
    let resolved = test_ok(resolve_rate(
        &index,
        RateQuery {
            region: &region,
            sku: "S",
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: "S.dim",
            currency: crate::prices::p01::Currency::USD,
            at: PriceInstant::midnight(test_ok(PriceDate::parse("2027-03-16"))),
            tier: 0,
        },
    ));
    let rejected = assess_resolved_observation(input.evidence, &region, Some(resolved));
    assert!(rejected.publication().is_empty());
    assert_eq!(
        rejected.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );
}

#[test]
fn non_usd_resolved_quote_is_unpriced() {
    let input = evidence_only();
    let result = resolved_consumer(input, crate::prices::p01::Currency::EUR);
    assert!(result.publication().is_empty());
    assert_eq!(
        result.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );
}

#[test]
fn price_that_cuts_over_before_observation_is_not_published() {
    let mut input = priced_valid();
    let price = test_some(input.price.as_mut());
    let interval = test_some(input.evidence.observation);
    price.effective_until = Some(interval.ended_at);

    let result = project_consumer(&[input]);
    assert!(result.publication().is_empty());
    assert_eq!(
        result.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );
}

#[test]
fn boundary_duplicate_and_protection_keep_claims_isolated() {
    let mut below_expiry_boundary = priced_valid();
    if let Some(expiry) = below_expiry_boundary.evidence.expiry.as_mut() {
        expiry.expires_at += 1;
    }
    assert_eq!(
        classify(below_expiry_boundary.evidence, below_expiry_boundary.price),
        Classification::NotEligible
    );
    let below_expiry_consumer = project_consumer(&[below_expiry_boundary]);
    assert_eq!(below_expiry_consumer.items().len(), 1);
    assert_eq!(
        below_expiry_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        below_expiry_consumer.items().checked_first().subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        below_expiry_consumer.items().checked_first().evidence,
        Some(below_expiry_boundary.evidence)
    );
    assert!(below_expiry_consumer.publication().is_empty());
    assert_eq!(
        below_expiry_consumer.items().checked_first().classification,
        Classification::NotEligible
    );
    let mut at_expiry_boundary = priced_valid();
    let ended = BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds;
    if let Some(expiry) = at_expiry_boundary.evidence.expiry.as_mut() {
        expiry.expires_at = ended - POLICY.expiry_threshold_seconds;
        expiry.observed_through = ended;
    }
    assert_eq!(
        classify(at_expiry_boundary.evidence, at_expiry_boundary.price),
        priced()
    );
    let at_expiry_consumer = project_consumer(&[at_expiry_boundary]);
    assert_eq!(at_expiry_consumer.items().len(), 1);
    assert_eq!(at_expiry_consumer.publication().len(), 1);
    assert_eq!(
        at_expiry_consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        at_expiry_consumer
            .publication()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        at_expiry_consumer.publication().checked_first().evidence,
        Some(at_expiry_boundary.evidence)
    );
    assert_eq!(
        at_expiry_consumer
            .publication()
            .checked_first()
            .classification,
        priced()
    );
    let mut above_expiry_boundary = priced_valid();
    if let Some(expiry) = above_expiry_boundary.evidence.expiry.as_mut() {
        expiry.expires_at -= 1;
    }
    assert_eq!(
        classify(above_expiry_boundary.evidence, above_expiry_boundary.price),
        priced()
    );
    let above_expiry_consumer = project_consumer(&[above_expiry_boundary]);
    assert_eq!(above_expiry_consumer.items().len(), 1);
    assert_eq!(above_expiry_consumer.publication().len(), 1);
    assert_eq!(
        above_expiry_consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        above_expiry_consumer
            .publication()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        above_expiry_consumer.publication().checked_first().evidence,
        Some(above_expiry_boundary.evidence)
    );
    assert_eq!(
        above_expiry_consumer
            .publication()
            .checked_first()
            .classification,
        priced()
    );
    let mut at_threshold = priced_valid();
    assert_eq!(
        classify(at_threshold.evidence, at_threshold.price),
        priced()
    );
    let at_threshold_consumer = project_consumer(&[at_threshold]);
    assert_eq!(at_threshold_consumer.items().len(), 1);
    assert_eq!(at_threshold_consumer.publication().len(), 1);
    assert_eq!(
        at_threshold_consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        at_threshold_consumer
            .publication()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        at_threshold_consumer.publication().checked_first().evidence,
        Some(at_threshold.evidence)
    );
    assert_eq!(
        at_threshold_consumer
            .publication()
            .checked_first()
            .classification,
        priced()
    );

    at_threshold.evidence.allocated_storage_gib = Some(9);
    assert_eq!(
        classify(at_threshold.evidence, at_threshold.price),
        Classification::BelowThreshold {
            monthly_cost_micros: 9_000_000
        }
    );
    let below_threshold_consumer = project_consumer(&[at_threshold]);
    assert_eq!(below_threshold_consumer.items().len(), 1);
    assert_eq!(
        below_threshold_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        below_threshold_consumer
            .items()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        below_threshold_consumer.items().checked_first().evidence,
        Some(at_threshold.evidence)
    );
    assert!(below_threshold_consumer.publication().is_empty());
    assert_eq!(
        below_threshold_consumer
            .items()
            .checked_first()
            .classification,
        Classification::BelowThreshold {
            monthly_cost_micros: 9_000_000
        }
    );

    at_threshold.evidence.allocated_storage_gib = Some(11);
    assert_eq!(
        classify(at_threshold.evidence, at_threshold.price),
        Classification::Priced {
            monthly_savings_micros: 11_000_000,
            guidance: Guidance::ReviewAndCleanupEligible,
        }
    );
    let above_threshold_consumer = project_consumer(&[at_threshold]);
    assert_eq!(above_threshold_consumer.items().len(), 1);
    assert_eq!(above_threshold_consumer.publication().len(), 1);
    assert_eq!(
        above_threshold_consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        above_threshold_consumer
            .publication()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        above_threshold_consumer
            .publication()
            .checked_first()
            .evidence,
        Some(at_threshold.evidence)
    );
    assert_eq!(
        above_threshold_consumer
            .publication()
            .checked_first()
            .classification,
        Classification::Priced {
            monthly_savings_micros: 11_000_000,
            guidance: Guidance::ReviewAndCleanupEligible,
        }
    );

    let mut protected = priced_valid();
    protected.evidence.deletion_protection = Some(true);
    assert_eq!(
        classify(protected.evidence, protected.price),
        Classification::Priced {
            monthly_savings_micros: POLICY.monthly_threshold_micros,
            guidance: Guidance::BlockedByProtection,
        }
    );
    let protected_consumer = project_consumer(&[protected]);
    assert_eq!(protected_consumer.items().len(), 1);
    assert_eq!(protected_consumer.publication().len(), 1);
    assert_eq!(
        protected_consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        protected_consumer
            .publication()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        protected_consumer.publication().checked_first().evidence,
        Some(protected.evidence)
    );
    assert_eq!(
        protected_consumer
            .publication()
            .checked_first()
            .classification,
        Classification::Priced {
            monthly_savings_micros: POLICY.monthly_threshold_micros,
            guidance: Guidance::BlockedByProtection,
        }
    );
    let mut retained = priced_valid();
    retained.evidence.retention_until =
        Some(BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds + 1);
    assert_eq!(
        classify(retained.evidence, retained.price),
        Classification::Priced {
            monthly_savings_micros: POLICY.monthly_threshold_micros,
            guidance: Guidance::BlockedByRetention,
        }
    );
    let retained_consumer = project_consumer(&[retained]);
    assert_eq!(retained_consumer.items().len(), 1);
    assert_eq!(retained_consumer.publication().len(), 1);
    assert_eq!(
        retained_consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        retained_consumer
            .publication()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        retained_consumer.publication().checked_first().evidence,
        Some(retained.evidence)
    );
    assert_eq!(
        retained_consumer
            .publication()
            .checked_first()
            .classification,
        Classification::Priced {
            monthly_savings_micros: POLICY.monthly_threshold_micros,
            guidance: Guidance::BlockedByRetention,
        }
    );

    let duplicate_input = priced_valid();
    let duplicate = assess_batch(&[duplicate_input, duplicate_input]);
    assert_eq!(duplicate.len(), 1);
    assert_eq!(
        duplicate.checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(duplicate.checked_first().subject_digest, Some(SUBJECT));
    assert_eq!(
        duplicate.checked_first().evidence,
        Some(duplicate_input.evidence)
    );
    assert_eq!(duplicate.checked_first().classification, priced());
    let duplicate_consumer = project_consumer(&[duplicate_input, duplicate_input]);
    assert_eq!(duplicate_consumer.items().len(), 1);
    assert_eq!(duplicate_consumer.publication().len(), 1);
    assert_eq!(
        duplicate_consumer.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        duplicate_consumer
            .publication()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        duplicate_consumer.publication().checked_first().evidence,
        Some(duplicate_input.evidence)
    );

    let mut incomplete_scope = priced_valid();
    test_some(incomplete_scope.evidence.dependency_scope.as_mut()).complete = false;
    assert_eq!(
        classify(incomplete_scope.evidence, incomplete_scope.price),
        Classification::NotAssessed(NotAssessedReason::InvalidDependencyScope)
    );
    let incomplete_scope_consumer = project_consumer(&[incomplete_scope]);
    assert_eq!(incomplete_scope_consumer.items().len(), 1);
    assert_eq!(
        incomplete_scope_consumer.items().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        incomplete_scope_consumer
            .items()
            .checked_first()
            .subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        incomplete_scope_consumer.items().checked_first().evidence,
        Some(incomplete_scope.evidence)
    );
    assert!(incomplete_scope_consumer.publication().is_empty());
    assert_eq!(
        incomplete_scope_consumer
            .items()
            .checked_first()
            .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidDependencyScope)
    );
}

#[test]
fn resolved_consumer_rejects_quote_then_recovers_with_indexed_usd_rate() {
    let input = evidence_only();
    let initial = resolved_consumer(input, crate::prices::p01::Currency::USD);
    assert_eq!(initial.publication().len(), 1);

    let rejected = resolved_consumer(input, crate::prices::p01::Currency::EUR);
    assert!(rejected.publication().is_empty());
    assert_eq!(
        rejected.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );

    let recovered = resolved_consumer(input, crate::prices::p01::Currency::USD);
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(
        recovered.publication().checked_first().classification,
        priced()
    );
}

#[test]
fn consumer_projection_has_no_stale_publication_and_recovers_after_rejection() {
    let accepted = priced_valid();
    let published = project_consumer(&[accepted]);
    assert_eq!(published.items().len(), 1);
    assert_eq!(published.publication(), published.items());
    assert_eq!(
        published.publication().checked_first().check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(
        published.publication().checked_first().evidence,
        Some(accepted.evidence)
    );
    assert_eq!(
        published.publication().checked_first().classification,
        priced()
    );

    let mut missing = accepted;
    missing.evidence.observation = None;
    let rejected = project_consumer(&[missing]);
    assert!(rejected.publication().is_empty());
    assert_eq!(
        rejected.items().checked_first().subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(
        rejected.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );

    let recovered = project_consumer(&[accepted]);
    assert_eq!(recovered, published);

    let mut active = accepted;
    if let Some(expiry) = active.evidence.expiry.as_mut() {
        expiry.expires_at += POLICY.lookback_seconds + POLICY.expiry_threshold_seconds + 1;
    }
    let counterexample = project_consumer(&[active]);
    assert!(counterexample.publication().is_empty());
    assert_eq!(
        counterexample.items().checked_first().classification,
        Classification::NotEligible
    );
    assert_eq!(project_consumer(&[accepted]), published);
}

#[test]
fn consumer_projection_isolates_unpriced_subjects_from_priced_publication() {
    let accepted = priced_valid();
    let mut missing = priced_valid();
    missing.evidence.resource_digest = Some([70; 32]);
    missing.evidence.dependency_scope = None;
    test_some(missing.price.as_mut()).resource_digest = [70; 32];
    let mixed = project_consumer(&[accepted, missing]);
    assert_eq!(mixed.items().len(), 2);
    assert_eq!(mixed.publication().len(), 1);
    assert_eq!(
        mixed.publication().checked_first().subject_digest,
        Some(SUBJECT)
    );
    assert_eq!(mixed.items().checked_get(1).subject_digest, Some([70; 32]));
    assert_eq!(
        mixed.items().checked_get(1).classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
}

#[test]
fn indexed_quote_evidence_retains_provenance_and_exact_resource_scope() {
    let quote = test_some(priced_valid().price);
    assert_ne!(quote.source_digest(), [0; 32]);
    assert_eq!(quote.source_date(), (2026, 3, 1));
    assert!(quote.effective_date() <= quote.source_date());
    assert_eq!(quote.effective_date(), (2026, 1, 1));
    assert_eq!(quote.currency(), *b"USD");
    assert_eq!(quote.unit(), PriceUnit::GbMonth);
    assert_eq!(quote.usd_micros_per_unit(), Some(1_000_000));
    assert_eq!(quote.resource_digest(), SUBJECT);
    let expected_region_digest: [u8; 32] = Sha256::digest(b"us-east-1").into();
    assert_eq!(quote.region_digest(), expected_region_digest);
    assert_eq!(quote.scope_digest(), [10; 32]);
    assert_ne!(quote.storage_type(), StorageType::Gp2);
    assert_eq!(classify(valid().evidence, Some(quote)), priced());
}

#[test]
fn unavailable_price_and_mismatched_price_binding_are_not_assessed() {
    let accepted = valid();
    let quoted = priced_valid();
    let no_quote = project_consumer(&[AssessmentInput {
        price: None,
        ..accepted
    }]);
    assert!(no_quote.publication().is_empty());
    assert_eq!(
        no_quote.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );

    let mut wrong_region = test_some(quoted.price);
    wrong_region.region_digest = [12; 32];
    let mismatch = project_consumer(&[AssessmentInput {
        evidence: quoted.evidence,
        price: Some(wrong_region),
    }]);
    assert!(mismatch.publication().is_empty());
    assert_eq!(
        mismatch.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );

    let mut wrong_scope = test_some(quoted.price);
    wrong_scope.scope_digest = [11; 32];
    let mismatch = project_consumer(&[AssessmentInput {
        evidence: quoted.evidence,
        price: Some(wrong_scope),
    }]);
    assert!(mismatch.publication().is_empty());
    assert_eq!(
        mismatch.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );

    let mut wrong_date = test_some(quoted.price);
    wrong_date.effective_date = (2026, 4, 1);
    let mismatch = project_consumer(&[AssessmentInput {
        evidence: quoted.evidence,
        price: Some(wrong_date),
    }]);
    assert!(mismatch.publication().is_empty());
    assert_eq!(
        mismatch.items().checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );
}

#[cfg(not(inventory_verus))]
proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(8_208),
        ..ProptestConfig::default()
    })]

    #[test]
    fn bounded_cost_and_conflicting_duplicate_order_are_stable(
        quantity in 1i128..=20,
        delta in 1i64..=1_000,
    ) {
        let mut accepted = priced_valid();
        accepted.evidence.allocated_storage_gib = Some(quantity);
        test_some(accepted.price.as_mut()).usd_micros_per_unit = Some(1_000_000);
        let single = project_consumer(&[accepted]);
        prop_assert_eq!(single.items().len(), 1, "one subject must produce one item");
        prop_assert_eq!(single.items().checked_first().check, CheckId::ExpiredTemporaryClone, "the policy id must be stable");
        prop_assert_eq!(single.items().checked_first().subject_digest, Some(SUBJECT), "the subject binding must survive projection");
        prop_assert_eq!(single.items().checked_first().evidence, Some(accepted.evidence), "accepted evidence must be retained");
        if quantity >= 10 {
            prop_assert_eq!(single.publication().len(), 1, "only priced components publish");
            prop_assert_eq!(single.publication().checked_first().classification, Classification::Priced {
                monthly_savings_micros: quantity * 1_000_000,
                guidance: Guidance::ReviewAndCleanupEligible,
            }, "priced component and cleanup guidance must remain exact");
        } else {
            prop_assert!(single.publication().is_empty(), "below-threshold evidence must not publish");
            prop_assert_eq!(single.items().checked_first().classification, Classification::BelowThreshold {
                monthly_cost_micros: quantity * 1_000_000,
            }, "below-threshold component must not publish savings");
        }

        let mut conflicting = accepted;
        test_some(conflicting.evidence.expiry.as_mut()).expires_at += delta;

        let forward = project_consumer(&[accepted, conflicting]);
        let reverse = project_consumer(&[conflicting, accepted]);
        for result in [&forward, &reverse] {
            prop_assert_eq!(result.items().len(), 1, "conflicting evidence remains one subject-local item");
            prop_assert_eq!(result.publication().len(), 0, "conflicting evidence must not publish");
            let item = &result.items().checked_first();
            prop_assert_eq!(item.check, CheckId::ExpiredTemporaryClone, "the policy id must remain stable");
            prop_assert_eq!(item.subject_digest, Some(SUBJECT), "the conflicting subject must remain identified");
            prop_assert_eq!(item.evidence, None, "conflicting evidence must be withheld");
            prop_assert_eq!(item.price, None, "conflicting price evidence must be withheld");
            prop_assert_eq!(
                item.classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence),
                "conflicting duplicate evidence must erase the prior result"
            );
        }
        prop_assert_eq!(&forward, &reverse, "duplicate order must not affect the public result");
    }
}

#[test]
fn duplicate_conflict_and_unbound_rates_fail_closed() {
    let good = valid();
    let mut missing = good;
    missing.evidence.observation = None;
    let conflict = assess_batch(&[good, missing]);
    assert_eq!(conflict.len(), 1);
    assert_eq!(
        conflict.checked_first().classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence)
    );

    let mut unresolved = priced_valid();
    test_some(unresolved.price.as_mut()).usd_micros_per_unit = None;
    assert_eq!(
        classify(unresolved.evidence, unresolved.price),
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );
}
