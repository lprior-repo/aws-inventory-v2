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

use inventory_assessment::{
    evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    },
    evidence::view::{
        AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    },
    prices::p02::{PriceInstant, ingest_offer_file},
    report::{
        csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv},
        redaction::{RedactionPolicy, share_view},
    },
    waste::wrds01::*,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const SOURCE: &str = "cur://rds";
const INSTANCE_TYPE: &str = "db.m6g.large";
const ALTERNATIVE_INSTANCE_TYPE: &str = "db.m6g.medium";
const MONTHLY_MICROS: i128 = 69_120_000;

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(std::io::Error::other(format!(
                "assertion failed: {} == {} (left: {:?}, right: {:?})",
                stringify!($left),
                stringify!($right),
                left,
                right
            ))
            .into());
        }
    }};
}

macro_rules! check {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(std::io::Error::other(format!(
                "assertion failed: {}",
                stringify!($condition)
            ))
            .into());
        }
    }};
}

fn resource(subject: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::RDS::DBInstance")?,
        id: ResourceId::parse(subject)?,
    })
}

fn finding(check: CheckId, subject: &str, evidence_byte: u8, period: u64) -> TestResult<Finding> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: subject.as_bytes(),
            evidence_source: SOURCE.as_bytes(),
            evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
            period,
            envelope,
        },
    )?)
}

fn view_for<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> TestResult<AssessmentView<'a>> {
    let mut unique_keys = Vec::new();
    for key in keys {
        if !unique_keys.contains(&key) {
            unique_keys.push(key);
        }
    }
    let coverage: Vec<ResourceCoverageEvidence> = unique_keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE.as_bytes())
        })
        .collect();
    let source: &[u8] = SOURCE.as_bytes();
    let source_links: Vec<_> = unique_keys.iter().map(|key| (*key, source)).collect();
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
            eligible: u32::try_from(unique_keys.len())?,
            observed: u32::try_from(unique_keys.len())?,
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
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(input, &finding_resources)?;
    Ok(builder.finish())
}

fn input(
    check: CheckId,
    resource: &ResourceKey,
    finding: &Finding,
    evidence: RdsEvidence,
) -> RdsInput {
    RdsInput {
        binding: RdsBinding {
            resource: resource.clone(),
            source: SOURCE.to_owned(),
            stable_id: finding.stable_id(),
            evidence_reference: finding.selected_provenance().evidence_reference(),
            period: finding.period(),
        },
        check,
        evidence,
    }
}

fn resolved_rate_bytes() -> &'static [u8] {
    br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"SKU-RDS":{"sku":"SKU-RDS","productFamily":"Database Instance","attributes":{"instanceType":"db.m6g.large","regionCode":"us-east-1"}},"SKU-RDS-ALT":{"sku":"SKU-RDS-ALT","productFamily":"Database Instance","attributes":{"instanceType":"db.m6g.medium","regionCode":"us-east-1"}}},"terms":{"OnDemand":{"SKU-RDS":{"SKU-RDS.term":{"sku":"SKU-RDS","offerTermCode":"term","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"SKU-RDS.term.hourly":{"rateCode":"SKU-RDS.term.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.096"}}}}},"SKU-RDS-ALT":{"SKU-RDS-ALT.term":{"sku":"SKU-RDS-ALT","offerTermCode":"term","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"SKU-RDS-ALT.term.hourly":{"rateCode":"SKU-RDS-ALT.term.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.05"}}}}}}}}"#
}

fn resolved_rates(resource: &ResourceKey) -> TestResult<RdsRates> {
    let bytes = resolved_rate_bytes();
    let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, bytes)?;
    let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
    let dimensions = [("instanceType", INSTANCE_TYPE), ("regionCode", "us-east-1")];
    RdsRates::from_price_index(
        &index,
        resource,
        RdsOfferQuery {
            sku: "SKU-RDS",
            dimensions: &dimensions,
            dimension_code: "SKU-RDS.term.hourly",
        },
        RdsOfferQuery {
            sku: "SKU-RDS-ALT",
            dimensions: &[
                ("instanceType", "db.m6g.medium"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS-ALT.term.hourly",
        },
        at,
    )
    .map_err(|error| std::io::Error::other(format!("{error:?}")))
    .map_err(Into::into)
}

fn zero_evidence(connections: i128, quantity: i128) -> RdsEvidence {
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections,
        cpu_observed: true,
        cpu_p95_pct: 11,
        memory_observed: true,
        memory_p95_used_pct: 26,
        quantity,
        age_days: 45,
        instance_state_observed: true,
        instance_running: true,
        role_observed: true,
        role: RdsRole::Primary,
        reservation_observed: true,
        reservation_covered: false,
        alternative_instance_class_digest: Some(
            *blake3::hash(ALTERNATIVE_INSTANCE_TYPE.as_bytes()).as_bytes(),
        ),
        instance_class_digest: Some(*blake3::hash(INSTANCE_TYPE.as_bytes()).as_bytes()),
    }
}

