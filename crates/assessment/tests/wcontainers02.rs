//! Consumer-boundary tests for wcontainers02: the published result on each
//! call must reflect the evidence at that moment — no stale savings, no
//! pricing without proven quantities, and the production savings projection
//! only emits a recommendation for priced evidence on the shared boundary.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{
    ItemRateQuery, PricedItemRate, RateCandidate, price_item_quantity,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SavingsRecommendationInput, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wcontainers02::{
    CheckId, Classification, ContainerEvidence, ExclusionReason, NotAssessedReason, Observed,
    ResourceKind, classify,
    savings::{
        BatchRecommendation, Publication, RecommendationError, Withheld, deduplicate_batch,
        project_recommendation, publication_for,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::json;

fn mem(requested: i128, p95: Observed, rate: Option<i128>) -> ContainerEvidence {
    ContainerEvidence {
        kind: ResourceKind::EcsTaskDefinition,
        requested_mib: Observed::Known(requested),
        p95_used_mib: p95,
        task_definition_revision: Observed::Known(7),
        memory_window_complete: true,
        reserved_units: Observed::Missing,
        assigned_tasks: Observed::Missing,
        schedule_window_complete: false,
        task_history_complete: false,
        standby: false,
        memory_rate_per_mib_month: rate,
        reserved_unit_rate_per_month: None,
    }
}

fn svc(units: i128, assigned: Observed, rate: Option<i128>) -> ContainerEvidence {
    ContainerEvidence {
        kind: ResourceKind::EcsService,
        requested_mib: Observed::Missing,
        p95_used_mib: Observed::Missing,
        task_definition_revision: Observed::Missing,
        memory_window_complete: false,
        reserved_units: Observed::Known(units),
        assigned_tasks: assigned,
        schedule_window_complete: true,
        task_history_complete: true,
        standby: false,
        memory_rate_per_mib_month: None,
        reserved_unit_rate_per_month: rate,
    }
}

#[test]
fn consumer_sees_fresh_result_per_call_no_stale_savings() {
    let good = mem(1024, Observed::Known(256), Some(1));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, good),
        Classification::Priced {
            monthly_savings: 768
        }
    );

    // Evidence degrades between calls: p95 goes missing. The consumer must see
    // not-assessed immediately, never the previous 768 savings.
    let degraded = mem(1024, Observed::Missing, Some(1));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, degraded),
        Classification::NotAssessed(NotAssessedReason::MissingP95Usage)
    );

    // Evidence recovers: priced again with the same deterministic value.
    assert_eq!(
        classify(CheckId::LowRequestedMemory, good),
        Classification::Priced {
            monthly_savings: 768
        }
    );
}

#[test]
fn reservation_pricing_tracks_window_completeness_and_standby() {
    let complete = svc(3, Observed::Known(0), Some(10));
    assert_eq!(
        classify(CheckId::UnscheduledReservedCapacity, complete),
        Classification::Priced {
            monthly_savings: 30
        }
    );

    let mut ev = complete;
    ev.schedule_window_complete = false;
    assert_eq!(
        classify(CheckId::UnscheduledReservedCapacity, ev),
        Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
    );

    ev.schedule_window_complete = true;
    ev.standby = true;
    assert_eq!(
        classify(CheckId::UnscheduledReservedCapacity, ev),
        Classification::Excluded {
            reason: ExclusionReason::Standby
        }
    );
}

type ContainerKey = inventory_core::inventory::ResourceKey;

struct ContainerScope<'a> {
    account: &'a str,
    region: &'a str,
    amount_micros: u64,
}

fn ensure(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn container_finding_for_rule(
    rule_id: &[u8],
    subject: &[u8],
    source: &[u8],
    evidence_byte: u8,
    kind: &str,
    resource_id: &str,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_in_scope(
        rule_id,
        subject,
        source,
        evidence_byte,
        kind,
        resource_id,
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )
}

fn container_finding_in_scope(
    rule_id: &[u8],
    subject: &[u8],
    source: &[u8],
    evidence_byte: u8,
    kind: &str,
    resource_id: &str,
    scope: ContainerScope<'_>,
) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    let ContainerScope {
        account,
        region,
        amount_micros,
    } = scope;
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(resource_id)?,
    };
    let scope = format!("aws/{account}");
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross {
            usd_micros: amount_micros,
        },
    )?;
    Ok((
        Finding::new(
            rule_id,
            b"1",
            subject,
            source,
            EvidenceReference::from_bytes([evidence_byte; 32]),
            17,
            envelope,
        )?,
        key,
    ))
}

