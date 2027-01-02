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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p02::{PriceIndex, ingest_offer_file};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wdynamodb01::{
    BillingMode, CheckId, Classification, DynamoDbCapacityQuoteSelector, DynamoDbEvidence,
    DynamoDbInput, DynamoDbPolicy, DynamoDbQuoteSelector, DynamoDbRates, DynamoDbRequest,
    DynamoDbResult, NotAssessedReason, ResourceKind, SavingsOutcome, assess_dynamodb_with_quotes,
    current_recommendations, evidence_reference, priced_amount_text, recommendations,
    savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const SCOPE: &[u8] = b"aws/123456789012";
const SOURCE: &[u8] = b"cur://dynamodb";

#[derive(Debug, PartialEq)]
struct PublicRecommendation {
    check: CheckId,
    subject: String,
    evidence_reference: EvidenceReference,
    period: u64,
    outcome: SavingsOutcome,
    savings_micros: Option<i128>,
    amount: Option<String>,
    savings_row: bool,
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        if $left != $right {
            return Err(std::io::Error::other(format!(
                "assertion failed: {} == {}",
                stringify!($left),
                stringify!($right)
            ))
            .into());
        }
    };
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other(format!(
                "assertion failed: {}",
                stringify!($condition)
            ))
            .into());
        }
    };
}

#[derive(Debug, PartialEq)]
struct PublicOutcome {
    results: Vec<DynamoDbResult>,
    publication_len: usize,
    total: i128,
    recommendations: Vec<PublicRecommendation>,
    csv: String,
}

fn resource_key(kind: &str, subject: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(subject)?,
    })
}

fn index_identity(table_id: &str, index_name: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wdynamodb01/gsi/v1\0");
    hasher.update(table_id.as_bytes());
    hasher.update(&[0]);
    hasher.update(index_name.as_bytes());
    *hasher.finalize().as_bytes()
}

fn finding_for_parts(
    check: CheckId,
    subject: &str,
    source: &[u8],
    evidence_reference: EvidenceReference,
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, SCOPE)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: source,
            evidence_reference,
            period,
            envelope,
        },
    )?)
}

fn finding_for_input(input: &DynamoDbInput) -> Result<Finding, Box<dyn Error>> {
    finding_for_parts(
        input.check,
        input.binding.resource.id.as_str(),
        input.binding.source.as_bytes(),
        input.binding.evidence_reference,
        input.binding.period,
    )
}

fn make_missing_required(check: CheckId, subject: &str) -> Result<DynamoDbInput, Box<dyn Error>> {
    let mut input = make_input(check, subject, 100)?;
    match check {
        CheckId::IdleProvisionedTable => input.evidence.lookback_hours = None,
        CheckId::UnusedSecondaryIndex => input.evidence.table_read_units = None,
    }
    rebind(&mut input)?;
    Ok(input)
}

fn make_input(
    check: CheckId,
    subject: &str,
    quantity: i128,
) -> Result<DynamoDbInput, Box<dyn Error>> {
    let (kind, period) = match check {
        CheckId::IdleProvisionedTable => ("AWS::DynamoDB::Table", 19),
        CheckId::UnusedSecondaryIndex => ("AWS::DynamoDB::Table", 20),
    };
    let resource = resource_key(kind, subject)?;
    let mut evidence = match check {
        CheckId::IdleProvisionedTable => DynamoDbEvidence {
            resource_kind: ResourceKind::Table,
            billing_mode: BillingMode::ProvisionedOnly,
            observations_available: true,
            lookback_hours: Some(336),
            observed_read_units: Some(0),
            table_read_units: None,
            age_days: 45,
            read_capacity_unit_hours: Some(quantity),
            write_capacity_unit_hours: None,
            index_identity: None,
            deployed_resource_digest: None,
        },
        CheckId::UnusedSecondaryIndex => DynamoDbEvidence {
            resource_kind: ResourceKind::SecondaryIndex,
            billing_mode: BillingMode::ProvisionedOnly,
            observations_available: true,
            lookback_hours: Some(336),
            observed_read_units: Some(0),
            table_read_units: Some(1),
            age_days: 45,
            read_capacity_unit_hours: Some(quantity),
            write_capacity_unit_hours: None,
            index_identity: Some(index_identity(subject, "default")),
            deployed_resource_digest: None,
        },
    };
    evidence.deployed_resource_digest = Some(*resource.digest().as_bytes());
    let reference = evidence_reference(&evidence, &resource, SCOPE, SOURCE, period)
        .ok_or("DynamoDB evidence did not bind to the deployed resource")?;
    let finding = finding_for_parts(check, subject, SOURCE, reference, period)?;
    Ok(DynamoDbInput {
        binding: inventory_assessment::waste::wdynamodb01::DynamoDbBinding {
            resource,
            source: String::from_utf8(SOURCE.to_vec())?,
            scope: SCOPE.to_vec(),
            stable_id: finding.stable_id(),
            evidence_reference: reference,
            period,
            index_identity: evidence.index_identity,
        },
        check,
        evidence,
    })
}

