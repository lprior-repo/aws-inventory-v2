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

use proptest::prelude::*;
use std::error::Error;

#[path = "networking_cost/support.rs"]
mod support;

use inventory_assessment::evidence::fact::{
    AmountBasis, Eligibility, EvidenceReference, FactError, Finding, NextAction, ResourceScope,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::ops::networking_cost::NetworkingCostError;
use inventory_assessment::prices::p02::PriceIndex;
use inventory_assessment::prices::quote::UnpricedReason;
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wbalancing02::*;
use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};
use support::{
    AddressOwnership, Fixtures, NetworkingEvidence, NetworkingResource, all_specs, hours, spec,
};

macro_rules! ensure_assert {
    ($condition:expr $(,)?) => {
        support::ensure($condition, stringify!($condition))?
    };
}

macro_rules! ensure_assert_eq {
    ($left:expr, $right:expr $(,)?) => {
        support::ensure($left == $right, stringify!($left == $right))?
    };
}

macro_rules! ensure_assert_ne {
    ($left:expr, $right:expr $(,)?) => {
        support::ensure($left != $right, stringify!($left != $right))?
    };
}

fn entry(log: &BalancingLog, index: usize) -> Result<&Finding, Box<dyn Error>> {
    log.entries()
        .get(index)
        .ok_or_else(|| format!("missing finding at index {index}").into())
}

const KIND: &str = "AWS::ElasticLoadBalancingV2::LoadBalancer";
const START: u64 = 1_000_000;
const END: u64 = START + LOOKBACK_MS;
const SCOPE: &[u8] = b"aws/123456789012";
const MALFORMED_SCOPE: &[u8] = b"aws/123456789012/evil";
const OTHER_SCOPE: &[u8] = b"aws/210987654321";
const SUBJECT: &[u8] = b"net-prod";

fn scope_for(resource: &ResourceKey) -> &'static [u8] {
    match resource.account.as_str() {
        "123456789012" => SCOPE,
        "210987654321" => OTHER_SCOPE,
        _ => MALFORMED_SCOPE,
    }
}

fn observation(kind: BalancerKind, signal: Signal) -> Observation {
    Observation {
        kind,
        signal,
        source: AwsSource::CloudWatch,
        unit: Unit::Count,
        value: Some(0),
        interval: Some(Interval {
            start_ms: START,
            end_ms: END,
        }),
        observed_at_ms: END,
        scope: Scope::Known,
        provenance: match signal {
            Signal::Requests => Provenance::VerifiedRequests,
            Signal::NewFlows => Provenance::VerifiedNewFlows,
            Signal::Other => Provenance::Unverified,
        },
        completeness: Completeness::Complete,
        conflicts: 0,
        protection: Protection::None,
        retention: Retention::None,
    }
}

fn shifted(mut observation: Observation, amount: u64) -> Result<Observation, Box<dyn Error>> {
    let start_ms = START
        .checked_add(amount)
        .ok_or("observation start timestamp overflow")?;
    let end_ms = END
        .checked_add(amount)
        .ok_or("observation end timestamp overflow")?;
    observation.interval = Some(Interval { start_ms, end_ms });
    observation.observed_at_ms = end_ms;
    Ok(observation)
}

fn input<'a>(
    check: CheckId,
    observation: Observation,
    reference: u8,
    resource: &'a ResourceKey,
) -> FindingInput<'a> {
    FindingInput {
        check,
        resource,
        scope_id: scope_for(resource),
        evidence_reference: EvidenceReference::from_bytes([reference; 32]),
        observation,
    }
}

fn pure_price(check: CheckId) -> PriceEvidence {
    PriceEvidence {
        component: Some(Component::LoadBalancer),
        hours_scaled: Some(expected_hours_scaled(check)),
        amount_micros: Some(4_200_000),
        amount_precise: true,
        currency_usd: true,
        unpriced: false,
    }
}

fn resolved_price<'a>(
    fixtures: &Fixtures,
    key: &'a ResourceKey,
    index: &'a PriceIndex,
    missing_lb_rate: bool,
) -> Result<BalancingPrice<'a, 'a>, Box<dyn Error>> {
    let lb_dims = [
        ("regionCode", key.region.as_str()),
        ("servicecode", "AWSAppELB"),
    ];
    let mut components = all_specs();
    *components
        .get_mut(3)
        .ok_or("missing load-balancer specification")? = spec(
        support::NetworkingComponent::LoadBalancer,
        "LB-SKU",
        "AWSAppELB",
        &lb_dims,
        "LB-SKU.T1.SharedRate",
    );
    if missing_lb_rate {
        *components
            .get_mut(3)
            .ok_or("missing load-balancer specification")? = spec(
            support::NetworkingComponent::LoadBalancer,
            "MISSING-LB-SKU",
            "AWSAppELB",
            &lb_dims,
            "MISSING-LB-SKU.T1.SharedRate",
        );
    }
    let resources = [NetworkingResource {
        component: support::NetworkingComponent::LoadBalancer,
        hours: hours("168")?,
        shared_address: None,
    }];
    let evidence = NetworkingEvidence {
        resource: key,
        resources: &resources,
        components: &components,
        bytes_spec: None,
        variable_bytes: None,
        ownership: AddressOwnership::Unattested,
        at: fixtures.instant(),
    };
    Ok(BalancingPrice::resolve(index, key, evidence)?)
}