fn container_finding(source: &[u8]) -> Result<(Finding, ContainerKey), Box<dyn Error>> {
    container_finding_for_rule(
        CheckId::LowRequestedMemory.as_str().as_bytes(),
        b"ecs-task-wcontainers02",
        source,
        42,
        "AWS::ECS::TaskDefinition",
        "ecs-task-wcontainers02",
    )
}

fn container_view<'a>(
    finding: &'a Finding,
    key: &'a ContainerKey,
    source: &'a [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wcontainers02",
        status: SectionStatus::Complete,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn container_view_pair<'a>(
    first: &'a Finding,
    first_key: &'a ContainerKey,
    first_source: &'a [u8],
    second: &'a Finding,
    second_key: &'a ContainerKey,
    second_source: &'a [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [
        ResourceCoverageEvidence::new(first_key, Eligibility::Eligible, true, first_source),
        ResourceCoverageEvidence::new(second_key, Eligibility::Eligible, true, second_source),
    ];
    let links = [(first_key, first_source), (second_key, second_source)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wcontainers02",
        status: SectionStatus::Complete,
        findings: &[first, second],
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn container_safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [inventory_core::inventory::AccountId; 0] = [];
    let resources: [inventory_core::inventory::ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn container_price_index(
    region: &str,
    amount: &str,
    publication: &str,
    rate_date: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    let region = Region::parse(region)?;
    let dimension = "CONTAINER01.TERM01.rate";
    let source = serde_json::to_vec(&json!({
        "formatVersion":"v1.0",
        "publicationDate":publication,
        "products":{"CONTAINER01":{"sku":"CONTAINER01","attributes":{
            "servicecode":"AmazonECS",
            "regionCode":region.as_str(),
            "location":if region.as_str() == "us-west-2" {
                "US West (Oregon)"
            } else {
                "US East (N. Virginia)"
            }
        }}},
        "terms":{"OnDemand":{"CONTAINER01":{"CONTAINER01.TERM01":{
            "sku":"CONTAINER01","offerTermCode":"TERM01",
            "effectiveDate":rate_date,"termAttributes":{},
            "priceDimensions":{(dimension):{
                "rateCode":dimension,"description":"monthly container memory",
                "unit":"GB-Mo","beginRange":"0","endRange":"Inf",
                "appliesTo":[],"pricePerUnit":{"USD":amount}
            }}
        }}}}
    }))?;
    Ok(ingest_offer_file(Partition::Aws, region, &source)?)
}

fn priced_container(
    index: &PriceIndex,
    quantity: &str,
) -> Result<PricedItemRate<'_, '_>, Box<dyn Error>> {
    static CANDIDATES: [RateCandidate<'static>; 1] = [RateCandidate {
        sku: "CONTAINER01",
        dimension_code: "CONTAINER01.TERM01.rate",
    }];
    static EAST_DIMENSIONS: [(&str, &str); 3] = [
        ("servicecode", "AmazonECS"),
        ("regionCode", "us-east-1"),
        ("location", "US East (N. Virginia)"),
    ];
    static WEST_DIMENSIONS: [(&str, &str); 3] = [
        ("servicecode", "AmazonECS"),
        ("regionCode", "us-west-2"),
        ("location", "US West (Oregon)"),
    ];
    let dimensions: &'static [(&str, &str)] = match index.region().as_str() {
        "us-east-1" => &EAST_DIMENSIONS,
        "us-west-2" => &WEST_DIMENSIONS,
        _ => return Err("test container price region not supported".into()),
    };
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: index.region(),
        service_code: "AmazonECS",
        dimensions: &dimensions,
        candidates: &CANDIDATES,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::parse("2025-01-01T00:00:00Z")?,
        tier: 0,
    };
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::parse(quantity)?)?;
    Ok(price_item_quantity(index, query, quantity)?)
}