fn rebind(input: &mut DynamoDbInput) -> Result<(), Box<dyn Error>> {
    let resource = input.binding.resource.clone();
    input.evidence.deployed_resource_digest = Some(*resource.digest().as_bytes());
    let period = input.binding.period;
    let reference = evidence_reference(
        &input.evidence,
        &resource,
        SCOPE,
        input.binding.source.as_bytes(),
        period,
    )
    .ok_or("rebound DynamoDB evidence did not bind")?;
    let finding = finding_for_parts(
        input.check,
        input.binding.resource.id.as_str(),
        input.binding.source.as_bytes(),
        reference,
        period,
    )?;
    input.binding.evidence_reference = reference;
    input.binding.stable_id = finding.stable_id();
    input.binding.index_identity = input.evidence.index_identity;
    Ok(())
}

fn view_for<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let unique_keys = keys
        .iter()
        .fold(Vec::<&ResourceKey>::new(), |mut unique, key| {
            if !unique.contains(&key) {
                unique.push(key);
            }
            unique
        });
    let coverage: Vec<ResourceCoverageEvidence> = unique_keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect();
    let source_links: Vec<(&ResourceKey, &[u8])> =
        unique_keys.iter().map(|key| (*key, SOURCE)).collect();
    let finding_resources: Vec<FindingResourceBinding> = findings
        .iter()
        .copied()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let eligible = u32::try_from(unique_keys.len())?;
    let mut builder = ViewBuilder::new();
    let status = if findings
        .iter()
        .all(|finding| finding.envelope().coverage_class() == CoverageClass::Fresh)
    {
        SectionStatus::Complete
    } else {
        SectionStatus::Partial
    };
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "dynamodb-waste",
            status,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible,
                observed: eligible,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn quote_index() -> Result<PriceIndex, Box<dyn Error>> {
    let offer = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2024-12-01T00:00:00Z",
        "products": {
            "DDBREAD": {
                "sku": "DDBREAD",
                "productFamily": "Database",
                "attributes": {
                    "servicecode": "AmazonDynamoDB",
                    "regionCode": "us-east-1",
                    "group": "Provisioned read capacity"
                }
            },
            "DDBWRITE": {
                "sku": "DDBWRITE",
                "productFamily": "Database",
                "attributes": {
                    "servicecode": "AmazonDynamoDB",
                    "regionCode": "us-east-1",
                    "group": "Provisioned write capacity"
                }
            }
        },
        "terms": {
            "OnDemand": {
                "DDBREAD": {
                    "DDBREAD.TERM": {
                        "sku": "DDBREAD",
                        "offerTermCode": "TERM",
                        "effectiveDate": "2024-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "DDBREAD.TERM.DDBREADDIM": {
                                "rateCode": "DDBREAD.TERM.DDBREADDIM",
                                "description": "DynamoDB read capacity hour",
                                "unit": "ReadCapacityUnit-Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": { "USD": "0.000001" }
                            }
                        }
                    }
                },
                "DDBWRITE": {
                    "DDBWRITE.TERM": {
                        "sku": "DDBWRITE",
                        "offerTermCode": "TERM",
                        "effectiveDate": "2024-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "DDBWRITE.TERM.DDBWRITEDIM": {
                                "rateCode": "DDBWRITE.TERM.DDBWRITEDIM",
                                "description": "DynamoDB write capacity hour",
                                "unit": "WriteCapacityUnit-Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": { "USD": "0.000001" }
                            }
                        }
                    }
                }
            }
        }
    });
    let bytes = offer.to_string();
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        bytes.as_bytes(),
    )?)
}

