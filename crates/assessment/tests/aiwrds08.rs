#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, EvidenceReference, ReasonCode,
};
use inventory_assessment::evidence::status::SectionStatus;
use inventory_assessment::evidence::view::{ResourceDenominator, ScopeDenominator};
use inventory_assessment::prices::p01::{Currency, PriceDate};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_assessment::report::csv::savings::{SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE};
use inventory_assessment::report::redaction::{RedactionCategory, RedactionPolicy};
use inventory_assessment::waste::wrds08::consumer::{
    Disposition, EconomicEffect, FindingClass, PublishError, UnpricedObservation, publish_unpriced,
};
use inventory_assessment::waste::wrds08::{
    AssessmentInput, CheckId, Classification, CloneMarker, CloneMarkerSource, DatabaseEngine,
    DbState, DependencyScope, Deployment, EXPIRY_THRESHOLD_SECONDS, ExpiryEvidence, ExpirySource,
    Guidance, NoSavingsReason, NotAssessedReason, ObservationInterval, POLICY, RdsEvidence,
    ResourceKind, StorageType, assess_resolved_observation, project_consumer,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};

const NO_REDACTION: RedactionPolicy<'static> = RedactionPolicy::new(&[], &[], &[]);
const STARTED_AT: i64 = 1_800_000_000;
const SKU: &str = "S";
const RATE_CODE: &str = "S.ONDEMAND.STORAGE";
const RATE_DIMENSIONS: [(&str, &str); 4] = [
    ("regionCode", "us-east-1"),
    ("usagetype", "RDS:GP3-Storage"),
    ("databaseEngine", "MySQL"),
    ("deploymentOption", "Single-AZ"),
];

fn observation_end() -> i64 {
    STARTED_AT + POLICY.lookback_seconds
}

fn rds_clone_key(region: &Region, id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid fixture account"),
        region: region.clone(),
        kind: Kind::parse("aws::rds::dbinstance").expect("valid fixture kind"),
        id: ResourceId::parse(id).expect("valid fixture resource id"),
    }
}

fn evidence(subject: [u8; 32]) -> RdsEvidence {
    let ended_at = observation_end();
    RdsEvidence {
        kind: ResourceKind::TemporaryRdsClone,
        resource_digest: Some(subject),
        region_digest: Some(Sha256::digest(b"us-east-1").into()),
        state: Some(DbState::Available),
        clone_marker: Some(CloneMarker {
            source: CloneMarkerSource::TemporaryCloneTag,
            is_temporary_clone: true,
            owner_confirmed_disposable: Some(true),
        }),
        expiry: Some(ExpiryEvidence {
            expires_at: STARTED_AT,
            observed_at: STARTED_AT,
            observed_through: ended_at,
            source: ExpirySource::TemporaryCloneExpiresAtTag,
        }),
        observation: Some(ObservationInterval {
            started_at: STARTED_AT,
            ended_at,
            complete: true,
        }),
        dependency_scope: Some(DependencyScope {
            resource_digest: subject,
            scope_digest: [subject[0].wrapping_add(10); 32],
            observed_through: ended_at,
            complete: true,
            dependent_count: 0,
        }),
        allocated_storage_gib: Some(10),
        storage_type: Some(StorageType::Gp3),
        database_engine: Some(DatabaseEngine::MySql),
        deployment: Some(Deployment::Instance),
        deletion_protection: Some(false),
        retention_until: Some(0),
    }
}

fn offer_index(region: Region) -> PriceIndex {
    let source = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {
            "S": {
                "sku": "S",
                "productFamily": "Database Storage",
                "attributes": {
                    "regionCode": "us-east-1",
                    "usagetype": "RDS:GP3-Storage",
                    "databaseEngine": "MySQL",
                    "deploymentOption": "Single-AZ"
                }
            }
        },
        "terms": {
            "OnDemand": {
                "S": {
                    "S.ONDEMAND": {
                        "sku": "S",
                        "offerTermCode": "ONDEMAND",
                        "effectiveDate": "2026-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "S.ONDEMAND.STORAGE": {
                                "rateCode": "S.ONDEMAND.STORAGE",
                                "description": "RDS GP3 storage",
                                "unit": "GB-Mo",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": "1.0"}
                            }
                        }
                    }
                }
            }
        }
    });
    let bytes = serde_json::to_vec(&source).expect("serialize deterministic price fixture");
    ingest_offer_file(Partition::Aws, region, &bytes).expect("ingest deterministic AWS offer")
}

