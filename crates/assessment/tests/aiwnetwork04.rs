use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
use inventory_assessment::finance::usage_estimate::{
    BillingUsageIdentity, RateSelection, UsageRateDefinition, UsageRateMapping, estimate_cur2_usage,
};
use inventory_assessment::prices::p01::{Currency, Unit};
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wnetwork04::{
    ACCELERATOR_POLICY, AcceleratorState, AcceleratorTraffic, Assessment, AttachmentState, CheckId,
    CleanupGuidance, CoreDecision, FIREWALL_POLICY, Interval, NetworkEvidence, NoMatchReason,
    NotAssessedReason, ObservationEvidence, ObservationRecordFields, ObservationRejection, Policy,
    PriceEvidence, Protection, ProtectionBlock, RelatedResources, Signal, Subject, TRAFFIC_DAYS,
    TrafficDimension, TrafficMetric, TrafficSeries, assess, evaluate, evaluate_savings_batch,
};
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_core::record::{ContentHash, Exclusions, FieldId, Key, Record, Value};
use inventory_fleet_core::Partition;
use std::error::Error;

const HOUR: i128 = 10_000_000_000;
const WEEK_HOURS: i128 = 168 * HOUR;
const HOUR_U128: u128 = 10_000_000_000;
const START_MS: i64 = 1_767_225_600_000;
const START: &str = "2026-01-01T00:00:00Z";
const FIREWALL_END: &str = "2026-01-02T00:00:00Z";
const ACCELERATOR_END: &str = "2026-01-31T00:00:00Z";

fn required<T>(value: Option<T>, message: &'static str) -> Result<T, Box<dyn Error>> {
    value.ok_or_else(|| std::io::Error::other(message).into())
}

fn at<T>(values: &[T], index: usize) -> Result<&T, Box<dyn Error>> {
    values
        .get(index)
        .ok_or_else(|| std::io::Error::other("missing network assessment").into())
}
fn evaluated<'a>(rows: &[NetworkEvidence<'a>]) -> Result<Vec<Assessment<'a>>, Box<dyn Error>> {
    evaluate(rows).map_err(|error| std::io::Error::other(format!("{error:?}")).into())
}

fn decimal(scaled: i128) -> String {
    let negative = scaled < 0;
    let magnitude = scaled.unsigned_abs();
    format!(
        "{}{}.{:010}",
        if negative { "-" } else { "" },
        magnitude / HOUR_U128,
        magnitude % HOUR_U128
    )
}

fn subject(policy: Policy) -> Subject<'static> {
    Subject {
        account: "123456789012",
        region: "us-east-1",
        resource_id: match policy.id {
            CheckId::FirewallEndpoint => "fw-endpoint-1",
            CheckId::Accelerator => "accelerator-1",
        },
        kind: policy.kind,
        related: match policy.id {
            CheckId::FirewallEndpoint => RelatedResources {
                firewall_id: Some("firewall-1"),
                vpc_endpoint_id: Some("vpce-1"),
                listener_id: None,
                endpoint_group_id: None,
            },
            CheckId::Accelerator => RelatedResources {
                firewall_id: None,
                vpc_endpoint_id: None,
                listener_id: None,
                endpoint_group_id: None,
            },
        },
    }
}

fn interval(policy: Policy) -> Interval {
    Interval {
        start_ms: START_MS,
        end_ms: START_MS + policy.lookback_ms,
    }
}

fn interval_text(policy: Policy) -> (&'static str, &'static str) {
    match policy.id {
        CheckId::FirewallEndpoint => (START, FIREWALL_END),
        CheckId::Accelerator => (START, ACCELERATOR_END),
    }
}

fn service_code(policy: Policy) -> &'static str {
    match policy.id {
        CheckId::FirewallEndpoint => "AmazonNetworkFirewall",
        CheckId::Accelerator => "AWSGlobalAccelerator",
    }
}

