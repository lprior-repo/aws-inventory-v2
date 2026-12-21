use super::*;
#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};

const SUBJECT: [u8; 32] = [7; 32];
const BASE_TIME: i64 = 1_800_000_000;

#[cfg(not(inventory_verus))]
fn resolved_consumer(
    input: AssessmentInput,
    currency: crate::prices::p01::Currency,
) -> ConsumerAssessment {
    use crate::prices::p01::PriceDate;
    use crate::prices::p02::{PriceInstant, ingest_offer_file};
    use crate::prices::rate::{RateQuery, resolve_rate};
    use inventory_fleet_core::Partition;
    let region = inventory_core::inventory::Region::parse("us-east-1").unwrap();
    let date = PriceDate::parse("2026-03-01").unwrap();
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
    let bytes = serde_json::to_vec(&source).unwrap();
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes).unwrap();
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("usagetype", "RDS:GP3-Storage"),
        ("databaseEngine", "MySQL"),
        ("deploymentOption", "Single-AZ"),
    ];
    let resolved = resolve_rate(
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
    )
    .unwrap();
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
        price: result.items()[0].price,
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
    let quote = accepted.price.unwrap();
    assert_ne!(quote.source_digest(), [0; 32]);
    let first = assess_batch(&[accepted]);
    let second = assess_batch(&[accepted]);
    assert_eq!(first, second);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].check, CheckId::ExpiredTemporaryClone);
    assert_eq!(first[0].classification, priced());
    assert_eq!(
        CheckId::ExpiredTemporaryClone.as_str(),
        "wrds08.expired_temporary_clone"
    );
    assert_eq!(POLICIES.len(), 1);
    let policy = &POLICIES[0];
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
    let accepted = valid();
    let mut missing_marker = accepted.evidence;
    missing_marker.clone_marker = None;
    assert_eq!(
        classify(missing_marker, accepted.price),
        Classification::NotAssessed(NotAssessedReason::MissingCloneMarker)
    );
    let mut incomplete_interval = accepted.evidence;
    let mut future_source = accepted.price.unwrap();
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
    let mut missing_interval = accepted.evidence;
    missing_interval.observation = None;
    assert_eq!(
        classify(missing_interval, accepted.price),
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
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
}

#[test]
fn adverse_case_after_success_cannot_reuse_a_prior_publication() {
    let accepted = valid();
    assert_eq!(assess_batch(&[accepted])[0].classification, priced());
    let mut missing = accepted;
    missing.evidence.dependency_scope = None;
    let result = assess_batch(&[missing]);
    assert_eq!(result.len(), 1);
    assert_eq!(
        result[0].classification,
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
            result.items()[0].classification,
            Classification::NotAssessed(reason)
        );
    }
}

#[test]
fn future_intraday_index_publication_is_rejected_at_same_date() {
    let mut input = evidence_only();
    input.evidence.observation.as_mut().unwrap().ended_at = 1_805_158_800; // 2027-03-16T01:00:00Z
    input.evidence.expiry.as_mut().unwrap().observed_through = 1_805_158_800;
    input
        .evidence
        .dependency_scope
        .as_mut()
        .unwrap()
        .observed_through = 1_805_158_800;
    let region = inventory_core::inventory::Region::parse("us-east-1").unwrap();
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
    let bytes = serde_json::to_vec(&publication).unwrap();
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes).unwrap();
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("usagetype", "RDS:GP3-Storage"),
        ("databaseEngine", "MySQL"),
        ("deploymentOption", "Single-AZ"),
    ];
    let resolved = resolve_rate(
        &index,
        RateQuery {
            region: &region,
            sku: "S",
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: "S.dim",
            currency: crate::prices::p01::Currency::USD,
            at: PriceInstant::midnight(PriceDate::parse("2027-03-16").unwrap()),
            tier: 0,
        },
    )
    .unwrap();
    let rejected = assess_resolved_observation(input.evidence, &region, Some(resolved));
    assert!(rejected.publication().is_empty());
    assert_eq!(
        rejected.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );
}