#[test]
fn production_savings_projection_valid_rejected_recovered() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;

    let (finding, key) = container_finding(b"cur://wcontainers02-memory")?;
    let view = container_view(&finding, &key, b"cur://wcontainers02-memory")?;
    let safe = container_safe_report(&view)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.75")?;
    let rate_mismatch_index = container_price_index(
        "us-east-1",
        "2",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let rate_mismatch_price = priced_container(&rate_mismatch_index, "0.75")?;
    let priced = mem(1024, Observed::Known(256), Some(1));
    let foreign_region_index = container_price_index(
        "us-west-2",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let foreign_region_price = priced_container(&foreign_region_index, "0.75")?;
    let classification = classify(CheckId::LowRequestedMemory, priced);
    ensure(
        classification
            == Classification::Priced {
                monthly_savings: 768,
            },
        "priced memory classification changed",
    )?;
    ensure(
        publication_for(classification) == Publication::Recommended,
        "priced memory classification was not publishable",
    )?;

    // Valid: priced evidence projects into the shared CSV boundary with the
    // exact rendered amount and stable subject terms.
    let mut buffer = String::new();
    let recommendation = project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        priced,
        classification,
        price,
        BillingPeriod::Monthly,
        &mut buffer,
    )?
    .ok_or("priced classification must project")?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    ensure(
        csv == format!("{SAVINGS_CSV_HEADER}123456789012,768,USD,monthly,known\r\n"),
        "valid savings CSV changed",
    )?;
    let annual_recommendation = SavingsRecommendationInput::new(
        finding_view,
        Some("768"),
        "USD",
        BillingPeriod::Annual,
    )?;
    ensure(
        matches!(
            BatchRecommendation::new(
                CheckId::LowRequestedMemory,
                finding_view,
                priced,
                classification,
                annual_recommendation,
                price,
            ),
            Err(RecommendationError::UnsupportedBillingPeriod)
        ),
        "batch intake accepted a manually constructed annual recommendation",
    )?;
    let mut annual_buffer = String::from("caller-prefix");
    ensure(
        matches!(
            project_recommendation(
                finding_view,
                CheckId::LowRequestedMemory,
                priced,
                classification,
                price,
                BillingPeriod::Annual,
                &mut annual_buffer,
            ),
            Err(RecommendationError::UnsupportedBillingPeriod)
        ),
        "monthly savings were published with an annual period",
    )?;
    ensure(
        annual_buffer == "caller-prefix",
        "rejected non-monthly period mutated the amount buffer",
    )?;
    // Actual batch intake: identical repeated evidence is deduplicated
    // before CSV, rather than passing a pre-deduplicated slice to the CSV
    // encoder.
    let mut repeat_buffer = String::new();
    let repeat = project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        priced,
        classification,
        price,
        BillingPeriod::Monthly,
        &mut repeat_buffer,
    )?
    .ok_or("priced classification must project")?;
    let first = BatchRecommendation::new(
        CheckId::LowRequestedMemory,
        finding_view,
        priced,
        classification,
        recommendation,
        price,
    )?;
    let second = BatchRecommendation::new(
        CheckId::LowRequestedMemory,
        finding_view,
        priced,
        classification,
        repeat,
        price,
    )?;
    let deduplicated = deduplicate_batch(&[first, second])?;
    ensure(deduplicated.len() == 1, "exact duplicate was not collapsed")?;
    let repeated_csv = encode_savings_csv(&view, &safe, &deduplicated)?;
    ensure(repeated_csv == csv, "deduplicated savings CSV changed")?;

    // The same check and full resource with a different amount is a conflict,
    // not a second row and not a silent choice of either amount.
    let conflicting_classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(128), Some(1)),
    );
    let mut conflict_buffer = String::new();
    let conflict_price = priced_container(&price_index, "0.875")?;
    let conflicting = project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(128), Some(1)),
        conflicting_classification,
        conflict_price,
        BillingPeriod::Monthly,
        &mut conflict_buffer,
    )?
    .ok_or("conflicting classification must project")?;
    let conflict = BatchRecommendation::new(
        CheckId::LowRequestedMemory,
        finding_view,
        mem(1024, Observed::Known(128), Some(1)),
        conflicting_classification,
        conflicting,
        conflict_price,
    )?;
    ensure(
        matches!(
            deduplicate_batch(&[first, conflict]),
            Err(RecommendationError::ConflictingAmount { .. })
        ),
        "conflicting amount was not rejected",
    )?;

    // Rejected: a price whose resolved rate does not produce the classified
    // savings amount fails closed without changing earlier caller contents.
    let mut rejected_buffer = String::from("caller-prefix");
    let rejected = project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        priced,
        classification,
        rate_mismatch_price,
        BillingPeriod::Monthly,
        &mut rejected_buffer,
    );
    ensure(
        matches!(rejected, Err(RecommendationError::PriceMismatch)),
        "mismatched price was not rejected",
    )?;
    ensure(
        rejected_buffer == "caller-prefix",
        "rejected projection changed earlier buffer contents",
    )?;
    let foreign_region_rejected = project_recommendation(
        finding_view,
        CheckId::LowRequestedMemory,
        priced,
        classification,
        foreign_region_price,
        BillingPeriod::Monthly,
        &mut rejected_buffer,
    );
    ensure(
        matches!(
            foreign_region_rejected,
            Err(RecommendationError::PriceMismatch)
        ),
        "foreign-region price was accepted",
    )?;

    // Recovered on the same buffer: only the new suffix is published, never
    // the rejected rendering or a duplicated amount.
    let recovered_csv = {
        let recovered = project_recommendation(
            finding_view,
            CheckId::LowRequestedMemory,
            priced,
            classification,
            price,
            BillingPeriod::Monthly,
            &mut rejected_buffer,
        )?
        .ok_or("priced classification must project")?;
        ensure(
            recovered.amount().map(|amount| amount.as_str()) == Some("768"),
            "reused buffer published a stale or duplicated amount",
        )?;
        encode_savings_csv(&view, &safe, &[recovered])?
    };
    ensure(
        rejected_buffer == "caller-prefix768",
        "successful projection did not preserve earlier buffer contents",
    )?;
    ensure(recovered_csv == csv, "recovered savings CSV changed")?;
    Ok(())
}