fn low_cpu_evidence(cpu_p95_pct: i128, memory_observed: bool, quantity: i128) -> RdsEvidence {
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections: 3,
        cpu_observed: true,
        cpu_p95_pct,
        memory_observed,
        memory_p95_used_pct: 20,
        quantity,
        age_days: 45,
        instance_state_observed: true,
        instance_running: true,
        role_observed: true,
        role: RdsRole::Primary,
        reservation_observed: true,
        reservation_covered: false,
        alternative_instance_class_digest: Some(
            *blake3::hash(ALTERNATIVE_INSTANCE_TYPE.as_bytes()).as_bytes(),
        ),
        instance_class_digest: Some(*blake3::hash(INSTANCE_TYPE.as_bytes()).as_bytes()),
    }
}

fn consume(
    view: &AssessmentView<'_>,
    assessment: &RdsAssessment,
    expected: Classification,
    expected_recommendations: usize,
) -> TestResult<String> {
    check_eq!(assessment.items().len(), 1);
    let result = assessment
        .items()
        .first()
        .ok_or_else(|| std::io::Error::other("assessment item missing"))?;
    check_eq!(result.classification, expected);

    let recommendations = recommendations(view, assessment);
    check_eq!(recommendations, current_recommendations(view, assessment));
    check_eq!(recommendations.len(), expected_recommendations);
    if let Some(recommendation) = recommendations.first() {
        check_eq!(recommendation.check, result.check);
        check_eq!(recommendation.finding.stable_id(), result.binding.stable_id);
        check_eq!(recommendation.finding.resource(), &result.binding.resource);
        check_eq!(
            recommendation.evidence_reference(),
            result.binding.evidence_reference
        );
        check_eq!(recommendation.evidence_period(), result.binding.period);
        match expected {
            Classification::Priced { monthly_savings } => check_eq!(
                recommendation.outcome,
                SavingsOutcome::Priced {
                    monthly_savings_micros: monthly_savings,
                }
            ),
            Classification::BelowThreshold { .. } => {
                check_eq!(recommendation.outcome, SavingsOutcome::BelowThreshold)
            }
            Classification::NotAssessed(reason) => {
                check_eq!(recommendation.outcome, SavingsOutcome::NotPriced { reason })
            }
            Classification::NotEligible => {
                check_eq!(recommendation.outcome, SavingsOutcome::NotEligible)
            }
        }
    }

    let mut inputs = Vec::with_capacity(recommendations.len());
    let amount_texts: Vec<_> = recommendations.iter().map(priced_amount_text).collect();
    for (recommendation, amount_text) in recommendations.iter().zip(&amount_texts) {
        if let Some(input) = savings_input(
            view,
            assessment,
            recommendation,
            amount_text.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|error| std::io::Error::other(format!("{error:?}")))?
        {
            inputs.push(input);
        }
    }
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe =
        share_view(view, &policy).map_err(|error| std::io::Error::other(format!("{error:?}")))?;
    Ok(encode_savings_csv(view, &safe, &inputs)
        .map_err(|error| std::io::Error::other(format!("{error:?}")))?)
}

