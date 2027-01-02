use std::error::Error;

use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use crate::prices::p02::{PriceInstant, ingest_offer_file};
use crate::prices::p07::{DatabaseEngine, Deployment, ManagedDbQuery, price_managed_db};
use crate::prices::quote::{ItemRateQuery, RateCandidate, price_item_quantity};
use crate::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;

fn offer_index(
    check: CheckId,
    monthly_cost: i128,
) -> Result<crate::prices::p02::PriceIndex, Box<dyn std::error::Error>> {
    let hourly_units = monthly_cost
        .checked_div(9)
        .and_then(|amount| amount.checked_mul(125))
        .ok_or_else(|| {
            std::io::Error::other("fixture monthly cost cannot be represented hourly")
        })?;
    offer_index_for_hourly_units(check, hourly_units)
}

fn offer_index_for_hourly_units(
    check: CheckId,
    hourly_units: i128,
) -> Result<crate::prices::p02::PriceIndex, Box<dyn std::error::Error>> {
    let family = match check {
        CheckId::OverprovisionedProxyCapacity => "Database Proxy",
        CheckId::IdleAuroraCluster => "Database Instance",
    };
    let dimensions = match check {
        CheckId::OverprovisionedProxyCapacity => {
            r#""servicecode":"AmazonRDS","regionCode":"us-east-1""#
        }
        CheckId::IdleAuroraCluster => {
            r#""servicecode":"AmazonRDS","regionCode":"us-east-1","databaseEngine":"Aurora MySQL","deploymentOption":"Aurora""#
        }
    };
    let description = match check {
        CheckId::OverprovisionedProxyCapacity => "proxy hourly",
        CheckId::IdleAuroraCluster => "instance hour",
    };
    let hourly_dollars = hourly_units / 10_000_000_000;
    let hourly_fraction = hourly_units % 10_000_000_000;
    let source = format!(
        r#"{{"formatVersion":"v1.0","publicationDate":"2024-12-01T00:00:00Z","products":{{"RDS-SKU":{{"sku":"RDS-SKU","productFamily":"{family}","attributes":{{{dimensions}}}}}}},"terms":{{"OnDemand":{{"RDS-SKU":{{"RDS-SKU.TERM":{{"sku":"RDS-SKU","offerTermCode":"TERM","effectiveDate":"2024-01-01T00:00:00Z","termAttributes":{{}},"priceDimensions":{{"RDS-SKU.TERM.hourly":{{"rateCode":"RDS-SKU.TERM.hourly","description":"{description}","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"{hourly_dollars}.{hourly_fraction:010}"}}}}}}}}}}}}}}}}"#
    );
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        source.as_bytes(),
    )?)
}

fn bind_prices(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> Vec<RdsInput> {
    inputs
        .iter()
        .map(|input| {
            if input.cost.pricing_binding.is_some() {
                return input.clone();
            }
            let Some(monthly_cost) = input.cost.usd_micros_per_month else {
                return input.clone();
            };
            let Some(finding) = view.findings().find(|finding| {
                finding.resource() == &input.binding.resource
                    && finding.stable_id() == input.binding.stable_id
                    && finding.finding().selected_provenance().evidence_reference()
                        == input.binding.evidence_reference
                    && finding.finding().period() == input.binding.period
            }) else {
                return input.clone();
            };
            let Ok(index) = offer_index(input.check, monthly_cost) else {
                return input.clone();
            };
            let region = finding.resource().region.clone();
            match input.check {
                CheckId::OverprovisionedProxyCapacity => {
                    let dimensions = [
                        ("regionCode", region.as_str()),
                        ("servicecode", "AmazonRDS"),
                    ];
                    let candidates = [RateCandidate {
                        sku: "RDS-SKU",
                        dimension_code: "RDS-SKU.TERM.hourly",
                    }];
                    let Ok(at) = PriceInstant::parse("2024-12-01T00:00:00Z") else {
                        return input.clone();
                    };
                    let Ok(monthly_hours) = DecimalScaled::parse("720") else {
                        return input.clone();
                    };
                    let Ok(usage) = UsageQuantity::new(Unit::Hours, monthly_hours) else {
                        return input.clone();
                    };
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
                    );
                    let Ok(resolved_quote) = quote else {
                        return input.clone();
                    };
                    input
                        .clone()
                        .with_proxy_item_price(&resolved_quote, &finding)
                        .unwrap_or_else(|_| input.clone())
                }
                CheckId::IdleAuroraCluster => {
                    let Ok(resolved_index) = offer_index(input.check, monthly_cost) else {
                        return input.clone();
                    };
                    let Ok(at) = PriceInstant::parse("2024-12-01T00:00:00Z") else {
                        return input.clone();
                    };
                    let quote = price_managed_db(
                        &resolved_index,
                        ManagedDbQuery {
                            engine: DatabaseEngine::AuroraMySql,
                            deployment: Deployment::Aurora,
                            region: &region,
                            sku: "RDS-SKU",
                            dimension_code: "RDS-SKU.TERM.hourly",
                            cores: 2,
                            support_start_seconds: 0,
                            support_end_seconds: 2_592_000,
                            currency: Currency::USD,
                            at,
                        },
                    );
                    let Ok(resolved_quote) = quote else {
                        return input.clone();
                    };
                    input
                        .clone()
                        .with_managed_db_price(&resolved_quote, &finding)
                        .unwrap_or_else(|_| input.clone())
                }
            }
        })
        .collect()
}

fn assess_rds(view: &AssessmentView<'_>, inputs: &[RdsInput]) -> RdsAssessment {
    let priced = bind_prices(view, inputs);
    super::assess_rds(view, &priced)
}

fn rds_resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn rds_finding_for_input(input: &RdsInput) -> Result<Finding, FactError> {
    let scope = b"aws/123456789012";
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: input.check.finding_rule_id(),
        rule_version: b"1",
        subject_key: input.binding.resource.id.as_str().as_bytes(),
        evidence_source: input.binding.source.as_bytes(),
        evidence_reference: input.binding.evidence_reference,
        period: input.binding.period,
        envelope,
    })
}

fn rds_binding(
    check: CheckId,
    kind: &str,
    subject: &str,
    evidence: RdsEvidence,
    period: u64,
) -> RdsBinding {
    let source = "cur://rds";
    let resource = rds_resource(kind, subject).expect("valid RDS resource");
    let reference = evidence.evidence_reference(check, &resource);
    let finding = {
        let scope = b"aws/123456789012";
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, scope).expect("known scope"),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        })
        .expect("valid envelope");
        Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: check.finding_rule_id(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: source.as_bytes(),
            evidence_reference: reference,
            period,
            envelope,
        })
        .expect("valid finding")
    };
    RdsBinding {
        resource,
        source: source.to_string(),
        stable_id: finding.stable_id(),
        evidence_reference: reference,
        period,
    }
}