#[test]
fn distinct_rules_use_distinct_finding_ids_and_batch_rows() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;

    let (memory, memory_key) = container_finding_for_rule(
        CheckId::LowRequestedMemory.as_str().as_bytes(),
        b"ecs-container-wcontainers02",
        b"cur://wcontainers02-memory",
        42,
        "AWS::ECS::TaskDefinition",
        "ecs-container-wcontainers02",
    )?;
    let (reserved, reserved_key) = container_finding_for_rule(
        CheckId::UnscheduledReservedCapacity.as_str().as_bytes(),
        b"ecs-container-wcontainers02",
        b"cur://wcontainers02-reserved",
        43,
        "AWS::ECS::Service",
        "ecs-container-wcontainers02",
    )?;
    let view = container_view_pair(
        &memory,
        &memory_key,
        b"cur://wcontainers02-memory",
        &reserved,
        &reserved_key,
        b"cur://wcontainers02-reserved",
    )?;
    let safe = container_safe_report(&view)?;
    let memory_view = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::LowRequestedMemory.as_str().as_bytes()
        })
        .ok_or("memory finding missing")?;
    let reserved_view = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == CheckId::UnscheduledReservedCapacity.as_str().as_bytes()
        })
        .ok_or("reservation finding missing")?;
    let memory_price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let memory_price = priced_container(&memory_price_index, "0.75")?;
    let reserved_price_index = container_price_index(
        "us-east-1",
        "10",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let reserved_price = priced_container(&reserved_price_index, "3")?;
    let memory_classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
    );
    ensure(
        memory_classification
            == Classification::Priced {
                monthly_savings: 768,
            },
        "memory example did not retain its priced component",
    )?;
    let reserved_classification = classify(
        CheckId::UnscheduledReservedCapacity,
        svc(3, Observed::Known(0), Some(10)),
    );
    ensure(
        reserved_classification
            == Classification::Priced {
                monthly_savings: 30,
            },
        "reserved capacity classification changed",
    )?;
    let mut memory_buffer = String::new();
    let mut reserved_buffer = String::new();
    let memory_recommendation = project_recommendation(
        memory_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
        memory_classification,
        memory_price,
        BillingPeriod::Monthly,
        &mut memory_buffer,
    )?
    .ok_or("memory recommendation missing")?;
    ensure(
        matches!(
            project_recommendation(
                reserved_view,
                CheckId::UnscheduledReservedCapacity,
                svc(3, Observed::Known(0), Some(10)),
                reserved_classification,
                reserved_price,
                BillingPeriod::Monthly,
                &mut reserved_buffer,
            ),
            Err(RecommendationError::UnsupportedPriceUnit)
        ),
        "unrelated GB-month price was accepted for reserved task capacity",
    )?;
    ensure(
        memory_view.finding().subject_key() == reserved_view.finding().subject_key(),
        "distinct rules unexpectedly changed the subject",
    )?;
    ensure(
        memory_view.stable_id() != reserved_view.stable_id(),
        "distinct rules shared a finding ID",
    )?;
    let batch = [BatchRecommendation::new(
        CheckId::LowRequestedMemory,
        memory_view,
        mem(1024, Observed::Known(256), Some(1)),
        memory_classification,
        memory_recommendation,
        memory_price,
    )?];
    let unique = deduplicate_batch(&batch)?;
    ensure(unique.len() == 1, "memory recommendation was not retained")?;
    let csv = encode_savings_csv(&view, &safe, &unique)?;
    ensure(
        csv == format!("{SAVINGS_CSV_HEADER}123456789012,768,USD,monthly,known\r\n"),
        "memory savings CSV changed after unsupported reservation pricing was withheld",
    )?;
    Ok(())
}