fn price(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    rate_scaled: i128,
) -> Result<PriceEvidence<'static>, Box<dyn Error>> {
    price_with_quantity(policy, subject, interval, rate_scaled, HOUR)
}

fn price_with_quantity(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    rate_scaled: i128,
    quantity_scaled: i128,
) -> Result<PriceEvidence<'static>, Box<dyn Error>> {
    let region = Region::parse(subject.region)?;
    let service_code = service_code(policy);
    let rate_text = decimal(rate_scaled);
    let quantity_text = decimal(quantity_scaled);
    let offer = format!(
        "{{\"formatVersion\":\"v1.0\",\"publicationDate\":\"2026-02-01T00:00:00Z\",\"products\":{{\"S\":{{\"sku\":\"S\",\"attributes\":{{\"regionCode\":\"us-east-1\",\"servicecode\":\"{}\"}}}}}},\"terms\":{{\"OnDemand\":{{\"S\":{{\"S.T\":{{\"offerTermCode\":\"T\",\"sku\":\"S\",\"effectiveDate\":\"2025-12-31\",\"termAttributes\":{{}},\"priceDimensions\":{{\"S.T.RATE\":{{\"rateCode\":\"S.T.RATE\",\"description\":\"hourly\",\"unit\":\"Hrs\",\"beginRange\":\"0\",\"endRange\":\"Inf\",\"appliesTo\":[],\"pricePerUnit\":{{\"USD\":\"{}\"}}}}}}}}}}}}}}}}",
        service_code, rate_text
    );
    let index = ingest_offer_file(Partition::Aws, region.clone(), offer.as_bytes())?;
    let (start, end) = interval_text(policy);
    let row = Cur2ExportRow {
        row_number: 1,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some(START),
        payer_account: Some(subject.account),
        usage_account: Some(subject.account),
        region: Some(subject.region),
        service: Some(service_code),
        usage: Some("Hours"),
        usage_start: Some(start),
        usage_end: Some(end),
        usage_amount: Some(quantity_text.as_str()),
        amount: Some("0"),
        currency: Some("USD"),
        resource_id: Some(subject.resource_id),
        bedrock_model: None,
    };
    let line = adapt_cur2_row(&row)?;
    let dimensions = [("regionCode", "us-east-1"), ("servicecode", service_code)];
    let candidates = [RateCandidate {
        sku: "S",
        dimension_code: "S.T.RATE",
    }];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code,
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::parse(start)?,
        tier: 0,
    };
    let mapping = UsageRateMapping::from_billing_catalog(
        BillingUsageIdentity {
            partition: Partition::Aws,
            cur_service: service_code,
            price_service_code: service_code,
        },
        UsageRateDefinition {
            usage: "Hours",
            unit: Unit::Hours,
            candidates: &candidates,
        },
        RateSelection {
            dimensions: &dimensions,
            term_attributes: &[],
            applicable_to: &[],
            term_type: "OnDemand",
            tier: 0,
        },
    );
    let estimate = estimate_cur2_usage(&line, &index, query, mapping)?;
    Ok(PriceEvidence::from_production(
        policy.id, subject, interval, estimate,
    ))
}

fn unused_accelerator_series() -> Vec<TrafficSeries> {
    [
        TrafficMetric::NewFlowCount,
        TrafficMetric::ActiveFlowCount,
        TrafficMetric::ProcessedBytesIn,
        TrafficMetric::ProcessedBytesOut,
    ]
    .into_iter()
    .flat_map(|metric| {
        [
            TrafficDimension::Accelerator,
            TrafficDimension::Listener,
            TrafficDimension::EndpointGroup,
        ]
        .into_iter()
        .map(move |dimension| TrafficSeries {
            metric,
            dimension,
            daily_sums: [Some(0); TRAFFIC_DAYS],
        })
    })
    .collect()
}