fn rebind_evidence(input: &mut RdsInput) {
    input.binding.evidence_reference = input
        .evidence
        .evidence_reference(input.check, &input.binding.resource);
    let finding = rds_finding_for_input(input).expect("valid observation finding");
    input.binding.stable_id = finding.stable_id();
}
fn proxy_input(subject: &str, capacity: i128, needed: i128, unit_cost: Option<i128>) -> RdsInput {
    let evidence = RdsEvidence {
        kind: EligibleKind::RdsProxy,
        proxy_capacity_units: Some(100),
        observed_needed_capacity_units: capacity
            .checked_sub(needed)
            .and_then(|excess| 100_i128.checked_sub(excess)),
        proxy_p95_connections: Some(25),
        connection_count: None,
        query_count_per_day: None,
        cluster_running: None,
        standby_present: None,
        lookback_hours: Some(720),
        backup_retention_days: Some(0),
        deletion_protection: Some(false),
    };
    RdsInput {
        binding: rds_binding(
            CheckId::OverprovisionedProxyCapacity,
            "AWS::RDS::DBProxy",
            subject,
            evidence,
            17,
        ),
        check: CheckId::OverprovisionedProxyCapacity,
        evidence,
        cost: ComponentCost::unbound(unit_cost),
    }
}

fn aurora_input(subject: &str, connections: i128, cluster_cost: Option<i128>) -> RdsInput {
    let evidence = RdsEvidence {
        kind: EligibleKind::AuroraCluster,
        proxy_capacity_units: None,
        observed_needed_capacity_units: None,
        proxy_p95_connections: None,
        connection_count: Some(connections),
        query_count_per_day: Some(0),
        cluster_running: Some(true),
        standby_present: Some(false),
        lookback_hours: Some(720),
        backup_retention_days: Some(0),
        deletion_protection: Some(false),
    };
    RdsInput {
        binding: rds_binding(
            CheckId::IdleAuroraCluster,
            "AWS::RDS::DBCluster",
            subject,
            evidence,
            18,
        ),
        check: CheckId::IdleAuroraCluster,
        evidence,
        cost: ComponentCost::unbound(cluster_cost),
    }
}

fn valid_input(check: CheckId, subject: &str) -> RdsInput {
    match check {
        CheckId::OverprovisionedProxyCapacity => proxy_input(subject, 20, 5, Some(18)),
        CheckId::IdleAuroraCluster => aurora_input(subject, 0, Some(108)),
    }
}

fn expected_savings(check: CheckId) -> i128 {
    match check {
        CheckId::OverprovisionedProxyCapacity => 270,
        CheckId::IdleAuroraCluster => 0,
    }
}

fn expected_savings_text(check: CheckId) -> &'static str {
    match check {
        CheckId::OverprovisionedProxyCapacity => "0.000270",
        CheckId::IdleAuroraCluster => "0.000000",
    }
}

fn expected_component_cost(check: CheckId) -> i128 {
    match check {
        CheckId::OverprovisionedProxyCapacity => 18,
        CheckId::IdleAuroraCluster => 108,
    }
}

fn put_section<'a>(
    builder: &mut ViewBuilder<'a>,
    findings: &[&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<(), Box<dyn std::error::Error>> {
    put_section_with_mode(builder, findings, keys, false)
}

fn put_section_with_mode<'a>(
    builder: &mut ViewBuilder<'a>,
    findings: &[&'a Finding],
    keys: &'a [ResourceKey],
    replace: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    put_section_named(builder, "rds-waste", findings, keys, replace)
}

fn put_partial_unobserved_section<'a>(
    builder: &mut ViewBuilder<'a>,
    input: &'a RdsInput,
    finding: &'a Finding,
) -> Result<(), Box<dyn std::error::Error>> {
    let key = &input.binding.resource;
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        false,
        input.binding.source.as_bytes(),
    )];
    let source_links = [(key, input.binding.source.as_bytes())];
    let finding_resources = [FindingResourceBinding::new(finding, key)];
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "rds-partial",
            status: SectionStatus::Partial,
            findings: &[finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 0,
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
            observed_at_ms: 1_735_689_600_000,
        },
        &finding_resources,
    )?;
    Ok(())
}

fn put_section_named<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    findings: &[&'a Finding],
    keys: &'a [ResourceKey],
    replace: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let unique_keys = keys
        .iter()
        .enumerate()
        .filter_map(|(index, key)| (!keys[..index].contains(key)).then_some(key))
        .collect::<Vec<_>>();
    let observed_keys = unique_keys
        .iter()
        .copied()
        .filter(|key| {
            findings.iter().zip(keys).any(|(finding, finding_key)| {
                finding_key == *key && finding.subject_key() == key.id.as_str().as_bytes()
            })
        })
        .count();
    let source_for_key = |key: &ResourceKey| {
        findings
            .iter()
            .zip(keys)
            .find(|(finding, finding_key)| {
                *finding_key == key && finding.subject_key() == key.id.as_str().as_bytes()
            })
            .map_or(b"cur://rds" as &[u8], |(finding, _)| {
                finding.evidence_source()
            })
    };
    let coverage: Vec<ResourceCoverageEvidence> = unique_keys
        .iter()
        .copied()
        .map(|key| {
            ResourceCoverageEvidence::new(
                key,
                Eligibility::Eligible,
                findings.iter().zip(keys).any(|(finding, finding_key)| {
                    finding_key == key && finding.subject_key() == key.id.as_str().as_bytes()
                }),
                source_for_key(key),
            )
        })
        .collect();
    let source_links: Vec<_> = unique_keys
        .iter()
        .copied()
        .map(|key| (key, source_for_key(key)))
        .collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .copied()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let input = SectionInput {
        id,
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(unique_keys.len()).map_err(|_| FactError::AllocationFailed)?,
            observed: u32::try_from(observed_keys).map_err(|_| FactError::AllocationFailed)?,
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
        observed_at_ms: 1_735_689_600_000,
    };
    if replace {
        builder.replace_section_with_finding_resources(input, &finding_resources)?;
    } else {
        builder.add_section_with_finding_resources(input, &finding_resources)?;
    }
    Ok(())
}

fn with_view<T>(authoritative: &[RdsInput], f: impl FnOnce(&AssessmentView<'_>) -> T) -> T {
    let findings = authoritative
        .iter()
        .map(|input| rds_finding_for_input(input).expect("valid authoritative finding"))
        .collect::<Vec<_>>();
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    if !authoritative.is_empty() {
        put_section(&mut builder, &finding_refs, &keys).expect("valid authoritative view");
    }
    let view = builder.finish();
    f(&view)
}

fn safe_report_with_consent<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn std::error::Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    if cost_consent {
        policy = policy.with_cost_consent();
    }
    Ok(share_view(view, &policy)?)
}