#[test]
fn non_usd_resolved_quote_is_unpriced() {
    let input = evidence_only();
    let result = resolved_consumer(input, crate::prices::p01::Currency::EUR);
    assert!(result.publication().is_empty());
    assert_eq!(
        result.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );
}

#[test]
fn price_that_cuts_over_before_observation_is_not_published() {
    let mut input = valid();
    let Some(price) = input.price.as_mut() else {
        panic!("fixture has a resolved quote");
    };
    let interval = input.evidence.observation.unwrap();
    price.effective_until = Some(interval.ended_at);

    let result = project_consumer(&[input]);
    assert!(result.publication().is_empty());
    assert_eq!(
        result.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );
}

#[test]
fn boundary_duplicate_and_protection_keep_claims_isolated() {
    let mut below_expiry_boundary = valid();
    if let Some(expiry) = below_expiry_boundary.evidence.expiry.as_mut() {
        expiry.expires_at += 1;
    }
    assert_eq!(
        classify(below_expiry_boundary.evidence, below_expiry_boundary.price),
        Classification::NotEligible
    );
    let mut at_expiry_boundary = valid();
    let ended = BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds;
    if let Some(expiry) = at_expiry_boundary.evidence.expiry.as_mut() {
        expiry.expires_at = ended - POLICY.expiry_threshold_seconds;
        expiry.observed_through = ended;
    }
    assert_eq!(
        classify(at_expiry_boundary.evidence, at_expiry_boundary.price),
        priced()
    );
    let mut above_expiry_boundary = valid();
    if let Some(expiry) = above_expiry_boundary.evidence.expiry.as_mut() {
        expiry.expires_at -= 1;
    }
    assert_eq!(
        classify(above_expiry_boundary.evidence, above_expiry_boundary.price),
        priced()
    );
    let mut at_threshold = valid();
    assert_eq!(
        classify(at_threshold.evidence, at_threshold.price),
        priced()
    );
    at_threshold.evidence.allocated_storage_gib = Some(9);
    assert_eq!(
        classify(at_threshold.evidence, at_threshold.price),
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

    let mut protected = valid();
    protected.evidence.deletion_protection = Some(true);
    assert_eq!(
        classify(protected.evidence, protected.price),
        Classification::Priced {
            monthly_savings_micros: POLICY.monthly_threshold_micros,
            guidance: Guidance::BlockedByProtection,
        }
    );
    let mut retained = valid();
    retained.evidence.retention_until =
        Some(BASE_TIME + POLICY.lookback_seconds + POLICY.expiry_threshold_seconds + 1);
    assert_eq!(
        classify(retained.evidence, retained.price),
        Classification::Priced {
            monthly_savings_micros: POLICY.monthly_threshold_micros,
            guidance: Guidance::BlockedByRetention,
        }
    );

    let duplicate = assess_batch(&[valid(), valid()]);
    assert_eq!(duplicate.len(), 1);
    assert_eq!(duplicate[0].classification, priced());
    let duplicate_consumer = project_consumer(&[valid(), valid()]);
    assert_eq!(duplicate_consumer.items().len(), 1);
    assert_eq!(duplicate_consumer.publication().len(), 1);

    let mut incomplete_scope = valid();
    incomplete_scope
        .evidence
        .dependency_scope
        .as_mut()
        .map(|scope| scope.complete = false);
    assert_eq!(
        classify(incomplete_scope.evidence, incomplete_scope.price),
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
        rejected.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );

    let recovered = resolved_consumer(input, crate::prices::p01::Currency::USD);
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(recovered.publication()[0].classification, priced());
}

#[test]
fn consumer_projection_has_no_stale_publication_and_recovers_after_rejection() {
    let accepted = priced_valid();
    let published = project_consumer(&[accepted]);
    assert_eq!(published.items().len(), 1);
    assert_eq!(published.publication(), published.items());
    assert_eq!(
        published.publication()[0].check,
        CheckId::ExpiredTemporaryClone
    );
    assert_eq!(published.publication()[0].evidence, Some(accepted.evidence));
    assert_eq!(published.publication()[0].classification, priced());

    let mut missing = accepted;
    missing.evidence.observation = None;
    let rejected = project_consumer(&[missing]);
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.items()[0].subject_digest, Some(SUBJECT));
    assert_eq!(
        rejected.items()[0].classification,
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
        counterexample.items()[0].classification,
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
    if let Some(price) = missing.price.as_mut() {
        price.resource_digest = [70; 32];
    }
    let mixed = project_consumer(&[accepted, missing]);
    assert_eq!(mixed.items().len(), 2);
    assert_eq!(mixed.publication().len(), 1);
    assert_eq!(mixed.publication()[0].subject_digest, Some(SUBJECT));
    assert_eq!(mixed.items()[1].subject_digest, Some([70; 32]));
    assert_eq!(
        mixed.items()[1].classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
}

#[test]
fn indexed_quote_evidence_retains_provenance_and_exact_resource_scope() {
    let quote = priced_valid().price.unwrap();
    assert_ne!(quote.source_digest(), [0; 32]);
    assert_eq!(quote.source_date(), (2026, 3, 1));
    assert!(quote.effective_date() <= quote.source_date());
    assert_eq!(quote.effective_date(), (2026, 1, 1));
    assert_eq!(quote.currency(), *b"USD");
    assert_eq!(quote.unit(), PriceUnit::GbMonth);
    assert_eq!(quote.usd_micros_per_unit(), Some(1_000_000));
    assert_eq!(quote.resource_digest(), SUBJECT);
    assert_eq!(
        quote.region_digest(),
        Sha256::digest("us-east-1".as_bytes()).into()
    );
    assert_eq!(quote.scope_digest(), [10; 32]);
    assert_ne!(quote.storage_type(), StorageType::Gp2);
    assert_eq!(classify(valid().evidence, Some(quote)), priced());
}

#[test]
fn unavailable_price_and_mismatched_price_binding_are_not_assessed() {
    let accepted = valid();
    let no_quote = project_consumer(&[AssessmentInput {
        price: None,
        ..accepted
    }]);
    assert!(no_quote.publication().is_empty());
    assert_eq!(
        no_quote.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );

    let mut wrong_region = accepted.price.unwrap();
    wrong_region.region_digest = [12; 32];
    let mismatch = project_consumer(&[AssessmentInput {
        price: Some(wrong_region),
        ..accepted
    }]);
    assert!(mismatch.publication().is_empty());
    assert_eq!(
        mismatch.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );

    let mut wrong_scope = accepted.price.unwrap();
    wrong_scope.scope_digest = [11; 32];
    let mismatch = project_consumer(&[AssessmentInput {
        price: Some(wrong_scope),
        ..accepted
    }]);
    assert!(mismatch.publication().is_empty());
    assert_eq!(
        mismatch.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );

    let mut wrong_date = accepted.price.unwrap();
    wrong_date.effective_date = (2026, 4, 1);
    let mismatch = project_consumer(&[AssessmentInput {
        price: Some(wrong_date),
        ..accepted
    }]);
    assert!(mismatch.publication().is_empty());
    assert_eq!(
        mismatch.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::PriceBindingMismatch)
    );
}

#[test]
fn duplicate_conflict_and_unbound_rates_fail_closed() {
    let good = valid();
    let mut missing = good;
    missing.evidence.observation = None;
    let conflict = assess_batch(&[good, missing]);
    assert_eq!(conflict.len(), 1);
    assert_eq!(
        conflict[0].classification,
        Classification::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence)
    );

    let mut unresolved = valid();
    if let Some(price) = unresolved.price.as_mut() {
        price.usd_micros_per_unit = None;
    }
    assert_eq!(
        classify(unresolved.evidence, unresolved.price),
        Classification::NotAssessed(NotAssessedReason::MissingPrice)
    );
}
