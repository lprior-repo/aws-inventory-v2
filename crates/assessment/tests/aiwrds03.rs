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
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, FactError, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate, price_item_quantity};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::wrds03::{
    CheckId, ComponentCost, EligibleKind, NotAssessedReason, RdsBinding, RdsEvidence, RdsInput,
    SavingsOutcome, assess_rds, current_recommendations, priced_amount_text, savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const SOURCE: &str = "cur://rds";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn required_entry<T>(items: &[T]) -> Result<&T, Box<dyn Error>> {
    items
        .first()
        .ok_or_else(|| std::io::Error::other("expected at least one assessment item").into())
}

fn envelope() -> Result<Envelope, Box<dyn Error>> {
    Ok(Envelope::new(
        &inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        },
    )?)
}

fn proxy_evidence(capacity: i128, needed: i128, lookback_hours: i128) -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: Some(capacity),
        observed_needed_capacity_units: Some(needed),
        proxy_p95_connections: Some(25),
        connection_count: None,
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        lookback_hours: Some(lookback_hours),
        backup_retention_days: Some(0),
        deletion_protection: Some(false),
    }
}

fn idle_evidence(connections: i128, lookback_hours: i128) -> RdsEvidence {
    RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        proxy_p95_connections: None,
        connection_count: Some(connections),
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        lookback_hours: Some(lookback_hours),
        backup_retention_days: Some(0),
        deletion_protection: Some(false),
    }
}

fn input(check: CheckId, subject: &str, evidence: RdsEvidence) -> Result<RdsInput, Box<dyn Error>> {
    let (kind, period) = match check {
        CheckId::OverprovisionedProxyCapacity => ("AWS::RDS::DBProxy", 17),
        CheckId::IdleAuroraCluster => ("AWS::RDS::DBCluster", 18),
    };
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(subject)?,
    };
    let evidence_reference = evidence.evidence_reference(check, &resource);
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: check.finding_rule_id(),
        rule_version: b"1",
        subject_key: subject.as_bytes(),
        evidence_source: SOURCE.as_bytes(),
        evidence_reference,
        period,
        envelope: envelope()?,
    })?;
    Ok(RdsInput {
        binding: RdsBinding {
            resource,
            source: SOURCE.to_string(),
            stable_id: finding.stable_id(),
            evidence_reference,
            period,
        },
        check,
        evidence,
        cost: ComponentCost::unpriced(),
    })
}

fn finding_for(input: &RdsInput) -> Result<Finding, Box<dyn Error>> {
    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: input.check.finding_rule_id(),
        rule_version: b"1",
        subject_key: input.binding.resource.id.as_str().as_bytes(),
        evidence_source: input.binding.source.as_bytes(),
        evidence_reference: input.binding.evidence_reference,
        period: input.binding.period,
        envelope: envelope()?,
    })
    .map_err(Into::into)
}

fn put_section<'a>(
    builder: &mut ViewBuilder<'a>,
    findings: &[&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<(), Box<dyn Error>> {
    let coverage: Vec<ResourceCoverageEvidence> = keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE.as_bytes())
        })
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, SOURCE.as_bytes())).collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .copied()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let input = SectionInput {
        id: "rds-waste",
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
            observed: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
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
    builder.add_section_with_finding_resources(input, &finding_resources)?;
    Ok(())
}

fn with_view<T>(
    authoritative: &[RdsInput],
    f: impl FnOnce(&AssessmentView<'_>) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let findings = authoritative
        .iter()
        .map(finding_for)
        .collect::<Result<Vec<_>, _>>()?;
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    put_section(&mut builder, &finding_refs, &keys)?;
    let view = builder.finish();
    f(&view)
}

fn proxy_offer_index(monthly_cost: i128) -> Result<PriceIndex, Box<dyn Error>> {
    let hourly_units = monthly_cost
        .checked_div(9)
        .and_then(|amount| amount.checked_mul(125))
        .ok_or_else(|| std::io::Error::other("fixture monthly cost has no exact hourly quote"))?;
    let hourly_dollars = hourly_units / 10_000_000_000;
    let hourly_fraction = hourly_units % 10_000_000_000;
    let source = format!(
        r#"{{"formatVersion":"v1.0","publicationDate":"2024-12-01T00:00:00Z","products":{{"RDS-SKU":{{"sku":"RDS-SKU","productFamily":"Database Proxy","attributes":{{"servicecode":"AmazonRDS","regionCode":"us-east-1"}}}}}},"terms":{{"OnDemand":{{"RDS-SKU":{{"RDS-SKU.TERM":{{"sku":"RDS-SKU","offerTermCode":"TERM","effectiveDate":"2024-01-01T00:00:00Z","termAttributes":{{}},"priceDimensions":{{"RDS-SKU.TERM.hourly":{{"rateCode":"RDS-SKU.TERM.hourly","description":"proxy hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"{hourly_dollars}.{hourly_fraction:010}"}}}}}}}}}}}}}}}}"#
    );
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        source.as_bytes(),
    )?)
}