fn indexed_rate<'a>(index: &'a PriceIndex, region: &Region) -> ResolvedRate<'a> {
    let at = PriceInstant::midnight(PriceDate::parse("2026-03-01").expect("valid fixture date"));
    resolve_rate(
        index,
        RateQuery {
            region,
            sku: SKU,
            dimensions: &RATE_DIMENSIONS,
            term_type: "OnDemand",
            dimension_code: RATE_CODE,
            currency: Currency::USD,
            at,
            tier: 0,
        },
    )
    .expect("resolve indexed RDS storage quote")
}

fn assess(
    evidence: RdsEvidence,
    region: &Region,
    rate: ResolvedRate<'_>,
) -> inventory_assessment::waste::wrds08::ConsumerAssessment {
    assess_resolved_observation(evidence, region, Some(rate))
}

fn assert_published(
    result: &inventory_assessment::waste::wrds08::ConsumerAssessment,
    evidence: RdsEvidence,
    expected: Classification,
) {
    assert_eq!(result.items().len(), 1);
    assert_eq!(result.publication().len(), 1);
    let item = &result.items()[0];
    assert_eq!(item.check, CheckId::ExpiredTemporaryClone);
    assert_eq!(item.subject_digest, evidence.resource_digest);
    assert_eq!(item.evidence, Some(evidence));
    let price = item
        .price
        .expect("accepted consumer item must retain indexed quote evidence");
    assert!(price.resource_bound_to(evidence));
    assert!(price.region_bound_to(evidence));
    assert!(price.exact_scope_bound_to(evidence));
    assert!(price.quote_metadata_valid());
    assert_eq!(
        price.unit(),
        inventory_assessment::waste::wrds08::PriceUnit::GbMonth
    );
    assert_eq!(price.usd_micros_per_unit(), Some(1_000_000));
    assert_ne!(price.source_digest(), [0; 32]);
    assert_eq!(item.classification, expected);
    assert_eq!(result.publication()[0], *item);
}

fn assert_unpublished(
    result: &inventory_assessment::waste::wrds08::ConsumerAssessment,
    evidence: RdsEvidence,
    expected: Classification,
) {
    assert_eq!(result.items().len(), 1);
    assert!(result.publication().is_empty());
    let item = &result.items()[0];
    assert_eq!(item.check, CheckId::ExpiredTemporaryClone);
    assert_eq!(item.subject_digest, evidence.resource_digest);
    assert_eq!(item.evidence, Some(evidence));
    assert_eq!(item.classification, expected);
}

#[test]
fn public_resolved_boundary_is_subject_local_and_recovers_after_rejections() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);

    for subject in [[7; 32], [8; 32]] {
        let accepted_evidence = evidence(subject);
        let accepted = assess(accepted_evidence, &region, rate);
        let expected = Classification::FindingUnpriced {
            guidance: Guidance::ReviewAndCleanupEligible,
            reason: NoSavingsReason::InstanceQuoteUnavailable,
        };
        assert_published(&accepted, accepted_evidence, expected);
        assert_eq!(assess(accepted_evidence, &region, rate), accepted);
        assert_unpublished(
            &assess_resolved_observation(accepted_evidence, &region, None),
            accepted_evidence,
            Classification::NotAssessed(NotAssessedReason::MissingPrice),
        );

        let mut missing_observation = accepted_evidence;
        missing_observation.observation = None;
        assert_unpublished(
            &assess(missing_observation, &region, rate),
            missing_observation,
            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval),
        );

        let mut missing_scope = accepted_evidence;
        missing_scope.dependency_scope = None;
        assert_unpublished(
            &assess(missing_scope, &region, rate),
            missing_scope,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        );

        let mut dependent = accepted_evidence;
        let mut dependent_scope = dependent.dependency_scope.expect("complete scope observed");
        dependent_scope.dependent_count = 1;
        dependent.dependency_scope = Some(dependent_scope);
        assert_unpublished(
            &assess(dependent, &region, rate),
            dependent,
            Classification::NotEligible,
        );

        let mut missing_protection = accepted_evidence;
        missing_protection.deletion_protection = None;
        assert_unpublished(
            &assess(missing_protection, &region, rate),
            missing_protection,
            Classification::NotAssessed(NotAssessedReason::MissingProtectionObservation),
        );

        let mut active_counterexample = accepted_evidence;
        active_counterexample
            .expiry
            .as_mut()
            .expect("expiry observed")
            .expires_at = observation_end();
        assert_unpublished(
            &assess(active_counterexample, &region, rate),
            active_counterexample,
            Classification::NotEligible,
        );

        assert_published(
            &assess(accepted_evidence, &region, rate),
            accepted_evidence,
            expected,
        );
    }
}