#[derive(Debug)]
enum ProjectCsvError {
    ExpectedOneRecommendation { found: usize },
    MissingRecommendation,
    MissingPricedSavingsRow,
    Source(String),
}

impl std::fmt::Display for ProjectCsvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExpectedOneRecommendation { found } => {
                write!(f, "expected one recommendation, got {found}")
            }
            Self::MissingRecommendation => write!(f, "expected one recommendation, got none"),
            Self::MissingPricedSavingsRow => write!(f, "no priced savings row produced"),
            Self::Source(message) => f.write_str(message),
        }
    }
}

fn project_csv_request(
    authoritative: &[RdsInput],
    requested: &[RdsInput],
    cost_consent: bool,
) -> Result<String, ProjectCsvError> {
    with_view(authoritative, |view| {
        let assessment = assess_rds(view, requested);
        let recommendations = current_recommendations(view, &assessment);
        if recommendations.len() != 1 {
            return Err(ProjectCsvError::ExpectedOneRecommendation {
                found: recommendations.len(),
            });
        }
        let recommendation = recommendations
            .first()
            .ok_or(ProjectCsvError::MissingRecommendation)?;
        let amount_text = priced_amount_text(recommendation);
        let savings = savings_input(
            view,
            &assessment,
            recommendation,
            amount_text.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|error| ProjectCsvError::Source(error.to_string()))?
        .ok_or(ProjectCsvError::MissingPricedSavingsRow)?;
        let safe = safe_report_with_consent(view, cost_consent)
            .map_err(|error| ProjectCsvError::Source(error.to_string()))?;
        encode_savings_csv(view, &safe, &[savings])
            .map_err(|error| ProjectCsvError::Source(error.to_string()))
    })
}

fn project_csv(input: RdsInput, cost_consent: bool) -> Result<String, String> {
    project_csv_request(
        std::slice::from_ref(&input),
        std::slice::from_ref(&input),
        cost_consent,
    )
    .map_err(|error| error.to_string())
}

#[test]
fn public_caller_projects_each_priced_id_through_existing_savings_csv() {
    let proxy = project_csv(
        valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-csv"),
        true,
    )
    .expect("proxy CSV projection");
    assert_eq!(
        proxy,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000270,USD,monthly,known\r\n")
    );
    let aurora_input = valid_input(CheckId::IdleAuroraCluster, "aurora-csv");
    with_view(&[aurora_input.clone()], |view| {
        let assessment = assess_rds(view, &[aurora_input]);
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
        assert_eq!(
            assessment.items()[0].unpriced_reason(),
            Some(NotAssessedReason::IncompleteClusterPricingScope)
        );
    });
}

#[test]
fn duplicate_public_input_produces_one_csv_row() {
    let input = valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-duplicate-csv");
    let duplicate = input.clone();
    let caller_inputs = [input.clone(), duplicate];
    let csv = project_csv_request(std::slice::from_ref(&input), &caller_inputs, true)
        .expect("duplicate input still has one authentic projection");
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000270,USD,monthly,known\r\n")
    );
    assert_eq!(csv.matches("123456789012").count(), 1);
}

#[test]
fn csv_without_cost_consent_withholds_amount_and_marks_coverage_unknown() {
    let csv = project_csv(
        valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-no-consent"),
        false,
    )
    .expect("projection without consent");
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    assert!(!csv.contains(",0,"));
}

#[test]
fn policy_rows_describe_each_ids_contract() {
    assert_eq!(
        RDS_POLICY[0],
        RdsPolicy {
            check: CheckId::OverprovisionedProxyCapacity,
            eligible_kind: EligibleKind::RdsProxy,
            aws_source: "rds:DescribeDBProxies+CloudWatch",
            units: "excess-capacity-unit-month",
            signal: "maximum proxy capacity units and p95 connections",
            lookback_hours: 720,
            proxy_p95_connections_max: Some(25),
            aurora_queries_per_day_max: None,
            aurora_connections_max: None,
            exclusions: "connection burst and failover headroom; deletion protection; backup retention of 30 days or more",
            remediation: "Reduce proxy capacity toward observed need after workload validation; never remove a protected resource.",
        }
    );
    assert_eq!(
        RDS_POLICY[1],
        RdsPolicy {
            check: CheckId::IdleAuroraCluster,
            eligible_kind: EligibleKind::AuroraCluster,
            aws_source: "rds:DescribeDBClusters+CloudWatch",
            units: "complete cluster-month",
            signal: "running cluster with zero queries/day and zero connections; no standby; complete member-level pricing required",
            lookback_hours: 720,
            proxy_p95_connections_max: None,
            aurora_queries_per_day_max: Some(0),
            aurora_connections_max: Some(0),
            exclusions: "cluster/member double-count and replicas; deletion protection; backup retention of 30 days or more",
            remediation: "Stop or remove the idle Aurora cluster only after owner approval and retention checks.",
        }
    );
}

#[test]
fn missing_current_finding_after_priced_proxy_fails_closed_and_recovers() {
    let input = valid_input(
        CheckId::OverprovisionedProxyCapacity,
        "proxy-missing-finding",
    );
    let unrelated = valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-unrelated");
    with_view(&[input.clone(), unrelated.clone()], |view| {
        let accepted = assess_rds(view, &[input.clone()]);
        assert_eq!(accepted.publication().len(), 1);
        assert_eq!(accepted.priced_total_monthly_savings(), 270);

        let missing_finding = with_view(&[unrelated], |other_view| {
            assess_rds(other_view, &[input.clone()])
        });
        assert!(missing_finding.publication().is_empty());
        assert_eq!(missing_finding.priced_total_monthly_savings(), 0);
        assert_eq!(missing_finding.items().len(), 1);
        assert_eq!(
            missing_finding.items()[0].unpriced_reason(),
            Some(NotAssessedReason::InvalidBinding)
        );

        let recovered = assess_rds(view, &[input]);
        assert_eq!(recovered.publication().len(), 1);
        assert_eq!(recovered.priced_total_monthly_savings(), 270);
    });
}

#[test]
fn missing_protection_or_retention_blocks_public_cleanup_guidance() {
    for missing in ["protection", "retention", "both"] {
        let mut input = proxy_input("proxy-unknown-exclusion", 20, 5, Some(18));
        match missing {
            "protection" => input.evidence.deletion_protection = None,
            "retention" => input.evidence.backup_retention_days = None,
            _ => {
                input.evidence.deletion_protection = None;
                input.evidence.backup_retention_days = None;
            }
        }
        rebind_evidence(&mut input);
        with_view(&[input.clone()], |view| {
            let assessment = assess_rds(view, &[input]);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert_eq!(assessment.items().len(), 1);
            assert_eq!(
                assessment.items()[0].unpriced_reason(),
                Some(NotAssessedReason::ExcludedProtected)
            );
            assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
            assert_eq!(assessment.items()[0].remediation(), None);
            let recommendations = current_recommendations(view, &assessment);
            assert_eq!(recommendations.len(), 1);
            assert_eq!(
                recommendations[0].outcome(),
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::ExcludedProtected,
                }
            );
            assert_eq!(recommendations[0].priced_monthly_savings_micros(), None);
        });
    }
}