fn bind_proxy_price(
    input: &RdsInput,
    view: &AssessmentView<'_>,
) -> Result<RdsInput, Box<dyn Error>> {
    bind_proxy_price_at_cost(input, view, 18)
}

fn bind_proxy_price_at_cost(
    input: &RdsInput,
    view: &AssessmentView<'_>,
    monthly_cost: i128,
) -> Result<RdsInput, Box<dyn Error>> {
    let finding = view
        .findings()
        .find(|finding| finding.resource() == &input.binding.resource)
        .ok_or_else(|| std::io::Error::other("authoritative proxy finding is missing"))?;
    let index = proxy_offer_index(monthly_cost)?;
    let region = finding.resource().region.clone();
    let dimensions = [
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonRDS"),
    ];
    let candidates = [RateCandidate {
        sku: "RDS-SKU",
        dimension_code: "RDS-SKU.TERM.hourly",
    }];
    let at = PriceInstant::parse("2024-12-01T00:00:00Z")?;
    let monthly_hours = DecimalScaled::parse("720")?;
    let usage = UsageQuantity::new(Unit::Hours, monthly_hours)?;
    let quote = price_item_quantity(
        &index,
        ItemRateQuery {
            partition: Partition::Aws,
            region: &region,
            service_code: "AmazonRDS",
            dimensions: &dimensions,
            candidates: &candidates,
            term_attributes: &[],
            applicable_to: &[],
            term_type: "OnDemand",
            currency: Currency::USD,
            at,
            tier: 0,
        },
        usage,
    )?;
    input
        .clone()
        .with_proxy_item_price(&quote, &finding)
        .map_err(|error| std::io::Error::other(format!("{error:?}")).into())
}

