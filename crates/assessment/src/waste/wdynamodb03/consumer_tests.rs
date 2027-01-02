use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    Finding, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;

const TABLE: &str = "shared-table";
const SOURCE: &str = "dynamodb://integration";
const PERIOD: u64 = 19;
const OBSERVED_AT_MS: u64 = 1_700_000_000_000;

fn metadata_evidence() -> DynamoDbEvidence {
    DynamoDbEvidence {
        deployed_table: true,
        billing_mode: BillingMode::Provisioned,
        scaling_policy_observed: true,
        demand_observed: true,
        trace_observed: true,
        min_capacity_observed: true,
        interval_hours: 720,
        min_rcu: 100,
        p95_rcu: 25,
        service_floor_rcu: 20,
        provisioned_request_units: 1_000,
        on_demand_request_units: 1_000,
        provisioned_quote_usd_micros: Some(12_000_000),
        on_demand_quote_usd_micros: Some(10_000_000),
        quote_source: QuoteSource::SyntheticFixture,
    }
}

fn metadata_key(account: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::DynamoDB::Table")?,
        id: ResourceId::parse(TABLE)?,
    })
}

fn metadata_finding(check: CheckId, key: &ResourceKey) -> Result<Finding, Box<dyn Error>> {
    let scope = format!("aws/{}", key.account.as_str());
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: TABLE.as_bytes(),
        evidence_source: SOURCE.as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([41; 32]),
        period: PERIOD,
        envelope,
    })?)
}

fn metadata_input(check: CheckId, key: &ResourceKey, finding: &Finding) -> DynamoDbInput {
    DynamoDbInput {
        binding: DynamoDbBinding {
            resource: key.clone(),
            source: SOURCE.to_owned(),
            stable_id: finding.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([41; 32]),
            period: PERIOD,
        },
        check,
        evidence: metadata_evidence(),
    }
}

fn metadata_view<'data>(
    findings: &[&'data Finding],
    keys: &[&'data ResourceKey],
) -> Result<AssessmentView<'data>, Box<dyn Error>> {
    let coverage = keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE.as_bytes())
        })
        .collect::<Vec<_>>();
    let source_links = keys
        .iter()
        .map(|key| (*key, SOURCE.as_bytes()))
        .collect::<Vec<_>>();
    let bindings = findings
        .iter()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect::<Vec<_>>();
    let eligible = u32::try_from(keys.len())?;
    let section = SectionInput {
        id: "dynamodb-waste",
        status: SectionStatus::Complete,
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
    };
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(section, &bindings)?;
    Ok(builder.finish())
}

#[test]
fn priced_savings_require_usd_monthly_metadata() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ProvisionedVsOnDemand;
    let key = metadata_key("123456789012")?;
    let finding = metadata_finding(check, &key)?;
    let view = metadata_view(&[&finding], &[&key])?;
    let assessment = assess_dynamodb(
        &view,
        &DynamoDbRequest {
            inputs: vec![metadata_input(check, &key, &finding)],
            rates: DynamoDbRates::unresolved(),
        },
    );
    let recs = recommendations(&view, &assessment);
    let [recommendation] = recs.as_slice() else {
        return Err("expected one priced recommendation".into());
    };
    let amount = priced_amount_text(recommendation).ok_or("expected priced amount")?;
    let input = savings_input(
        &view,
        &assessment,
        recommendation,
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("expected USD/Monthly accepted")?;
    assert_eq!(input.amount().map(|value| value.as_str()), Some(amount.as_str()));
    assert_eq!(input.currency().as_str(), "USD");
    assert_eq!(input.billing_period(), BillingPeriod::Monthly);
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            recommendation,
            Some(&amount),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidCurrency)
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            recommendation,
            Some(&amount),
            "USD",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    assert_eq!(
        savings_input(
            &view,
            &assessment,
            recommendation,
            Some("999.00"),
            "EUR",
            BillingPeriod::Annual,
        ),
        Err(SavingsInputError::InvalidAmount)
    );
    let mut unpriced_input = metadata_input(check, &key, &finding);
    unpriced_input.evidence.provisioned_quote_usd_micros = None;
    let unpriced_assessment = assess_dynamodb(
        &view,
        &DynamoDbRequest {
            inputs: vec![unpriced_input],
            rates: DynamoDbRates::unresolved(),
        },
    );
    let unpriced_recs = recommendations(&view, &unpriced_assessment);
    let [unpriced] = unpriced_recs.as_slice() else {
        return Err("expected one unpriced recommendation".into());
    };
    assert!(matches!(unpriced.outcome, SavingsOutcome::NotPriced(_)));
    assert!(
        savings_input(
            &view,
            &unpriced_assessment,
            unpriced,
            None,
            "EUR",
            BillingPeriod::Annual,
        )?
        .is_none()
    );
    Ok(())
}