fn active_accelerator_series() -> Vec<TrafficSeries> {
    let mut series = unused_accelerator_series();
    if let Some(day) = series
        .last_mut()
        .and_then(|item| item.daily_sums.last_mut())
    {
        *day = Some(1);
    }
    series
}

fn observation(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
) -> Result<ObservationEvidence<'static>, Box<dyn Error>> {
    observation_with_listener_records(
        policy,
        subject,
        interval,
        true,
        &unused_accelerator_series(),
    )
}

fn observation_with_listener_records(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    include_listener_records: bool,
    traffic_series: &[TrafficSeries],
) -> Result<ObservationEvidence<'static>, Box<dyn Error>> {
    let region = Region::parse(subject.region)?;
    let account = AccountId::parse(subject.account)?;
    let context = [7; 32];
    let mut scopes = Vec::new();
    for source in policy.sources() {
        let (source_service, operation) = source
            .split_once(':')
            .ok_or_else(|| std::io::Error::other("policy source has no operation"))?;
        // CloudWatch series are supplied through `traffic_series`, not as inventory scopes.
        if operation == "GetMetricData" {
            continue;
        }
        if (policy.id, operation) == (CheckId::FirewallEndpoint, "DescribeRouteTables") {
            scopes.push(
                ScopeKey::new(
                    account.clone(),
                    region.clone(),
                    ServiceId::parse(source_service)?,
                    OperationId::parse(operation)?,
                    None,
                )?
                .with_context(ContentHash::from_bytes(context)),
            );
            continue;
        }
        if policy.id == CheckId::Accelerator
            && operation == "ListEndpointGroups"
            && subject.related.listener_id.is_none()
        {
            continue;
        }
        let (kind, id) = match (policy.id, operation) {
            (CheckId::FirewallEndpoint, "ListFirewalls") => (
                "AWS::NetworkFirewall::Firewall",
                required(subject.related.firewall_id, "missing firewall parent")?,
            ),
            (CheckId::FirewallEndpoint, "ListVpcEndpointAssociations") => (
                "AWS::NetworkFirewall::VpcEndpointAssociation",
                subject.resource_id,
            ),
            (CheckId::FirewallEndpoint, "DescribeVpcEndpoints") => (
                "AWS::EC2::VPCEndpoint",
                required(
                    subject.related.vpc_endpoint_id,
                    "missing VPC endpoint parent",
                )?,
            ),
            (
                CheckId::Accelerator,
                "ListAccelerators" | "DescribeAccelerator" | "ListListeners",
            ) => ("AWS::GlobalAccelerator::Accelerator", subject.resource_id),
            (CheckId::Accelerator, "ListEndpointGroups") => (
                "AWS::GlobalAccelerator::Listener",
                required(subject.related.listener_id, "missing listener parent")?,
            ),
            _ => return Err(std::io::Error::other("unsupported network operation").into()),
        };
        let parent = ResourceKey {
            account: account.clone(),
            region: region.clone(),
            kind: Kind::parse(kind)?,
            id: ResourceId::parse(id)?,
        };
        scopes.push(
            ScopeKey::new(
                account.clone(),
                region.clone(),
                ServiceId::parse(source_service)?,
                OperationId::parse(operation)?,
                Some(parent),
            )?
            .with_context(ContentHash::from_bytes(context)),
        );
    }
    if policy.id == CheckId::Accelerator
        && let Some(listener_id) = subject.related.listener_id
        && !scopes.iter().any(|scope| {
            scope.operation().as_str() == "ListEndpointGroups"
                && scope
                    .parent()
                    .is_some_and(|parent| parent.id.as_str() == listener_id)
        })
    {
        let parent = ResourceKey {
            account: account.clone(),
            region: region.clone(),
            kind: Kind::parse("AWS::GlobalAccelerator::Listener")?,
            id: ResourceId::parse(listener_id)?,
        };
        scopes.push(
            ScopeKey::new(
                account.clone(),
                region.clone(),
                ServiceId::parse("global-accelerator")?,
                OperationId::parse("ListEndpointGroups")?,
                Some(parent),
            )?
            .with_context(ContentHash::from_bytes(context)),
        );
    }
    let rows: Vec<_> = scopes
        .iter()
        .map(|scope| ScopeOutcomeEvidence::new(scope, ScopeOutcome::Complete, &context))
        .collect();
    let mut records = match policy.id {
        CheckId::Accelerator if !include_listener_records => Vec::new(),
        CheckId::Accelerator => match subject.related.listener_id {
            Some(listener_id) => vec![Observation::new(
                ResourceKey {
                    account: account.clone(),
                    region: region.clone(),
                    kind: Kind::parse("AWS::GlobalAccelerator::Listener")?,
                    id: ResourceId::parse(listener_id)?,
                },
                Record::encode(&Value::Map(
                    [(
                        Key::Field(FieldId::new(103)?),
                        Value::Text(subject.resource_id.to_owned()),
                    )]
                    .into_iter()
                    .collect(),
                ))?,
                &Exclusions::none(),
                None,
            )?],
            None => Vec::new(),
        },
        CheckId::FirewallEndpoint => vec![Observation::new(
            ResourceKey {
                account: account.clone(),
                region: region.clone(),
                kind: Kind::parse("AWS::EC2::VPCEndpoint")?,
                id: ResourceId::parse(subject.related.vpc_endpoint_id.ok_or_else(|| {
                    std::io::Error::other("missing firewall endpoint fixture id")
                })?)?,
            },
            Record::encode(&Value::Map(std::collections::BTreeMap::new()))?,
            &Exclusions::none(),
            None,
        )?],
    };
    if policy.id == CheckId::Accelerator
        && let (Some(listener_id), Some(endpoint_group_id)) = (
            subject.related.listener_id,
            subject.related.endpoint_group_id,
        )
    {
        records.push(Observation::new(
            ResourceKey {
                account: account.clone(),
                region: region.clone(),
                kind: Kind::parse("AWS::GlobalAccelerator::EndpointGroup")?,
                id: ResourceId::parse(endpoint_group_id)?,
            },
            Record::encode(&Value::Map(
                [(
                    Key::Field(FieldId::new(104)?),
                    Value::Text(listener_id.to_owned()),
                )]
                .into_iter()
                .collect(),
            ))?,
            &Exclusions::none(),
            None,
        )?);
    }
    let arn_field = match policy.id {
        CheckId::Accelerator => Some(FieldId::new(103)?),
        CheckId::FirewallEndpoint => None,
    };
    let listener_arn_field = match policy.id {
        CheckId::Accelerator => Some(FieldId::new(104)?),
        CheckId::FirewallEndpoint => None,
    };
    let association_fields = if policy.id == CheckId::FirewallEndpoint {
        Some((FieldId::new(101)?, FieldId::new(102)?))
    } else {
        None
    };
    let accelerator_traffic = (policy.id == CheckId::Accelerator).then_some(AcceleratorTraffic {
        accelerator_id: subject.resource_id,
        interval,
        series: traffic_series,
        standby_or_burst_reserve: Some(false),
    });
    Ok(ObservationEvidence::from_scopes_with_records(
        policy.id,
        subject,
        interval,
        &rows,
        &records,
        ObservationRecordFields {
            association_fields,
            accelerator_arn_field: arn_field,
            listener_arn_field,
            route_table_fields: None,
        },
        accelerator_traffic,
    ))
}