#[test]
fn storage_only_unpriced_finding_is_partial_uncertain_zero_without_savings() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);
    let resource = rds_clone_key(&region, "clone-7");
    let accepted_evidence = evidence(*resource.digest().as_bytes());
    let result = assess(accepted_evidence, &region, rate);
    let item = &result.publication()[0];
    let observation = UnpricedObservation {
        resource: &resource,
        scope: b"aws/123456789012",
        source: POLICY.aws_source.as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        period: 1,
        observed_at_ms: 1_800_000_000_000,
    };
    let published = publish_unpriced(observation, item, &NO_REDACTION)
        .expect("storage-only unpriced finding publishes");
    assert_eq!(published.section_status, SectionStatus::Partial);
    assert_eq!(
        published.disposition,
        Disposition::Finding(FindingClass::Waste)
    );
    assert_eq!(
        published.economic_effect,
        EconomicEffect::NoEconomicClaim(NoSavingsReason::InstanceQuoteUnavailable)
    );
    assert_eq!(
        published.eligible_resources,
        ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        }
    );
    assert_eq!(
        published.default_resources,
        ResourceDenominator::Known {
            eligible: 0,
            observed: 0
        }
    );
    assert_eq!(
        published.expected_scopes,
        ScopeDenominator::Known { expected: 0 }
    );
    assert_eq!(published.finding.rule_id(), POLICY.id.as_str().as_bytes());
    assert_eq!(published.finding.subject_key(), b"clone-7");
    assert_eq!(
        published.finding.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        published.finding.envelope().coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(published.finding.envelope().reason_code(), ReasonCode::None);
    assert_eq!(
        published.savings_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let rejected = assess_resolved_observation(accepted_evidence, &region, None);
    assert!(matches!(
        publish_unpriced(observation, &rejected.items()[0], &NO_REDACTION),
        Err(PublishError::NotUnpriced)
    ));
}

#[test]
fn publication_applies_the_callers_redaction_and_never_adds_cost_consent() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);
    let resource = rds_clone_key(&region, "clone-7");
    let result = assess(evidence(*resource.digest().as_bytes()), &region, rate);
    let item = &result.publication()[0];
    let observation = UnpricedObservation {
        resource: &resource,
        scope: b"aws/123456789012",
        source: b"ticket owner@example.com",
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        period: 1,
        observed_at_ms: 1_800_000_000_000,
    };
    let accounts = [resource.account.clone()];
    let resources = [resource.id.clone()];
    let contacts = ["owner@example.com"];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);

    let withheld =
        publish_unpriced(observation, item, &policy).expect("redacted finding still publishes");
    for category in [
        RedactionCategory::AccountIdentifier,
        RedactionCategory::ResourceIdentifier,
        RedactionCategory::ContactInformation,
    ] {
        assert!(
            withheld.applied_redactions.includes(category),
            "{category:?}"
        );
    }
    assert!(!withheld.savings_csv.contains("123456789012"));
    assert!(!withheld.cost_consent);

    let consented = publish_unpriced(observation, item, &policy.with_cost_consent())
        .expect("consented finding publishes");
    assert!(consented.cost_consent);
    assert_eq!(consented.applied_redactions, withheld.applied_redactions);
    assert_eq!(consented.savings_csv, withheld.savings_csv);

    let unredacted = publish_unpriced(observation, item, &NO_REDACTION)
        .expect("unredacted finding publishes without consent");
    assert_eq!(unredacted.applied_redactions.category_mask(), 0);
    assert!(!unredacted.cost_consent);
}