#[test]
fn public_proxy_valid_projects_only_its_id_evidence_and_price() {
    let input = valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-0abc1234");
    with_view(&[input.clone()], |view| {
        let assessment = assess_rds(view, std::slice::from_ref(&input));
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(
            assessment.priced_total_monthly_savings(),
            expected_savings(CheckId::OverprovisionedProxyCapacity)
        );
        let result = &assessment.items()[0];
        assert_eq!(result.check_id(), "rds.overprovisioned_proxy_capacity");
        assert_eq!(result.subject_id(), "proxy-0abc1234");
        assert_eq!(result.evidence().proxy_capacity_units, Some(100));
        assert_eq!(result.evidence().observed_needed_capacity_units, Some(85));
        assert_eq!(
            result.priced_monthly_savings_micros(),
            Some(expected_savings(CheckId::OverprovisionedProxyCapacity))
        );
        assert_eq!(result.unpriced_reason(), None);
        assert!(result.remediation().is_some());

        let recommendations = current_recommendations(view, &assessment);
        assert_eq!(recommendations.len(), 1);
        let recommendation = &recommendations[0];
        assert_eq!(
            recommendation.check_id(),
            "rds.overprovisioned_proxy_capacity"
        );
        assert_eq!(recommendation.subject_id(), "proxy-0abc1234");
        assert_eq!(
            recommendation.evidence_reference(),
            input.binding.evidence_reference
        );
        assert_eq!(recommendation.evidence_period(), 17);
        assert_eq!(
            recommendation.priced_monthly_savings_micros(),
            Some(expected_savings(CheckId::OverprovisionedProxyCapacity))
        );
        assert_eq!(
            priced_amount_text(recommendation).as_deref(),
            Some(expected_savings_text(CheckId::OverprovisionedProxyCapacity))
        );
        assert!(
            savings_input(
                view,
                &assessment,
                recommendation,
                Some(expected_savings_text(CheckId::OverprovisionedProxyCapacity)),
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("authentic priced projection")
            .is_some()
        );
    });
}

#[test]
fn aurora_single_instance_quote_cannot_price_whole_cluster() {
    let input = valid_input(CheckId::IdleAuroraCluster, "aurora-0abc1234");
    with_view(&[input.clone()], |view| {
        let assessment = assess_rds(view, &[input]);
        assert_eq!(assessment.items().len(), 1);
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        let result = &assessment.items()[0];
        assert_eq!(result.evidence().connection_count, Some(0));
        assert_eq!(result.evidence().lookback_hours, Some(720));
        assert_eq!(result.priced_monthly_savings_micros(), None);
        assert_eq!(
            result.unpriced_reason(),
            Some(NotAssessedReason::IncompleteClusterPricingScope)
        );

        let recommendations = current_recommendations(view, &assessment);
        assert_eq!(recommendations.len(), 1);
        assert_eq!(recommendations[0].priced_monthly_savings_micros(), None);
    });
}

#[test]
fn caller_measurement_tampering_is_rejected_until_authentic_observation_recovers() {
    let original = proxy_input("proxy-measurement-tamper", 20, 5, Some(18));
    let mut forged = original.clone();
    forged.evidence.proxy_capacity_units = Some(40);
    forged.evidence.observed_needed_capacity_units = Some(0);
    with_view(&[original.clone()], |view| {
        let prior_success = assess_rds(view, &[original.clone()]);
        assert_eq!(prior_success.publication().len(), 1);
        assert_eq!(prior_success.priced_total_monthly_savings(), 270);

        let fabricated = assess_rds(view, &[forged.clone()]);
        assert!(fabricated.publication().is_empty());
        assert_eq!(fabricated.priced_total_monthly_savings(), 0);
        assert_eq!(fabricated.items()[0].priced_monthly_savings_micros(), None);
        assert_eq!(
            fabricated.items()[0].unpriced_reason(),
            Some(NotAssessedReason::InvalidBinding)
        );

        let recovered = assess_rds(view, &[original.clone()]);
        assert_eq!(recovered.publication().len(), 1);
        assert_eq!(recovered.priced_total_monthly_savings(), 270);
        assert_eq!(
            recovered.items()[0].priced_monthly_savings_micros(),
            Some(270)
        );
    });
}
#[test]
fn price_binding_is_required_after_manual_cost_replacement() {
    let input = valid_input(CheckId::OverprovisionedProxyCapacity, "manual-replacement");
    with_view(&[input.clone()], |view| {
        let assessed = assess_rds(view, &[input.clone()]);
        assert_eq!(assessed.publication().len(), 1);
        let mut manually_changed = input;
        manually_changed.cost = ComponentCost::unbound(Some(18));
        let assessment = super::assess_rds(view, &[manually_changed]);
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert_eq!(
            assessment.items()[0].unpriced_reason(),
            Some(NotAssessedReason::InvalidBinding)
        );
    });
}

#[test]
fn a_proxy_cost_known_only_in_scaled_units_still_needs_its_price_binding() {
    let mut input = valid_input(CheckId::OverprovisionedProxyCapacity, "scaled-only");
    with_view(&[input.clone()], |view| {
        input.cost = ComponentCost {
            usd_micros_per_month: None,
            scaled_units_per_month: Some(5),
            pricing_binding: None,
        };
        let results = classify_batch(view, &[input]);
        assert_eq!(
            results
                .iter()
                .map(RdsResult::classification)
                .collect::<Vec<_>>(),
            [Classification::NotAssessed(
                NotAssessedReason::InvalidBinding
            )]
        );
    });
}

#[test]
fn unbound_costs_cannot_create_public_savings() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let mut input = valid_input(check, "unbound-cost");
        input.cost = ComponentCost::unbound(Some(expected_component_cost(check)));
        with_view(&[input.clone()], |view| {
            let assessment = super::assess_rds(view, &[input]);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert_eq!(
                assessment.items()[0].unpriced_reason(),
                Some(if check == CheckId::IdleAuroraCluster {
                    NotAssessedReason::IncompleteClusterPricingScope
                } else {
                    NotAssessedReason::InvalidBinding
                })
            );
            assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
        });
    }
}