#[test]
fn same_subject_in_different_resource_scopes_survives_batch() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;

    let rule_id = CheckId::LowRequestedMemory.as_str().as_bytes();
    let (first, first_key) = container_finding_in_scope(
        rule_id,
        b"shared-container",
        b"cur://wcontainers02-scope-a",
        51,
        "AWS::ECS::TaskDefinition",
        "shared-container",
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )?;
    let (second, second_key) = container_finding_in_scope(
        rule_id,
        b"shared-container",
        b"cur://wcontainers02-scope-b",
        52,
        "AWS::ECS::TaskDefinition",
        "shared-container",
        ContainerScope {
            account: "210987654321",
            region: "us-west-2",
            amount_micros: 12_500_000,
        },
    )?;
    let view = container_view_pair(
        &first,
        &first_key,
        b"cur://wcontainers02-scope-a",
        &second,
        &second_key,
        b"cur://wcontainers02-scope-b",
    )?;
    let safe = container_safe_report(&view)?;
    let first_view = view
        .findings()
        .find(|finding| finding.finding().evidence_source() == b"cur://wcontainers02-scope-a")
        .ok_or("first scoped finding missing")?;
    let second_view = view
        .findings()
        .find(|finding| finding.finding().evidence_source() == b"cur://wcontainers02-scope-b")
        .ok_or("second scoped finding missing")?;
    ensure(
        first_view.finding().subject_key() == second_view.finding().subject_key(),
        "resource scopes unexpectedly changed the subject",
    )?;
    ensure(
        first_view.resource() != second_view.resource(),
        "resource scopes unexpectedly shared a resource",
    )?;
    let classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
    );
    let first_price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let first_price = priced_container(&first_price_index, "0.75")?;
    let second_price_index = container_price_index(
        "us-west-2",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let second_price = priced_container(&second_price_index, "0.75")?;
    let mut first_buffer = String::new();
    let mut second_buffer = String::new();
    let first_recommendation = project_recommendation(
        first_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        first_price,
        BillingPeriod::Monthly,
        &mut first_buffer,
    )?
    .ok_or("first scoped recommendation missing")?;
    let second_recommendation = project_recommendation(
        second_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        second_price,
        BillingPeriod::Monthly,
        &mut second_buffer,
    )?
    .ok_or("second scoped recommendation missing")?;
    let batch = [
        BatchRecommendation::new(
            CheckId::LowRequestedMemory,
            first_view,
            mem(1024, Observed::Known(256), Some(1)),
            classification,
            first_recommendation,
            first_price,
        )?,
        BatchRecommendation::new(
            CheckId::LowRequestedMemory,
            second_view,
            mem(1024, Observed::Known(256), Some(1)),
            classification,
            second_recommendation,
            second_price,
        )?,
    ];
    let unique = deduplicate_batch(&batch)?;
    ensure(
        unique.len() == 2,
        "distinct resource scopes were deduplicated",
    )?;
    let csv = encode_savings_csv(&view, &safe, &unique)?;
    ensure(
        csv == format!(
            "{SAVINGS_CSV_HEADER}123456789012,768,USD,monthly,known\r\n\
             210987654321,768,USD,monthly,known\r\n"
        ),
        "resource-scoped savings CSV changed",
    )?;
    Ok(())
}