#[test]
fn unpriced_item_for_another_resource_is_not_published() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);
    let assessed = rds_clone_key(&region, "clone-7");
    let other = rds_clone_key(&region, "clone-8");
    let result = assess(evidence(*assessed.digest().as_bytes()), &region, rate);
    let observation = UnpricedObservation {
        resource: &other,
        scope: b"aws/123456789012",
        source: POLICY.aws_source.as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        period: 1,
        observed_at_ms: 1_800_000_000_000,
    };
    assert!(matches!(
        publish_unpriced(observation, &result.publication()[0], &NO_REDACTION),
        Err(PublishError::SubjectMismatch)
    ));
}

#[test]
fn blocked_unpriced_item_is_not_published_as_waste() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);
    let clone = rds_clone_key(&region, "clone-7");
    let subject = *clone.digest().as_bytes();
    let mut protected = evidence(subject);
    protected.deletion_protection = Some(true);
    let mut retained = evidence(subject);
    retained.retention_until = Some(observation_end() + 1);
    let observation = UnpricedObservation {
        resource: &clone,
        scope: b"aws/123456789012",
        source: POLICY.aws_source.as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        period: 1,
        observed_at_ms: 1_800_000_000_000,
    };
    for (blocked, guidance) in [
        (protected, Guidance::BlockedByProtection),
        (retained, Guidance::BlockedByRetention),
    ] {
        let result = assess(blocked, &region, rate);
        let item = &result.publication()[0];
        assert_eq!(
            item.classification,
            Classification::FindingUnpriced {
                guidance,
                reason: NoSavingsReason::InstanceQuoteUnavailable,
            }
        );
        assert!(matches!(
            publish_unpriced(observation, item, &NO_REDACTION),
            Err(PublishError::Blocked(found)) if found == guidance
        ));
    }
}

#[test]
fn stopped_temporary_clone_remains_eligible_for_storage_cost_assessment() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);
    let mut stopped = evidence([10; 32]);
    stopped.state = Some(DbState::Stopped);
    assert_published(
        &assess(stopped, &region, rate),
        stopped,
        Classification::FindingUnpriced {
            guidance: Guidance::ReviewAndCleanupEligible,
            reason: NoSavingsReason::InstanceQuoteUnavailable,
        },
    );
}

#[test]
fn public_boundary_observation_lookback_is_exact() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);
    let subject = [9; 32];
    let mut exact = evidence(subject);
    let exact_end = STARTED_AT + POLICY.lookback_seconds;
    exact.observation = Some(ObservationInterval {
        started_at: STARTED_AT,
        ended_at: exact_end,
        complete: true,
    });
    exact
        .expiry
        .as_mut()
        .expect("expiry observed")
        .observed_through = exact_end;
    exact
        .dependency_scope
        .as_mut()
        .expect("scope observed")
        .observed_through = exact_end;
    assert_published(
        &assess(exact, &region, rate),
        exact,
        Classification::FindingUnpriced {
            guidance: Guidance::ReviewAndCleanupEligible,
            reason: NoSavingsReason::InstanceQuoteUnavailable,
        },
    );

    let mut too_short = exact;
    let short_end = STARTED_AT + POLICY.lookback_seconds - 1;
    too_short.observation = Some(ObservationInterval {
        started_at: STARTED_AT,
        ended_at: short_end,
        complete: true,
    });
    too_short
        .expiry
        .as_mut()
        .expect("expiry observed")
        .observed_through = short_end;
    too_short
        .dependency_scope
        .as_mut()
        .expect("scope observed")
        .observed_through = short_end;
    assert_unpublished(
        &assess(too_short, &region, rate),
        too_short,
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback),
    );
}