#[test]
fn missing_component_cost_is_explicitly_unpriced_for_each_id() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let mut input = valid_input(check, "missing-cost");
        input.cost = ComponentCost::unbound(None);
        with_view(&[input.clone()], |view| {
            let assessment = assess_rds(view, &[input]);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert_eq!(
                assessment.items()[0].unpriced_reason(),
                Some(NotAssessedReason::MissingComponentCost)
            );
            assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
            let recommendations = current_recommendations(view, &assessment);
            assert_eq!(recommendations.len(), 1);
            assert_eq!(
                recommendations[0].outcome(),
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::MissingComponentCost,
                }
            );
            assert_eq!(recommendations[0].priced_monthly_savings_micros(), None);
            assert!(
                savings_input(
                    view,
                    &assessment,
                    &recommendations[0],
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                )
                .expect("unpriced outcome is not an error")
                .is_none()
            );
        });
    }
}

#[test]
fn short_lookback_is_not_published_and_720_hour_evidence_recovers() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let valid = valid_input(check, "interval-recovery");
        assert_eq!(
            valid.cost.usd_micros_per_month,
            Some(expected_component_cost(check))
        );
        with_view(&[valid.clone()], |view| {
            let accepted = assess_rds(view, &[valid.clone()]);
            if check == CheckId::IdleAuroraCluster {
                assert!(accepted.publication().is_empty());
                assert_eq!(accepted.items()[0].priced_monthly_savings_micros(), None);
                assert_eq!(
                    accepted.items()[0].unpriced_reason(),
                    Some(NotAssessedReason::IncompleteClusterPricingScope)
                );
            } else {
                assert_eq!(accepted.publication().len(), 1);
                assert_eq!(
                    accepted.items()[0].priced_monthly_savings_micros(),
                    Some(expected_savings(check))
                );
            }

            for hours in [1, 719] {
                let mut adverse = valid.clone();
                adverse.evidence.lookback_hours = Some(hours);
                rebind_evidence(&mut adverse);
                with_view(&[adverse.clone()], |adverse_view| {
                    let rejected = assess_rds(adverse_view, &[adverse]);
                    assert!(rejected.publication().is_empty());
                    assert_eq!(rejected.priced_total_monthly_savings(), 0);
                    assert_eq!(
                        rejected.items()[0].unpriced_reason(),
                        Some(NotAssessedReason::InsufficientLookbackHours)
                    );
                    assert_eq!(rejected.items()[0].priced_monthly_savings_micros(), None);
                    let recommendations = current_recommendations(adverse_view, &rejected);
                    assert_eq!(recommendations.len(), 1);
                    assert_eq!(recommendations[0].priced_monthly_savings_micros(), None);
                });
            }

            let recovered = assess_rds(view, &[valid.clone()]);
            if check == CheckId::IdleAuroraCluster {
                assert!(recovered.publication().is_empty());
                assert_eq!(recovered.items()[0].priced_monthly_savings_micros(), None);
            } else {
                assert_eq!(recovered.publication().len(), 1);
                assert_eq!(
                    recovered.items()[0].priced_monthly_savings_micros(),
                    Some(expected_savings(check))
                );
            }
        });
    }
}

#[test]
fn missing_required_field_and_dependency_scope_are_not_published() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let valid = valid_input(check, "required-recovery");
        let mut missing_field = valid.clone();
        match check {
            CheckId::OverprovisionedProxyCapacity => {
                missing_field.evidence.proxy_capacity_units = None;
            }
            CheckId::IdleAuroraCluster => missing_field.evidence.connection_count = None,
        }
        rebind_evidence(&mut missing_field);
        let mut missing_scope = valid.clone();
        missing_scope.binding.source = "cur://missing".to_string();
        with_view(&[valid.clone()], |view| {
            let baseline = assess_rds(view, &[valid.clone()]);
            assert_eq!(
                baseline.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            let recovered = assess_rds(view, &[valid.clone()]);
            assert_eq!(
                recovered.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            assert_eq!(
                recovered.items()[0].priced_monthly_savings_micros(),
                (check == CheckId::OverprovisionedProxyCapacity).then_some(expected_savings(check))
            );
        });
        with_view(&[missing_field.clone()], |view| {
            let field_rejected = assess_rds(view, std::slice::from_ref(&missing_field));
            assert!(field_rejected.publication().is_empty());
            assert_eq!(field_rejected.priced_total_monthly_savings(), 0);
            assert_eq!(
                field_rejected.items()[0].unpriced_reason(),
                Some(match check {
                    CheckId::OverprovisionedProxyCapacity => {
                        NotAssessedReason::MissingProxyCapacity
                    }
                    CheckId::IdleAuroraCluster => NotAssessedReason::MissingConnectionCount,
                })
            );
        });
        with_view(&[missing_scope.clone()], |view| {
            let scope_rejected = assess_rds(view, std::slice::from_ref(&missing_scope));
            assert!(scope_rejected.publication().is_empty());
            assert_eq!(scope_rejected.priced_total_monthly_savings(), 0);
            assert_eq!(
                scope_rejected.items()[0].unpriced_reason(),
                Some(NotAssessedReason::InvalidBinding)
            );
            assert!(current_recommendations(view, &scope_rejected).is_empty());
        });
    }
}

#[test]
fn total_savings_overflow_rejects_all_priced_items_without_losing_results() {
    let cost = (i128::MAX / 10_000 / 9) * 9;
    let inputs = (0..=100)
        .map(|index| proxy_input(&format!("overflow-{index}"), 100, 0, Some(cost)))
        .collect::<Vec<_>>();
    with_view(&inputs, |view| {
        let assessment = assess_rds(view, &inputs);
        assert_eq!(assessment.items().len(), inputs.len());
        assert_eq!(assessment.publication().len(), 0);
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert!(
            assessment.items().iter().all(|item| {
                item.unpriced_reason() == Some(NotAssessedReason::ArithmeticOverflow)
            })
        );
        let recommendations = current_recommendations(view, &assessment);
        assert_eq!(recommendations.len(), inputs.len());
        assert!(recommendations.iter().all(|recommendation| {
            recommendation.outcome()
                == SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::ArithmeticOverflow,
                }
        }));
    });
}

#[test]
fn active_counterexample_has_no_match_and_recovery_is_clean() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let valid = valid_input(check, "active-recovery");
        let mut adverse = valid.clone();
        match check {
            CheckId::OverprovisionedProxyCapacity => {
                adverse.evidence.observed_needed_capacity_units =
                    adverse.evidence.proxy_capacity_units;
            }
            CheckId::IdleAuroraCluster => adverse.evidence.connection_count = Some(1),
        }
        rebind_evidence(&mut adverse);
        with_view(&[valid.clone()], |view| {
            let baseline = assess_rds(view, std::slice::from_ref(&valid));
            assert_eq!(
                baseline.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            let recovered = assess_rds(view, std::slice::from_ref(&valid));
            assert_eq!(
                recovered.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            assert_eq!(
                recovered.items()[0].priced_monthly_savings_micros(),
                (check == CheckId::OverprovisionedProxyCapacity).then_some(expected_savings(check))
            );
        });
        with_view(&[adverse.clone()], |view| {
            let rejected = assess_rds(view, std::slice::from_ref(&adverse));
            assert!(matches!(
                rejected.items()[0].classification(),
                Classification::BelowThreshold { .. }
            ));
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            assert!(current_recommendations(view, &rejected).is_empty());
        });
    }
}