fn index_for_region(
    region: &inventory_core::inventory::Region,
) -> Result<PriceIndex, Box<dyn Error>> {
    let rate = serde_json::json!({
        "rateCode": "LB-SKU.T1.SharedRate",
        "description": "fixed hourly component",
        "unit": "Hrs",
        "beginRange": "0",
        "endRange": "Inf",
        "appliesTo": [],
        "pricePerUnit": {"USD": "0.025"}
    });
    let document = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {"LB-SKU": {
            "sku": "LB-SKU",
            "attributes": {"regionCode": region.as_str(), "servicecode": "AWSAppELB"}
        }},
        "terms": {"OnDemand": {"LB-SKU": {"LB-SKU.T1": {
            "sku": "LB-SKU",
            "offerTermCode": "T1",
            "effectiveDate": support::EFFECTIVE,
            "termAttributes": {},
            "priceDimensions": {"LB-SKU.T1.SharedRate": rate}
        }}}}
    });
    let bytes = serde_json::to_vec(&document)?;
    Ok(support::ingest_offer_file(
        support::Partition::Aws,
        region.clone(),
        &bytes,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let source = finding.evidence_source();
    let context = finding.envelope().context();
    let known = context.eligibility() == Eligibility::Eligible
        && matches!(context.scope(), ResourceScope::Known(_));
    let eligibility = if known {
        Eligibility::Eligible
    } else {
        Eligibility::Unknown
    };
    let coverage = [ResourceCoverageEvidence::new(
        key,
        eligibility,
        known,
        source,
    )];
    let status = if finding.envelope().next_action() == NextAction::Assess {
        SectionStatus::Complete
    } else {
        SectionStatus::Partial
    };
    let eligible_resources = if known {
        ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        }
    } else {
        ResourceDenominator::Unknown
    };
    let default_resources = if known {
        ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        }
    } else {
        ResourceDenominator::Unknown
    };
    let mut builder = ViewBuilder::new();
    let bindings = [FindingResourceBinding::new(finding, key)];
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "balancing",
            status,
            findings: &[finding],
            eligible_resources,
            default_resources,
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(key, source)],
            scope_explanations: &[],
            observed_at_ms: finding.envelope().observed_at_ms(),
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn view_for_many<'a>(
    findings: &[&'a Finding],
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    for (index, finding) in findings.iter().enumerate() {
        let context = finding.envelope().context();
        let known = context.eligibility() == Eligibility::Eligible
            && matches!(context.scope(), ResourceScope::Known(_));
        let eligibility = if known {
            Eligibility::Eligible
        } else {
            Eligibility::Unknown
        };
        let coverage = [ResourceCoverageEvidence::new(
            key,
            eligibility,
            known,
            finding.evidence_source(),
        )];
        let source_links = [(key, finding.evidence_source())];
        let binding = [FindingResourceBinding::new(finding, key)];
        let eligible_resources = if known {
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            }
        } else {
            ResourceDenominator::Unknown
        };
        let default_resources = if known {
            ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            }
        } else {
            ResourceDenominator::Unknown
        };
        let id = match index {
            0 => "balancing-first",
            _ => "balancing-second",
        };
        builder.add_section_with_finding_resources(
            SectionInput {
                id,
                status: SectionStatus::Partial,
                findings: std::slice::from_ref(finding),
                eligible_resources,
                default_resources,
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: finding.envelope().observed_at_ms(),
            },
            &binding,
        )?;
    }
    Ok(builder.finish())
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn consumer_csv<'data>(
    log: &BalancingLog,
    view: &AssessmentView<'data>,
    price: &BalancingPrice<'_, '_>,
    amount: Option<&'data str>,
) -> Result<String, Box<dyn Error>> {
    let finding = view.findings().next().ok_or("missing finding view")?;
    let recommendation = recommendation(log, finding, price, amount)?;
    let safe = safe_report(view)?;
    Ok(encode_savings_csv(view, &safe, &[recommendation])?)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 16,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0202),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_consumer_tracks_bounded_policy_transition_sequences(
        events in prop::collection::vec(0_u8..4, 1..=8),
    ) {
        let result = (|| -> Result<(), TestCaseError> {
        let fixtures = Fixtures::new()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let key = fixtures.resource(KIND)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let index = fixtures.index()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let price = resolved_price(&fixtures, &key, &index, false)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        for (check, kind, signal) in [
            (CheckId::ZeroRequests, BalancerKind::Application, Signal::Requests),
            (CheckId::ZeroConnections, BalancerKind::Network, Signal::NewFlows),
        ] {
            let mut log = BalancingLog::new();
            for (step, event) in events.iter().enumerate() {
                let step_offset = u64::try_from(step)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let offset = step_offset.checked_add(1)
                    .ok_or_else(|| TestCaseError::fail("observation offset overflow"))?;
                let reference_number = step
                    .checked_add(1)
                    .ok_or_else(|| TestCaseError::fail("evidence reference overflow"))?;
                let reference = u8::try_from(reference_number)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let mut observed = shifted(observation(kind, signal), offset)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                match event {
                    1 => observed.value = Some(1),
                    2 => observed.interval = None,
                    3 => observed.retention = Retention::Required,
                    _ => (),
                }
                let actual = record(&mut log, input(check, observed, reference, &key), &price)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                match event {
                    0 => prop_assert_eq!(actual.classification.priced_micros(), Some(4_200_000)),
                    1 => prop_assert_eq!(actual.classification, Classification::NotMatched),
                    2 => prop_assert_eq!(actual.classification, Classification::Unknown(UnknownReason::MissingInterval)),
                    _ => prop_assert_eq!(actual.classification, Classification::Excluded(Exclusion::Retention)),
                }
                let oracle_current = match event {
                    0 => (true, true),
                    1 => (true, false),
                    2 => (false, false),
                    _ => (false, true),
                };

                let report = if let Some(finding) = log.entries().first() {
                    let view = view_for(finding, &key)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?;
                    let safe = safe_report(&view)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?;
                    savings_report_csv(&log, &view, &safe, &[&price])
                        .map_err(|error| TestCaseError::fail(error.to_string()))?
                } else {
                    let view = ViewBuilder::new().finish();
                    let safe = safe_report(&view)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?;
                    savings_report_csv(&log, &view, &safe, &[&price])
                        .map_err(|error| TestCaseError::fail(error.to_string()))?
                };
                match oracle_current {
                    (true, true) => {
                        prop_assert_eq!(log.len(), 1);
                        prop_assert_eq!(report, format!("{SAVINGS_CSV_HEADER}123456789012,18.25,USD,monthly,known\r\n"));
                    }
                    (false, false) => {
                        prop_assert_eq!(log.len(), 1);
                        prop_assert!(report.contains(UNKNOWN_SAVINGS_COVERAGE));
                        prop_assert!(!report.contains(",4.2,"));
                    }
                    (true, false) => {
                        prop_assert!(log.is_empty());
                        prop_assert_eq!(report, SAVINGS_CSV_HEADER);
                    }
                    (false, true) => {
                        prop_assert!(log.is_empty());
                        prop_assert_eq!(report, SAVINGS_CSV_HEADER);
                    }
                }
            }
        }
        Ok(())
        })();
        prop_assert!(result.is_ok(), "generated test failed: {result:?}");
    }
}
#[test]
fn table_ids_and_deployed_examples_are_isolated() -> Result<(), Box<dyn Error>> {
    ensure_assert_ne!(
        CheckId::ZeroRequests.as_str(),
        CheckId::ZeroConnections.as_str()
    );
    for check in CheckId::ALL {
        let info = policy_info(check);
        ensure_assert_eq!(info.id, check.as_str());
        ensure_assert_eq!(
            info.eligible_kind,
            match check {
                CheckId::ZeroRequests => {
                    "AWS::ElasticLoadBalancingV2::LoadBalancer/type=application"
                }
                CheckId::ZeroConnections => {
                    "AWS::ElasticLoadBalancingV2::LoadBalancer/type=network"
                }
            }
        );
        ensure_assert_eq!(info.aws_source, "AWS CloudWatch");
        ensure_assert_eq!(info.units, "Count summed over every bucket in the window");
        ensure_assert_eq!(
            info.evidenced_signal,
            match check {
                CheckId::ZeroRequests => "RequestCount: complete, conflict-free, verified zero",
                CheckId::ZeroConnections => "NewFlowCount: complete, conflict-free, verified zero",
            }
        );
        ensure_assert_eq!(info.threshold, 0);
        ensure_assert_eq!(info.lookback_ms, LOOKBACK_MS);
        ensure_assert!(info.exclusions.contains("protection"));
        ensure_assert!(info.remediation.contains("review dependencies"));
    }

    let application = observation(BalancerKind::Application, Signal::Requests);
    let network = observation(BalancerKind::Network, Signal::NewFlows);
    ensure_assert_eq!(
        classify(
            CheckId::ZeroRequests,
            application,
            pure_price(CheckId::ZeroRequests)
        )
        .priced_micros(),
        Some(4_200_000)
    );
    ensure_assert_eq!(
        classify(
            CheckId::ZeroConnections,
            application,
            pure_price(CheckId::ZeroConnections)
        ),
        Classification::NotMatched
    );
    ensure_assert_eq!(
        classify(
            CheckId::ZeroConnections,
            network,
            pure_price(CheckId::ZeroConnections)
        )
        .priced_micros(),
        Some(4_200_000)
    );
    ensure_assert_eq!(
        classify(
            CheckId::ZeroRequests,
            network,
            pure_price(CheckId::ZeroRequests)
        ),
        Classification::NotMatched
    );

    for check in CheckId::ALL {
        let (kind_only, signal_only) = match check {
            CheckId::ZeroRequests => (
                observation(BalancerKind::Network, Signal::Requests),
                observation(BalancerKind::Application, Signal::NewFlows),
            ),
            CheckId::ZeroConnections => (
                observation(BalancerKind::Application, Signal::NewFlows),
                observation(BalancerKind::Network, Signal::Requests),
            ),
        };
        ensure_assert_eq!(
            classify(check, kind_only, pure_price(check)),
            Classification::NotMatched
        );
        ensure_assert_eq!(
            classify(check, signal_only, pure_price(check)),
            Classification::NotMatched
        );
    }
    Ok(())
}