fn evidence(policy: Policy, rate_scaled: i128) -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    evidence_with_quantity(policy, rate_scaled, HOUR)
}

fn evidence_with_quantity(
    policy: Policy,
    rate_scaled: i128,
    quantity_scaled: i128,
) -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    let subject = subject(policy);
    let interval = interval(policy);
    let signal = match policy.id {
        CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Unknown),
        CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Unused),
    };
    Ok(NetworkEvidence {
        check_id: policy.id,
        subject: Some(subject),
        interval: Some(interval),
        signal: Some(signal),
        observation: Some(observation(policy, subject, interval)?),
        price: Some(price_with_quantity(
            policy,
            subject,
            interval,
            rate_scaled,
            quantity_scaled,
        )?),
        protection: Some(Protection::Unprotected),
    })
}

fn with_rate(
    policy: Policy,
    input: NetworkEvidence<'static>,
    rate_scaled: i128,
) -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    let subject = required(input.subject, "missing price subject")?;
    let interval = required(input.interval, "missing price interval")?;
    Ok(NetworkEvidence {
        price: Some(price(policy, subject, interval, rate_scaled)?),
        ..input
    })
}

fn assert_no_savings(result: &inventory_assessment::waste::wnetwork04::Assessment<'_>) {
    assert_eq!(result.savings(), None);
    assert_eq!(result.component(), None);
}