#[test]
fn invalid_duplicate_cannot_suppress_later_authentic_observation() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let valid = valid_input(check, "duplicate-recovery");
        let mut invalid = valid.clone();
        invalid.binding.evidence_reference = EvidenceReference::from_bytes([99; 32]);
        with_view(&[valid.clone()], |view| {
            let recovered = assess_rds(view, &[invalid, valid.clone()]);
            assert_eq!(recovered.items().len(), 1);
            assert_eq!(
                recovered.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            assert_eq!(
                recovered.items()[0].priced_monthly_savings_micros(),
                (check == CheckId::OverprovisionedProxyCapacity).then_some(expected_savings(check))
            );
        });
    }
}

#[test]
fn priceable_values_above_and_below_threshold_are_distinct_for_each_id() {
    let cases = [
        (
            proxy_input("proxy-exact", 100, 88, Some(9)),
            proxy_input("proxy-below", 100, 100, Some(9)),
            CheckId::OverprovisionedProxyCapacity,
        ),
        (
            aurora_input("aurora-above", 0, Some(108)),
            aurora_input("aurora-below", 0, Some(99)),
            CheckId::IdleAuroraCluster,
        ),
    ];
    for (exact, below, check) in cases {
        let authoritative = [exact.clone(), below.clone()];
        with_view(&authoritative, |view| {
            let assessment = assess_rds(view, &authoritative);
            assert_eq!(assessment.items().len(), 2);
            assert_eq!(
                assessment.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            let exact_result = assessment
                .items()
                .iter()
                .find(|result| result.subject_id() == exact.binding.resource.id.as_str())
                .expect("exact threshold result");
            let below_result = assessment
                .items()
                .iter()
                .find(|result| result.subject_id() == below.binding.resource.id.as_str())
                .expect("below threshold result");
            assert_eq!(exact_result.check(), check);
            if check == CheckId::IdleAuroraCluster {
                assert_eq!(exact_result.priced_monthly_savings_micros(), None);
                assert_eq!(
                    exact_result.unpriced_reason(),
                    Some(NotAssessedReason::IncompleteClusterPricingScope)
                );
                assert_eq!(
                    below_result.unpriced_reason(),
                    Some(NotAssessedReason::IncompleteClusterPricingScope)
                );
            } else {
                assert_eq!(exact_result.priced_monthly_savings_micros(), Some(108));
                assert!(matches!(
                    below_result.classification(),
                    Classification::BelowThreshold { delta: 0 }
                ));
            }
            assert_eq!(below_result.priced_monthly_savings_micros(), None);
        });
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(30503),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_public_rds_cases_preserve_thresholds_and_adverse_gating(
        connections in 0_i128..=3,
        missing_field in 0_u8..=2,
    ) {
        for (case, excess, unit_cost, expected_delta) in [
            ("positive-small", 1_i128, 9_i128, 9_i128),
            ("above-by-8", 12_i128, 9_i128, 108_i128),
            ("above-by-17", 13_i128, 9_i128, 117_i128),
            ("zero", 0_i128, 9_i128, 0_i128),
        ] {
            let proxy = proxy_input(
                &format!("proxy-{case}"),
                100,
                100 - excess,
                Some(unit_cost),
            );
            with_view(&[proxy.clone()], |view| {
                let priced = bind_prices(view, std::slice::from_ref(&proxy));
                let assessment = assess_rds(view, &priced);
                prop_assert_eq!(assessment.items().len(), 1);
                let result = &assessment.items()[0];
                prop_assert_eq!(result.check_id(), "rds.overprovisioned_proxy_capacity");
                prop_assert_eq!(result.evidence().observed_needed_capacity_units, Some(100 - excess));
                prop_assert_eq!(result.evidence().proxy_capacity_units, Some(100));
                if expected_delta > 0 {
                    prop_assert_eq!(result.priced_monthly_savings_micros(), Some(expected_delta));
                    prop_assert_eq!(assessment.priced_total_monthly_savings(), expected_delta);
                    prop_assert_eq!(assessment.publication().len(), 1);
                } else {
                    prop_assert!(
                        matches!(result.classification(), Classification::BelowThreshold { delta } if delta == expected_delta),
                        "zero-savings proxy result must preserve delta {}",
                        expected_delta
                    );
                    prop_assert!(assessment.publication().is_empty());
                    prop_assert_eq!(assessment.priced_total_monthly_savings(), 0);
                }
                Ok::<(), TestCaseError>(())
            })?;
        }

        let mut adverse = proxy_input("proxy-missing-field", 20, 5, Some(18));
        match missing_field {
            0 => adverse.evidence.proxy_capacity_units = None,
            1 => adverse.evidence.observed_needed_capacity_units = None,
            _ => adverse.evidence.lookback_hours = None,
        }
        rebind_evidence(&mut adverse);
        with_view(&[adverse.clone()], |view| {
            let assessment = assess_rds(view, std::slice::from_ref(&adverse));
            prop_assert_eq!(assessment.items().len(), 1);
            prop_assert_eq!(assessment.items()[0].check_id(), "rds.overprovisioned_proxy_capacity");
            prop_assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
            prop_assert!(assessment.publication().is_empty());
            prop_assert_eq!(assessment.priced_total_monthly_savings(), 0);
            let expected_reason = match missing_field {
                0 => NotAssessedReason::MissingProxyCapacity,
                1 => NotAssessedReason::MissingObservedNeed,
                _ => NotAssessedReason::MissingLookbackHours,
            };
            prop_assert_eq!(assessment.items()[0].unpriced_reason(), Some(expected_reason));
            Ok::<(), TestCaseError>(())
        })?;

        let aurora = aurora_input("aurora-generated-scope", connections, Some(108));
        with_view(&[aurora.clone()], |view| {
            let assessment = assess_rds(view, std::slice::from_ref(&aurora));
            prop_assert_eq!(assessment.items().len(), 1);
            let result = &assessment.items()[0];
            prop_assert_eq!(result.check_id(), "rds.idle_aurora_cluster");
            prop_assert_eq!(result.evidence().connection_count, Some(connections));
            prop_assert_eq!(result.priced_monthly_savings_micros(), None);
            prop_assert!(assessment.publication().is_empty());
            if connections == 0 {
                prop_assert_eq!(result.unpriced_reason(), Some(NotAssessedReason::IncompleteClusterPricingScope));
            } else {
                prop_assert!(
                    matches!(result.classification(), Classification::BelowThreshold { .. }),
                    "active Aurora connections must never match the idle recommendation"
                );
            }
            Ok::<(), TestCaseError>(())
        })?;

    }
}

#[test]
fn protection_and_retention_block_public_cleanup_guidance() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let valid = valid_input(check, "protected");
        let mut protected = valid.clone();
        match check {
            CheckId::OverprovisionedProxyCapacity => {
                protected.evidence.deletion_protection = Some(true);
            }
            CheckId::IdleAuroraCluster => protected.evidence.backup_retention_days = Some(30),
        }
        rebind_evidence(&mut protected);
        with_view(&[protected.clone()], |view| {
            let assessment = assess_rds(view, &[protected]);
            assert!(assessment.publication().is_empty());
            assert_eq!(assessment.priced_total_monthly_savings(), 0);
            assert_eq!(assessment.items()[0].remediation(), None);
            assert_eq!(
                assessment.items()[0].unpriced_reason(),
                Some(NotAssessedReason::ExcludedProtected)
            );
            let recommendations = current_recommendations(view, &assessment);
            assert_eq!(recommendations.len(), 1);
            assert_eq!(recommendations[0].priced_monthly_savings_micros(), None);
        });
    }
}