#[test]
fn public_boundary_threshold_duplicates_and_cleanup_blocks_are_exact_per_subject() {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    let index = offer_index(region.clone());
    let rate = indexed_rate(&index, &region);
    let priced = |guidance| Classification::FindingUnpriced {
        guidance,
        reason: NoSavingsReason::InstanceQuoteUnavailable,
    };

    for subject in [[7; 32], [8; 32]] {
        let mut below_expiry = evidence(subject);
        below_expiry
            .expiry
            .as_mut()
            .expect("expiry observed")
            .expires_at = observation_end() - EXPIRY_THRESHOLD_SECONDS + 1;
        assert_unpublished(
            &assess(below_expiry, &region, rate),
            below_expiry,
            Classification::NotEligible,
        );

        let mut owner_unknown = evidence(subject);
        owner_unknown
            .clone_marker
            .as_mut()
            .expect("clone marker observed")
            .owner_confirmed_disposable = None;
        assert_unpublished(
            &assess(owner_unknown, &region, rate),
            owner_unknown,
            Classification::NotAssessed(NotAssessedReason::MissingOwnerConfirmation),
        );

        let mut not_owner_confirmed = evidence(subject);
        not_owner_confirmed
            .clone_marker
            .as_mut()
            .expect("clone marker observed")
            .owner_confirmed_disposable = Some(false);
        assert_unpublished(
            &assess(not_owner_confirmed, &region, rate),
            not_owner_confirmed,
            Classification::NotEligible,
        );

        let at_expiry = evidence(subject);
        let accepted = assess(at_expiry, &region, rate);
        assert_published(
            &accepted,
            at_expiry,
            priced(Guidance::ReviewAndCleanupEligible),
        );

        let mut older_than_threshold = at_expiry;
        older_than_threshold
            .expiry
            .as_mut()
            .expect("expiry observed")
            .expires_at -= 1;
        assert_published(
            &assess(older_than_threshold, &region, rate),
            older_than_threshold,
            priced(Guidance::ReviewAndCleanupEligible),
        );

        let input = AssessmentInput {
            evidence: at_expiry,
            price: accepted.items()[0].price,
        };
        let duplicate = project_consumer(&[input, input]);
        assert_eq!(duplicate.items().len(), 1);
        assert_eq!(duplicate.publication().len(), 1);
        assert_eq!(duplicate.items()[0].subject_digest, Some(subject));
        assert_eq!(duplicate.items()[0].evidence, Some(at_expiry));
        assert_eq!(
            duplicate.items()[0].classification,
            priced(Guidance::ReviewAndCleanupEligible)
        );

        let mut conflicting = at_expiry;
        conflicting
            .expiry
            .as_mut()
            .expect("expiry observed")
            .expires_at -= 1;
        let conflict = project_consumer(&[
            input,
            AssessmentInput {
                evidence: conflicting,
                price: assess(conflicting, &region, rate).items()[0].price,
            },
        ]);
        assert_eq!(conflict.items().len(), 1);
        assert!(conflict.publication().is_empty());
        assert_eq!(conflict.items()[0].subject_digest, Some(subject));
        assert_eq!(conflict.items()[0].evidence, None);
        assert_eq!(
            conflict.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence)
        );

        let mut protected = at_expiry;
        protected.deletion_protection = Some(true);
        assert_published(
            &assess(protected, &region, rate),
            protected,
            priced(Guidance::BlockedByProtection),
        );

        let mut retained = at_expiry;
        retained.retention_until = Some(observation_end() + 1);
        assert_published(
            &assess(retained, &region, rate),
            retained,
            priced(Guidance::BlockedByRetention),
        );
    }
}

fn storage_attributes<'a>(
    usage_type: &'a str,
    engine: &'a str,
    deployment_option: &'a str,
) -> Vec<(&'a str, &'a str)> {
    vec![
        ("servicecode", "AmazonRDS"),
        ("location", "US East (N. Virginia)"),
        ("locationType", "AWS Region"),
        ("storageMedia", "SSD"),
        ("minVolumeSize", "5 GB"),
        ("maxVolumeSize", "16 TB"),
        ("operation", "CreateDBInstance:0002"),
        ("servicename", "Amazon Relational Database Service"),
        ("usagetype", usage_type),
        ("databaseEngine", engine),
        ("deploymentOption", deployment_option),
    ]
}