#[test]
fn changed_envelope_duplicate_and_mismatched_finding_are_rejected() -> Result<(), Box<dyn Error>> {
    let rule_id = CheckId::LowRequestedMemory.as_str().as_bytes();
    let source = b"cur://wcontainers02-envelope";
    let (first, first_key) = container_finding_in_scope(
        rule_id,
        b"shared-container",
        source,
        61,
        "AWS::ECS::TaskDefinition",
        "shared-container",
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 12_500_000,
        },
    )?;
    let (second, second_key) = container_finding_in_scope(
        rule_id,
        b"shared-container",
        source,
        61,
        "AWS::ECS::TaskDefinition",
        "shared-container",
        ContainerScope {
            account: "123456789012",
            region: "us-east-1",
            amount_micros: 13_500_000,
        },
    )?;
    ensure(
        first_key == second_key,
        "changed envelope changed the resource key",
    )?;
    let first_assessment = container_view(&first, &first_key, source)?;
    let second_assessment = container_view(&second, &second_key, source)?;
    let first_view = first_assessment
        .findings()
        .next()
        .ok_or("first envelope finding missing")?;
    let second_view = second_assessment
        .findings()
        .next()
        .ok_or("second envelope finding missing")?;
    ensure(
        first_view.stable_id() == second_view.stable_id(),
        "changed envelope changed the stable finding ID",
    )?;
    ensure(
        first_view.finding() != second_view.finding(),
        "changed envelope did not change the finding",
    )?;
    let classification = classify(
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
    );
    let alternate_price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-30T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let alternate_price = priced_container(&alternate_price_index, "0.75")?;
    let price_index = container_price_index(
        "us-east-1",
        "1024",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.75")?;
    let first_price = priced_container(&price_index, "0.75")?;
    let second_price = priced_container(&price_index, "0.75")?;
    let mut first_buffer = String::new();
    let mut second_buffer = String::new();
    let first_recommendation = project_recommendation(
        first_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        first_price,
        BillingPeriod::Monthly,
        &mut first_buffer,
    )?
    .ok_or("first envelope recommendation missing")?;
    ensure(
        matches!(
            project_recommendation(
                first_view,
                CheckId::LowRequestedMemory,
                mem(1024, Observed::Known(256), Some(1)),
                classification,
                alternate_price,
                BillingPeriod::Monthly,
                &mut String::new(),
            ),
            Err(RecommendationError::PriceMismatch)
        ),
        "publication newer than the evidence date was accepted",
    )?;
    let second_recommendation = project_recommendation(
        second_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        second_price,
        BillingPeriod::Monthly,
        &mut second_buffer,
    )?
    .ok_or("second envelope recommendation missing")?;
    let first_batch = BatchRecommendation::new(
        CheckId::LowRequestedMemory,
        first_view,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        first_recommendation,
        first_price,
    )?;
    let second_batch = BatchRecommendation::new(
        CheckId::LowRequestedMemory,
        second_view,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        second_recommendation,
        second_price,
    )?;
    let mut alternate_buffer = String::new();
    let alternate_recommendation = project_recommendation(
        first_view,
        CheckId::LowRequestedMemory,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        alternate_price,
        BillingPeriod::Monthly,
        &mut alternate_buffer,
    )?
    .ok_or("alternate price recommendation missing")?;
    let alternate_batch = BatchRecommendation::new(
        CheckId::LowRequestedMemory,
        first_view,
        mem(1024, Observed::Known(256), Some(1)),
        classification,
        alternate_recommendation,
        alternate_price,
    )?;
    ensure(
        matches!(
            deduplicate_batch(&[first_batch, alternate_batch]),
            Err(RecommendationError::ConflictingEvidence { .. })
        ),
        "different resolved price identity was accepted for duplicate evidence",
    )?;
    ensure(
        matches!(
            BatchRecommendation::new(
                CheckId::LowRequestedMemory,
                first_view,
                mem(1024, Observed::Known(256), Some(1)),
                classification,
                second_recommendation,
                price,
            ),
            Err(RecommendationError::CheckFindingMismatch)
        ),
        "mismatched finding view was not rejected",
    )?;
    ensure(
        matches!(
            deduplicate_batch(&[first_batch, second_batch]),
            Err(RecommendationError::ConflictingEvidence { .. })
        ),
        "changed envelope duplicate was not rejected",
    )?;
    Ok(())
}