fn finding_rule_id(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::FirewallEndpoint => b"aws.network.unattached-firewall-endpoint",
        CheckId::Accelerator => b"aws.network.unused-global-accelerator",
    }
}

fn report_finding(
    check: CheckId,
    input: &NetworkEvidence<'_>,
    subject: Subject<'_>,
) -> Result<Finding, Box<dyn Error>> {
    let provenance = match input.observation {
        Some(ObservationEvidence::Bound(observation)) => observation.provenance(),
        _ => return Err("network observation did not bind report provenance".into()),
    };
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let amount_micros = u64::try_from(
        input
            .price
            .and_then(|price| match price {
                PriceEvidence::Bound(price) => Some(price.amount() / 10_000),
                _ => None,
            })
            .ok_or("missing bound price")?,
    )?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        u64::try_from(START_MS)?,
        1000,
        AmountBasis::Gross {
            usd_micros: amount_micros,
        },
    )?;
    Ok(Finding::new(
        finding_rule_id(check),
        b"1",
        subject.resource_id.as_bytes(),
        b"aws:network",
        EvidenceReference::from_bytes(provenance),
        u64::try_from(required(input.interval, "missing report interval")?.start_ms)?,
        envelope,
    )?)
}

fn live_network_report<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<(AssessmentView<'a>, ShareSafeReport<'a>), Box<dyn Error>> {
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, b"aws:network"))
        .collect();
    let source: &[u8] = b"aws:network";
    let source_links: Vec<_> = keys.iter().map(|key| (key, source)).collect();
    let bindings: Vec<_> = findings
        .iter()
        .copied()
        .zip(keys)
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "network-assessment",
            status: SectionStatus::Complete,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(findings.len())?,
                observed: u32::try_from(findings.len())?,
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
            observed_at_ms: u64::try_from(START_MS)?,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    Ok((view, safe))
}

#[test]
fn deployed_network_examples_are_isolated_and_repeat_through_the_public_consumer()
-> Result<(), Box<dyn Error>> {
    let firewall = evidence(FIREWALL_POLICY, 100)?;
    let accelerator = evidence(ACCELERATOR_POLICY, 100)?;
    let batch = evaluated(&[firewall, accelerator])?;
    assert_eq!(batch.len(), 2);
    let accelerator_result = at(&batch, 0)?;
    let firewall_result = at(&batch, 1)?;
    assert_eq!(accelerator_result.check_id(), CheckId::Accelerator);
    assert_eq!(firewall_result.check_id(), CheckId::FirewallEndpoint);
    assert_eq!(
        accelerator_result.decision(),
        CoreDecision::Priced { amount: 100 }
    );
    assert_eq!(accelerator_result.savings(), Some(100));
    assert_eq!(
        accelerator_result
            .component()
            .map(|component| component.amount()),
        Some(100)
    );
    assert_eq!(
        firewall_result.decision(),
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
    );
    assert_no_savings(firewall_result);
    assert!(!firewall_result.sources().is_empty());
    assert!(firewall_result.provenance().is_some());
    assert!(!accelerator_result.sources().is_empty());
    assert!(accelerator_result.provenance().is_some());
    assert_ne!(firewall_result.stable_id(), accelerator_result.stable_id());

    for input in [firewall, accelerator] {
        let once = evaluated(&[input])?;
        let repeated = evaluated(&[input, input])?;
        assert_eq!(repeated, once);
    }
    Ok(())
}