#[test]
fn deployed_examples_preserve_result_through_real_savings_consumer() -> Result<(), Box<dyn Error>> {
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        let fixtures = Fixtures::new()?;
        let key = fixtures.resource(KIND)?;
        let index = fixtures.index()?;
        let price = resolved_price(&fixtures, &key, &index, false)?;
        let observed = observation(kind, signal);
        let mut log = BalancingLog::new();
        let result = record(&mut log, input(check, observed, 7, &key), &price)?;
        ensure_assert_eq!(result.classification.priced_micros(), Some(4_200_000));
        ensure_assert_eq!(result.outcome, Some(RecordOutcome::Added));
        ensure_assert_eq!(log.len(), 1);

        let other = match check {
            CheckId::ZeroRequests => CheckId::ZeroConnections,
            CheckId::ZeroConnections => CheckId::ZeroRequests,
        };
        let isolated = record(&mut log, input(other, observed, 8, &key), &price)?;
        ensure_assert_eq!(isolated.classification, Classification::NotMatched);
        ensure_assert_eq!(isolated.outcome, None);
        ensure_assert_eq!(log.len(), 1);

        let finding = entry(&log, 0)?;
        ensure_assert_eq!(finding.rule_id(), check.rule_id());
        ensure_assert_eq!(finding.subject_key(), SUBJECT);
        ensure_assert_eq!(finding.period(), LOOKBACK_MS);
        ensure_assert_eq!(
            finding
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            &[7; 32]
        );
        ensure_assert_eq!(
            finding.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 4_200_000
            }
        );
        let view = view_for(finding, &key)?;
        ensure_assert_eq!(view.findings().count(), 1);
        ensure_assert_eq!(
            consumer_csv(&log, &view, &price, Some("18.25"))?,
            format!("{SAVINGS_CSV_HEADER}123456789012,18.25,USD,monthly,known\r\n")
        );
    }
    Ok(())
}

#[test]
fn public_batch_boundary_reaches_savings_report_and_recovers_adverse_evidence()
-> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let requests = observation(BalancerKind::Application, Signal::Requests);
    let connections = observation(BalancerKind::Network, Signal::NewFlows);
    let mut log = BalancingLog::new();

    let inputs = [
        input(CheckId::ZeroRequests, requests, 21, &key),
        input(CheckId::ZeroRequests, requests, 21, &key),
        input(CheckId::ZeroConnections, connections, 22, &key),
    ];
    let prices = [&price, &price, &price];
    let results = record_batch(&mut log, &inputs, &prices)?;
    ensure_assert_eq!(results.len(), 3);
    ensure_assert_eq!(
        results
            .first()
            .ok_or("missing first batch result")?
            .classification
            .priced_micros(),
        Some(4_200_000)
    );
    ensure_assert_eq!(
        results.first().ok_or("missing first batch result")?.outcome,
        Some(RecordOutcome::Added)
    );
    ensure_assert_eq!(
        results.get(1).ok_or("missing second batch result")?.outcome,
        Some(RecordOutcome::Duplicate)
    );
    ensure_assert_eq!(
        results
            .get(2)
            .ok_or("missing third batch result")?
            .classification
            .priced_micros(),
        Some(4_200_000)
    );
    ensure_assert_eq!(
        results.get(2).ok_or("missing third batch result")?.outcome,
        Some(RecordOutcome::Added)
    );
    ensure_assert_eq!(log.len(), 2);
    let repeated_connections = record(
        &mut log,
        input(CheckId::ZeroConnections, connections, 22, &key),
        &price,
    )?;
    ensure_assert_eq!(repeated_connections.outcome, Some(RecordOutcome::Duplicate));
    ensure_assert_eq!(log.len(), 2);
    let repeated_view = view_for(log.entries().get(1).ok_or("missing second finding")?, &key)?;
    let repeated_report = savings_report_csv(
        &log,
        &repeated_view,
        &safe_report(&repeated_view)?,
        &[&price],
    )?;
    ensure_assert_eq!(
        repeated_report
            .matches("123456789012,18.25,USD,monthly,known")
            .count(),
        1
    );

    for (check, reference) in [
        (CheckId::ZeroRequests, [21; 32]),
        (CheckId::ZeroConnections, [22; 32]),
    ] {
        let finding = log
            .entries()
            .iter()
            .find(|finding| finding.rule_id() == check.rule_id())
            .ok_or("missing batch finding")?;
        ensure_assert_eq!(
            finding
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            &reference
        );
        ensure_assert_eq!(
            finding.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 4_200_000
            }
        );
        let view = view_for(finding, &key)?;
        ensure_assert_eq!(
            savings_report_csv(&log, &view, &safe_report(&view)?, &[&price])?,
            format!("{SAVINGS_CSV_HEADER}123456789012,18.25,USD,monthly,known\r\n")
        );
        ensure_assert!(matches!(
            savings_report_csv(&log, &view, &safe_report(&view)?, &[]),
            Err(BalanceError::ResourceMismatch)
        ));
    }

    let both_findings = [
        log.entries().first().ok_or("missing first finding")?,
        log.entries().get(1).ok_or("missing second finding")?,
    ];
    let full_view = view_for_many(&both_findings, &key)?;
    let full_report = savings_report_csv(&log, &full_view, &safe_report(&full_view)?, &[&price])?;
    ensure_assert_eq!(
        full_report
            .matches("123456789012,18.25,USD,monthly,known")
            .count(),
        2
    );
    let before_failure = log.clone();
    ensure_assert!(matches!(
        record_batch(
            &mut log,
            &[input(CheckId::ZeroRequests, requests, 25, &key)],
            &[]
        ),
        Err(BalanceError::BatchLengthMismatch)
    ));
    ensure_assert_eq!(log.entries(), before_failure.entries());

    let mut missing_requests = shifted(requests, 1)?;
    missing_requests.scope = Scope::Unknown;
    let mut missing_connections = shifted(connections, 1)?;
    missing_connections.scope = Scope::Unknown;
    let adverse_inputs = [
        input(CheckId::ZeroRequests, missing_requests, 23, &key),
        input(CheckId::ZeroConnections, missing_connections, 26, &key),
    ];
    let adverse_prices = [&price, &price];
    let adverse = record_batch(&mut log, &adverse_inputs, &adverse_prices)?;
    for (result, check) in adverse.iter().zip(CheckId::ALL) {
        ensure_assert_eq!(
            result.classification,
            Classification::Unknown(UnknownReason::UnknownScope)
        );
        ensure_assert_eq!(result.classification.priced_micros(), None);
        ensure_assert_eq!(result.outcome, Some(RecordOutcome::Replaced));
        let current = log
            .entries()
            .iter()
            .find(|finding| finding.rule_id() == check.rule_id())
            .ok_or("missing adverse finding")?;
        ensure_assert_eq!(current.envelope().amount_basis(), AmountBasis::Absent);
        let view = view_for(current, &key)?;
        let csv = savings_report_csv(&log, &view, &safe_report(&view)?, &[&price])?;
        ensure_assert!(csv.contains(UNKNOWN_SAVINGS_COVERAGE));
        ensure_assert!(!csv.contains(",4.2,"));
    }

    let mut recovered_requests = shifted(requests, 2)?;
    recovered_requests.scope = Scope::Known;
    let mut recovered_connections = shifted(connections, 2)?;
    recovered_connections.scope = Scope::Known;
    let recovery_inputs = [
        input(CheckId::ZeroRequests, recovered_requests, 24, &key),
        input(CheckId::ZeroConnections, recovered_connections, 27, &key),
    ];
    let recovery_prices = [&price, &price];
    let recovery = record_batch(&mut log, &recovery_inputs, &recovery_prices)?;
    for (result, (check, reference)) in recovery.iter().zip([
        (CheckId::ZeroRequests, [24; 32]),
        (CheckId::ZeroConnections, [27; 32]),
    ]) {
        ensure_assert_eq!(result.classification.priced_micros(), Some(4_200_000));
        ensure_assert_eq!(result.outcome, Some(RecordOutcome::Replaced));
        let current = log
            .entries()
            .iter()
            .find(|finding| finding.rule_id() == check.rule_id())
            .ok_or("missing recovered finding")?;
        ensure_assert_eq!(
            current
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            &reference
        );
        let view = view_for(current, &key)?;
        ensure_assert_eq!(
            savings_report_csv(&log, &view, &safe_report(&view)?, &[&price])?,
            format!("{SAVINGS_CSV_HEADER}123456789012,18.25,USD,monthly,known\r\n")
        );
    }
    ensure_assert_eq!(log.len(), 2);
    Ok(())
}