#[test]
fn historical_observation_cannot_republish_and_current_observation_recovers() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let old = valid_input(check, "historical-recovery");
        let mut current = old.clone();
        current.binding.period = 19;
        rebind_evidence(&mut current);
        let old_finding = rds_finding_for_input(&old).expect("old finding");
        let current_finding = rds_finding_for_input(&current).expect("current finding");
        let keys = [old.binding.resource.clone()];
        let old_findings = [&old_finding];
        let current_findings = [&current_finding];
        let mut builder = ViewBuilder::new();
        put_section_with_mode(&mut builder, &old_findings, &keys, false)
            .expect("old current section");
        put_section_with_mode(&mut builder, &current_findings, &keys, true)
            .expect("replace with current section");
        let view = builder.finish();

        let stale = assess_rds(&view, &[old]);
        assert!(stale.publication().is_empty());
        assert_eq!(stale.priced_total_monthly_savings(), 0);
        assert_eq!(
            stale.items()[0].unpriced_reason(),
            Some(NotAssessedReason::InvalidBinding)
        );
        assert!(current_recommendations(&view, &stale).is_empty());

        let recovered = assess_rds(&view, &[current]);
        assert_eq!(
            recovered.publication().len(),
            usize::from(check == CheckId::OverprovisionedProxyCapacity)
        );
        let recommendations = current_recommendations(&view, &recovered);
        assert_eq!(recommendations.len(), 1);
        assert_eq!(recommendations[0].evidence_period(), 19);
        assert_eq!(
            recommendations[0].priced_monthly_savings_micros(),
            (check == CheckId::OverprovisionedProxyCapacity).then_some(expected_savings(check))
        );
    }
}

#[test]
fn partial_unobserved_section_never_prices_or_recommends_and_recovers() -> Result<(), Box<dyn Error>>
{
    let input = valid_input(CheckId::OverprovisionedProxyCapacity, "partial-unobserved");
    let finding = rds_finding_for_input(&input)?;
    let key = input.binding.resource.clone();
    let findings = [&finding];
    let keys = [key];
    let mut partial_builder = ViewBuilder::new();
    put_partial_unobserved_section(&mut partial_builder, &input, &finding)?;
    let partial_view = partial_builder.finish();
    let partial = assess_rds(&partial_view, &[input.clone()]);
    assert!(partial.publication().is_empty());
    assert_eq!(partial.priced_total_monthly_savings(), 0);
    assert_eq!(
        partial.items()[0].unpriced_reason(),
        Some(NotAssessedReason::InvalidBinding)
    );
    assert!(current_recommendations(&partial_view, &partial).is_empty());

    let mut complete_builder = ViewBuilder::new();
    put_section(&mut complete_builder, &findings, &keys)?;
    let complete_view = complete_builder.finish();
    let recovered = assess_rds(&complete_view, &[input]);
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(
        recovered.priced_total_monthly_savings(),
        expected_savings(CheckId::OverprovisionedProxyCapacity)
    );
    Ok(())
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let proxy = valid_input(CheckId::OverprovisionedProxyCapacity, "shared-subject");
    let aurora = valid_input(CheckId::IdleAuroraCluster, "shared-subject");
    let authoritative = [proxy.clone(), aurora.clone()];
    let requested = [proxy.clone(), proxy, aurora.clone(), aurora];
    with_view(&authoritative, |view| {
        let assessment = assess_rds(view, &requested);
        assert_eq!(assessment.items().len(), 2);
        assert_eq!(assessment.publication().len(), 1);
        for check in [
            CheckId::OverprovisionedProxyCapacity,
            CheckId::IdleAuroraCluster,
        ] {
            assert_eq!(
                assessment
                    .items()
                    .iter()
                    .filter(|result| {
                        result.check() == check && result.subject_id() == "shared-subject"
                    })
                    .count(),
                1
            );
        }
        assert_eq!(assessment.priced_total_monthly_savings(), 270);
    });
}

#[test]
fn distinct_valid_prices_for_same_observation_are_rejected() {
    let first = proxy_input("proxy-conflicting-prices", 20, 5, Some(18));
    let second = proxy_input("proxy-conflicting-prices", 20, 5, Some(27));
    let finding = rds_finding_for_input(&first).expect("same observation finding");
    let resource = first.binding.resource.clone();
    let findings = [&finding];
    let keys = [resource];
    let mut builder = ViewBuilder::new();
    put_section(&mut builder, &findings, &keys).expect("current finding");
    let view = builder.finish();

    let priced = bind_prices(&view, &[first, second]);
    assert_eq!(priced.len(), 2);
    assert!(
        priced
            .iter()
            .all(|input| input.cost.pricing_binding.is_some())
    );
    let first_cost = priced[0].cost.usd_micros_per_month;
    let second_cost = priced[1].cost.usd_micros_per_month;
    assert_eq!(first_cost, Some(18));
    assert_eq!(second_cost, Some(27));
    assert_ne!(first_cost, second_cost);

    let assessment = super::assess_rds(&view, &priced);
    assert_eq!(assessment.items().len(), 1);
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
    assert_eq!(
        assessment.items()[0].unpriced_reason(),
        Some(NotAssessedReason::InvalidBinding)
    );

    for (left, right) in [(&priced[0], &priced[1]), (&priced[1], &priced[0])] {
        let mut repeated = vec![left.clone(), right.clone()];
        repeated.resize(40, left.clone());
        let conflicted = super::assess_rds(&view, &repeated);
        assert_eq!(conflicted.items(), assessment.items());
        assert!(conflicted.publication().is_empty());
        assert_eq!(conflicted.priced_total_monthly_savings(), 0);
    }

    for ordered in [
        [priced[0].clone(), priced[1].clone()],
        [priced[1].clone(), priced[0].clone()],
    ] {
        let next_assessment = super::assess_rds(&view, &ordered);
        assert_eq!(next_assessment.items().len(), 1);
        assert!(next_assessment.publication().is_empty());
        assert_eq!(next_assessment.priced_total_monthly_savings(), 0);
        assert_eq!(
            next_assessment.items()[0].priced_monthly_savings_micros(),
            None
        );
    }
}