fn capacity_selector(sku: &str, dimension_code: &str) -> DynamoDbCapacityQuoteSelector {
    DynamoDbCapacityQuoteSelector {
        sku: sku.to_owned(),
        dimension_code: dimension_code.to_owned(),
    }
}

fn quote_selector(input: &DynamoDbInput) -> DynamoDbQuoteSelector {
    DynamoDbQuoteSelector {
        check: input.check,
        stable_id: input.binding.stable_id,
        read: input
            .evidence
            .read_capacity_unit_hours
            .map(|_| capacity_selector("DDBREAD", "DDBREAD.TERM.DDBREADDIM")),
        write: input
            .evidence
            .write_capacity_unit_hours
            .map(|_| capacity_selector("DDBWRITE", "DDBWRITE.TERM.DDBWRITEDIM")),
    }
}

fn safe_report_with_consent<'data>(
    view: &AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    if cost_consent {
        policy = policy.with_cost_consent();
    }
    Ok(share_view(view, &policy)?)
}

fn assess_public(inputs: Vec<DynamoDbInput>) -> Result<PublicOutcome, Box<dyn Error>> {
    let mut findings = Vec::<Finding>::new();
    let mut keys = Vec::<ResourceKey>::new();
    for input in &inputs {
        let finding = finding_for_input(input)?;
        if !findings.contains(&finding) {
            findings.push(finding);
            keys.push(input.binding.resource.clone());
        }
    }
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = view_for(&finding_refs, &keys)?;
    let mut bound_inputs = Vec::new();
    for input in &inputs {
        let finding = finding_for_input(input)?;
        let current = view
            .findings()
            .find(|candidate| candidate.finding() == &finding)
            .ok_or("current finding missing for DynamoDB input")?;
        if DynamoDbInput::from_finding(input.check, input.evidence, current).is_none() {
            return Err("DynamoDB input did not bind to its current finding".into());
        }
        bound_inputs.push(input.clone());
    }
    let index = quote_index()?;
    let selectors = bound_inputs.iter().map(quote_selector).collect::<Vec<_>>();
    let request = DynamoDbRequest {
        inputs: bound_inputs,
        rates: DynamoDbRates::unpriced(),
        policy: DynamoDbPolicy::default_policy(),
    };
    let assessment = assess_dynamodb_with_quotes(&view, &request, &index, &selectors);
    let recommendations = recommendations(&view, &assessment);
    let current = current_recommendations(&view, &assessment);
    if recommendations != current {
        return Err("current and general recommendation projections differ".into());
    }
    let amounts = recommendations
        .iter()
        .map(priced_amount_text)
        .collect::<Vec<_>>();
    let mut savings_inputs = Vec::new();
    let mut savings_rows = Vec::new();
    for (recommendation, amount) in recommendations.iter().zip(&amounts) {
        let input = savings_input(
            &view,
            &assessment,
            recommendation,
            amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?;
        savings_rows.push(input.is_some());
        if let Some(present_input) = input {
            savings_inputs.push(present_input);
        }
    }
    let safe = safe_report_with_consent(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &savings_inputs)?;
    let projected = recommendations
        .iter()
        .zip(&amounts)
        .zip(savings_rows)
        .map(
            |((recommendation, amount), savings_row)| PublicRecommendation {
                check: recommendation.check,
                subject: recommendation.subject_id().to_owned(),
                evidence_reference: recommendation.evidence_reference(),
                period: recommendation.evidence_period(),
                outcome: recommendation.outcome,
                savings_micros: recommendation.priced_monthly_savings_micros(),
                amount: amount.as_deref().map(str::to_owned),
                savings_row,
            },
        )
        .collect();
    Ok(PublicOutcome {
        results: assessment.items().to_vec(),
        publication_len: assessment.publication().len(),
        total: assessment.priced_total_monthly_savings(),
        recommendations: projected,
        csv,
    })
}

fn only_result(outcome: &PublicOutcome) -> Result<&DynamoDbResult, &'static str> {
    outcome
        .results
        .first()
        .ok_or("expected one assessed result")
}