#[test]
fn fixed_price_adapter_preserves_charge_and_unknown_traffic() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let components = all_specs();
    let resources = [NetworkingResource {
        component: support::NetworkingComponent::LoadBalancer,
        hours: hours("168")?,
        shared_address: None,
    }];
    let bytes_spec = support::bytes_spec(&support::LB_BYTES_DIMS);
    let zero_bytes = support::resolve_networking_price(
        &index,
        support::evidence(
            &key,
            &resources,
            &components,
            Some(bytes_spec),
            Some(0),
            fixtures.instant(),
        ),
    )?;
    support::ensure(
        zero_bytes.is_complete(),
        "explicit zero bytes must complete the fixed charge",
    )?;
    let evidence = support::evidence(
        &key,
        &resources,
        &components,
        Some(bytes_spec),
        None,
        fixtures.instant(),
    );
    let fixed = support::resolve_networking_price(&index, evidence)?;
    support::ensure_eq(
        fixed
            .charges()
            .iter()
            .find(|charge| charge.component() == support::NetworkingComponent::LoadBalancer)
            .and_then(|charge| match charge {
                support::ComponentCharge::Priced(priced_charge) => {
                    Some(priced_charge.billed_hours().scaled_units())
                }
                support::ComponentCharge::Unpriced { .. } => None,
            }),
        Some(support::HOUR_SCALE * 168),
        "168 actual LoadBalancer hours must be retained",
    )?;
    let charge = support::charge_for(&fixed, support::NetworkingComponent::LoadBalancer)?;
    match charge {
        support::ComponentCharge::Priced(priced_charge) => {
            support::ensure_eq(
                priced_charge.billed_hours().scaled_units(),
                support::HOUR_SCALE * 168,
                "the resolved fixture preserves 168 billed hours",
            )?;
            ensure_assert_eq!(
                priced_charge.amount(),
                support::Money::new(42_000_000_000, support::Currency::USD)
            );
            ensure_assert_eq!(priced_charge.amount().currency(), support::Currency::USD);
        }
        support::ComponentCharge::Unpriced { .. } => {
            return Err("known LoadBalancer rate was not priced".into());
        }
    }
    ensure_assert!(matches!(
        fixed.variable(),
        support::VariableTraffic::Unknown
    ));

    let nat = fixtures.resource("AWS::EC2::NatGateway")?;
    let foreign_resource = [NetworkingResource {
        component: support::NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: Some("eipalloc-foreign"),
    }];
    support::ensure_err(
        support::resolve_networking_price(
            &index,
            support::evidence_with_owned(
                &nat,
                &foreign_resource,
                &components,
                &[],
                fixtures.instant(),
            ),
        )
        .err(),
        support::NetworkingCostError::ForeignResourceClaim,
        "complete ownership evidence must reject a foreign address",
    )?;
    Ok(())
}

#[test]
fn real_unpriced_charge_is_explicit_not_assessed() -> Result<(), Box<dyn Error>> {
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        let fixtures = Fixtures::new()?;
        let key = fixtures.resource(KIND)?;
        let index = fixtures.index()?;
        let unpriced = resolved_price(&fixtures, &key, &index, true)?;
        let priced = resolved_price(&fixtures, &key, &index, false)?;
        let observed = observation(kind, signal);
        let mut log = BalancingLog::new();
        let result = record(&mut log, input(check, observed, 9, &key), &unpriced)?;
        ensure_assert_eq!(result.unpriced_reason, Some(UnpricedReason::SkuAbsent));
        ensure_assert_eq!(result.classification.priced_micros(), None);
        ensure_assert!(matches!(
            result.classification,
            Classification::Matched(MatchedFinding {
                amount: Amount::NotAssessed(PriceReason::Unpriced),
                ..
            })
        ));
        let stale_log = log.clone();
        let finding = entry(&stale_log, 0)?;
        ensure_assert_eq!(finding.rule_id(), check.rule_id());
        ensure_assert_eq!(
            finding.envelope().amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
        let view = view_for(finding, &key)?;
        let report = savings_report_csv(&log, &view, &safe_report(&view)?, &[&unpriced])?;
        ensure_assert!(report.contains(",,USD,monthly,"));
        ensure_assert!(report.contains(UNKNOWN_SAVINGS_COVERAGE));
        ensure_assert!(!report.contains(",0,"));
        let csv = consumer_csv(&stale_log, &view, &unpriced, None)?;
        ensure_assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        ensure_assert!(!csv.contains(",0,"));

        let recovered = record(
            &mut log,
            input(check, shifted(observed, 1)?, 10, &key),
            &priced,
        )?;
        ensure_assert_eq!(recovered.unpriced_reason, None);
        ensure_assert_eq!(recovered.outcome, Some(RecordOutcome::Replaced));
        ensure_assert_eq!(recovered.classification.priced_micros(), Some(4_200_000));
        ensure_assert_eq!(log.len(), 1);
        ensure_assert_eq!(entry(&log, 0)?.rule_id(), check.rule_id());
        ensure_assert_eq!(
            entry(&log, 0)?.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 4_200_000
            }
        );
        let recovered_view = view_for(entry(&log, 0)?, &key)?;
        let public_report = savings_report_csv(
            &log,
            &recovered_view,
            &safe_report(&recovered_view)?,
            &[&priced],
        )?;
        ensure_assert!(public_report.contains(",18.25,USD,monthly,known"));
        let recovered_csv = consumer_csv(&log, &recovered_view, &priced, Some("18.25"))?;
        ensure_assert_eq!(
            recovered_csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,18.25,USD,monthly,known\r\n")
        );
        ensure_assert!(consumer_csv(&log, &view, &unpriced, None).is_err());
    }
    Ok(())
}

#[test]
fn removed_required_fields_are_unknown_and_never_priced() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let valid = observation(BalancerKind::Application, Signal::Requests);
    let mut missing_value = valid;
    missing_value.value = None;
    let mut missing_interval = valid;
    missing_interval.interval = None;
    let mut missing_scope = valid;
    missing_scope.scope = Scope::Unknown;

    for (observed, reason) in [
        (missing_value, UnknownReason::MissingValue),
        (missing_interval, UnknownReason::MissingInterval),
        (missing_scope, UnknownReason::UnknownScope),
    ] {
        ensure_assert_eq!(
            classify(
                CheckId::ZeroRequests,
                observed,
                pure_price(CheckId::ZeroRequests)
            ),
            Classification::Unknown(reason)
        );
        let mut log = BalancingLog::new();
        let result = record(
            &mut log,
            input(CheckId::ZeroRequests, observed, 10, &key),
            &price,
        )?;
        ensure_assert_eq!(result.classification, Classification::Unknown(reason));
        ensure_assert_eq!(result.classification.priced_micros(), None);
        let finding = entry(&log, 0)?;
        ensure_assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
        let view = view_for(finding, &key)?;
        let csv = consumer_csv(&log, &view, &price, None)?;
        ensure_assert!(csv.contains(UNKNOWN_SAVINGS_COVERAGE));
        ensure_assert!(!csv.contains(",4.2,"));
    }
    Ok(())
}