#[test]
fn distinct_current_observations_for_one_subject_check_are_rejected() {
    let first = proxy_input("proxy-conflicting-observations", 20, 5, Some(18));
    let second = proxy_input("proxy-conflicting-observations", 12, 1, Some(18));
    let first_finding = rds_finding_for_input(&first).expect("first observation");
    let second_finding = rds_finding_for_input(&second).expect("second observation");
    let resource = first.binding.resource.clone();
    let first_findings = [&first_finding];
    let first_keys = [resource.clone()];
    let second_findings = [&second_finding];
    let second_keys = [resource.clone()];
    let mut builder = ViewBuilder::new();
    put_section_named(
        &mut builder,
        "rds-first",
        &first_findings,
        &first_keys,
        false,
    )
    .expect("first current section");
    put_section_named(
        &mut builder,
        "rds-second",
        &second_findings,
        &second_keys,
        false,
    )
    .expect("second current section");
    let view = builder.finish();

    let assessment = assess_rds(&view, &[first.clone(), second]);
    assert_eq!(assessment.items().len(), 1);
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert_eq!(assessment.items()[0].priced_monthly_savings_micros(), None);
    assert_eq!(
        assessment.items()[0].unpriced_reason(),
        Some(NotAssessedReason::InvalidBinding)
    );

    let recovered = assess_rds(&view, &[first]);
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(recovered.priced_total_monthly_savings(), 270);
}
#[test]
fn public_missing_required_fields_are_unpriced_then_recover() {
    let cases = [
        (
            CheckId::OverprovisionedProxyCapacity,
            NotAssessedReason::MissingProxyCapacity,
        ),
        (
            CheckId::OverprovisionedProxyCapacity,
            NotAssessedReason::MissingObservedNeed,
        ),
        (
            CheckId::IdleAuroraCluster,
            NotAssessedReason::MissingConnectionCount,
        ),
    ];
    for (check, reason) in cases {
        let valid = valid_input(check, "required-field");
        let mut adverse = valid.clone();
        match reason {
            NotAssessedReason::MissingProxyCapacity => {
                adverse.evidence.proxy_capacity_units = None;
            }
            NotAssessedReason::MissingObservedNeed => {
                adverse.evidence.observed_needed_capacity_units = None;
            }
            NotAssessedReason::MissingConnectionCount => {
                adverse.evidence.connection_count = None;
            }
            _ => unreachable!("unexpected test reason"),
        }
        rebind_evidence(&mut adverse);
        with_view(&[valid.clone()], |view| {
            assert_eq!(
                assess_rds(view, &[valid.clone()]).publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            let recovered = assess_rds(view, &[valid.clone()]);
            assert_eq!(
                recovered.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            assert_eq!(
                recovered.items()[0].priced_monthly_savings_micros(),
                (check == CheckId::OverprovisionedProxyCapacity).then_some(expected_savings(check))
            );
        });
        with_view(&[adverse.clone()], |view| {
            let rejected = assess_rds(view, &[adverse.clone()]);
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            assert_eq!(rejected.items()[0].unpriced_reason(), Some(reason));
            assert_eq!(rejected.items()[0].priced_monthly_savings_micros(), None);
        });
    }
}

#[test]
fn out_of_scope_dependency_is_invalid_and_recovery_is_clean() {
    for check in [
        CheckId::OverprovisionedProxyCapacity,
        CheckId::IdleAuroraCluster,
    ] {
        let valid = valid_input(check, "dependency-scope");
        let mut adverse = valid.clone();
        adverse.binding.source = "cur://missing-scope".to_string();
        with_view(&[valid.clone()], |view| {
            assert_eq!(
                assess_rds(view, &[valid.clone()]).publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
            let rejected = assess_rds(view, &[adverse.clone()]);
            assert!(rejected.publication().is_empty());
            assert_eq!(rejected.priced_total_monthly_savings(), 0);
            assert_eq!(
                rejected.items()[0].unpriced_reason(),
                Some(NotAssessedReason::InvalidBinding)
            );
            assert!(current_recommendations(view, &rejected).is_empty());
            let recovered = assess_rds(view, &[valid.clone()]);
            assert_eq!(
                recovered.publication().len(),
                usize::from(check == CheckId::OverprovisionedProxyCapacity)
            );
        });
    }
}

#[path = "consumer_price_recovery.rs"]
mod consumer_price_recovery;

#[test]
fn priced_savings_require_usd_monthly_metadata() {
    let input = valid_input(CheckId::OverprovisionedProxyCapacity, "proxy-metadata");
    with_view(&[input.clone()], |view| {
        let assessment = assess_rds(view, std::slice::from_ref(&input));
        let recommendations = current_recommendations(view, &assessment);
        assert_eq!(recommendations.len(), 1);
        let recommendation = &recommendations[0];
        let amount = priced_amount_text(recommendation);
        assert_eq!(
            amount.as_deref(),
            Some(expected_savings_text(CheckId::OverprovisionedProxyCapacity))
        );
        assert!(
            savings_input(
                view,
                &assessment,
                recommendation,
                amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("USD/Monthly accepted")
            .is_some()
        );
        assert_eq!(
            savings_input(
                view,
                &assessment,
                recommendation,
                amount.as_deref(),
                "EUR",
                BillingPeriod::Annual,
            ),
            Err(crate::report::csv::savings::SavingsInputError::InvalidCurrency)
        );
        assert_eq!(
            savings_input(
                view,
                &assessment,
                recommendation,
                amount.as_deref(),
                "USD",
                BillingPeriod::Annual,
            ),
            Err(crate::report::csv::savings::SavingsInputError::InvalidAmount)
        );
        assert_eq!(
            savings_input(
                view,
                &assessment,
                recommendation,
                Some("999.00"),
                "EUR",
                BillingPeriod::Annual,
            ),
            Err(crate::report::csv::savings::SavingsInputError::InvalidAmount)
        );
        let mut unpriced_input = input.clone();
        unpriced_input.cost = ComponentCost::unpriced();
        let unpriced_assessment = assess_rds(view, std::slice::from_ref(&unpriced_input));
        let unpriced = current_recommendations(view, &unpriced_assessment);
        assert_eq!(unpriced.len(), 1);
        assert_eq!(
            unpriced[0].outcome(),
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingComponentCost,
            }
        );
        assert!(
            savings_input(
                view,
                &unpriced_assessment,
                &unpriced[0],
                None,
                "EUR",
                BillingPeriod::Annual,
            )
            .expect("unpriced is not an error")
            .is_none()
        );
    });
}