fn recommendation_for<'a>(
    outcome: &'a PublicOutcome,
    check: CheckId,
    subject: &str,
) -> Result<&'a PublicRecommendation, &'static str> {
    outcome
        .recommendations
        .iter()
        .find(|recommendation| recommendation.check == check && recommendation.subject == subject)
        .ok_or("missing recommendation for check and subject")
}

fn assert_no_savings(outcome: &PublicOutcome) -> Result<(), Box<dyn Error>> {
    ensure_eq!(outcome.publication_len, 0);
    ensure_eq!(outcome.total, 0);
    ensure!(outcome.recommendations.iter().all(|recommendation| {
        recommendation.savings_micros.is_none()
            && recommendation.amount.is_none()
            && !recommendation.savings_row
    }));
    ensure_eq!(outcome.csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn quoted_table_and_index_reach_the_real_savings_report() -> Result<(), Box<dyn Error>> {
    let table = make_input(CheckId::IdleProvisionedTable, "tb-0abc1234", 100)?;
    let index = make_input(CheckId::UnusedSecondaryIndex, "ix-0abc1234", 200)?;
    let outcome = assess_public(vec![table.clone(), index.clone()])?;
    ensure_eq!(outcome.results.len(), 2);
    ensure_eq!(outcome.publication_len, 2);
    ensure_eq!(outcome.total, 300);
    for (input, expected) in [(&table, 100), (&index, 200)] {
        let result = outcome
            .results
            .iter()
            .find(|result| result.check == input.check)
            .ok_or("missing result for DynamoDB check")?;
        ensure_eq!(
            result.classification,
            Classification::Priced {
                monthly_savings: expected,
            },
        );
        ensure_eq!(
            result.binding.resource.id.as_str(),
            input.binding.resource.id.as_str(),
        );
        let recommendation =
            recommendation_for(&outcome, input.check, input.binding.resource.id.as_str())?;
        ensure_eq!(
            recommendation.outcome,
            SavingsOutcome::Priced {
                monthly_savings_micros: expected,
            },
        );
        ensure_eq!(
            recommendation.evidence_reference,
            input.binding.evidence_reference,
        );
        ensure_eq!(recommendation.period, input.binding.period);
        ensure_eq!(recommendation.savings_micros, Some(expected));
        ensure!(recommendation.savings_row);
    }
    let table_row = "123456789012,0.000100,USD,monthly,known\r\n";
    let index_row = "123456789012,0.000200,USD,monthly,known\r\n";
    ensure!(outcome.csv.starts_with(SAVINGS_CSV_HEADER));
    ensure!(outcome.csv.contains(table_row));
    ensure!(outcome.csv.contains(index_row));
    ensure_eq!(outcome.csv.matches("123456789012").count(), 2);
    ensure_eq!(
        outcome.csv.len(),
        SAVINGS_CSV_HEADER.len() + table_row.len() + index_row.len(),
    );
    Ok(())
}

#[test]
fn cross_service_resource_kind_is_rejected_before_pricing_and_publication()
-> Result<(), Box<dyn Error>> {
    let mut input = make_input(CheckId::IdleProvisionedTable, "shared-subject", 100)?;
    input.binding.resource.kind = inventory_core::inventory::Kind::parse("AWS::RDS::DBInstance")?;
    input.evidence.deployed_resource_digest = Some(*input.binding.resource.digest().as_bytes());
    let reference = evidence_reference(
        &input.evidence,
        &input.binding.resource,
        SCOPE,
        input.binding.source.as_bytes(),
        input.binding.period,
    )
    .ok_or("cross-service evidence did not bind to resource")?;
    input.binding.evidence_reference = reference;
    let finding = finding_for_parts(
        input.check,
        input.binding.resource.id.as_str(),
        input.binding.source.as_bytes(),
        reference,
        input.binding.period,
    )?;
    let keys = [input.binding.resource.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let current = view
        .findings()
        .next()
        .ok_or("cross-service finding missing")?;
    ensure!(DynamoDbInput::from_finding(input.check, input.evidence, current).is_none());
    let selector = quote_selector(&input);
    let assessment = assess_dynamodb_with_quotes(
        &view,
        &DynamoDbRequest {
            inputs: vec![input],
            rates: DynamoDbRates::unpriced(),
            policy: DynamoDbPolicy::default_policy(),
        },
        &quote_index()?,
        &[selector],
    );
    ensure!(assessment.publication().is_empty());
    ensure_eq!(assessment.priced_total_monthly_savings(), 0);
    ensure!(recommendations(&view, &assessment).is_empty());
    Ok(())
}

#[test]
fn stale_current_evidence_is_unknown_at_public_assessment_and_projection()
-> Result<(), Box<dyn Error>> {
    for (check, subject) in [
        (CheckId::IdleProvisionedTable, "tb-stale1234"),
        (CheckId::UnusedSecondaryIndex, "tb-stale1235"),
    ] {
        let input = make_input(check, subject, 100)?;
        let stale_envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, SCOPE)?,
            coverage_class: CoverageClass::Stale,
            reason_code: ReasonCode::StaleWindow,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        })?;
        let stale_finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE,
            evidence_reference: input.binding.evidence_reference,
            period: input.binding.period,
            envelope: stale_envelope,
        })?;
        let keys = [input.binding.resource.clone()];
        let findings = [&stale_finding];
        let view = view_for(&findings, &keys)?;
        let result = assess_dynamodb_with_quotes(
            &view,
            &DynamoDbRequest {
                inputs: vec![input.clone()],
                rates: DynamoDbRates::unpriced(),
                policy: DynamoDbPolicy::default_policy(),
            },
            &quote_index()?,
            &[quote_selector(&input)],
        );
        ensure_eq!(result.items().len(), 1);
        ensure_eq!(
            result
                .items()
                .first()
                .ok_or("missing DynamoDB result")?
                .classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding),
        );
        ensure!(result.publication().is_empty());
        ensure_eq!(result.priced_total_monthly_savings(), 0);
        let recommendations = current_recommendations(&view, &result);
        ensure!(recommendations.is_empty());
        let stale_view = view.findings().next().ok_or("missing stale finding")?;
        ensure!(DynamoDbInput::from_finding(check, input.evidence, stale_view).is_none());
    }
    Ok(())
}