#[test]
fn active_adverse_after_success_revokes_then_recovery_restores() -> Result<(), Box<dyn Error>> {
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        let fixtures = Fixtures::new()?;
        let key = fixtures.resource(KIND)?;
        let index = fixtures.index()?;
        let price = resolved_price(&fixtures, &key, &index, false)?;
        let valid = observation(kind, signal);
        let mut active = shifted(valid, 1)?;
        active.value = Some(1);
        ensure_assert_eq!(
            classify(check, active, pure_price(check)),
            Classification::NotMatched
        );

        let mut log = BalancingLog::new();
        record(&mut log, input(check, valid, 11, &key), &price)?;
        let old_finding = *entry(&log, 0)?;
        let old_view = view_for(&old_finding, &key)?;
        let old = old_view.findings().next().ok_or("missing old finding")?;
        let adverse = record(&mut log, input(check, active, 12, &key), &price)?;
        ensure_assert_eq!(adverse.classification, Classification::NotMatched);
        ensure_assert_eq!(adverse.outcome, Some(RecordOutcome::Removed));
        ensure_assert!(log.is_empty());
        ensure_assert!(matches!(
            recommendation(&log, old, &price, Some("18.25")),
            Err(BalanceError::StaleFinding)
        ));
        let empty = ViewBuilder::new().finish();
        let safe = safe_report(&empty)?;
        ensure_assert_eq!(encode_savings_csv(&empty, &safe, &[])?, SAVINGS_CSV_HEADER);
        let stale_success = record(&mut log, input(check, valid, 27, &key), &price)?;
        ensure_assert_eq!(stale_success.outcome, Some(RecordOutcome::Superseded));
        ensure_assert!(log.is_empty());

        let recovered = record(&mut log, input(check, shifted(valid, 2)?, 13, &key), &price)?;
        ensure_assert_eq!(recovered.classification.priced_micros(), Some(4_200_000));
        ensure_assert_eq!(entry(&log, 0)?.rule_id(), check.rule_id());
        ensure_assert_eq!(
            entry(&log, 0)?.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 4_200_000
            }
        );
        let recovered_view = view_for(entry(&log, 0)?, &key)?;
        ensure_assert!(
            consumer_csv(&log, &recovered_view, &price, Some("18.25"))?
                .contains(",18.25,USD,monthly,known")
        );
        ensure_assert!(matches!(
            recommendation(&log, old, &price, Some("18.25")),
            Err(BalanceError::StaleFinding)
        ));
        ensure_assert!(consumer_csv(&log, &old_view, &price, Some("18.25")).is_err());

        let stale = record(&mut log, input(check, active, 12, &key), &price)?;
        ensure_assert_eq!(stale.outcome, Some(RecordOutcome::Superseded));
        ensure_assert_eq!(
            entry(&log, 0)?.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: 4_200_000
            }
        );

        let mut same_window_log = BalancingLog::new();
        record(&mut same_window_log, input(check, valid, 24, &key), &price)?;
        let mut active_same_window = valid;
        active_same_window.value = Some(1);
        let removed = record(
            &mut same_window_log,
            input(check, active_same_window, 25, &key),
            &price,
        )?;
        ensure_assert_eq!(removed.outcome, Some(RecordOutcome::Removed));
        ensure_assert!(same_window_log.is_empty());
        let recovered_same_window =
            record(&mut same_window_log, input(check, valid, 26, &key), &price)?;
        ensure_assert_eq!(recovered_same_window.outcome, Some(RecordOutcome::Added));
        ensure_assert_eq!(
            recovered_same_window.classification.priced_micros(),
            Some(4_200_000)
        );
        ensure_assert_eq!(
            same_window_log
                .entries()
                .first()
                .ok_or("missing same-window finding")?
                .rule_id(),
            check.rule_id()
        );
    }
    Ok(())
}

#[test]
fn same_window_evidence_removal_revokes_success_without_stale_csv() -> Result<(), Box<dyn Error>> {
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        let fixtures = Fixtures::new()?;
        let key = fixtures.resource(KIND)?;
        let index = fixtures.index()?;
        let price = resolved_price(&fixtures, &key, &index, false)?;
        let valid = observation(kind, signal);
        let mut log = BalancingLog::new();
        record(&mut log, input(check, valid, 21, &key), &price)?;
        let old_finding = *entry(&log, 0)?;
        let old_view = view_for(&old_finding, &key)?;
        let mut missing = valid;
        missing.value = None;
        let adverse = record(&mut log, input(check, missing, 22, &key), &price)?;
        ensure_assert_eq!(
            adverse.classification,
            Classification::Unknown(UnknownReason::MissingValue)
        );
        ensure_assert_eq!(adverse.outcome, Some(RecordOutcome::Replaced));
        ensure_assert_eq!(log.len(), 1);
        ensure_assert_eq!(entry(&log, 0)?.rule_id(), check.rule_id());
        ensure_assert_eq!(
            entry(&log, 0)?.envelope().amount_basis(),
            AmountBasis::Absent
        );
        ensure_assert!(consumer_csv(&log, &old_view, &price, Some("18.25")).is_err());
        let unknown_finding = *entry(&log, 0)?;
        let unknown_view = view_for(&unknown_finding, &key)?;
        let csv = consumer_csv(&log, &unknown_view, &price, None)?;
        ensure_assert!(csv.contains(UNKNOWN_SAVINGS_COVERAGE));
        ensure_assert!(!csv.contains(",4.2,"));

        let mut protected = valid;
        protected.protection = Protection::Protected;
        let revoked = record(&mut log, input(check, protected, 22, &key), &price)?;
        ensure_assert_eq!(
            revoked.classification,
            Classification::Excluded(Exclusion::Protection)
        );
        ensure_assert_eq!(revoked.outcome, Some(RecordOutcome::Removed));
        ensure_assert!(log.is_empty());
        ensure_assert!(consumer_csv(&log, &unknown_view, &price, None).is_err());

        let recovered = record(&mut log, input(check, valid, 23, &key), &price)?;
        ensure_assert_eq!(recovered.outcome, Some(RecordOutcome::Added));
        ensure_assert_eq!(recovered.classification.priced_micros(), Some(4_200_000));
        ensure_assert_eq!(entry(&log, 0)?.rule_id(), check.rule_id());
        let recovered_view = view_for(entry(&log, 0)?, &key)?;
        ensure_assert!(
            consumer_csv(&log, &recovered_view, &price, Some("18.25"))?
                .contains(",18.25,USD,monthly,known")
        );
        ensure_assert!(consumer_csv(&log, &old_view, &price, Some("18.25")).is_err());

        let mut reverse_log = BalancingLog::new();
        let mut counterexample = valid;
        counterexample.value = Some(1);
        let retired = record(
            &mut reverse_log,
            input(check, counterexample, 32, &key),
            &price,
        )?;
        ensure_assert_eq!(retired.classification, Classification::NotMatched);
        ensure_assert!(reverse_log.is_empty());
        let mut next_missing = valid;
        next_missing.value = None;
        let unknown = record(
            &mut reverse_log,
            input(check, next_missing, 32, &key),
            &price,
        )?;
        ensure_assert_eq!(
            unknown.classification,
            Classification::Unknown(UnknownReason::MissingValue)
        );
        ensure_assert_eq!(unknown.outcome, Some(RecordOutcome::Added));
        ensure_assert_eq!(reverse_log.len(), 1);
        let reverse_finding = *entry(&reverse_log, 0)?;
        let reverse_view = view_for(&reverse_finding, &key)?;
        let reverse_csv = consumer_csv(&reverse_log, &reverse_view, &price, None)?;
        ensure_assert!(reverse_csv.contains(UNKNOWN_SAVINGS_COVERAGE));
        ensure_assert!(!reverse_csv.contains(",4.2,"));
        let reverse_recovered = record(
            &mut reverse_log,
            input(check, shifted(valid, 1)?, 33, &key),
            &price,
        )?;
        ensure_assert_eq!(reverse_recovered.outcome, Some(RecordOutcome::Replaced));
        ensure_assert_eq!(
            reverse_recovered.classification.priced_micros(),
            Some(4_200_000)
        );
        let reverse_recovered_view = view_for(entry(&reverse_log, 0)?, &key)?;
        ensure_assert!(
            consumer_csv(&reverse_log, &reverse_recovered_view, &price, Some("18.25"))?
                .contains(",18.25,USD,monthly,known")
        );
        ensure_assert!(consumer_csv(&reverse_log, &reverse_view, &price, None).is_err());
    }
    Ok(())
}