#[test]
fn public_proxy_consumer_recovers_after_adverse_observation() -> Result<(), Box<dyn Error>> {
    macro_rules! assert_eq {
        ($left:expr, $right:expr $(,)?) => {{
            let left = &$left;
            let right = &$right;
            if left != right {
                return Err(std::io::Error::other(format!(
                    "assertion failed: left {:?}, right {:?}",
                    left, right
                ))
                .into());
            }
        }};
    }
    macro_rules! assert {
        ($condition:expr $(, $($message:tt)+)?) => {{
            if !$condition {
                return Err(std::io::Error::other(format!(
                    "assertion failed: {}",
                    stringify!($condition)
                ))
                .into());
            }
        }};
    }
    let proxy_input = input(
        CheckId::OverprovisionedProxyCapacity,
        "proxy-public",
        proxy_evidence(100, 85, 720),
    )?;
    with_view(
        std::slice::from_ref(&proxy_input),
        |view| -> Result<(), Box<dyn Error>> {
            let valid = bind_proxy_price(&proxy_input, view)?;
            let first = assess_rds(view, std::slice::from_ref(&valid));
            assert_eq!(first.items().len(), 1);
            assert_eq!(first.publication().len(), 1);
            assert_eq!(first.priced_total_monthly_savings(), 270);
            let result = required_entry(first.items())?;
            assert_eq!(result.subject_id(), "proxy-public");
            assert_eq!(result.check_id(), "rds.overprovisioned_proxy_capacity");
            assert_eq!(result.evidence().proxy_capacity_units, Some(100));
            assert_eq!(result.evidence().observed_needed_capacity_units, Some(85));
            assert_eq!(result.evidence().lookback_hours, Some(720));
            assert_eq!(result.priced_monthly_savings_micros(), Some(270));
            assert_eq!(result.unpriced_reason(), None);
            assert!(result.remediation().is_some());

            let repeated = assess_rds(view, &[valid.clone(), valid.clone()]);
            assert_eq!(repeated.items().len(), 1);
            assert_eq!(repeated.publication().len(), 1);
            assert_eq!(repeated.priced_total_monthly_savings(), 270);
            assert_eq!(current_recommendations(view, &repeated).len(), 1);

            let recommendations = current_recommendations(view, &first);
            assert_eq!(recommendations.len(), 1);
            let recommendation = required_entry(&recommendations)?;
            assert_eq!(recommendation.subject_id(), "proxy-public");
            assert_eq!(
                recommendation.check_id(),
                "rds.overprovisioned_proxy_capacity"
            );
            assert_eq!(
                recommendation.evidence_reference(),
                proxy_input.binding.evidence_reference
            );
            assert_eq!(recommendation.evidence_period(), 17);
            assert_eq!(recommendation.priced_monthly_savings_micros(), Some(270));
            let amount = priced_amount_text(recommendation);
            assert_eq!(amount.as_deref(), Some("0.000270"));
            assert!(
                savings_input(
                    view,
                    &first,
                    recommendation,
                    amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )?
                .is_some()
            );

            let mut adverse = valid.clone();
            adverse.evidence.proxy_capacity_units = Some(40);
            adverse.evidence.observed_needed_capacity_units = Some(0);
            let rejected = assess_rds(view, &[adverse]);
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            assert_eq!(
                required_entry(rejected.items())?.unpriced_reason(),
                Some(NotAssessedReason::InvalidBinding)
            );
            assert!(current_recommendations(view, &rejected).is_empty());
            assert!(matches!(
                savings_input(
                    view,
                    &rejected,
                    recommendation,
                    amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(inventory_assessment::report::csv::savings::SavingsInputError::InvalidAmount)
            ));
            assert!(matches!(
                savings_input(
                    view,
                    &rejected,
                    recommendation,
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(inventory_assessment::report::csv::savings::SavingsInputError::InvalidAmount)
            ));

            let active = input(
                CheckId::OverprovisionedProxyCapacity,
                "proxy-public",
                proxy_evidence(100, 100, 720),
            )?;
            with_view(
                std::slice::from_ref(&active),
                |active_view| -> Result<(), Box<dyn Error>> {
                    let resolved_active = bind_proxy_price(&active, active_view)?;
                    let assessment =
                        assess_rds(active_view, std::slice::from_ref(&resolved_active));
                    assert!(assessment.publication().is_empty());
                    assert_eq!(assessment.priced_total_monthly_savings(), 0);
                    let resolved_result = required_entry(assessment.items())?;
                    assert_eq!(resolved_result.subject_id(), "proxy-public");
                    assert_eq!(
                        resolved_result.check_id(),
                        "rds.overprovisioned_proxy_capacity"
                    );
                    assert_eq!(resolved_result.evidence().proxy_capacity_units, Some(100));
                    assert_eq!(
                        resolved_result.evidence().observed_needed_capacity_units,
                        Some(100)
                    );
                    assert_eq!(resolved_result.priced_monthly_savings_micros(), None);
                    assert!(current_recommendations(active_view, &assessment).is_empty());
                    Ok(())
                },
            )?;

            let recovered = assess_rds(view, std::slice::from_ref(&valid));
            assert_eq!(recovered.publication().len(), 1);
            assert_eq!(recovered.priced_total_monthly_savings(), 270);
            assert_eq!(
                required_entry(recovered.items())?.priced_monthly_savings_micros(),
                Some(270)
            );
            Ok(())
        },
    )?;
    Ok(())
}

#[test]
fn public_proxy_insufficient_lookback_is_not_priced() -> Result<(), Box<dyn Error>> {
    macro_rules! assert_eq {
        ($left:expr, $right:expr $(,)?) => {{
            let left = &$left;
            let right = &$right;
            if left != right {
                return Err(std::io::Error::other(format!(
                    "assertion failed: left {:?}, right {:?}",
                    left, right
                ))
                .into());
            }
        }};
    }
    macro_rules! assert {
        ($condition:expr $(, $($message:tt)+)?) => {{
            if !$condition {
                return Err(std::io::Error::other(format!(
                    "assertion failed: {}",
                    stringify!($condition)
                ))
                .into());
            }
        }};
    }
    let input = input(
        CheckId::OverprovisionedProxyCapacity,
        "proxy-public",
        proxy_evidence(20, 5, 0),
    )?;
    with_view(
        std::slice::from_ref(&input),
        |view| -> Result<(), Box<dyn Error>> {
            let priced = bind_proxy_price(&input, view)?;
            let assessment = assess_rds(view, std::slice::from_ref(&priced));
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert_eq!(
                required_entry(assessment.items())?.unpriced_reason(),
                Some(NotAssessedReason::InsufficientLookbackHours)
            );
            let recommendations = current_recommendations(view, &assessment);
            assert_eq!(recommendations.len(), 1);
            let recommendation = required_entry(&recommendations)?;
            assert_eq!(
                recommendation.outcome(),
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::InsufficientLookbackHours
                }
            );
            assert_eq!(priced_amount_text(recommendation), None);
            assert!(matches!(
                savings_input(
                    view,
                    &assessment,
                    recommendation,
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                )?,
                None
            ));
            Ok(())
        },
    )?;
    Ok(())
}

#[test]
fn public_aurora_consumer_preserves_unpriced_reason_and_recovery() -> Result<(), Box<dyn Error>> {
    macro_rules! assert_eq {
        ($left:expr, $right:expr $(,)?) => {{
            let left = &$left;
            let right = &$right;
            if left != right {
                return Err(std::io::Error::other(format!(
                    "assertion failed: left {:?}, right {:?}",
                    left, right
                ))
                .into());
            }
        }};
    }
    macro_rules! assert {
        ($condition:expr $(, $($message:tt)+)?) => {{
            if !$condition {
                return Err(std::io::Error::other(format!(
                    "assertion failed: {}",
                    stringify!($condition)
                ))
                .into());
            }
        }};
    }
    let input = input(
        CheckId::IdleAuroraCluster,
        "aurora-public",
        idle_evidence(0, 720),
    )?;
    with_view(
        std::slice::from_ref(&input),
        |view| -> Result<(), Box<dyn Error>> {
            let first = assess_rds(view, std::slice::from_ref(&input));
            assert_eq!(first.items().len(), 1);
            assert!(first.publication().is_empty());
            assert_eq!(first.priced_total_monthly_savings(), 0);
            let result = required_entry(first.items())?;
            assert_eq!(result.subject_id(), "aurora-public");
            assert_eq!(result.check_id(), "rds.idle_aurora_cluster");
            assert_eq!(result.evidence().connection_count, Some(0));
            assert_eq!(result.evidence().lookback_hours, Some(720));
            assert_eq!(result.priced_monthly_savings_micros(), None);
            assert_eq!(
                result.unpriced_reason(),
                Some(NotAssessedReason::MissingComponentCost)
            );
            assert_eq!(result.remediation(), None);

            let repeated = assess_rds(view, &[input.clone(), input.clone()]);
            assert_eq!(repeated.items().len(), 1);
            assert!(repeated.publication().is_empty());
            assert_eq!(current_recommendations(view, &repeated).len(), 1);

            let recommendations = current_recommendations(view, &first);
            assert_eq!(recommendations.len(), 1);
            let recommendation = required_entry(&recommendations)?;
            assert_eq!(recommendation.subject_id(), "aurora-public");
            assert_eq!(recommendation.check_id(), "rds.idle_aurora_cluster");
            assert_eq!(
                recommendation.evidence_reference(),
                input.binding.evidence_reference
            );
            assert_eq!(recommendation.evidence_period(), 18);
            assert_eq!(recommendation.priced_monthly_savings_micros(), None);
            assert_eq!(
                recommendation.outcome(),
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::MissingComponentCost
                }
            );
            assert!(matches!(
                savings_input(
                    view,
                    &first,
                    recommendation,
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                )?,
                None
            ));

            let mut adverse = input.clone();
            adverse.evidence.lookback_hours = None;
            let rejected = assess_rds(view, &[adverse]);
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            assert_eq!(
                required_entry(rejected.items())?.unpriced_reason(),
                Some(NotAssessedReason::InvalidBinding)
            );
            assert!(current_recommendations(view, &rejected).is_empty());

            let recovered = assess_rds(view, std::slice::from_ref(&input));
            assert!(recovered.publication().is_empty());
            assert_eq!(recovered.priced_total_monthly_savings(), 0);
            assert_eq!(
                required_entry(recovered.items())?.unpriced_reason(),
                Some(NotAssessedReason::MissingComponentCost)
            );
            Ok(())
        },
    )?;
    Ok(())
}