#[test]
fn public_accelerator_signal_uses_listener_inventory_records() -> Result<(), Box<dyn Error>> {
    let policy = ACCELERATOR_POLICY;
    let mut empty = evidence(policy, 100)?;
    let empty_result = evaluated(&[empty])?;
    assert_eq!(
        at(&empty_result, 0)?.decision(),
        CoreDecision::Priced { amount: 100 }
    );
    assert_eq!(at(&empty_result, 0)?.savings(), Some(100));

    let mut listener_only_subject = subject(policy);
    listener_only_subject.related.listener_id = Some("listener-1");
    let interval = interval(policy);
    let mut listener_only = empty;
    listener_only.subject = Some(listener_only_subject);
    listener_only.observation = Some(observation_with_listener_records(
        policy,
        listener_only_subject,
        interval,
        true,
        &active_accelerator_series(),
    )?);
    listener_only.price = Some(price(policy, listener_only_subject, interval, 100)?);
    let listener_only_result = evaluated(&[listener_only])?;
    assert_eq!(
        at(&listener_only_result, 0)?.decision(),
        CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
    assert_eq!(at(&listener_only_result, 0)?.savings(), None);

    let mut active_subject = listener_only_subject;
    active_subject.related.endpoint_group_id = Some("endpoint-group-1");
    empty.subject = Some(active_subject);
    empty.observation = Some(observation_with_listener_records(
        policy,
        active_subject,
        interval,
        true,
        &active_accelerator_series(),
    )?);
    empty.price = Some(price(policy, active_subject, interval, 100)?);
    let populated_result = evaluated(&[empty])?;
    assert_eq!(
        at(&populated_result, 0)?.decision(),
        CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
    assert_eq!(at(&populated_result, 0)?.savings(), None);

    let mut dropped_subject = listener_only_subject;
    dropped_subject.related.listener_id = Some("listener-1");
    let dropped_observation = observation_with_listener_records(
        policy,
        dropped_subject,
        interval,
        false,
        &unused_accelerator_series(),
    )?;
    let mut dropped = empty;
    dropped.subject = Some(dropped_subject);
    dropped.observation = Some(dropped_observation);
    dropped.price = Some(price(policy, dropped_subject, interval, 100)?);
    let dropped_result = evaluated(&[dropped])?;
    assert_eq!(
        at(&dropped_result, 0)?.decision(),
        CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    assert_eq!(at(&dropped_result, 0)?.savings(), None);
    assert_eq!(at(&populated_result, 0)?.savings(), None);
    Ok(())
}
#[test]
fn adverse_network_cases_publish_no_savings_and_recovery_restores_the_same_result()
-> Result<(), Box<dyn Error>> {
    for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
        let valid = evidence(policy, 100)?;
        let original = evaluated(&[valid])?;

        let mut missing_subject = valid;
        missing_subject.subject = None;
        let missing = evaluated(&[missing_subject])?;
        let result = at(&missing, 0)?;
        assert_eq!(
            result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingSubject)
        );
        assert_no_savings(result);
        assert_eq!(evaluated(&[valid])?, original);

        let mut missing_interval = valid;
        missing_interval.interval = None;
        missing_interval.observation = Some(ObservationEvidence::Rejected(
            ObservationRejection::InvalidInterval,
        ));
        let missing = evaluated(&[missing_interval])?;
        let result = at(&missing, 0)?;
        assert_eq!(
            result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingInterval)
        );
        assert_no_savings(result);
        assert_eq!(evaluated(&[valid])?, original);

        let mut missing_scope = valid;
        missing_scope.observation = Some(ObservationEvidence::Rejected(
            ObservationRejection::MissingScope,
        ));
        let missing = evaluated(&[missing_scope])?;
        let result = at(&missing, 0)?;
        assert_eq!(
            result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert_no_savings(result);
        assert_eq!(evaluated(&[valid])?, original);

        let mut active = valid;
        active.signal = Some(match policy.id {
            CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Attached),
            CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Active),
        });
        active.observation = Some(ObservationEvidence::MissingProvenance);
        let rejected = evaluated(&[active])?;
        let result = at(&rejected, 0)?;
        assert_eq!(
            result.decision(),
            CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)
        );
        assert_no_savings(result);
        assert_eq!(evaluated(&[valid])?, original);
    }
    Ok(())
}