fn exercise_public_consumer(
    check: CheckId,
    subject: &str,
    evidence_byte: u8,
    period: u64,
    expected_amount: &str,
) -> TestResult<()> {
    let key = resource(subject)?;
    let finding = finding(check, subject, evidence_byte, period)?;
    let keys = [key.clone()];
    let findings = [&finding];
    let view = view_for(&findings, &keys)?;
    let rates = resolved_rates(&key)?;
    let authority = rates
        .authority()
        .ok_or_else(|| std::io::Error::other("production price authority missing"))?;
    check_eq!(authority.resource(), &key);
    check_eq!(authority.monthly_usd_micros(), MONTHLY_MICROS);
    check_eq!(authority.alternative_monthly_usd_micros(), Some(36_000_000));
    check!(rates.applies_to(&key));

    let valid = match check {
        CheckId::ZeroConnectionInstance => zero_evidence(0, 1),
        CheckId::LowCpuMemoryHeadroom => low_cpu_evidence(5, true, 1),
    };
    let expected_cost = match check {
        CheckId::ZeroConnectionInstance => MONTHLY_MICROS,
        CheckId::LowCpuMemoryHeadroom => MONTHLY_MICROS - 36_000_000,
    };
    let threshold = expected_cost
        .checked_add(1)
        .ok_or_else(|| std::io::Error::other("assessment threshold overflow"))?;
    let policy = RdsPolicy {
        zero_connection_threshold: expected_cost,
        low_cpu_threshold: expected_cost,
        ..RdsPolicy::default_policy()
    };
    let assess = |inputs: Vec<RdsInput>| {
        assess_rds(
            &view,
            &RdsRequest {
                inputs,
                rates: rates.clone(),
                policy,
            },
        )
    };
    let valid_input = input(check, &key, &finding, valid);
    check_eq!(
        classify(check, valid, policy, rates.clone()),
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );

    let accepted = assess(vec![valid_input.clone()]);
    check_eq!(accepted.priced_total_monthly_savings(), expected_cost);
    if check == CheckId::LowCpuMemoryHeadroom {
        let mut unbound_class = valid;
        unbound_class.instance_class_digest = None;
        let missing_class = assess(vec![input(check, &key, &finding, unbound_class)]);
        check_eq!(missing_class.priced_total_monthly_savings(), 0);
        check!(missing_class.publication().is_empty());
        check_eq!(missing_class.items().len(), 1);
        check_eq!(
            missing_class.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        check_eq!(
            consume(
                &view,
                &missing_class,
                Classification::NotAssessed(NotAssessedReason::MissingObservation),
                1,
            )?,
            SAVINGS_CSV_HEADER
        );

        let mut wrong_class = valid;
        wrong_class.instance_class_digest = Some(*blake3::hash(b"db.m6g.xlarge").as_bytes());
        let mismatched_class = assess(vec![input(check, &key, &finding, wrong_class)]);
        check_eq!(mismatched_class.priced_total_monthly_savings(), 0);
        check!(mismatched_class.publication().is_empty());
        check_eq!(mismatched_class.items().len(), 1);
        check_eq!(
            mismatched_class.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        );
        check_eq!(
            consume(
                &view,
                &mismatched_class,
                Classification::NotAssessed(NotAssessedReason::InvalidBinding),
                1,
            )?,
            SAVINGS_CSV_HEADER
        );
    }
    for role in [
        RdsRole::Read,
        RdsRole::Standby,
        RdsRole::DisasterRecovery,
        RdsRole::Failover,
        RdsRole::SloHeadroom,
    ] {
        let mut excluded = valid;
        excluded.role = role;
        let rejected = assess(vec![input(check, &key, &finding, excluded)]);
        check_eq!(rejected.priced_total_monthly_savings(), 0);
        check!(rejected.publication().is_empty());
        check_eq!(
            consume(&view, &rejected, Classification::NotEligible, 0)?,
            SAVINGS_CSV_HEADER
        );
    }
    let mut stopped = valid;
    stopped.instance_running = false;
    let rejected = assess(vec![input(check, &key, &finding, stopped)]);
    check_eq!(rejected.priced_total_monthly_savings(), 0);
    check!(rejected.publication().is_empty());
    check_eq!(
        consume(&view, &rejected, Classification::NotEligible, 0)?,
        SAVINGS_CSV_HEADER
    );
    for missing in ["state", "role"] {
        let mut incomplete = valid;
        match missing {
            "state" => incomplete.instance_state_observed = false,
            "role" => incomplete.role_observed = false,
            _ => unreachable!(),
        }
        let rejected = assess(vec![input(check, &key, &finding, incomplete)]);
        check_eq!(rejected.priced_total_monthly_savings(), 0);
        check!(rejected.publication().is_empty());
        check_eq!(
            consume(
                &view,
                &rejected,
                Classification::NotAssessed(NotAssessedReason::MissingObservation),
                1,
            )?,
            SAVINGS_CSV_HEADER
        );
    }
    let accepted = assess(vec![valid_input.clone()]);
    check_eq!(accepted.priced_total_monthly_savings(), expected_cost);
    if check == CheckId::LowCpuMemoryHeadroom {
        for alternative_digest in [None, Some(*blake3::hash(b"db.m6g.xlarge").as_bytes())] {
            let mut adverse = valid;
            adverse.alternative_instance_class_digest = alternative_digest;
            let rejected = assess(vec![input(check, &key, &finding, adverse)]);
            check_eq!(rejected.priced_total_monthly_savings(), 0);
            check!(rejected.publication().is_empty());
            check_eq!(
                consume(
                    &view,
                    &rejected,
                    Classification::NotAssessed(NotAssessedReason::InvalidBinding),
                    1,
                )?,
                SAVINGS_CSV_HEADER
            );
        }
    }
    if check == CheckId::LowCpuMemoryHeadroom {
        let same_class_alt = RdsOfferQuery {
            sku: "SKU-RDS-ALT",
            dimensions: &[("instanceType", INSTANCE_TYPE), ("regionCode", "us-east-1")],
            dimension_code: "SKU-RDS-ALT.term.hourly",
        };
        let larger_alt = RdsOfferQuery {
            sku: "SKU-RDS-ALT",
            dimensions: &[
                ("instanceType", "db.m6g.xlarge"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS-ALT.term.hourly",
        };
        let incompatible_alt = RdsOfferQuery {
            sku: "SKU-RDS-ALT",
            dimensions: &[("regionCode", "us-east-1")],
            dimension_code: "SKU-RDS-ALT.term.hourly",
        };
        let bytes = resolved_rate_bytes();
        let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, bytes)?;
        let at = PriceInstant::parse("2026-03-01T00:00:00Z")?;
        for alternative in [same_class_alt, larger_alt, incompatible_alt] {
            let rejected_rates = RdsRates::from_price_index(
                &index,
                &key,
                RdsOfferQuery {
                    sku: "SKU-RDS",
                    dimensions: &[("instanceType", INSTANCE_TYPE), ("regionCode", "us-east-1")],
                    dimension_code: "SKU-RDS.term.hourly",
                },
                alternative,
                at,
            );
            check!(rejected_rates.is_err());
            let unpriced = assess_rds(
                &view,
                &RdsRequest {
                    inputs: vec![input(check, &key, &finding, valid)],
                    rates: RdsRates::unresolved(),
                    policy,
                },
            );
            check_eq!(unpriced.priced_total_monthly_savings(), 0);
            check!(unpriced.publication().is_empty());
            check_eq!(
                consume(
                    &view,
                    &unpriced,
                    Classification::NotAssessed(NotAssessedReason::MissingRate),
                    1,
                )?,
                SAVINGS_CSV_HEADER
            );
        }
    }
    let accepted_csv = consume(
        &view,
        &accepted,
        Classification::Priced {
            monthly_savings: expected_cost,
        },
        1,
    )?;
    check_eq!(
        accepted_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n")
    );
    let other_key = resource("db-wrong-rate-scope")?;
    let wrong_scope_rates = resolved_rates(&other_key)?;
    check!(!wrong_scope_rates.applies_to(&key));
    let wrong_scope = assess_rds(
        &view,
        &RdsRequest {
            inputs: vec![valid_input.clone()],
            rates: wrong_scope_rates,
            policy,
        },
    );
    check_eq!(wrong_scope.items().len(), 1);
    let wrong_scope_item = wrong_scope
        .items()
        .first()
        .ok_or_else(|| std::io::Error::other("wrong-scope assessment item missing"))?;
    check_eq!(wrong_scope_item.binding.resource, key);
    check_eq!(
        wrong_scope_item.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    check_eq!(wrong_scope.priced_total_monthly_savings(), 0);
    check!(wrong_scope.publication().is_empty());
    check_eq!(
        consume(
            &view,
            &wrong_scope,
            Classification::NotAssessed(NotAssessedReason::InvalidBinding),
            1,
        )?,
        SAVINGS_CSV_HEADER
    );
    let recovered_scope = assess(vec![valid_input.clone()]);
    check_eq!(
        recovered_scope.priced_total_monthly_savings(),
        expected_cost
    );
    check_eq!(
        consume(
            &view,
            &recovered_scope,
            Classification::Priced {
                monthly_savings: expected_cost,
            },
            1,
        )?,
        accepted_csv
    );

    let mut retained = valid;
    retained.age_days = policy
        .retention_days
        .checked_sub(1)
        .ok_or_else(|| std::io::Error::other("retention boundary underflow"))?;
    let retained_assessment = assess(vec![input(check, &key, &finding, retained)]);
    check_eq!(
        consume(&view, &retained_assessment, Classification::NotEligible, 0)?,
        SAVINGS_CSV_HEADER
    );

    let mut retention_boundary = valid;
    retention_boundary.age_days = policy.retention_days;
    let boundary_assessment = assess(vec![input(check, &key, &finding, retention_boundary)]);
    check_eq!(
        consume(
            &view,
            &boundary_assessment,
            Classification::Priced {
                monthly_savings: expected_cost,
            },
            1,
        )?,
        accepted_csv
    );

    let mut forged = valid_input.clone();
    forged.binding.period = forged
        .binding
        .period
        .checked_add(1)
        .ok_or_else(|| std::io::Error::other("period overflow"))?;
    for inputs in [
        vec![valid_input.clone(), forged.clone()],
        vec![forged, valid_input.clone()],
    ] {
        let repeated = assess(inputs);
        check_eq!(repeated.items().len(), 1);
        let repeated_item = repeated
            .items()
            .first()
            .ok_or_else(|| std::io::Error::other("repeated assessment item missing"))?;
        check_eq!(repeated_item.binding, valid_input.binding);
        check_eq!(repeated.priced_total_monthly_savings(), expected_cost);
        check_eq!(
            consume(
                &view,
                &repeated,
                Classification::Priced {
                    monthly_savings: expected_cost,
                },
                1,
            )?,
            accepted_csv
        );
    }

    for quantity in [0, -1, 2] {
        let mut invalid_quantity = valid;
        invalid_quantity.quantity = quantity;
        let invalid = assess(vec![input(check, &key, &finding, invalid_quantity)]);
        let invalid_item = invalid
            .items()
            .first()
            .ok_or_else(|| std::io::Error::other("invalid assessment item missing"))?;
        check_eq!(invalid_item.binding.resource, key);
        check_eq!(
            invalid_item.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        check_eq!(invalid.priced_total_monthly_savings(), 0);
        check!(invalid.publication().is_empty());
        check_eq!(
            consume(
                &view,
                &invalid,
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                1,
            )?,
            SAVINGS_CSV_HEADER
        );
    }

    let mut active = valid;
    match check {
        CheckId::ZeroConnectionInstance => active.connections = 3,
        CheckId::LowCpuMemoryHeadroom => active.cpu_p95_pct = 11,
    }
    let active_assessment = assess(vec![input(check, &key, &finding, active)]);

    if check == CheckId::LowCpuMemoryHeadroom {
        let mut boundary_cpu = valid;
        boundary_cpu.cpu_p95_pct = RdsPolicy::default_policy().cpu_p95_pct_threshold;
        let boundary_assessment = assess(vec![input(check, &key, &finding, boundary_cpu)]);
        check_eq!(
            boundary_assessment.priced_total_monthly_savings(),
            expected_cost
        );
        check_eq!(
            consume(
                &view,
                &boundary_assessment,
                Classification::Priced {
                    monthly_savings: expected_cost,
                },
                1,
            )?,
            accepted_csv
        );

        let mut boundary_memory = valid;
        boundary_memory.memory_p95_used_pct = RdsPolicy::default_policy().memory_p95_used_pct_limit;
        let boundary_assessment = assess(vec![input(check, &key, &finding, boundary_memory)]);
        check_eq!(
            boundary_assessment.priced_total_monthly_savings(),
            expected_cost
        );
        check_eq!(
            consume(
                &view,
                &boundary_assessment,
                Classification::Priced {
                    monthly_savings: expected_cost,
                },
                1,
            )?,
            accepted_csv
        );

        let mut high_memory = valid;
        high_memory.memory_p95_used_pct = 26;
        let high_memory_assessment = assess(vec![input(check, &key, &finding, high_memory)]);
        check_eq!(high_memory_assessment.priced_total_monthly_savings(), 0);
        check!(high_memory_assessment.publication().is_empty());
        check_eq!(
            consume(
                &view,
                &high_memory_assessment,
                Classification::NotEligible,
                0
            )?,
            SAVINGS_CSV_HEADER
        );
        let recovered = assess(vec![valid_input.clone()]);
        check_eq!(recovered.priced_total_monthly_savings(), expected_cost);
        check_eq!(
            consume(
                &view,
                &recovered,
                Classification::Priced {
                    monthly_savings: expected_cost
                },
                1
            )?,
            accepted_csv
        );
    }
    check_eq!(
        consume(&view, &active_assessment, Classification::NotEligible, 0)?,
        SAVINGS_CSV_HEADER
    );

    let mut missing = valid;
    match check {
        CheckId::ZeroConnectionInstance => missing.connections_observed = false,
        CheckId::LowCpuMemoryHeadroom => missing.memory_observed = false,
    }
    let missing_assessment = assess(vec![input(check, &key, &finding, missing)]);
    check_eq!(
        consume(
            &view,
            &missing_assessment,
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
            1,
        )?,
        SAVINGS_CSV_HEADER
    );

    let below_policy = RdsPolicy {
        zero_connection_threshold: threshold,
        low_cpu_threshold: threshold,
        ..policy
    };
    let below_assessment = assess_rds(
        &view,
        &RdsRequest {
            inputs: vec![valid_input.clone()],
            rates: rates.clone(),
            policy: below_policy,
        },
    );
    check_eq!(
        consume(
            &view,
            &below_assessment,
            Classification::BelowThreshold {
                monthly_cost: expected_cost,
            },
            1,
        )?,
        SAVINGS_CSV_HEADER
    );

    let recovered = assess(vec![valid_input]);
    check_eq!(
        consume(
            &view,
            &recovered,
            Classification::Priced {
                monthly_savings: expected_cost,
            },
            1,
        )?,
        accepted_csv
    );
    Ok(())
}

#[test]
fn public_consumer_does_not_duplicate_savings_for_overlapping_rds_checks() -> TestResult<()> {
    let key = resource("db-overlap-public")?;
    let zero_finding = finding(CheckId::ZeroConnectionInstance, "db-overlap-public", 25, 19)?;
    let low_finding = finding(CheckId::LowCpuMemoryHeadroom, "db-overlap-public", 26, 20)?;
    let findings = [&zero_finding, &low_finding];
    let keys = [key.clone(), key.clone()];
    let view = view_for(&findings, &keys)?;
    let rates = resolved_rates(&key)?;
    let policy = RdsPolicy {
        zero_connection_threshold: MONTHLY_MICROS,
        low_cpu_threshold: 1,
        ..RdsPolicy::default_policy()
    };
    let zero = input(
        CheckId::ZeroConnectionInstance,
        &key,
        &zero_finding,
        zero_evidence(0, 1),
    );
    let low = input(
        CheckId::LowCpuMemoryHeadroom,
        &key,
        &low_finding,
        low_cpu_evidence(5, true, 1),
    );
    let assessment = assess_rds(
        &view,
        &RdsRequest {
            inputs: vec![zero, low],
            rates,
            policy,
        },
    );

    check_eq!(assessment.items().len(), 2);
    check_eq!(assessment.publication().len(), 1);
    check_eq!(assessment.priced_total_monthly_savings(), MONTHLY_MICROS);
    check_eq!(
        assessment.items()[1].classification,
        Classification::Priced {
            monthly_savings: MONTHLY_MICROS - 36_000_000,
        }
    );
    check_eq!(
        assessment.publication()[0].check,
        CheckId::ZeroConnectionInstance
    );
    Ok(())
}

#[test]
fn zero_connection_public_consumers_cover_repeat_adverse_and_recovery() -> TestResult<()> {
    exercise_public_consumer(
        CheckId::ZeroConnectionInstance,
        "db-zero-public",
        23,
        17,
        "69.120000",
    )?;
    Ok(())
}

#[test]
fn low_cpu_public_consumers_cover_repeat_adverse_and_recovery() -> TestResult<()> {
    exercise_public_consumer(
        CheckId::LowCpuMemoryHeadroom,
        "db-low-public",
        24,
        18,
        "33.120000",
    )?;
    Ok(())
}

#[test]
fn reservation_covered_instance_is_excluded_from_both_checks() -> TestResult<()> {
    let key = resource("db-reserved-public")?;
    let zero_finding = finding(
        CheckId::ZeroConnectionInstance,
        "db-reserved-public",
        27,
        21,
    )?;
    let low_finding = finding(CheckId::LowCpuMemoryHeadroom, "db-reserved-public", 28, 22)?;
    let findings = [&zero_finding, &low_finding];
    let keys = [key.clone(), key.clone()];
    let view = view_for(&findings, &keys)?;
    let zero = RdsEvidence {
        reservation_covered: true,
        ..zero_evidence(0, 1)
    };
    let low = RdsEvidence {
        reservation_covered: true,
        ..low_cpu_evidence(5, true, 1)
    };
    let assessment = assess_rds(
        &view,
        &RdsRequest {
            inputs: vec![
                input(CheckId::ZeroConnectionInstance, &key, &zero_finding, zero),
                input(CheckId::LowCpuMemoryHeadroom, &key, &low_finding, low),
            ],
            rates: resolved_rates(&key)?,
            policy: RdsPolicy::default_policy(),
        },
    );

    check_eq!(
        assessment.items()[0].classification,
        Classification::NotEligible
    );
    check_eq!(
        assessment.items()[1].classification,
        Classification::NotEligible
    );
    check_eq!(assessment.priced_total_monthly_savings(), 0);
    check!(assessment.publication().is_empty());
    Ok(())
}

#[test]
fn unobserved_reservation_coverage_is_not_assessed() -> TestResult<()> {
    let key = resource("db-reservation-unknown-public")?;
    let finding = finding(
        CheckId::ZeroConnectionInstance,
        "db-reservation-unknown-public",
        29,
        23,
    )?;
    let findings = [&finding];
    let keys = [key.clone()];
    let view = view_for(&findings, &keys)?;
    let unknown = RdsEvidence {
        reservation_observed: false,
        ..zero_evidence(0, 1)
    };
    let assessment = assess_rds(
        &view,
        &RdsRequest {
            inputs: vec![input(
                CheckId::ZeroConnectionInstance,
                &key,
                &finding,
                unknown,
            )],
            rates: resolved_rates(&key)?,
            policy: RdsPolicy::default_policy(),
        },
    );

    check_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    check!(assessment.publication().is_empty());
    Ok(())
}

#[test]
fn published_check_is_independent_of_input_order() -> TestResult<()> {
    let key = resource("db-order-public")?;
    let zero_finding = finding(CheckId::ZeroConnectionInstance, "db-order-public", 30, 24)?;
    let low_finding = finding(CheckId::LowCpuMemoryHeadroom, "db-order-public", 31, 25)?;
    let findings = [&zero_finding, &low_finding];
    let keys = [key.clone(), key.clone()];
    let view = view_for(&findings, &keys)?;
    let policy = RdsPolicy {
        zero_connection_threshold: MONTHLY_MICROS,
        low_cpu_threshold: 1,
        ..RdsPolicy::default_policy()
    };
    let zero = input(
        CheckId::ZeroConnectionInstance,
        &key,
        &zero_finding,
        zero_evidence(0, 1),
    );
    let low = input(
        CheckId::LowCpuMemoryHeadroom,
        &key,
        &low_finding,
        low_cpu_evidence(5, true, 1),
    );
    let forward = assess_rds(
        &view,
        &RdsRequest {
            inputs: vec![zero.clone(), low.clone()],
            rates: resolved_rates(&key)?,
            policy,
        },
    );
    let reversed = assess_rds(
        &view,
        &RdsRequest {
            inputs: vec![low, zero],
            rates: resolved_rates(&key)?,
            policy,
        },
    );

    check_eq!(forward.publication().len(), 1);
    check_eq!(reversed.publication().len(), 1);
    check_eq!(
        reversed.publication()[0].check,
        CheckId::ZeroConnectionInstance
    );
    check_eq!(
        reversed.publication()[0].check,
        forward.publication()[0].check
    );
    check_eq!(reversed.priced_total_monthly_savings(), MONTHLY_MICROS);
    check_eq!(
        reversed.priced_total_monthly_savings(),
        forward.priced_total_monthly_savings()
    );
    Ok(())
}