#[test]
fn public_proxy_p95_ratio_above_capacity_is_not_priced() -> Result<(), Box<dyn Error>> {
    macro_rules! assert_eq {
        ($left:expr, $right:expr $(,)?) => {{
            let left = &$left;
            let right = &$right;
            if left != right {
                return Err(std::io::Error::other(format!(
                    "assertion failed: left {:?}, right {:?}",
                    left, right
                ))
                .into());
            }
        }};
    }
    macro_rules! assert {
        ($condition:expr $(, $($message:tt)+)?) => {{
            if !$condition {
                return Err(std::io::Error::other(format!(
                    "assertion failed: {}",
                    stringify!($condition)
                ))
                .into());
            }
        }};
    }
    let input = input(
        CheckId::OverprovisionedProxyCapacity,
        "proxy-under-capacity",
        proxy_evidence(99, 0, 720),
    )?;
    with_view(
        std::slice::from_ref(&input),
        |view| -> Result<(), Box<dyn Error>> {
            let resolved_input = bind_proxy_price(&input, view)?;
            let assessment = assess_rds(view, std::slice::from_ref(&resolved_input));
            assert_eq!(assessment.items().len(), 1);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert_eq!(required_entry(assessment.items())?.unpriced_reason(), None);
            assert_eq!(
                required_entry(assessment.items())?.priced_monthly_savings_micros(),
                None
            );
            let recommendations = current_recommendations(view, &assessment);
            assert_eq!(recommendations.len(), 0);
            Ok(())
        },
    )?;
    Ok(())
}