fn offer_prices(
    region_code: &str,
    attributes: &[(&str, &str)],
    storage_type: StorageType,
    engine: DatabaseEngine,
    deployment: Deployment,
) -> bool {
    let region = Region::parse(region_code).expect("valid fixture region");
    let mut dimensions = vec![("regionCode", region_code)];
    dimensions.extend_from_slice(attributes);
    let attributes: serde_json::Map<String, serde_json::Value> = dimensions
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).into()))
        .collect();
    let source = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {"S": {
            "sku": "S", "productFamily": "Database Storage", "attributes": attributes
        }},
        "terms": {"OnDemand": {"S": {"S.ONDEMAND": {
            "sku": "S",
            "offerTermCode": "ONDEMAND",
            "effectiveDate": "2026-01-01",
            "termAttributes": {},
            "priceDimensions": {RATE_CODE: {
                "rateCode": RATE_CODE,
                "description": "RDS storage",
                "unit": "GB-Mo",
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": "0.23"}
            }}
        }}}}
    });
    let bytes = serde_json::to_vec(&source).expect("serialize price fixture");
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes).expect("ingest offer");
    let rate = resolve_rate(
        &index,
        RateQuery {
            region: &region,
            sku: SKU,
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: RATE_CODE,
            currency: Currency::USD,
            at: PriceInstant::midnight(PriceDate::parse("2026-03-01").expect("valid date")),
            tier: 0,
        },
    )
    .expect("resolve storage quote");
    let mut observed = evidence([7; 32]);
    observed.region_digest = Some(Sha256::digest(region_code.as_bytes()).into());
    observed.storage_type = Some(storage_type);
    observed.database_engine = Some(engine);
    observed.deployment = Some(deployment);
    let result = assess(observed, &region, rate);
    let priced = result.items()[0].price.is_some();
    assert_eq!(result.publication().len(), usize::from(priced));
    priced
}