#[test]
fn negative_quantities_are_adverse_and_valid_recovery_is_repeatable() -> Result<(), Box<dyn Error>>
{
    for (check, subject) in [
        (CheckId::IdleProvisionedTable, "tb-0abc1234"),
        (CheckId::UnusedSecondaryIndex, "ix-0abc1234"),
    ] {
        let valid = make_input(check, subject, 100)?;
        let first = assess_public(vec![valid.clone()])?;
        ensure_eq!(first.total, 100);
        let missing_required = make_missing_required(check, subject)?;
        let rejected_after_valid = assess_public(vec![missing_required.clone()])?;
        let expected_missing_reason = match check {
            CheckId::IdleProvisionedTable => NotAssessedReason::MissingLookback,
            CheckId::UnusedSecondaryIndex => NotAssessedReason::MissingTableObservation,
        };
        ensure_eq!(
            only_result(&rejected_after_valid)?.classification,
            Classification::NotAssessed(expected_missing_reason),
        );
        assert_no_savings(&rejected_after_valid)?;
        ensure_eq!(rejected_after_valid.recommendations.len(), 1);
        ensure_eq!(
            rejected_after_valid
                .recommendations
                .first()
                .ok_or("missing rejection recommendation")?
                .outcome,
            SavingsOutcome::NotPriced {
                reason: expected_missing_reason,
            },
        );
        let repeated = assess_public(vec![valid.clone()])?;
        ensure_eq!(first, repeated);
        let mut adverse = valid.clone();
        match check {
            CheckId::IdleProvisionedTable => adverse.evidence.observed_read_units = Some(-1),
            CheckId::UnusedSecondaryIndex => adverse.evidence.table_read_units = Some(-1),
        }
        rebind(&mut adverse)?;
        let rejected = assess_public(vec![adverse])?;
        ensure_eq!(
            only_result(&rejected)?.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        );
        assert_no_savings(&rejected)?;
        ensure_eq!(rejected.recommendations.len(), 1);
        ensure_eq!(
            rejected
                .recommendations
                .first()
                .ok_or("missing rejection recommendation")?
                .outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::InvalidQuantity,
            },
        );
        let recovered = assess_public(vec![valid])?;
        ensure_eq!(recovered, first);
    }
    Ok(())
}