#[test]
fn every_adverse_case_revokes_prior_success_without_savings() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        for case in 0..4u8 {
            let valid = observation(kind, signal);
            let mut log = BalancingLog::new();
            record(&mut log, input(check, valid, 30, &key), &price)?;
            ensure_assert_eq!(
                entry(&log, 0)?.envelope().amount_basis(),
                AmountBasis::Gross {
                    usd_micros: 4_200_000
                }
            );
            let old_finding = *entry(&log, 0)?;
            let old_view = view_for(&old_finding, &key)?;
            let old = old_view.findings().next().ok_or("missing old finding")?;
            let mut adverse_observation = shifted(valid, 1)?;
            let expected = match case {
                0 => {
                    adverse_observation.value = None;
                    Classification::Unknown(UnknownReason::MissingValue)
                }
                1 => {
                    adverse_observation.interval = None;
                    Classification::Unknown(UnknownReason::MissingInterval)
                }
                2 => {
                    adverse_observation.scope = Scope::Unknown;
                    Classification::Unknown(UnknownReason::UnknownScope)
                }
                _ => {
                    adverse_observation.value = Some(1);
                    Classification::NotMatched
                }
            };
            let adverse = record(
                &mut log,
                input(check, adverse_observation, 31 + case, &key),
                &price,
            )?;
            ensure_assert_eq!(adverse.classification, expected);
            ensure_assert_eq!(adverse.classification.priced_micros(), None);
            ensure_assert!(matches!(
                recommendation(&log, old, &price, Some("18.25")),
                Err(BalanceError::StaleFinding)
            ));
            ensure_assert!(consumer_csv(&log, &old_view, &price, Some("18.25")).is_err());
            let csv = if let Some(finding) = log.entries().first() {
                ensure_assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
                let view = view_for(finding, &key)?;
                consumer_csv(&log, &view, &price, None)?
            } else {
                ensure_assert_eq!(adverse.outcome, Some(RecordOutcome::Removed));
                let view = ViewBuilder::new().finish();
                let safe = safe_report(&view)?;
                encode_savings_csv(&view, &safe, &[])?
            };
            ensure_assert!(!csv.contains(",4.2,"));
            if case == 3 {
                ensure_assert_eq!(csv, SAVINGS_CSV_HEADER);
            } else {
                ensure_assert!(csv.contains(UNKNOWN_SAVINGS_COVERAGE));
            }
        }
    }
    Ok(())
}

#[test]
fn threshold_sides_and_interval_boundaries_are_exact() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        let policy = policy(check);
        ensure_assert_eq!(policy.threshold, 0);
        ensure_assert_eq!(policy.id, check);
        let exact = observation(kind, signal);
        let mut above = shifted(exact, 1)?;
        above.value = Some(1);
        ensure_assert_eq!(
            classify(check, exact, pure_price(check)).priced_micros(),
            Some(4_200_000)
        );
        ensure_assert_eq!(
            classify(check, above, pure_price(check)),
            Classification::NotMatched
        );

        let mut log = BalancingLog::new();
        record(&mut log, input(check, exact, 41, &key), &price)?;
        let old = *entry(&log, 0)?;
        let old_view = view_for(&old, &key)?;
        let beyond_threshold = record(&mut log, input(check, above, 42, &key), &price)?;
        ensure_assert_eq!(beyond_threshold.outcome, Some(RecordOutcome::Removed));
        ensure_assert_eq!(beyond_threshold.classification, Classification::NotMatched);
        ensure_assert!(log.is_empty());
        ensure_assert!(matches!(
            recommendation(
                &log,
                old_view.findings().next().ok_or("missing old finding")?,
                &price,
                Some("18.25")
            ),
            Err(BalanceError::StaleFinding)
        ));
        let empty = ViewBuilder::new().finish();
        let safe = safe_report(&empty)?;
        ensure_assert_eq!(encode_savings_csv(&empty, &safe, &[])?, SAVINGS_CSV_HEADER);
    }

    let valid = observation(BalancerKind::Application, Signal::Requests);
    let mut short = valid;
    short.interval = Some(Interval {
        start_ms: START,
        end_ms: END - 1,
    });
    ensure_assert_eq!(
        classify(
            CheckId::ZeroRequests,
            short,
            pure_price(CheckId::ZeroRequests)
        ),
        Classification::Unknown(UnknownReason::InvalidInterval)
    );
    let mut wrong_observation_time = valid;
    wrong_observation_time.observed_at_ms = END + 1;
    ensure_assert_eq!(
        classify(
            CheckId::ZeroRequests,
            wrong_observation_time,
            pure_price(CheckId::ZeroRequests)
        ),
        Classification::Unknown(UnknownReason::InvalidInterval)
    );
    Ok(())
}

#[test]
fn malformed_aws_account_scope_cannot_publish_savings() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let observed = observation(BalancerKind::Application, Signal::Requests);
    let malformed = FindingInput {
        check: CheckId::ZeroRequests,
        resource: &key,
        scope_id: MALFORMED_SCOPE,
        evidence_reference: EvidenceReference::from_bytes([29; 32]),
        observation: observed,
    };
    let mut log = BalancingLog::new();
    let rejected = record(&mut log, malformed, &price)?;
    ensure_assert_eq!(
        rejected.classification,
        Classification::Unknown(UnknownReason::UnknownScope)
    );
    ensure_assert_eq!(rejected.classification.priced_micros(), None);
    let finding = log.entries().first().ok_or("missing unknown finding")?;
    ensure_assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
    let view = view_for(finding, &key)?;
    let report = savings_report_csv(&log, &view, &safe_report(&view)?, &[&price])?;
    ensure_assert!(report.contains(UNKNOWN_SAVINGS_COVERAGE));
    ensure_assert!(!report.contains(",4.2,"));
    Ok(())
}

#[test]
fn mismatched_known_scope_is_unknown_at_public_recording_boundary() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = ResourceKey {
        account: AccountId::parse("999999999999")?,
        ..fixtures.resource(KIND)?
    };
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let observed = observation(BalancerKind::Application, Signal::Requests);
    let matching_scope: &[u8] = b"aws/999999999999";
    let mut log = BalancingLog::new();
    let valid = FindingInput {
        check: CheckId::ZeroRequests,
        resource: &key,
        scope_id: matching_scope,
        evidence_reference: EvidenceReference::from_bytes([174; 32]),
        observation: observed,
    };
    let accepted = record(&mut log, valid, &price)?;
    ensure_assert_eq!(accepted.classification.priced_micros(), Some(4_200_000));
    let adverse = FindingInput {
        check: CheckId::ZeroRequests,
        resource: &key,
        scope_id: SCOPE,
        evidence_reference: EvidenceReference::from_bytes([175; 32]),
        observation: shifted(observed, 1)?,
    };
    let result = record(&mut log, adverse, &price)?;
    ensure_assert_eq!(
        result.classification,
        Classification::Unknown(UnknownReason::UnknownScope)
    );
    ensure_assert_eq!(result.classification.priced_micros(), None);
    ensure_assert_eq!(result.outcome, Some(RecordOutcome::Replaced));
    ensure_assert_eq!(log.len(), 1);
    let finding = log.entries().first().ok_or("missing unknown finding")?;
    ensure_assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
    let view = view_for(finding, &key)?;
    let report = savings_report_csv(&log, &view, &safe_report(&view)?, &[&price])?;
    ensure_assert!(report.contains(UNKNOWN_SAVINGS_COVERAGE));
    ensure_assert!(!report.contains(",4.2,"));
    Ok(())
}