#[test]
fn network_threshold_duplicates_and_protection_control_cleanup_guidance()
-> Result<(), Box<dyn Error>> {
    let accelerator = evidence(ACCELERATOR_POLICY, 100)?;
    let firewall = evidence(FIREWALL_POLICY, 100)?;
    for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
        let valid = evidence(policy, 100)?;
        for (rate, decision, savings) in [
            (99, CoreDecision::BelowThreshold { amount: 99 }, None),
            (100, CoreDecision::Priced { amount: 100 }, Some(100)),
            (101, CoreDecision::Priced { amount: 101 }, Some(101)),
        ] {
            let input = with_rate(policy, valid, rate)?;
            let result = evaluated(&[input])?;
            let assessment = at(&result, 0)?;
            let expected = if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                decision
            };
            assert_eq!(assessment.decision(), expected);
            assert_eq!(
                assessment.savings(),
                if policy.id == CheckId::Accelerator {
                    savings
                } else {
                    None
                }
            );
            assert_eq!(
                assessment.component().map(|component| component.amount()),
                if policy.id == CheckId::Accelerator {
                    Some(rate)
                } else {
                    None
                }
            );
        }
    }

    let duplicates = evaluated(&[firewall, firewall, accelerator, accelerator])?;
    assert_eq!(duplicates.len(), 2);
    assert_eq!(at(&duplicates, 0)?.check_id(), CheckId::Accelerator);
    assert_eq!(at(&duplicates, 1)?.check_id(), CheckId::FirewallEndpoint);

    for (protection, block) in [
        (Protection::Protected, ProtectionBlock::Protected),
        (Protection::Retained, ProtectionBlock::Retained),
    ] {
        for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
            let mut protected = evidence(policy, 100)?;
            protected.protection = Some(protection);
            let assessment = assess(&protected);
            let expected = if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::Priced { amount: 100 }
            };
            assert_eq!(assessment.decision(), expected);
            assert_eq!(
                assessment.savings(),
                if policy.id == CheckId::Accelerator {
                    Some(100)
                } else {
                    None
                }
            );
            assert_eq!(
                assessment.cleanup_guidance(),
                if policy.id == CheckId::FirewallEndpoint {
                    CleanupGuidance::Withheld
                } else {
                    CleanupGuidance::Blocked(block)
                }
            );
        }
    }
    Ok(())
}