#[test]
fn published_storage_offers_price_their_own_deployment() {
    use DatabaseEngine as Engine;
    use StorageType as Storage;
    const MIRROR: &str = "Multi-AZ (SQL Server Mirror)";
    const CLUSTER: &str = "Multi-AZ (readable standbys)";
    #[rustfmt::skip]
    let offers = [
        ("RDS:GP2-Storage", "MySQL", "Single-AZ", Storage::Gp2, Engine::MySql, Deployment::Instance),
        ("RDS:GP3-Storage", "MySQL", "Single-AZ", Storage::Gp3, Engine::MySql, Deployment::Instance),
        ("RDS:PIOPS-Storage", "Oracle", "Single-AZ", Storage::Io1, Engine::Oracle, Deployment::Instance),
        ("RDS:PIOPS-Storage-IO2", "PostgreSQL", "Single-AZ", Storage::Io2, Engine::Postgres, Deployment::Instance),
        ("RDS:StorageUsage", "MySQL", "Single-AZ", Storage::Magnetic, Engine::MySql, Deployment::Instance),
        ("RDS:Multi-AZ-GP2-Storage", "MariaDB", "Multi-AZ", Storage::Gp2, Engine::MariaDb, Deployment::MultiAzInstance),
        ("RDS:Multi-AZ-GP3-Storage", "PostgreSQL", "Multi-AZ", Storage::Gp3, Engine::Postgres, Deployment::MultiAzInstance),
        ("RDS:Multi-AZ-PIOPS-Storage", "MySQL", "Multi-AZ", Storage::Io1, Engine::MySql, Deployment::MultiAzInstance),
        ("RDS:Multi-AZ-PIOPS-Storage-IO2", "MySQL", "Multi-AZ", Storage::Io2, Engine::MySql, Deployment::MultiAzInstance),
        ("RDS:Multi-AZ-StorageUsage", "MySQL", "Multi-AZ", Storage::Magnetic, Engine::MySql, Deployment::MultiAzInstance),
        ("RDS:Mirror-GP2-Storage", "SQL Server", MIRROR, Storage::Gp2, Engine::SqlServer, Deployment::MultiAzInstance),
        ("RDS:Mirror-GP3-Storage", "SQL Server", MIRROR, Storage::Gp3, Engine::SqlServer, Deployment::MultiAzInstance),
        ("RDS:Mirror-PIOPS-Storage", "SQL Server", MIRROR, Storage::Io1, Engine::SqlServer, Deployment::MultiAzInstance),
        ("RDS:Mirror-PIOPS-Storage-IO2", "SQL Server", MIRROR, Storage::Io2, Engine::SqlServer, Deployment::MultiAzInstance),
        ("RDS:Mirror-StorageUsage", "SQL Server", MIRROR, Storage::Magnetic, Engine::SqlServer, Deployment::MultiAzInstance),
        ("RDS:Multi-AZCluster-GP3-Storage", "MySQL", CLUSTER, Storage::Gp3, Engine::MySql, Deployment::MultiAzCluster),
        ("RDS:Multi-AZCluster-PIOPS-Storage", "PostgreSQL", CLUSTER, Storage::Io1, Engine::Postgres, Deployment::MultiAzCluster),
        ("RDS:Multi-AZCluster-PIOPS-Storage-IO2", "MySQL", CLUSTER, Storage::Io2, Engine::MySql, Deployment::MultiAzCluster),
        ("Aurora:StorageUsage", "Aurora PostgreSQL", "Single-AZ", Storage::Aurora, Engine::AuroraPostgres, Deployment::Aurora),
        ("Aurora:StorageUsage", "Any", "Single-AZ", Storage::Aurora, Engine::AuroraMySql, Deployment::Aurora),
        ("Aurora:IO-OptimizedStorageUsage", "Aurora MySQL", "Single-AZ", Storage::AuroraIoOptimized, Engine::AuroraMySql, Deployment::Aurora),
        ("Aurora:IO-OptimizedStorageUsage", "Aurora PostgreSQL", "Single-AZ", Storage::AuroraIoOptimized, Engine::AuroraPostgres, Deployment::Aurora),
    ];
    for (index, (usage, engine_name, option, storage, engine, deployment)) in
        offers.into_iter().enumerate()
    {
        let attributes = storage_attributes(usage, engine_name, option);
        assert!(
            offer_prices("us-east-1", &attributes, storage, engine, deployment),
            "{usage}"
        );
        let prefixed = format!("USW2-{usage}");
        let attributes = storage_attributes(&prefixed, engine_name, option);
        assert!(
            offer_prices("us-west-2", &attributes, storage, engine, deployment),
            "{prefixed}"
        );
        for (other, (_, _, _, storage, engine, deployment)) in offers.into_iter().enumerate() {
            assert!(
                other == index
                    || !offer_prices("us-west-2", &attributes, storage, engine, deployment),
                "{usage} must not price {storage:?} {engine:?} {deployment:?}"
            );
        }
    }
}

#[test]
fn unsold_and_custom_storage_offers_fail_closed() {
    for (usage, storage) in [
        ("RDS:Multi-AZCluster-GP2-Storage", StorageType::Gp2),
        ("RDS:Multi-AZCluster-StorageUsage", StorageType::Magnetic),
    ] {
        let attributes = storage_attributes(usage, "MySQL", "Multi-AZ (readable standbys)");
        assert!(!offer_prices(
            "us-east-1",
            &attributes,
            storage,
            DatabaseEngine::MySql,
            Deployment::MultiAzCluster,
        ));
    }
    let mut custom = storage_attributes("RDS:GP3-Storage", "Oracle", "Single-AZ");
    let gp3_oracle = |attributes: &[(&str, &str)]| {
        offer_prices(
            "us-east-1",
            attributes,
            StorageType::Gp3,
            DatabaseEngine::Oracle,
            Deployment::Instance,
        )
    };
    assert!(gp3_oracle(&custom));
    custom.push(("deploymentModel", "Custom"));
    assert!(!gp3_oracle(&custom));
}