#[test]
fn duplicates_conflicts_and_reordering_never_double_count() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let observed = observation(BalancerKind::Application, Signal::Requests);
    let first = input(CheckId::ZeroRequests, observed, 14, &key);
    let mut log = BalancingLog::new();
    record(&mut log, first, &price)?;
    let duplicate = record(&mut log, first, &price)?;
    ensure_assert_eq!(duplicate.outcome, Some(RecordOutcome::Duplicate));
    ensure_assert_eq!(log.len(), 1);

    let conflicting = input(CheckId::ZeroRequests, observed, 28, &key);
    let conflict = record(&mut log, conflicting, &price);
    ensure_assert!(matches!(
        conflict,
        Err(BalanceError::Fact(FactError::ConflictingObservation { .. }))
    ));
    ensure_assert_eq!(log.len(), 1);
    ensure_assert_eq!(
        entry(&log, 0)?.envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 4_200_000
        }
    );

    let mut reverse_conflict = BalancingLog::new();
    record(&mut reverse_conflict, conflicting, &price)?;
    ensure_assert!(matches!(
        record(&mut reverse_conflict, first, &price),
        Err(BalanceError::Fact(FactError::ConflictingObservation { .. }))
    ));
    ensure_assert_eq!(reverse_conflict.len(), 1);
    ensure_assert_eq!(
        entry(&reverse_conflict, 0)?.envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 4_200_000
        }
    );

    let other_key = ResourceKey {
        id: ResourceId::parse("net-other")?,
        ..key.clone()
    };
    let other_price = resolved_price(&fixtures, &other_key, &index, false)?;
    let other_subject = input(CheckId::ZeroRequests, observed, 15, &other_key);
    let mut forward = BalancingLog::new();
    let mut reverse = BalancingLog::new();
    for (item, item_price) in [
        (first, &price),
        (other_subject, &other_price),
        (first, &price),
        (other_subject, &other_price),
    ] {
        record(&mut forward, item, item_price)?;
    }
    for (item, item_price) in [
        (other_subject, &other_price),
        (first, &price),
        (other_subject, &other_price),
        (first, &price),
    ] {
        record(&mut reverse, item, item_price)?;
    }
    ensure_assert_eq!(forward.len(), 2);
    ensure_assert_eq!(reverse.len(), 2);
    for subject in [SUBJECT, b"net-other".as_slice()] {
        ensure_assert_eq!(
            forward
                .entries()
                .iter()
                .filter(|finding| finding.subject_key() == subject)
                .count(),
            1
        );
        ensure_assert_eq!(
            reverse
                .entries()
                .iter()
                .filter(|finding| finding.subject_key() == subject)
                .count(),
            1
        );
    }
    Ok(())
}

#[test]
fn protection_and_retention_block_cleanup_and_revoke_success() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        let valid = observation(kind, signal);
        let mut protected = valid;
        protected.protection = Protection::Protected;
        let mut retained = valid;
        retained.retention = Retention::Required;
        ensure_assert_eq!(
            classify(check, protected, pure_price(check)),
            Classification::Excluded(Exclusion::Protection)
        );
        ensure_assert_eq!(
            classify(check, retained, pure_price(check)),
            Classification::Excluded(Exclusion::Retention)
        );
        for (adverse_observation, reason, reference) in [
            (protected, Exclusion::Protection, 18),
            (retained, Exclusion::Retention, 19),
        ] {
            let mut log = BalancingLog::new();
            record(&mut log, input(check, valid, 17, &key), &price)?;
            let old = *entry(&log, 0)?;
            let old_view = view_for(&old, &key)?;
            let stale = old_view.findings().next().ok_or("missing old finding")?;
            let adverse = record(
                &mut log,
                input(check, shifted(adverse_observation, 1)?, reference, &key),
                &price,
            )?;
            ensure_assert_eq!(adverse.classification, Classification::Excluded(reason));
            ensure_assert_eq!(adverse.outcome, Some(RecordOutcome::Removed));
            ensure_assert!(log.is_empty());
            ensure_assert!(matches!(
                recommendation(&log, stale, &price, Some("18.25")),
                Err(BalanceError::StaleFinding)
            ));
            let empty = ViewBuilder::new().finish();
            let safe = safe_report(&empty)?;
            ensure_assert_eq!(encode_savings_csv(&empty, &safe, &[])?, SAVINGS_CSV_HEADER);
            ensure_assert!(consumer_csv(&log, &old_view, &price, Some("18.25")).is_err());
        }
    }
    Ok(())
}

#[test]
fn incomplete_conflicting_and_untrusted_signals_are_not_negative_or_zero()
-> Result<(), Box<dyn Error>> {
    for (check, kind, signal) in [
        (
            CheckId::ZeroRequests,
            BalancerKind::Application,
            Signal::Requests,
        ),
        (
            CheckId::ZeroConnections,
            BalancerKind::Network,
            Signal::NewFlows,
        ),
    ] {
        let fixtures = Fixtures::new()?;
        let key = fixtures.resource(KIND)?;
        let index = fixtures.index()?;
        let price = resolved_price(&fixtures, &key, &index, false)?;
        let valid = observation(kind, signal);
        for (mut observed, reason, reference) in [
            (valid, UnknownReason::PartialEvidence, 170),
            (valid, UnknownReason::ConflictingEvidence, 171),
            (valid, UnknownReason::UnverifiedProvenance, 172),
            (valid, UnknownReason::SourceMismatch, 173),
            (valid, UnknownReason::UnitMismatch, 174),
        ] {
            match reason {
                UnknownReason::PartialEvidence => observed.completeness = Completeness::Partial,
                UnknownReason::ConflictingEvidence => observed.conflicts = 1,
                UnknownReason::UnverifiedProvenance => {
                    observed.provenance = match check {
                        CheckId::ZeroRequests => Provenance::VerifiedNewFlows,
                        CheckId::ZeroConnections => Provenance::VerifiedRequests,
                    }
                }
                UnknownReason::SourceMismatch => observed.source = AwsSource::Other,
                UnknownReason::UnitMismatch => observed.unit = Unit::Other,
                _ => return Err("unexpected adverse case".into()),
            }
            let mut log = BalancingLog::new();
            let accepted = record(&mut log, input(check, valid, reference - 10, &key), &price)?;
            ensure_assert_eq!(accepted.classification.priced_micros(), Some(4_200_000));
            let stale_log = log.clone();
            let old_view = view_for(
                stale_log.entries().first().ok_or("missing valid finding")?,
                &key,
            )?;
            let adverse = record(&mut log, input(check, observed, reference, &key), &price)?;
            ensure_assert_eq!(adverse.classification, Classification::Unknown(reason));
            ensure_assert_eq!(adverse.outcome, Some(RecordOutcome::Replaced));
            ensure_assert_eq!(log.len(), 1);
            ensure_assert_eq!(entry(&log, 0)?.rule_id(), check.rule_id());
            ensure_assert_eq!(
                entry(&log, 0)?.envelope().amount_basis(),
                AmountBasis::Absent
            );
            ensure_assert!(consumer_csv(&log, &old_view, &price, Some("18.25")).is_err());
            let unknown_view = view_for(entry(&log, 0)?, &key)?;
            let csv = consumer_csv(&log, &unknown_view, &price, None)?;
            ensure_assert!(csv.contains(UNKNOWN_SAVINGS_COVERAGE));
            ensure_assert!(!csv.contains(",4.2,"));
        }
    }
    Ok(())
}

#[test]
fn consumer_rejects_substituted_or_stale_amounts() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let observed = observation(BalancerKind::Application, Signal::Requests);
    let mut log = BalancingLog::new();
    record(
        &mut log,
        input(CheckId::ZeroRequests, observed, 19, &key),
        &price,
    )?;
    let view = view_for(entry(&log, 0)?, &key)?;
    let finding = view.findings().next().ok_or("missing finding")?;
    ensure_assert!(matches!(
        recommendation(&log, finding, &price, Some("4.21")),
        Err(BalanceError::AmountTextMismatch)
    ));
    ensure_assert!(matches!(
        recommendation(&log, finding, &price, None),
        Err(BalanceError::AmountTextMismatch)
    ));

    let mut adverse_log = BalancingLog::new();
    let mut missing = observed;
    missing.value = None;
    record(
        &mut adverse_log,
        input(CheckId::ZeroRequests, missing, 20, &key),
        &price,
    )?;
    let adverse_view = view_for(entry(&adverse_log, 0)?, &key)?;
    let adverse = adverse_view
        .findings()
        .next()
        .ok_or("missing adverse finding")?;
    ensure_assert!(matches!(
        recommendation(&adverse_log, adverse, &price, Some("18.25")),
        Err(BalanceError::UnexpectedAmountText)
    ));
    Ok(())
}