#[test]
fn public_proxy_p95_above_contract_boundary_is_not_priced() -> Result<(), Box<dyn Error>> {
    let input = input(
        CheckId::OverprovisionedProxyCapacity,
        "proxy-over-p95",
        RdsEvidence {
            proxy_p95_connections: Some(26),
            ..proxy_evidence(100, 0, 720)
        },
    )?;
    with_view(
        std::slice::from_ref(&input),
        |view| -> Result<(), Box<dyn Error>> {
            let resolved_input = bind_proxy_price(&input, view)?;
            let assessment = assess_rds(view, std::slice::from_ref(&resolved_input));
            assert_eq!(assessment.items().len(), 1);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert_eq!(
                required_entry(assessment.items())?.priced_monthly_savings_micros(),
                None
            );
            assert!(current_recommendations(view, &assessment).is_empty());
            Ok(())
        },
    )?;
    Ok(())
}

#[test]
fn public_proxy_arithmetic_overflow_with_authentic_price_fails_closed() -> Result<(), Box<dyn Error>>
{
    let inputs = (0..=100)
        .map(|index| {
            input(
                CheckId::OverprovisionedProxyCapacity,
                &format!("proxy-overflow-{index}"),
                proxy_evidence(100, 0, 720),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    with_view(&inputs, |view| {
        let overflow_cost = (i128::MAX / 10_000 / 9) * 9;
        let priced = inputs
            .iter()
            .map(|input| bind_proxy_price_at_cost(input, view, overflow_cost))
            .collect::<Result<Vec<_>, _>>()?;
        let assessment = assess_rds(view, &priced);
        assert_eq!(assessment.items().len(), inputs.len());
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert!(assessment.items().iter().all(|result| {
            result.unpriced_reason() == Some(NotAssessedReason::ArithmeticOverflow)
        }));
        let recommendations = current_recommendations(view, &assessment);
        assert_eq!(recommendations.len(), inputs.len());
        assert!(recommendations.iter().all(|recommendation| {
            recommendation.outcome()
                == SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::ArithmeticOverflow,
                }
        }));
        Ok(())
    })?;
    Ok(())
}

#[test]
fn public_rds_protection_and_retention_block_remediation() -> Result<(), Box<dyn Error>> {
    macro_rules! assert_eq {
        ($left:expr, $right:expr $(,)?) => {{
            let left = &$left;
            let right = &$right;
            if left != right {
                return Err(std::io::Error::other(format!(
                    "assertion failed: left {:?}, right {:?}",
                    left, right
                ))
                .into());
            }
        }};
    }
    macro_rules! assert {
        ($condition:expr $(, $($message:tt)+)?) => {{
            if !$condition {
                return Err(std::io::Error::other(format!(
                    "assertion failed: {}",
                    stringify!($condition)
                ))
                .into());
            }
        }};
    }
    let protected_proxy = input(
        CheckId::OverprovisionedProxyCapacity,
        "proxy-protected",
        RdsEvidence {
            deletion_protection: Some(true),
            ..proxy_evidence(100, 85, 720)
        },
    )?;
    let retained_aurora = input(
        CheckId::IdleAuroraCluster,
        "aurora-retained",
        RdsEvidence {
            backup_retention_days: Some(30),
            ..idle_evidence(0, 720)
        },
    )?;
    with_view(
        &[protected_proxy.clone(), retained_aurora.clone()],
        |view| -> Result<(), Box<dyn Error>> {
            let resolved_protected_proxy = bind_proxy_price(&protected_proxy, view)?;
            let assessment = assess_rds(view, &[resolved_protected_proxy, retained_aurora]);
            assert_eq!(assessment.items().len(), 2);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            for result in assessment.items() {
                assert_eq!(
                    result.unpriced_reason(),
                    Some(NotAssessedReason::ExcludedProtected)
                );
                assert_eq!(result.remediation(), None);
            }
            Ok(())
        },
    )?;
    Ok(())
}