#[test]
fn withheld_classifications_project_no_recommendation() -> Result<(), Box<dyn Error>> {
    let (finding, key) = container_finding(b"cur://wcontainers02-withheld")?;
    let view = container_view(&finding, &key, b"cur://wcontainers02-withheld")?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let price_index = container_price_index(
        "us-east-1",
        "1",
        "2024-12-31T00:00:00Z",
        "2024-01-01T00:00:00Z",
    )?;
    let price = priced_container(&price_index, "0.01")?;
    for (classification, expected) in [
        (
            Classification::NotEligible,
            Publication::Withheld(Withheld::NotEligible),
        ),
        (
            Classification::BelowThreshold { delta: 767 },
            Publication::Withheld(Withheld::BelowThreshold { delta: 767 }),
        ),
        (
            Classification::Excluded {
                reason: ExclusionReason::Standby,
            },
            Publication::Withheld(Withheld::Excluded(ExclusionReason::Standby)),
        ),
        (
            Classification::NotAssessed(NotAssessedReason::MissingP95Usage),
            Publication::Withheld(Withheld::NotAssessed(NotAssessedReason::MissingP95Usage)),
        ),
    ] {
        ensure(
            publication_for(classification) == expected,
            "withheld publication decision changed",
        )?;
        let mut scratch = String::new();
        ensure(
            project_recommendation(
                finding_view,
                CheckId::LowRequestedMemory,
                mem(1024, Observed::Known(256), Some(1)),
                classification,
                price,
                BillingPeriod::Monthly,
                &mut scratch,
            )?
            .is_none(),
            "withheld classification produced a recommendation",
        )?;
    }
    Ok(())
}

#[test]
fn published_savings_equals_delta_times_proven_rate_only() {
    // Priced memory subject: savings is exactly (request - p95) x rate.
    let priced = mem(1024, Observed::Known(128), Some(3));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, priced),
        Classification::Priced {
            monthly_savings: 2688
        }
    );

    // Same subject with a negative rate publishes nothing, not negative
    // savings.
    let neg_rate = mem(1024, Observed::Known(128), Some(-3));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, neg_rate),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );

    // Below-threshold publishes no savings claim at all.
    let near_miss = mem(1024, Observed::Known(257), Some(3));
    assert_eq!(
        classify(CheckId::LowRequestedMemory, near_miss),
        Classification::BelowThreshold { delta: 767 }
    );
}