#[test]
fn same_id_resources_coexist_but_price_substitution_is_rejected() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let other_key = ResourceKey {
        account: AccountId::parse("210987654321")?,
        ..key.clone()
    };
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let other_price = resolved_price(&fixtures, &other_key, &index, false)?;
    let observed = observation(BalancerKind::Application, Signal::Requests);
    let mut log = BalancingLog::new();
    ensure_assert!(matches!(
        record(
            &mut log,
            input(CheckId::ZeroRequests, observed, 40, &other_key),
            &price
        ),
        Err(BalanceError::ResourceMismatch)
    ));
    ensure_assert!(log.is_empty());

    record(
        &mut log,
        input(CheckId::ZeroRequests, observed, 41, &key),
        &price,
    )?;
    let finding = *entry(&log, 0)?;
    let added = record(
        &mut log,
        input(CheckId::ZeroRequests, observed, 41, &other_key),
        &other_price,
    )?;
    ensure_assert_eq!(added.outcome, Some(RecordOutcome::Added));
    ensure_assert_eq!(log.len(), 2);
    let other_finding = *entry(&log, 1)?;
    ensure_assert_eq!(
        other_finding.envelope().amount_basis(),
        finding.envelope().amount_basis()
    );
    let duplicate = record(
        &mut log,
        input(CheckId::ZeroRequests, observed, 41, &other_key),
        &other_price,
    )?;
    ensure_assert_eq!(duplicate.outcome, Some(RecordOutcome::Duplicate));
    ensure_assert_eq!(log.len(), 2);

    ensure_assert!(view_for(&finding, &other_key).is_err());
    ensure_assert!(view_for(&other_finding, &key).is_err());
    let view = view_for(&finding, &key)?;
    let other_view = view_for(&other_finding, &other_key)?;
    let current = view.findings().next().ok_or("missing current finding")?;
    let other_current = other_view
        .findings()
        .next()
        .ok_or("missing other current finding")?;
    ensure_assert!(matches!(
        recommendation(&log, current, &other_price, Some("18.25")),
        Err(BalanceError::ResourceMismatch)
    ));
    ensure_assert!(matches!(
        recommendation(&log, other_current, &price, Some("18.25")),
        Err(BalanceError::ResourceMismatch)
    ));
    ensure_assert!(consumer_csv(&log, &view, &other_price, Some("18.25")).is_err());
    ensure_assert!(consumer_csv(&log, &other_view, &price, Some("18.25")).is_err());
    ensure_assert!(
        consumer_csv(&log, &view, &price, Some("18.25"))?
            .contains("123456789012,18.25,USD,monthly,known")
    );
    ensure_assert!(
        consumer_csv(&log, &other_view, &other_price, Some("18.25"))?
            .contains("210987654321,18.25,USD,monthly,known")
    );
    Ok(())
}

#[test]
fn same_account_region_origins_cannot_cross_real_consumer() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let other_key = ResourceKey {
        region: inventory_core::inventory::Region::parse("us-west-2")?,
        ..key.clone()
    };
    let index = fixtures.index()?;
    let other_index = index_for_region(&other_key.region)?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let other_price = resolved_price(&fixtures, &other_key, &other_index, false)?;
    let observed = observation(BalancerKind::Application, Signal::Requests);
    let mut log = BalancingLog::new();
    record(
        &mut log,
        input(CheckId::ZeroRequests, observed, 42, &key),
        &price,
    )?;
    let added = record(
        &mut log,
        input(CheckId::ZeroRequests, observed, 43, &other_key),
        &other_price,
    )?;
    ensure_assert_eq!(added.outcome, Some(RecordOutcome::Added));
    ensure_assert_eq!(log.len(), 2);

    let finding = log
        .entries()
        .iter()
        .find(|finding| {
            finding
                .selected_provenance()
                .evidence_reference()
                .as_bytes()
                == &[42; 32]
        })
        .copied()
        .ok_or("missing first-origin finding")?;
    let other_finding = log
        .entries()
        .iter()
        .find(|item_finding| {
            item_finding
                .selected_provenance()
                .evidence_reference()
                .as_bytes()
                == &[43; 32]
        })
        .copied()
        .ok_or("missing second-origin finding")?;
    ensure_assert_eq!(finding.subject_key(), other_finding.subject_key());
    ensure_assert_eq!(finding.envelope(), other_finding.envelope());
    ensure_assert_ne!(finding.rule_version(), other_finding.rule_version());

    let view = view_for(&finding, &key)?;
    let other_view = view_for(&other_finding, &other_key)?;
    let crossed_view = view_for(&finding, &other_key)?;
    let reverse_crossed_view = view_for(&other_finding, &key)?;
    let crossed = crossed_view
        .findings()
        .next()
        .ok_or("missing crossed finding")?;
    let reverse_crossed = reverse_crossed_view
        .findings()
        .next()
        .ok_or("missing reverse crossed finding")?;
    ensure_assert!(matches!(
        recommendation(&log, crossed, &other_price, Some("18.25")),
        Err(BalanceError::ResourceMismatch)
    ));
    ensure_assert!(matches!(
        recommendation(&log, reverse_crossed, &price, Some("18.25")),
        Err(BalanceError::ResourceMismatch)
    ));
    ensure_assert!(consumer_csv(&log, &crossed_view, &other_price, Some("18.25")).is_err());
    ensure_assert!(consumer_csv(&log, &reverse_crossed_view, &price, Some("18.25")).is_err());
    ensure_assert_eq!(
        consumer_csv(&log, &view, &price, Some("18.25"))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,18.25,USD,monthly,known\r\n")
    );
    ensure_assert_eq!(
        consumer_csv(&log, &other_view, &other_price, Some("18.25"))?,
        format!("{SAVINGS_CSV_HEADER}123456789012,18.25,USD,monthly,known\r\n")
    );
    ensure_assert_ne!(finding.observation_key(), other_finding.observation_key());
    ensure_assert_ne!(finding.stable_id(), other_finding.stable_id());
    Ok(())
}

#[test]
fn resource_kind_origins_are_distinct_through_public_consumers() -> Result<(), Box<dyn Error>> {
    let fixtures = Fixtures::new()?;
    let key = fixtures.resource(KIND)?;
    let other_key = ResourceKey {
        kind: inventory_core::inventory::Kind::parse("AWS::ElasticLoadBalancing::LoadBalancer")?,
        ..key.clone()
    };
    ensure_assert_ne!(key, other_key);
    let index = fixtures.index()?;
    let price = resolved_price(&fixtures, &key, &index, false)?;
    let components = all_specs();
    let resources = [NetworkingResource {
        component: support::NetworkingComponent::LoadBalancer,
        hours: hours("168")?,
        shared_address: None,
    }];
    let evidence = support::evidence(
        &other_key,
        &resources,
        &components,
        None,
        None,
        fixtures.instant(),
    );
    support::ensure_err(
        BalancingPrice::resolve(&index, &other_key, evidence)
            .err()
            .and_then(|error| match error {
                BalanceError::NetworkingCost(networking_cost_error) => Some(networking_cost_error),
                _ => None,
            }),
        NetworkingCostError::UnsupportedResourceKind,
        "unsupported resource kinds must be rejected",
    )?;
    let observed = observation(BalancerKind::Application, Signal::Requests);
    let mut log = BalancingLog::new();
    record(
        &mut log,
        input(CheckId::ZeroRequests, observed, 42, &key),
        &price,
    )?;
    let finding = log.entries().first().ok_or("missing finding")?;
    let view = view_for(finding, &key)?;
    ensure_assert!(consumer_csv(&log, &view, &price, Some("18.25"))?.contains("18.25,USD"));
    Ok(())
}