#[test]
fn public_report_projection_prices_accelerator_and_explains_unpriced_firewall()
-> Result<(), Box<dyn Error>> {
    let amount = 10_000_000_000;
    for (policy, quantity) in [
        (FIREWALL_POLICY, HOUR),
        (ACCELERATOR_POLICY, HOUR),
        (ACCELERATOR_POLICY, WEEK_HOURS),
    ] {
        let input = evidence_with_quantity(policy, amount, quantity)?;
        let subject = required(input.subject, "missing report subject")?;
        let finding = report_finding(policy.id, &input, subject)?;
        let account = AccountId::parse(subject.account)?;
        let key = ResourceKey {
            account,
            region: Region::parse(subject.region)?,
            kind: Kind::parse(subject.kind.aws_kind())?,
            id: ResourceId::parse(subject.resource_id)?,
        };
        let findings = [&finding];
        let keys = [key];
        let (view, safe) = live_network_report(&findings, &keys)?;
        let projected = evaluate_savings_batch(&view, &safe, &[input, input]);
        match policy.id {
            CheckId::Accelerator => {
                let csv = projected?;
                assert_eq!(csv.lines().count(), 2);
                let expected_amount = amount * (quantity / HOUR);
                assert!(csv.contains(&format!(
                    "123456789012,{},USD,weekly,known",
                    decimal(expected_amount)
                )));
                assert!(!csv.contains("daily"));
                let assessments = evaluated(&[input])?;
                let component = required(
                    at(&assessments, 0)?.component(),
                    "missing bound accelerator price",
                )?;
                assert_eq!(component.quantity_scaled(), quantity);
                assert_eq!(component.amount(), expected_amount);
            }
            CheckId::FirewallEndpoint => {
                assert_eq!(
                    projected.err(),
                    Some(
                        inventory_assessment::waste::wnetwork04::ReportProjectionError::NotPriced(
                            CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
                        )
                    )
                );
            }
        }
    }
    Ok(())
}

fn assert_priced_at_100(policy: Policy) -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    let valid = evidence(policy, 100)?;
    let assessed = evaluated(&[valid])?;
    let result = at(&assessed, 0)?;
    assert_eq!(result.decision(), CoreDecision::Priced { amount: 100 });
    assert_eq!(result.savings(), Some(100));
    Ok(valid)
}

fn assert_binding_fails_closed(input: NetworkEvidence<'static>) -> Result<(), Box<dyn Error>> {
    let assessed = evaluated(&[input])?;
    let result = at(&assessed, 0)?;
    assert!(!matches!(
        result.decision(),
        CoreDecision::Priced { .. }
            | CoreDecision::BelowThreshold { .. }
            | CoreDecision::CredibleZero
    ));
    assert_no_savings(result);
    Ok(())
}

#[test]
fn network_subject_resource_mismatch_fails_closed() -> Result<(), Box<dyn Error>> {
    for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
        let mut mismatched = assert_priced_at_100(policy)?;
        mismatched.subject = Some(Subject {
            resource_id: "other-resource-1",
            ..subject(policy)
        });
        assert_binding_fails_closed(mismatched)?;
    }
    Ok(())
}

#[test]
fn network_subject_account_mismatch_fails_closed() -> Result<(), Box<dyn Error>> {
    for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
        let mut mismatched = assert_priced_at_100(policy)?;
        mismatched.subject = Some(Subject {
            account: "999999999999",
            ..subject(policy)
        });
        assert_binding_fails_closed(mismatched)?;
    }
    Ok(())
}

#[test]
fn network_interval_mismatch_fails_closed() -> Result<(), Box<dyn Error>> {
    for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
        let mut mismatched = assert_priced_at_100(policy)?;
        mismatched.interval = Some(Interval {
            start_ms: START_MS + 3_600_000,
            ..interval(policy)
        });
        assert_binding_fails_closed(mismatched)?;
    }
    Ok(())
}

#[test]
fn network_price_source_mismatch_fails_closed() -> Result<(), Box<dyn Error>> {
    for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
        let other = match policy.id {
            CheckId::FirewallEndpoint => ACCELERATOR_POLICY,
            CheckId::Accelerator => FIREWALL_POLICY,
        };
        let mut mismatched = assert_priced_at_100(policy)?;
        mismatched.price = Some(price(other, subject(policy), interval(policy), 100)?);
        assert_binding_fails_closed(mismatched)?;
    }
    Ok(())
}