#[test]
fn public_boundaries_duplicates_and_counterexamples_do_not_publish_savings()
-> Result<(), Box<dyn Error>> {
    let exact = make_input(CheckId::IdleProvisionedTable, "tb-threshold", 100)?;
    let exact_outcome = assess_public(vec![exact])?;
    ensure_eq!(
        only_result(&exact_outcome)?.classification,
        Classification::Priced {
            monthly_savings: 100,
        },
    );

    let below = make_input(CheckId::IdleProvisionedTable, "tb-below", 99)?;
    let below_outcome = assess_public(vec![below])?;
    ensure_eq!(
        only_result(&below_outcome)?.classification,
        Classification::BelowThreshold { monthly_cost: 99 },
    );
    assert_no_savings(&below_outcome)?;

    let mut retained = make_input(CheckId::IdleProvisionedTable, "tb-retained", 100)?;
    retained.evidence.age_days = 30;
    rebind(&mut retained)?;
    let retained_outcome = assess_public(vec![retained])?;
    ensure_eq!(
        only_result(&retained_outcome)?.classification,
        Classification::Priced {
            monthly_savings: 100,
        },
    );

    let mut too_young = make_input(CheckId::IdleProvisionedTable, "tb-young", 100)?;
    too_young.evidence.age_days = 29;
    rebind(&mut too_young)?;
    let young_outcome = assess_public(vec![too_young])?;
    ensure_eq!(
        only_result(&young_outcome)?.classification,
        Classification::NotEligible,
    );
    assert_no_savings(&young_outcome)?;
    ensure!(young_outcome.recommendations.is_empty());

    let mut short_lookback = make_input(CheckId::IdleProvisionedTable, "tb-lookback", 100)?;
    short_lookback.evidence.lookback_hours = Some(335);
    rebind(&mut short_lookback)?;
    let lookback_outcome = assess_public(vec![short_lookback])?;
    ensure_eq!(
        only_result(&lookback_outcome)?.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidObservation),
    );
    assert_no_savings(&lookback_outcome)?;

    let mut short_index_lookback = make_input(CheckId::UnusedSecondaryIndex, "ix-lookback", 100)?;
    short_index_lookback.evidence.lookback_hours = Some(335);
    rebind(&mut short_index_lookback)?;
    let short_index_outcome = assess_public(vec![short_index_lookback])?;
    ensure_eq!(
        only_result(&short_index_outcome)?.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidObservation),
    );
    assert_no_savings(&short_index_outcome)?;

    let mut active = make_input(CheckId::IdleProvisionedTable, "tb-active", 100)?;
    active.evidence.observed_read_units = Some(1);
    rebind(&mut active)?;
    let active_outcome = assess_public(vec![active])?;
    ensure_eq!(
        only_result(&active_outcome)?.classification,
        Classification::NotEligible,
    );
    assert_no_savings(&active_outcome)?;
    ensure!(active_outcome.recommendations.is_empty());

    let valid_in_scope = make_input(CheckId::IdleProvisionedTable, "tb-scope", 100)?;
    let valid_scope_outcome = assess_public(vec![valid_in_scope.clone()])?;
    ensure_eq!(
        only_result(&valid_scope_outcome)?.classification,
        Classification::Priced {
            monthly_savings: 100,
        },
    );
    let mut foreign_scope = valid_in_scope;
    foreign_scope.binding.scope = b"aws/999999999999".to_vec();
    let foreign_scope_outcome = assess_public(vec![foreign_scope])?;
    ensure_eq!(
        only_result(&foreign_scope_outcome)?.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding),
    );
    assert_no_savings(&foreign_scope_outcome)?;
    ensure!(foreign_scope_outcome.recommendations.is_empty());

    let mut missing = make_input(CheckId::IdleProvisionedTable, "tb-missing", 100)?;
    missing.evidence.observations_available = false;
    rebind(&mut missing)?;
    let missing_outcome = assess_public(vec![missing])?;
    ensure_eq!(
        only_result(&missing_outcome)?.classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    );
    assert_no_savings(&missing_outcome)?;

    let duplicate = make_input(CheckId::IdleProvisionedTable, "tb-duplicate", 100)?;
    let duplicate_outcome = assess_public(vec![duplicate.clone(), duplicate])?;
    ensure_eq!(duplicate_outcome.results.len(), 1);
    ensure_eq!(duplicate_outcome.publication_len, 1);
    ensure_eq!(duplicate_outcome.total, 100);
    ensure_eq!(duplicate_outcome.recommendations.len(), 1);
    ensure_eq!(duplicate_outcome.csv.matches("123456789012").count(), 1);

    let mut index_active = make_input(CheckId::UnusedSecondaryIndex, "ix-active", 100)?;
    index_active.evidence.observed_read_units = Some(1);
    index_active.evidence.table_read_units = Some(1);
    rebind(&mut index_active)?;
    let index_outcome = assess_public(vec![index_active])?;
    ensure_eq!(
        only_result(&index_outcome)?.classification,
        Classification::NotEligible,
    );
    assert_no_savings(&index_outcome)?;
    ensure!(index_outcome.recommendations.is_empty());
    Ok(())
}

#[test]
fn public_index_retention_protection_suppresses_cleanup_and_recovers() -> Result<(), Box<dyn Error>>
{
    let eligible = make_input(CheckId::UnusedSecondaryIndex, "ix-retention", 100)?;
    let eligible_outcome = assess_public(vec![eligible.clone()])?;
    ensure_eq!(
        only_result(&eligible_outcome)?.classification,
        Classification::Priced {
            monthly_savings: 100,
        },
    );
    ensure_eq!(eligible_outcome.publication_len, 1);
    ensure_eq!(eligible_outcome.total, 100);
    let recommendation = recommendation_for(
        &eligible_outcome,
        CheckId::UnusedSecondaryIndex,
        "ix-retention",
    )?;
    ensure_eq!(recommendation.savings_micros, Some(100));
    ensure!(recommendation.savings_row);
    ensure!(
        eligible_outcome
            .csv
            .contains("123456789012,0.000100,USD,monthly,known\r\n")
    );

    let mut protected = eligible.clone();
    protected.evidence.age_days = 29;
    rebind(&mut protected)?;
    let protected_outcome = assess_public(vec![protected])?;
    ensure_eq!(
        only_result(&protected_outcome)?.classification,
        Classification::NotEligible,
    );
    assert_no_savings(&protected_outcome)?;
    ensure!(protected_outcome.recommendations.is_empty());

    let recovered = assess_public(vec![eligible])?;
    ensure_eq!(recovered, eligible_outcome);
    Ok(())
}
