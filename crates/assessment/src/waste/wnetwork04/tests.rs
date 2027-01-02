use super::decision::{PriceState, finish, savings_amount};
use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
};
use crate::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
use crate::finance::usage_estimate::{
    BillingUsageIdentity, RateSelection, UsageRateDefinition, UsageRateMapping, estimate_cur2_usage,
};
use crate::maps::vpc::RouteTableFields;
use crate::prices::p01::{Currency, Unit};
use crate::prices::p02::{PriceInstant, ingest_offer_file};
use crate::prices::quote::{ItemRateQuery, RateCandidate};
use crate::report::csv::savings::SAVINGS_CSV_HEADER;
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_core::record::{ContentHash, Exclusions, FieldId, Key, Record, Value};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use std::error::Error;

const HOUR: i128 = 10_000_000_000;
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
        .ok_or_else(|| std::io::Error::other("missing test result").into())
}

fn related_or_missing(id: Option<&'static str>) -> &'static str {
    match id {
        Some(present_id) => present_id,
        None => "missing-related",
    }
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

fn fixture_subject(policy: Policy) -> Subject<'static> {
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

fn present_accelerator_subject() -> Subject<'static> {
    let mut subject = fixture_subject(ACCELERATOR_POLICY);
    subject.related.listener_id = Some("listener-1");
    subject.related.endpoint_group_id = Some("endpoint-group-1");
    subject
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

fn service(policy: Policy) -> &'static str {
    match policy.id {
        CheckId::FirewallEndpoint => "AmazonNetworkFirewall",
        CheckId::Accelerator => "AWSGlobalAccelerator",
    }
}

fn unit_text(unit: Unit) -> Option<&'static str> {
    match unit {
        Unit::Hours => Some("Hrs"),
        Unit::Requests => Some("Requests"),
        _ => None,
    }
}

fn price_with_service(
    policy: Policy,
    service_code: &str,
    subject: Subject<'static>,
    interval: Interval,
    rate_scaled: i128,
    quantity_scaled: i128,
    rate_unit: Unit,
    quantity_unit: Unit,
    effective_date: &str,
) -> PriceEvidence<'static> {
    let Some(rate_unit_text) = unit_text(rate_unit) else {
        return PriceEvidence::Rejected(PriceRejection::InvalidUnit);
    };
    let result = (|| -> Result<PriceEvidence<'static>, Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let rate_text = decimal(rate_scaled);
        let quantity_text = decimal(quantity_scaled);
        let offer = format!(
            "{{\"formatVersion\":\"v1.0\",\"publicationDate\":\"2026-02-01T00:00:00Z\",\"products\":{{\"S\":{{\"sku\":\"S\",\"attributes\":{{\"regionCode\":\"us-east-1\",\"servicecode\":\"{}\"}}}}}},\"terms\":{{\"OnDemand\":{{\"S\":{{\"S.T\":{{\"offerTermCode\":\"T\",\"sku\":\"S\",\"effectiveDate\":\"{effective_date}\",\"termAttributes\":{{}},\"priceDimensions\":{{\"S.T.RATE\":{{\"rateCode\":\"S.T.RATE\",\"description\":\"hourly\",\"unit\":\"{}\",\"beginRange\":\"0\",\"endRange\":\"Inf\",\"appliesTo\":[],\"pricePerUnit\":{{\"USD\":\"{rate_text}\"}}}}}}}}}}}}}}}}",
            service_code, rate_unit_text,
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
        let dimensions = vec![("regionCode", "us-east-1"), ("servicecode", service_code)];
        let candidates = vec![RateCandidate {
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
                unit: quantity_unit,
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
    })();
    match result {
        Ok(evidence) => evidence,
        Err(_) if rate_unit != quantity_unit => {
            PriceEvidence::Rejected(PriceRejection::InvalidUnit)
        }
        Err(_) => PriceEvidence::Rejected(PriceRejection::InvalidPrice),
    }
}

fn price_with(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    rate_scaled: i128,
    quantity_scaled: i128,
    rate_unit: Unit,
    quantity_unit: Unit,
    effective_date: &str,
) -> PriceEvidence<'static> {
    price_with_service(
        policy,
        service(policy),
        subject,
        interval,
        rate_scaled,
        quantity_scaled,
        rate_unit,
        quantity_unit,
        effective_date,
    )
}

fn price(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    amount: i128,
) -> PriceEvidence<'static> {
    price_with(
        policy,
        subject,
        interval,
        amount,
        HOUR,
        Unit::Hours,
        Unit::Hours,
        "2025-12-31",
    )
}

#[derive(Clone, Copy)]
struct ScopeOverride {
    operation: &'static str,
    service: Option<&'static str>,
    kind: Option<&'static str>,
    id: Option<&'static str>,
}

fn observation_with(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    outcome: ScopeOutcome,
    provenance_byte: u8,
    reverse: bool,
    forged: bool,
) -> Result<ObservationEvidence<'static>, Box<dyn Error>> {
    observation_with_service_override(
        policy,
        subject,
        interval,
        outcome,
        provenance_byte,
        reverse,
        forged,
        None,
    )
}

fn complete_traffic_series(daily_sum: u64) -> Vec<TrafficSeries> {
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
            daily_sums: [Some(daily_sum); TRAFFIC_DAYS],
        })
    })
    .collect()
}

fn observation_with_service_override(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    outcome: ScopeOutcome,
    provenance_byte: u8,
    reverse: bool,
    forged: bool,
    override_scope: Option<ScopeOverride>,
) -> Result<ObservationEvidence<'static>, Box<dyn Error>> {
    let series = complete_traffic_series(0);
    observation_with_traffic(
        policy,
        subject,
        interval,
        outcome,
        provenance_byte,
        reverse,
        forged,
        override_scope,
        Some(AcceleratorTraffic {
            accelerator_id: subject.resource_id,
            interval,
            series: &series,
            standby_or_burst_reserve: Some(false),
        }),
    )
}

fn observation_with_traffic(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    outcome: ScopeOutcome,
    provenance_byte: u8,
    reverse: bool,
    forged: bool,
    override_scope: Option<ScopeOverride>,
    traffic: Option<AcceleratorTraffic<'_>>,
) -> Result<ObservationEvidence<'static>, Box<dyn Error>> {
    let region = Region::parse(subject.region)
        .map_err(|error| std::io::Error::other(format!("invalid test region: {error}")))?;
    let mut scopes = Vec::new();
    for source in policy.sources() {
        let (source_service, operation) = source
            .split_once(':')
            .ok_or_else(|| std::io::Error::other("policy source missing operation separator"))?;
        if operation == "GetMetricData" {
            continue;
        }
        let mutation = override_scope.filter(|item| item.operation == operation);
        if policy.id == CheckId::Accelerator
            && operation == "ListEndpointGroups"
            && subject.related.listener_id.is_none()
            && mutation.is_none()
        {
            continue;
        }
        let service = match mutation.and_then(|item| item.service) {
            Some(service) => service,
            None => source_service,
        };
        if (policy.id, operation) == (CheckId::FirewallEndpoint, "DescribeRouteTables") {
            scopes.push(
                ScopeKey::new(
                    AccountId::parse(subject.account).map_err(|error| {
                        std::io::Error::other(format!("invalid test account: {error}"))
                    })?,
                    region.clone(),
                    ServiceId::parse(service).map_err(|error| {
                        std::io::Error::other(format!("invalid test service: {error}"))
                    })?,
                    OperationId::parse(operation).map_err(|error| {
                        std::io::Error::other(format!("invalid test operation: {error}"))
                    })?,
                    None,
                )
                .map_err(|error| std::io::Error::other(format!("invalid test scope: {error}")))?
                .with_context(ContentHash::from_bytes([provenance_byte; 32])),
            );
            continue;
        }
        let (default_kind, default_id) = match (policy.id, operation) {
            (CheckId::FirewallEndpoint, "ListFirewalls") => (
                "AWS::NetworkFirewall::Firewall",
                related_or_missing(subject.related.firewall_id),
            ),
            (CheckId::FirewallEndpoint, "ListVpcEndpointAssociations") => (
                "AWS::NetworkFirewall::VpcEndpointAssociation",
                subject.resource_id,
            ),
            (CheckId::FirewallEndpoint, "DescribeVpcEndpoints") => (
                "AWS::EC2::VPCEndpoint",
                related_or_missing(subject.related.vpc_endpoint_id),
            ),
            (CheckId::Accelerator, "ListAccelerators" | "DescribeAccelerator") => {
                ("AWS::GlobalAccelerator::Accelerator", subject.resource_id)
            }
            (CheckId::Accelerator, "ListListeners") => {
                ("AWS::GlobalAccelerator::Accelerator", subject.resource_id)
            }
            (CheckId::Accelerator, "ListEndpointGroups") => (
                "AWS::GlobalAccelerator::Listener",
                related_or_missing(subject.related.listener_id),
            ),
            _ => {
                return Err(Box::new(std::io::Error::other(
                    "unsupported test operation",
                )));
            }
        };
        let kind = match mutation.and_then(|item| item.kind) {
            Some(kind) => kind,
            None => default_kind,
        };
        let id = match mutation.and_then(|item| item.id) {
            Some(id) => id,
            None => default_id,
        };
        let parent = ResourceKey {
            account: AccountId::parse(subject.account)
                .map_err(|error| std::io::Error::other(format!("invalid test account: {error}")))?,
            region: region.clone(),
            kind: Kind::parse(kind)
                .map_err(|error| std::io::Error::other(format!("invalid test kind: {error}")))?,
            id: ResourceId::parse(id).map_err(|error| {
                std::io::Error::other(format!("invalid test resource: {error}"))
            })?,
        };
        scopes.push(
            ScopeKey::new(
                AccountId::parse(subject.account).map_err(|error| {
                    std::io::Error::other(format!("invalid test account: {error}"))
                })?,
                region.clone(),
                ServiceId::parse(service).map_err(|error| {
                    std::io::Error::other(format!("invalid test service: {error}"))
                })?,
                OperationId::parse(operation).map_err(|error| {
                    std::io::Error::other(format!("invalid test operation: {error}"))
                })?,
                Some(parent),
            )
            .map_err(|error| std::io::Error::other(format!("invalid test scope: {error}")))?
            .with_context(ContentHash::from_bytes([provenance_byte; 32])),
        );
    }
    let context = [provenance_byte; 32];
    let forged_source = [provenance_byte.wrapping_add(1); 32];
    let mut rows = Vec::new();
    for scope in &scopes {
        rows.push(ScopeOutcomeEvidence::new(
            scope,
            outcome,
            if forged { &forged_source } else { &context },
        ));
    }
    if reverse {
        rows.reverse();
    }
    let accelerator_arn_field = if policy.id == CheckId::Accelerator {
        Some(FieldId::new(103)?)
    } else {
        None
    };
    let listener_arn_field = if policy.id == CheckId::Accelerator {
        Some(FieldId::new(104)?)
    } else {
        None
    };
    let mut records = if policy.id == CheckId::Accelerator {
        if let Some(listener_id) = subject.related.listener_id {
            vec![Observation::new(
                ResourceKey {
                    account: AccountId::parse(subject.account)?,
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
            )?]
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    if policy.id == CheckId::Accelerator
        && let Some(endpoint_group_id) = subject.related.endpoint_group_id
    {
        let listener_id = required(
            subject.related.listener_id,
            "missing endpoint-group listener",
        )?;
        records.push(Observation::new(
            ResourceKey {
                account: AccountId::parse(subject.account)?,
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
    Ok(ObservationEvidence::from_scopes_with_records(
        policy.id,
        subject,
        interval,
        &rows,
        &records,
        ObservationRecordFields {
            association_fields: None,
            accelerator_arn_field,
            listener_arn_field,
            route_table_fields: None,
        },
        traffic,
    ))
}

fn firewall_observation_with_records(
    outcome: ScopeOutcome,
    records: &[Observation],
    route_table_fields: Option<RouteTableFields>,
) -> Result<ObservationEvidence<'static>, Box<dyn Error>> {
    let subject = fixture_subject(FIREWALL_POLICY);
    let account = AccountId::parse(subject.account)?;
    let region = Region::parse(subject.region)?;
    let context = [7; 32];
    let source_specs = [
        (
            "network-firewall",
            "ListFirewalls",
            "AWS::NetworkFirewall::Firewall",
            required(subject.related.firewall_id, "missing firewall")?,
        ),
        (
            "network-firewall",
            "ListVpcEndpointAssociations",
            "AWS::NetworkFirewall::VpcEndpointAssociation",
            subject.resource_id,
        ),
        (
            "ec2",
            "DescribeVpcEndpoints",
            "AWS::EC2::VPCEndpoint",
            required(subject.related.vpc_endpoint_id, "missing endpoint")?,
        ),
    ];
    let mut scopes = Vec::new();
    for (service, operation, kind, id) in source_specs {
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
                ServiceId::parse(service)?,
                OperationId::parse(operation)?,
                Some(parent),
            )?
            .with_context(ContentHash::from_bytes(context)),
        );
    }
    scopes.push(
        ScopeKey::new(
            account.clone(),
            region.clone(),
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeRouteTables")?,
            None,
        )?
        .with_context(ContentHash::from_bytes(context)),
    );
    let rows: Vec<_> = scopes
        .iter()
        .map(|scope| ScopeOutcomeEvidence::new(scope, outcome, &context))
        .collect();
    Ok(ObservationEvidence::from_scopes_with_records(
        CheckId::FirewallEndpoint,
        subject,
        interval(FIREWALL_POLICY),
        &rows,
        records,
        ObservationRecordFields {
            association_fields: Some((FieldId::new(101)?, FieldId::new(102)?)),
            accelerator_arn_field: None,
            listener_arn_field: None,
            route_table_fields,
        },
        None,
    ))
}

fn admitted_firewall_records(associated: bool) -> Result<Vec<Observation>, Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let endpoint_key = ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse("AWS::EC2::VPCEndpoint")?,
        id: ResourceId::parse("vpce-1")?,
    };
    let endpoint = Observation::new(
        endpoint_key,
        Record::encode(&Value::Map(std::collections::BTreeMap::new()))?,
        &Exclusions::none(),
        None,
    )?;
    let mut records = vec![endpoint];
    if associated {
        let fields = [
            (
                Key::Field(FieldId::new(101)?),
                Value::Text(
                    "arn:aws:network-firewall:us-east-1:123456789012:firewall/firewall-1"
                        .to_owned(),
                ),
            ),
            (
                Key::Field(FieldId::new(102)?),
                Value::Text("vpce-1".to_owned()),
            ),
        ]
        .into_iter()
        .collect();
        records.push(Observation::new(
            ResourceKey {
                account,
                region,
                kind: Kind::parse("AWS::NetworkFirewall::VpcEndpointAssociation")?,
                id: ResourceId::parse("arn:aws:network-firewall:us-east-1:123456789012:vpc-endpoint-association/assoc-1")?,
            },
            Record::encode(&Value::Map(fields))?,
            &Exclusions::none(),
            None,
        )?);
    }
    Ok(records)
}

fn observation(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
) -> Result<ObservationEvidence<'static>, Box<dyn Error>> {
    observation_with_service_override(
        policy,
        subject,
        interval,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        None,
    )
}

fn evidence(policy: Policy) -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    let subject = fixture_subject(policy);
    let interval = interval(policy);
    let signal = match policy.id {
        CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Unknown),
        CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Unused),
    };
    Ok(NetworkEvidence {
        check_id: policy.id,
        subject: Some(subject),
        signal: Some(signal),
        observation: Some(observation(policy, subject, interval)?),
        interval: Some(interval),
        protection: Some(Protection::Unprotected),
        price: Some(price(policy, subject, interval, 100)),
    })
}

fn firewall() -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    evidence(FIREWALL_POLICY)
}

fn firewall_with_records(associated: bool) -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    let mut input = firewall()?;
    let records = admitted_firewall_records(associated)?;
    input.observation = Some(firewall_observation_with_records(
        ScopeOutcome::Complete,
        &records,
        None,
    )?);
    Ok(input)
}

fn deployed_firewall() -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    firewall_with_records(false)
}

fn accelerator() -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    evidence(ACCELERATOR_POLICY)
}

fn rebuild_price(
    evidence: &mut NetworkEvidence<'static>,
    rate_scaled: i128,
    quantity_scaled: i128,
    rate_unit: Unit,
    quantity_unit: Unit,
    effective_date: &str,
) -> Result<(), Box<dyn Error>> {
    let policy = policy(evidence.check_id);
    let Some(subject) = evidence.subject else {
        return Ok(());
    };
    let Some(interval) = evidence.interval else {
        return Ok(());
    };
    evidence.price = Some(price_with(
        policy,
        subject,
        interval,
        rate_scaled,
        quantity_scaled,
        rate_unit,
        quantity_unit,
        effective_date,
    ));
    Ok(())
}

fn set_amount(evidence: &mut NetworkEvidence<'static>, amount: i128) -> Result<(), Box<dyn Error>> {
    rebuild_price(
        evidence,
        amount,
        HOUR,
        Unit::Hours,
        Unit::Hours,
        "2025-12-31",
    )?;
    Ok(())
}

fn current_rate(evidence: &NetworkEvidence<'static>) -> i128 {
    match evidence.price {
        Some(PriceEvidence::Bound(price)) => price.rate_scaled(),
        _ => 100,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mutation {
    Unchanged,
    ZeroRate,
    ZeroQuantity,
    HalfQuantity,
    QuantityTwo,
    Protected,
    Retained,
    ReverseSources,
    DifferentProvenance,
    DifferentInterval,
    DifferentPriceDate,
    DifferentPriceSource,
    DifferentResource,
    DifferentAccount,
    MissingSubject,
    MissingSignal,
    UnknownSignal,
    Active,
    WrongSignal,
    MissingSources,
    InvalidSources,
    MissingProvenance,
    EmptyProvenance,
    MissingInterval,
    InvalidInterval,
    MissingScope,
    PartialScope,
    UnknownScope,
    MissingProtection,
    MissingQuantity,
    WrongQuantityUnit,
    MissingPrice,
    WrongPriceUnit,
    NegativeRate,
}

use Mutation::*;

#[derive(Clone, Copy, Debug)]
enum Expected {
    Priced(i128),
    Below(i128),
    Zero,
    NoMatch(NoMatchReason),
    Unknown(NotAssessedReason),
}

#[derive(Clone, Copy, Debug)]
struct Control {
    amount: i128,
    mutation: Mutation,
    expected: Expected,
}

const fn control(amount: i128, mutation: Mutation, expected: Expected) -> Control {
    Control {
        amount,
        mutation,
        expected,
    }
}

const CONTROLS: [Control; 80] = [
    control(100, Unchanged, Expected::Priced(100)),
    control(99, Unchanged, Expected::Below(99)),
    control(101, Unchanged, Expected::Priced(101)),
    control(100, ZeroRate, Expected::Zero),
    control(100, ZeroQuantity, Expected::Zero),
    control(100, HalfQuantity, Expected::Below(50)),
    control(1, Unchanged, Expected::Below(1)),
    control(100, Protected, Expected::Priced(100)),
    control(100, Retained, Expected::Priced(100)),
    control(
        100,
        DifferentAccount,
        Expected::Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(100, ReverseSources, Expected::Priced(100)),
    control(
        100,
        DifferentProvenance,
        Expected::Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        100,
        DifferentInterval,
        Expected::Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(50, QuantityTwo, Expected::Priced(100)),
    control(49, QuantityTwo, Expected::Below(98)),
    control(51, QuantityTwo, Expected::Priced(102)),
    control(0, QuantityTwo, Expected::Zero),
    control(
        100,
        DifferentPriceDate,
        Expected::Unknown(NotAssessedReason::InvalidPrice),
    ),
    control(
        100,
        DifferentPriceSource,
        Expected::Unknown(NotAssessedReason::InvalidPrice),
    ),
    control(
        100,
        DifferentResource,
        Expected::Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        99,
        MissingSubject,
        Expected::Unknown(NotAssessedReason::MissingSubject),
    ),
    control(
        100,
        MissingSubject,
        Expected::Unknown(NotAssessedReason::MissingSubject),
    ),
    control(
        101,
        MissingSubject,
        Expected::Unknown(NotAssessedReason::MissingSubject),
    ),
    control(
        99,
        MissingSignal,
        Expected::Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(
        100,
        MissingSignal,
        Expected::Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(
        101,
        MissingSignal,
        Expected::Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(
        99,
        UnknownSignal,
        Expected::Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(
        100,
        UnknownSignal,
        Expected::Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(
        101,
        UnknownSignal,
        Expected::Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(
        99,
        Active,
        Expected::NoMatch(NoMatchReason::ActiveCounterexample),
    ),
    control(
        100,
        Active,
        Expected::NoMatch(NoMatchReason::ActiveCounterexample),
    ),
    control(
        101,
        Active,
        Expected::NoMatch(NoMatchReason::ActiveCounterexample),
    ),
    control(99, WrongSignal, Expected::Below(99)),
    control(100, WrongSignal, Expected::Priced(100)),
    control(101, WrongSignal, Expected::Priced(101)),
    control(
        99,
        MissingSources,
        Expected::Unknown(NotAssessedReason::MissingSource),
    ),
    control(
        100,
        MissingSources,
        Expected::Unknown(NotAssessedReason::MissingSource),
    ),
    control(
        101,
        MissingSources,
        Expected::Unknown(NotAssessedReason::MissingSource),
    ),
    control(
        99,
        InvalidSources,
        Expected::Unknown(NotAssessedReason::InvalidSource),
    ),
    control(
        100,
        InvalidSources,
        Expected::Unknown(NotAssessedReason::InvalidSource),
    ),
    control(
        101,
        InvalidSources,
        Expected::Unknown(NotAssessedReason::InvalidSource),
    ),
    control(
        99,
        MissingProvenance,
        Expected::Unknown(NotAssessedReason::MissingProvenance),
    ),
    control(
        100,
        MissingProvenance,
        Expected::Unknown(NotAssessedReason::MissingProvenance),
    ),
    control(
        101,
        MissingProvenance,
        Expected::Unknown(NotAssessedReason::MissingProvenance),
    ),
    control(
        99,
        EmptyProvenance,
        Expected::Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        100,
        EmptyProvenance,
        Expected::Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        101,
        EmptyProvenance,
        Expected::Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        99,
        MissingInterval,
        Expected::Unknown(NotAssessedReason::MissingInterval),
    ),
    control(
        100,
        MissingInterval,
        Expected::Unknown(NotAssessedReason::MissingInterval),
    ),
    control(
        101,
        MissingInterval,
        Expected::Unknown(NotAssessedReason::MissingInterval),
    ),
    control(
        99,
        InvalidInterval,
        Expected::Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(
        100,
        InvalidInterval,
        Expected::Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(
        101,
        InvalidInterval,
        Expected::Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(
        99,
        MissingScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        100,
        MissingScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        101,
        MissingScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        99,
        PartialScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        100,
        PartialScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        101,
        PartialScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        99,
        UnknownScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        100,
        UnknownScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        101,
        UnknownScope,
        Expected::Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        99,
        MissingProtection,
        Expected::Unknown(NotAssessedReason::MissingProtection),
    ),
    control(
        100,
        MissingProtection,
        Expected::Unknown(NotAssessedReason::MissingProtection),
    ),
    control(
        101,
        MissingProtection,
        Expected::Unknown(NotAssessedReason::MissingProtection),
    ),
    control(
        99,
        MissingQuantity,
        Expected::Unknown(NotAssessedReason::MissingQuantity),
    ),
    control(
        100,
        MissingQuantity,
        Expected::Unknown(NotAssessedReason::MissingQuantity),
    ),
    control(
        101,
        MissingQuantity,
        Expected::Unknown(NotAssessedReason::MissingQuantity),
    ),
    control(
        99,
        WrongQuantityUnit,
        Expected::Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        100,
        WrongQuantityUnit,
        Expected::Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        101,
        WrongQuantityUnit,
        Expected::Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        99,
        MissingPrice,
        Expected::Unknown(NotAssessedReason::MissingPrice),
    ),
    control(
        100,
        MissingPrice,
        Expected::Unknown(NotAssessedReason::MissingPrice),
    ),
    control(
        101,
        MissingPrice,
        Expected::Unknown(NotAssessedReason::MissingPrice),
    ),
    control(
        99,
        WrongPriceUnit,
        Expected::Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        100,
        WrongPriceUnit,
        Expected::Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        101,
        WrongPriceUnit,
        Expected::Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        99,
        NegativeRate,
        Expected::Unknown(NotAssessedReason::InvalidPrice),
    ),
    control(
        100,
        NegativeRate,
        Expected::Unknown(NotAssessedReason::InvalidPrice),
    ),
    control(
        101,
        NegativeRate,
        Expected::Unknown(NotAssessedReason::InvalidPrice),
    ),
];

fn unknown_accelerator_traffic(
    policy: Policy,
    evidence: &mut NetworkEvidence<'static>,
) -> Result<(), Box<dyn Error>> {
    let subject = required(evidence.subject, "fixture missing subject")?;
    let window = interval(policy);
    let series = complete_traffic_series(0);
    evidence.observation = Some(observation_with_traffic(
        policy,
        subject,
        window,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        None,
        Some(AcceleratorTraffic {
            accelerator_id: subject.resource_id,
            interval: window,
            series: &series,
            standby_or_burst_reserve: None,
        }),
    )?);
    Ok(())
}

fn apply(
    policy: Policy,
    mutation: Mutation,
    evidence: &mut NetworkEvidence<'static>,
) -> Result<(), Box<dyn Error>> {
    match mutation {
        Unchanged => {}
        ZeroRate => set_amount(evidence, 0)?,
        ZeroQuantity => {
            let rate = current_rate(evidence);
            rebuild_price(evidence, rate, 0, Unit::Hours, Unit::Hours, "2025-12-31")?;
        }
        HalfQuantity => {
            let rate = current_rate(evidence);
            rebuild_price(
                evidence,
                rate,
                HOUR / 2,
                Unit::Hours,
                Unit::Hours,
                "2025-12-31",
            )?;
        }
        QuantityTwo => {
            let rate = current_rate(evidence);
            rebuild_price(
                evidence,
                rate,
                2 * HOUR,
                Unit::Hours,
                Unit::Hours,
                "2025-12-31",
            )?;
        }
        Protected => evidence.protection = Some(Protection::Protected),
        Retained => evidence.protection = Some(Protection::Retained),
        ReverseSources => {
            let subject = required(evidence.subject, "fixture missing subject")?;
            let interval = required(evidence.interval, "fixture missing interval")?;
            evidence.observation = Some(observation_with(
                policy,
                subject,
                interval,
                ScopeOutcome::Complete,
                7,
                true,
                false,
            )?);
        }
        DifferentProvenance => {
            let subject = required(evidence.subject, "fixture missing subject")?;
            let interval = required(evidence.interval, "fixture missing interval")?;
            evidence.observation = Some(observation_with(
                policy,
                subject,
                interval,
                ScopeOutcome::Complete,
                7,
                false,
                true,
            )?);
        }
        EmptyProvenance => {
            evidence.observation = Some(ObservationEvidence::Rejected(
                ObservationRejection::InvalidProvenance,
            ));
        }
        DifferentInterval => {
            evidence.interval = Some(Interval {
                start_ms: START_MS + 1_000,
                end_ms: START_MS + 1_000 + policy.lookback_ms,
            });
        }
        DifferentPriceDate => {
            let rate = current_rate(evidence);
            rebuild_price(evidence, rate, HOUR, Unit::Hours, Unit::Hours, "2026-01-02")?;
        }
        DifferentPriceSource => {
            evidence.price = Some(PriceEvidence::Rejected(PriceRejection::InvalidPrice));
        }
        DifferentResource => {
            if let Some(subject) = &mut evidence.subject {
                subject.resource_id = "network-2";
            }
        }
        DifferentAccount => {
            if let Some(subject) = &mut evidence.subject {
                subject.account = "210987654321";
            }
        }
        MissingSubject => evidence.subject = None,
        MissingSignal => match policy.id {
            CheckId::FirewallEndpoint => evidence.signal = None,
            CheckId::Accelerator => unknown_accelerator_traffic(policy, evidence)?,
        },
        UnknownSignal => match policy.id {
            CheckId::FirewallEndpoint => {
                evidence.signal = Some(Signal::Firewall(AttachmentState::Unknown));
            }
            CheckId::Accelerator => unknown_accelerator_traffic(policy, evidence)?,
        },
        Active => match policy.id {
            CheckId::FirewallEndpoint => {
                let records = admitted_firewall_records(true)?;
                evidence.observation = Some(firewall_observation_with_records(
                    ScopeOutcome::Complete,
                    &records,
                    None,
                )?);
            }
            CheckId::Accelerator => {
                let series = active_traffic_series()?;
                let subject = required(evidence.subject, "fixture missing subject")?;
                let window = interval(policy);
                evidence.observation = Some(observation_with_traffic(
                    policy,
                    subject,
                    window,
                    ScopeOutcome::Complete,
                    7,
                    false,
                    false,
                    None,
                    Some(AcceleratorTraffic {
                        accelerator_id: subject.resource_id,
                        interval: window,
                        series: &series,
                        standby_or_burst_reserve: Some(false),
                    }),
                )?);
            }
        },
        WrongSignal => {
            if policy.id == CheckId::FirewallEndpoint {
                evidence.signal = Some(Signal::Accelerator(AcceleratorState::Unused));
            }
        }
        MissingSources => evidence.observation = None,
        InvalidSources => {
            evidence.observation = Some(ObservationEvidence::Rejected(
                ObservationRejection::InvalidSource,
            ));
        }
        MissingProvenance => evidence.observation = Some(ObservationEvidence::MissingProvenance),
        MissingInterval => evidence.interval = None,
        InvalidInterval => {
            if let Some(interval) = &mut evidence.interval {
                interval.end_ms += 1;
            }
        }
        MissingScope => {
            evidence.observation = Some(ObservationEvidence::Rejected(
                ObservationRejection::MissingScope,
            ));
        }
        PartialScope | UnknownScope => {
            let subject = required(evidence.subject, "fixture missing subject")?;
            let interval = required(evidence.interval, "fixture missing interval")?;
            let outcome = if matches!(mutation, PartialScope) {
                ScopeOutcome::Partial
            } else {
                ScopeOutcome::Failed
            };
            evidence.observation = Some(observation_with(
                policy, subject, interval, outcome, 7, false, false,
            )?);
        }
        MissingProtection => evidence.protection = None,
        MissingQuantity => evidence.price = Some(PriceEvidence::MissingQuantity),
        WrongQuantityUnit => {
            let rate = current_rate(evidence);
            rebuild_price(
                evidence,
                rate,
                HOUR,
                Unit::Hours,
                Unit::Requests,
                "2025-12-31",
            )?;
        }
        MissingPrice => evidence.price = Some(PriceEvidence::MissingPrice),
        WrongPriceUnit => {
            let rate = current_rate(evidence);
            rebuild_price(
                evidence,
                rate,
                HOUR,
                Unit::Requests,
                Unit::Requests,
                "2025-12-31",
            )?;
        }
        NegativeRate => {
            rebuild_price(evidence, -1, HOUR, Unit::Hours, Unit::Hours, "2025-12-31")?;
        }
    }
    Ok(())
}

fn expected_decision(expected: Expected) -> CoreDecision {
    match expected {
        Expected::Priced(amount) => CoreDecision::Priced { amount },
        Expected::Below(amount) => CoreDecision::BelowThreshold { amount },
        Expected::Zero => CoreDecision::CredibleZero,
        Expected::NoMatch(reason) => CoreDecision::NoMatch(reason),
        Expected::Unknown(reason) => CoreDecision::NotAssessed(reason),
    }
}

#[test]
fn independent_control_matrix_160() -> Result<(), Box<dyn Error>> {
    let mut executed = 0;
    for policy in POLICIES {
        for (index, control) in CONTROLS.iter().copied().enumerate() {
            let mut input = evidence(policy)?;
            set_amount(&mut input, control.amount)?;
            apply(policy, control.mutation, &mut input)?;
            let result = assess(&input);
            let expected = if policy.id == CheckId::FirewallEndpoint {
                match control.mutation {
                    MissingSubject => Expected::Unknown(NotAssessedReason::MissingSubject),
                    DifferentProvenance | EmptyProvenance => {
                        Expected::Unknown(NotAssessedReason::InvalidProvenance)
                    }
                    DifferentResource | DifferentAccount => {
                        Expected::Unknown(NotAssessedReason::InvalidProvenance)
                    }
                    MissingSources => Expected::Unknown(NotAssessedReason::MissingSource),
                    InvalidSources => Expected::Unknown(NotAssessedReason::InvalidSource),
                    MissingProvenance => Expected::Unknown(NotAssessedReason::MissingProvenance),
                    Active => Expected::NoMatch(NoMatchReason::ActiveCounterexample),
                    MissingScope => Expected::Unknown(NotAssessedReason::MissingDependencyScope),
                    PartialScope | UnknownScope => {
                        Expected::Unknown(NotAssessedReason::IncompleteDependencyScope)
                    }
                    MissingInterval => Expected::Unknown(NotAssessedReason::MissingInterval),
                    DifferentInterval | InvalidInterval => {
                        Expected::Unknown(NotAssessedReason::InvalidInterval)
                    }
                    _ => Expected::Unknown(NotAssessedReason::UnknownSignal),
                }
            } else {
                control.expected
            };
            assert_eq!(
                result.decision(),
                expected_decision(expected),
                "control {} for {}",
                index,
                policy.id.stable_id()
            );
            assert_eq!(result.check_id(), policy.id);
            match expected {
                Expected::Priced(amount) => {
                    assert_eq!(result.savings(), Some(amount));
                    assert_eq!(
                        result.component().map(|component| component.amount()),
                        Some(amount)
                    );
                }
                Expected::Below(amount) => {
                    assert_eq!(result.savings(), None);
                    assert_eq!(
                        result.component().map(|component| component.amount()),
                        Some(amount)
                    );
                }
                Expected::Zero => {
                    assert_eq!(result.savings(), None);
                    assert_eq!(
                        result.component().map(|component| component.amount()),
                        Some(0)
                    );
                }
                Expected::NoMatch(_) | Expected::Unknown(_) => {
                    assert_eq!(result.savings(), None);
                    assert_eq!(result.component(), None);
                    assert_eq!(result.cleanup_guidance(), CleanupGuidance::Withheld);
                }
            }
            executed += 1;
        }
    }
    assert_eq!(executed, 160);
    Ok(())
}

fn report_finding<'a>(
    check: CheckId,
    input: &NetworkEvidence<'a>,
    subject: Subject<'a>,
) -> Result<Finding, Box<dyn Error>> {
    let provenance = match input.observation {
        Some(ObservationEvidence::Bound(observation)) => observation.provenance(),
        _ => return Err("network observation did not bind report provenance".into()),
    };
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let amount_micros = input
        .price
        .and_then(|price| match price {
            PriceEvidence::Bound(bound_price) => Some(bound_price.amount() / 10_000),
            _ => None,
        })
        .ok_or("missing bound price")?;
    let converted_amount_micros = u64::try_from(amount_micros)?;
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_767_225_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: converted_amount_micros,
        },
    })?;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: check.finding_rule_id(),
        rule_version: b"1",
        subject_key: subject.resource_id.as_bytes(),
        evidence_source: b"aws:network",
        evidence_reference: EvidenceReference::from_bytes(provenance),
        period: u64::try_from(input.interval.ok_or("missing interval")?.start_ms)?,
        envelope,
    })?)
}

fn live_network_report<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<
    (
        crate::evidence::view::AssessmentView<'a>,
        ShareSafeReport<'a>,
    ),
    Box<dyn Error>,
> {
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
            observed_at_ms: 1_767_225_600_000,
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

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(4004),
        ..ProptestConfig::default()
    })]

    #[test]
    fn consumer_scope_hash_binds_evidence_and_ignores_source_order(
        provenance_byte in 0_u8..=254,
        reverse_batch_order in any::<bool>(),
        partial_scope in any::<bool>(),
        changed_account in any::<bool>(),
    ) {
        for policy in [FIREWALL_POLICY, ACCELERATOR_POLICY] {
        let subject = fixture_subject(policy);
        let interval = interval(policy);
        let outcome = if partial_scope { ScopeOutcome::Partial } else { ScopeOutcome::Complete };
        let mut canonical = match evidence(policy) {
            Ok(evidence) => evidence,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        };
        canonical.observation = Some(match observation_with(
            policy, subject, interval, outcome, provenance_byte, false, false,
        ) {
            Ok(observation) => observation,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        });
        let mut reordered = match evidence(policy) {
            Ok(evidence) => evidence,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        };
        reordered.observation = Some(match observation_with(
            policy, subject, interval, outcome, provenance_byte, true, false,
        ) {
            Ok(observation) => observation,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        });
        let mut changed_source = match evidence(policy) {
            Ok(evidence) => evidence,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        };
        changed_source.observation = Some(match observation_with(
            policy, subject, interval, outcome, provenance_byte.wrapping_add(1), false, false,
        ) {
            Ok(observation) => observation,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        });
        let mut changed_outcome = match evidence(policy) {
            Ok(evidence) => evidence,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        };
        changed_outcome.observation = Some(match observation_with(
            policy,
            subject,
            interval,
            if partial_scope { ScopeOutcome::Complete } else { ScopeOutcome::Partial },
            provenance_byte,
            false,
            false,
        ) {
            Ok(observation) => observation,
            Err(error) => return Err(proptest::test_runner::TestCaseError::fail(format!("observation construction failed: {error}"))),
        });

        let expected_decision = match (policy.id, partial_scope) {
            (CheckId::FirewallEndpoint, false) => {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            }
            (CheckId::Accelerator, false) => CoreDecision::Priced { amount: 100 },
            (CheckId::Accelerator, true) => {
                CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope)
            }
            _ => CoreDecision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        };
        let expected_savings = (policy.id == CheckId::Accelerator && !partial_scope).then_some(100);
        let canonical_assessment = assess(&canonical);
        let reordered_assessment = assess(&reordered);
        let changed_assessment = assess(&changed_source);
        let expected_id = match policy.id {
            CheckId::FirewallEndpoint => "aws-inventory-v2-aiwnetwork04/firewall-endpoint",
            CheckId::Accelerator => "aws-inventory-v2-aiwnetwork04/accelerator",
        };
        prop_assert_eq!(canonical_assessment.stable_id(), expected_id);
        prop_assert_eq!(canonical_assessment.decision(), expected_decision);
        prop_assert_eq!(reordered_assessment.decision(), expected_decision);
        prop_assert_eq!(canonical_assessment.savings(), expected_savings);
        prop_assert_eq!(reordered_assessment.savings(), expected_savings);
        prop_assert_eq!(canonical_assessment.provenance(), reordered_assessment.provenance());
        if !partial_scope {
            prop_assert!(canonical_assessment.provenance().is_some());
            prop_assert_ne!(canonical_assessment.provenance(), changed_assessment.provenance());
            prop_assert_ne!(
                canonical_assessment.provenance(),
                assess(&changed_outcome).provenance(),
            );
        }

        let batch = if reverse_batch_order {
            evaluate(&[reordered, canonical])
        } else {
            evaluate(&[canonical, reordered])
        };
        let inner_batch = match batch {
            Ok(resolved_batch) => resolved_batch,
            Err(error) => {
                return Err(proptest::test_runner::TestCaseError::fail(format!("batch evaluation failed: {error:?}")));
            }
        };
        let result = match inner_batch.get(0) {
            Some(result) => result,
            None => return Err(proptest::test_runner::TestCaseError::fail("missing batch result")),
        };
        prop_assert_eq!(inner_batch.len(), 1);
        prop_assert_eq!(result.stable_id(), expected_id);
        prop_assert_eq!(result.decision(), expected_decision);
        prop_assert_eq!(result.savings(), expected_savings);
        prop_assert_eq!(result.provenance(), canonical_assessment.provenance());
        if !partial_scope {
            prop_assert!(
                matches!(
                    evaluate(&[canonical, changed_source]),
                    Err(BatchError::ConflictingEvidence { check_id, .. }) if check_id == policy.id
                ),
                    "conflicting evidence must be rejected for {:?}", policy.id
            );
        }

        let mut detached = canonical;
        let changed_subject = if changed_account {
            Subject { account: "210987654321", ..subject }
        } else {
            match policy.id {
                CheckId::FirewallEndpoint => Subject {
                    related: RelatedResources { firewall_id: Some("firewall-2"), ..subject.related },
                    ..subject
                },
                CheckId::Accelerator => Subject { resource_id: "accelerator-2", ..subject },
            }
        };
        detached.subject = Some(changed_subject);
        let detached_result = assess(&detached);
        let expected_detached = if partial_scope && policy.id == CheckId::Accelerator {
            expected_decision
        } else {
            CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance)
        };
        prop_assert_eq!(detached_result.decision(), expected_detached);
        prop_assert_eq!(detached_result.component(), None);
        prop_assert_eq!(detached_result.savings(), None);
        }
    }
}

#[test]
fn deployed_accelerator_projects_through_share_safe_library_report() -> Result<(), Box<dyn Error>> {
    let mut accelerator = accelerator()?;
    set_amount(&mut accelerator, 10_000_000_000)?;
    let subject = required(accelerator.subject, "fixture missing accelerator subject")?;
    let finding = report_finding(CheckId::Accelerator, &accelerator, subject)?;
    let key = ResourceKey {
        account: AccountId::parse(subject.account)?,
        region: Region::parse(subject.region)?,
        kind: Kind::parse(subject.kind.aws_kind())?,
        id: ResourceId::parse(subject.resource_id)?,
    };
    let findings = [&finding];
    let keys = [key];
    let (view, safe) = live_network_report(&findings, &keys)?;

    let csv = evaluate_savings_batch(&view, &safe, &[accelerator, accelerator])?;
    assert!(csv.starts_with(SAVINGS_CSV_HEADER));
    assert_eq!(csv.lines().count(), 2);
    assert!(csv.contains("123456789012,730.0000000000,USD,monthly,known"));
    assert!(!csv.contains("daily"));

    assert_eq!(
        assess(&firewall()?).decision(),
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
    );
    assert_eq!(assess(&firewall()?).savings(), None);

    let mut missing_scope = accelerator;
    missing_scope.observation = Some(ObservationEvidence::Rejected(
        ObservationRejection::MissingScope,
    ));
    assert!(evaluate_savings_batch(&view, &safe, &[missing_scope]).is_err());
    Ok(())
}

#[test]
fn deployed_examples_are_isolated_through_public_consumer() -> Result<(), Box<dyn Error>> {
    let deployed_batch = evaluate(&[deployed_firewall()?, accelerator()?])
        .map_err(|error| std::io::Error::other(format!("batch evaluation failed: {error:?}")))?;
    let first = at(&deployed_batch, 0)?;
    let second = at(&deployed_batch, 1)?;
    assert_eq!(deployed_batch.len(), 2);
    assert_eq!(first.check_id(), CheckId::Accelerator);
    assert_eq!(second.check_id(), CheckId::FirewallEndpoint);
    assert_eq!(first.savings(), Some(100));
    assert_eq!(second.savings(), Some(100));
    assert_eq!(
        required(first.component(), "missing priced component")?.amount(),
        100
    );
    assert_eq!(
        required(second.component(), "missing priced component")?.amount(),
        100
    );

    for policy in POLICIES {
        let input = if policy.id == CheckId::FirewallEndpoint {
            deployed_firewall()?
        } else {
            evidence(policy)?
        };
        let own = assess(&input);
        let other_id = match policy.id {
            CheckId::FirewallEndpoint => CheckId::Accelerator,
            CheckId::Accelerator => CheckId::FirewallEndpoint,
        };
        let mut other_input = input;
        other_input.check_id = other_id;
        let other = assess(&other_input);
        assert_eq!(own.decision(), CoreDecision::Priced { amount: 100 });
        assert_eq!(own.stable_id(), policy.id.stable_id());
        assert_eq!(own.subject(), input.subject);
        assert_eq!(own.interval(), input.interval);
        let expected_sources: &[&str] = match policy.id {
            CheckId::FirewallEndpoint => policy.sources(),
            CheckId::Accelerator => &[
                "global-accelerator:ListAccelerators",
                "global-accelerator:DescribeAccelerator",
                "global-accelerator:ListListeners",
                "cloudwatch:GetMetricData",
            ],
        };
        assert_eq!(own.sources(), expected_sources);
        assert!(own.provenance().is_some());
        assert_eq!(
            other.decision(),
            CoreDecision::NoMatch(NoMatchReason::IneligibleKind)
        );
        assert_eq!(other.component(), None);

        let consumed = evaluate(&[input]).map_err(|error| {
            std::io::Error::other(format!("batch evaluation failed: {error:?}"))
        })?;
        let result = at(&consumed, 0)?;
        assert_eq!(consumed.len(), 1);
        assert_eq!(result, &own);
        let component = required(result.component(), "missing priced component")?;
        assert_eq!(component.amount(), 100);
        assert_eq!(component.quantity_scaled(), HOUR);
        assert_eq!(component.rate_scaled(), 100);
        assert_eq!(component.source_row(), 1);
        assert_ne!(component.source_sha256(), &[0; 32]);
        assert!(component.effective_start_ms() <= START_MS);
    }
    Ok(())
}

#[test]
fn unpriced_deployed_examples_have_explicit_reason_and_only_own_id() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        let mut input = if policy.id == CheckId::FirewallEndpoint {
            deployed_firewall()?
        } else {
            evidence(policy)?
        };
        input.price = None;
        let consumed = evaluate(&[input]).map_err(|error| {
            std::io::Error::other(format!("batch evaluation failed: {error:?}"))
        })?;
        let result = at(&consumed, 0)?;
        assert_eq!(consumed.len(), 1);
        assert_eq!(result.check_id(), policy.id);
        assert_eq!(
            result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingPrice)
        );
        assert_eq!(result.component(), None);
        assert_eq!(result.savings(), None);
    }
    Ok(())
}

#[test]
fn threshold_and_zero_boundaries_survive_the_consuming_boundary() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        for amount in [0, 99, 100, 101] {
            let mut input = if policy.id == CheckId::FirewallEndpoint {
                deployed_firewall()?
            } else {
                evidence(policy)?
            };
            set_amount(&mut input, amount)?;
            let consumed = evaluate(&[input]).map_err(|error| {
                std::io::Error::other(format!("batch evaluation failed: {error:?}"))
            })?;
            let result = at(&consumed, 0)?;
            assert_eq!(consumed.len(), 1);
            let expected = match amount {
                0 => CoreDecision::CredibleZero,
                99 => CoreDecision::BelowThreshold { amount },
                _ => CoreDecision::Priced { amount },
            };
            assert_eq!(result.decision(), expected);
            assert_eq!(
                result.component().map(|component| component.amount()),
                Some(amount)
            );
            assert_eq!(
                result.savings(),
                if amount >= 100 { Some(amount) } else { None }
            );
        }
    }
    Ok(())
}

#[test]
fn exact_duplicates_and_source_reordering_publish_once_without_double_counting()
-> Result<(), Box<dyn Error>> {
    let first = firewall()?;
    let mut reordered = firewall()?;
    apply(FIREWALL_POLICY, ReverseSources, &mut reordered)?;
    let second = accelerator()?;
    let consumed = evaluate(&[first, reordered, second, second])
        .map_err(|error| std::io::Error::other(format!("batch evaluation failed: {error:?}")))?;
    let first_result = at(&consumed, 0)?;
    let second_result = at(&consumed, 1)?;
    assert_eq!(consumed.len(), 2);
    assert_eq!(first_result.check_id(), CheckId::Accelerator);
    assert_eq!(second_result.check_id(), CheckId::FirewallEndpoint);
    let total: i128 = consumed.iter().filter_map(Assessment::savings).sum();
    assert_eq!(total, 100);
    Ok(())
}

#[test]
fn same_subject_keeps_explicit_ids_independent() -> Result<(), Box<dyn Error>> {
    let own = firewall()?;
    let mut other_id = own;
    other_id.check_id = CheckId::Accelerator;
    let consumed = evaluate(&[own, other_id])
        .map_err(|error| std::io::Error::other(format!("batch evaluation failed: {error:?}")))?;
    assert_eq!(consumed.len(), 2);
    let firewall_result = consumed
        .iter()
        .find(|result| result.check_id() == CheckId::FirewallEndpoint)
        .ok_or_else(|| std::io::Error::other("missing firewall result"))?;
    let accelerator_result = consumed
        .iter()
        .find(|result| result.check_id() == CheckId::Accelerator)
        .ok_or_else(|| std::io::Error::other("missing accelerator result"))?;
    assert_eq!(
        firewall_result.decision(),
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
    );
    assert_eq!(firewall_result.savings(), None);
    assert_eq!(
        accelerator_result.decision(),
        CoreDecision::NoMatch(NoMatchReason::IneligibleKind)
    );
    assert_eq!(accelerator_result.savings(), None);
    Ok(())
}

#[test]
fn conflicts_reject_the_whole_batch_and_reordering_is_deterministic() -> Result<(), Box<dyn Error>>
{
    let first = firewall()?;
    let mut conflict = firewall()?;
    set_amount(&mut conflict, 101)?;
    assert!(matches!(
        evaluate(&[first, conflict]),
        Err(BatchError::ConflictingEvidence {
            check_id: CheckId::FirewallEndpoint,
            ..
        })
    ));

    let mut related_conflict = firewall()?;
    required(related_conflict.subject.as_mut(), "fixture missing subject")?
        .related
        .firewall_id = Some("firewall-2");
    assert!(matches!(
        evaluate(&[first, related_conflict]),
        Err(BatchError::ConflictingEvidence {
            check_id: CheckId::FirewallEndpoint,
            ..
        })
    ));
    assert!(matches!(
        evaluate(&[related_conflict, first]),
        Err(BatchError::ConflictingEvidence {
            check_id: CheckId::FirewallEndpoint,
            ..
        })
    ));

    let mut other = firewall()?;
    if let Some(subject) = &mut other.subject {
        subject.resource_id = "fw-endpoint-2";
    }
    let forward = evaluate(&[first, other])
        .map_err(|error| std::io::Error::other(format!("batch evaluation failed: {error:?}")))?;
    let reverse = evaluate(&[other, first])
        .map_err(|error| std::io::Error::other(format!("batch evaluation failed: {error:?}")))?;
    assert_eq!(forward, reverse);

    let mut repeated_source = firewall()?;
    repeated_source.observation = Some(ObservationEvidence::Rejected(
        ObservationRejection::InvalidSource,
    ));
    let mut distinct_source = firewall()?;
    distinct_source.observation = Some(ObservationEvidence::Rejected(
        ObservationRejection::InvalidProvenance,
    ));
    assert_ne!(repeated_source, distinct_source);
    assert!(matches!(
        evaluate(&[repeated_source, distinct_source]),
        Err(BatchError::ConflictingEvidence { .. })
    ));
    Ok(())
}

#[test]
fn missing_sources_are_not_echoed_as_observed_evidence() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        let mut input = evidence(policy)?;
        input.observation = None;
        let result = assess(&input);
        assert_eq!(
            result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingSource)
        );
        assert!(result.sources().is_empty());
        assert_eq!(result.provenance(), None);
        assert_eq!(result.component(), None);
        assert_eq!(result.savings(), None);
    }
    Ok(())
}

#[test]
fn empty_subject_fields_are_missing_not_deployed_identities() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        for field in 0..3 {
            let mut input = evidence(policy)?;
            if let Some(subject) = &mut input.subject {
                match field {
                    0 => subject.account = "",
                    1 => subject.region = "",
                    _ => subject.resource_id = "",
                }
            }
            let result = assess(&input);
            assert_eq!(
                result.decision(),
                CoreDecision::NotAssessed(NotAssessedReason::MissingSubject)
            );
            assert_eq!(result.component(), None);
            assert_eq!(result.savings(), None);
        }
    }
    Ok(())
}

#[test]
fn adverse_input_immediately_clears_success_and_recovery_is_fresh() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        let valid = if policy.id == CheckId::FirewallEndpoint {
            deployed_firewall()?
        } else {
            evidence(policy)?
        };
        let published = evaluate(&[valid]).map_err(|error| {
            std::io::Error::other(format!("batch evaluation failed: {error:?}"))
        })?;
        let published_result = at(&published, 0)?;
        assert_eq!(published.len(), 1);
        assert_eq!(published_result.savings(), Some(100));
        let restore = || -> Result<(), Box<dyn Error>> {
            let recovered = evaluate(&[valid]).map_err(|error| {
                std::io::Error::other(format!("batch evaluation failed: {error:?}"))
            })?;
            assert_eq!(recovered, published);
            Ok(())
        };

        let mut missing_subject = valid;
        missing_subject.subject = None;
        let unknown = evaluate(&[missing_subject]).map_err(|error| {
            std::io::Error::other(format!("batch evaluation failed: {error:?}"))
        })?;
        let unknown_result = at(&unknown, 0)?;
        assert_eq!(
            unknown_result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingSubject)
        );
        assert_eq!(unknown_result.component(), None);
        assert_eq!(unknown_result.savings(), None);
        restore()?;

        let mut removed = valid;
        removed.interval = None;
        let adverse = evaluate(&[removed]).map_err(|error| {
            std::io::Error::other(format!("batch evaluation failed: {error:?}"))
        })?;
        let adverse_result = at(&adverse, 0)?;
        assert_eq!(
            adverse_result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingInterval)
        );
        assert_eq!(adverse_result.component(), None);
        assert_eq!(adverse_result.savings(), None);
        restore()?;

        let mut missing_scope = valid;
        missing_scope.observation = Some(ObservationEvidence::Rejected(
            ObservationRejection::MissingScope,
        ));
        let unknown_scope = evaluate(&[missing_scope]).map_err(|error| {
            std::io::Error::other(format!("batch evaluation failed: {error:?}"))
        })?;
        let unknown_scope_result = at(&unknown_scope, 0)?;
        assert_eq!(
            unknown_scope_result.decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert_eq!(unknown_scope_result.component(), None);
        assert_eq!(unknown_scope_result.savings(), None);
        restore()?;

        let mut active = valid;
        apply(policy, Active, &mut active)?;
        let counterexample = evaluate(&[active]).map_err(|error| {
            std::io::Error::other(format!("batch evaluation failed: {error:?}"))
        })?;
        let counterexample_result = at(&counterexample, 0)?;
        assert_eq!(
            counterexample_result.decision(),
            CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)
        );
        assert_eq!(counterexample_result.component(), None);
        assert_eq!(counterexample_result.savings(), None);
        restore()?;
    }
    Ok(())
}

#[test]
fn protection_and_retention_block_only_cleanup_guidance() -> Result<(), Box<dyn Error>> {
    for (protection, block) in [
        (Protection::Protected, ProtectionBlock::Protected),
        (Protection::Retained, ProtectionBlock::Retained),
    ] {
        for policy in POLICIES {
            let mut input = if policy.id == CheckId::FirewallEndpoint {
                deployed_firewall()?
            } else {
                evidence(policy)?
            };
            input.protection = Some(protection);
            let result = assess(&input);
            assert_eq!(result.decision(), CoreDecision::Priced { amount: 100 });
            assert_eq!(result.cleanup_guidance(), CleanupGuidance::Blocked(block));
            assert_eq!(result.savings(), Some(100));
        }
    }
    for policy in POLICIES {
        let mut input = evidence(policy)?;
        input.protection = Some(Protection::Unknown);
        let result = assess(&input);
        assert_eq!(
            result.decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownProtection)
            }
        );
        assert_eq!(result.cleanup_guidance(), CleanupGuidance::Withheld);
        assert_eq!(result.component(), None);
        assert_eq!(result.savings(), None);
    }
    let mut input = firewall()?;
    input.protection = Some(Protection::Unprotected);
    assert_eq!(assess(&input).cleanup_guidance(), CleanupGuidance::Withheld);
    Ok(())
}

#[test]
fn invalid_prices_overflow_and_inexact_amounts_never_publish() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        let mut overflow = evidence(policy)?;
        rebuild_price(
            &mut overflow,
            i128::MAX,
            2 * HOUR,
            Unit::Hours,
            Unit::Hours,
            "2025-12-31",
        )?;
        assert_eq!(
            assess(&overflow).decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
            }
        );

        let mut inexact = evidence(policy)?;
        rebuild_price(&mut inexact, 1, 1, Unit::Hours, Unit::Hours, "2025-12-31")?;
        let result = assess(&inexact);
        assert_eq!(
            result.decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
            }
        );
        assert_eq!(result.component(), None);
        assert_eq!(result.savings(), None);
    }
    Ok(())
}

#[test]
fn forged_detached_and_stale_records_never_publish() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        let valid = evidence(policy)?;
        let subject = required(valid.subject, "fixture missing subject")?;
        let interval = required(valid.interval, "fixture missing interval")?;

        let mut forged = valid;
        forged.observation = Some(observation_with(
            policy,
            subject,
            interval,
            ScopeOutcome::Complete,
            7,
            false,
            true,
        )?);
        assert_eq!(
            assess(&forged).decision(),
            CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance)
        );
        assert_eq!(assess(&forged).savings(), None);

        let mut detached_observation = valid;
        detached_observation.subject = Some(Subject {
            resource_id: "detached",
            ..subject
        });
        assert_eq!(
            assess(&detached_observation).decision(),
            CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance)
        );
        assert_eq!(assess(&detached_observation).savings(), None);

        let detached_subject = Subject {
            resource_id: "detached",
            ..subject
        };
        let mut detached_price = valid;
        detached_price.subject = Some(detached_subject);
        detached_price.observation = Some(observation(policy, detached_subject, interval)?);
        assert_eq!(
            assess(&detached_price).decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
            }
        );
        assert_eq!(assess(&detached_price).savings(), None);

        let mut stale = valid;
        rebuild_price(
            &mut stale,
            100,
            HOUR,
            Unit::Hours,
            Unit::Hours,
            "2026-01-02",
        )?;
        assert_eq!(
            assess(&stale).decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
            }
        );
        assert_eq!(assess(&stale).savings(), None);

        let mut absolute = valid;
        absolute.interval = Some(Interval {
            start_ms: START_MS + 1,
            end_ms: START_MS + 1 + policy.lookback_ms,
        });
        assert_eq!(
            assess(&absolute).decision(),
            CoreDecision::NotAssessed(NotAssessedReason::InvalidInterval)
        );
        assert_eq!(assess(&absolute).savings(), None);

        let mut wrong_service = valid;
        wrong_service.price = Some(price_with_service(
            policy,
            "AmazonEC2",
            subject,
            interval,
            100,
            HOUR,
            Unit::Hours,
            Unit::Hours,
            "2025-12-31",
        ));
        assert_eq!(
            assess(&wrong_service).decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
            }
        );
        assert_eq!(assess(&wrong_service).savings(), None);
    }
    Ok(())
}

#[test]
fn ec2_scope_service_is_validated_per_operation() -> Result<(), Box<dyn Error>> {
    let policy = FIREWALL_POLICY;
    let subject = fixture_subject(policy);
    let interval = interval(policy);
    assert!(matches!(
        observation(policy, subject, interval)?,
        ObservationEvidence::Bound(_)
    ));

    let wrong = observation_with_service_override(
        policy,
        subject,
        interval,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        Some(ScopeOverride {
            operation: "DescribeVpcEndpoints",
            service: Some("network-firewall"),
            kind: None,
            id: None,
        }),
    )?;
    assert_eq!(
        wrong,
        ObservationEvidence::Rejected(ObservationRejection::InvalidSource)
    );
    let mut input = evidence(policy)?;
    input.observation = Some(wrong);
    assert_eq!(
        assess(&input).decision(),
        CoreDecision::NotAssessed(NotAssessedReason::InvalidSource)
    );
    assert_eq!(assess(&input).savings(), None);
    Ok(())
}

#[test]
fn operation_parent_types_and_related_ids_are_enforced() -> Result<(), Box<dyn Error>> {
    let empty_accelerator = fixture_subject(ACCELERATOR_POLICY);
    assert!(matches!(
        observation(
            ACCELERATOR_POLICY,
            empty_accelerator,
            interval(ACCELERATOR_POLICY)
        )?,
        ObservationEvidence::Bound(_)
    ));
    let present_accelerator = present_accelerator_subject();
    assert!(matches!(
        observation(
            ACCELERATOR_POLICY,
            present_accelerator,
            interval(ACCELERATOR_POLICY)
        )?,
        ObservationEvidence::Bound(_)
    ));

    let cases = [
        (
            FIREWALL_POLICY,
            "ListFirewalls",
            "AWS::NetworkFirewall::VpcEndpointAssociation",
            "firewall-1",
        ),
        (
            FIREWALL_POLICY,
            "ListFirewalls",
            "AWS::NetworkFirewall::Firewall",
            "firewall-2",
        ),
        (
            FIREWALL_POLICY,
            "ListVpcEndpointAssociations",
            "AWS::NetworkFirewall::VpcEndpointAssociation",
            "fw-endpoint-2",
        ),
        (
            FIREWALL_POLICY,
            "DescribeVpcEndpoints",
            "AWS::NetworkFirewall::VpcEndpointAssociation",
            "vpce-1",
        ),
        (
            FIREWALL_POLICY,
            "DescribeVpcEndpoints",
            "AWS::EC2::VPCEndpoint",
            "vpce-2",
        ),
        (
            ACCELERATOR_POLICY,
            "ListAccelerators",
            "AWS::GlobalAccelerator::Accelerator",
            "accelerator-2",
        ),
        (
            ACCELERATOR_POLICY,
            "ListListeners",
            "AWS::GlobalAccelerator::Listener",
            "accelerator-1",
        ),
        (
            ACCELERATOR_POLICY,
            "ListListeners",
            "AWS::GlobalAccelerator::Accelerator",
            "accelerator-2",
        ),
        (
            ACCELERATOR_POLICY,
            "ListEndpointGroups",
            "AWS::GlobalAccelerator::Accelerator",
            "listener-1",
        ),
        (
            ACCELERATOR_POLICY,
            "ListEndpointGroups",
            "AWS::GlobalAccelerator::Listener",
            "listener-2",
        ),
    ];
    for (policy, operation, kind, id) in cases {
        let subject = if policy.id == CheckId::Accelerator {
            present_accelerator_subject()
        } else {
            fixture_subject(policy)
        };
        let wrong = observation_with_service_override(
            policy,
            subject,
            interval(policy),
            ScopeOutcome::Complete,
            7,
            false,
            false,
            Some(ScopeOverride {
                operation,
                service: None,
                kind: Some(kind),
                id: Some(id),
            }),
        )?;
        assert_eq!(
            wrong,
            ObservationEvidence::Rejected(ObservationRejection::InvalidSource),
            "{operation}"
        );
    }
    Ok(())
}

#[test]
fn missing_firewall_related_links_are_invalid() -> Result<(), Box<dyn Error>> {
    for operation in ["ListFirewalls", "DescribeVpcEndpoints"] {
        let mut subject = fixture_subject(FIREWALL_POLICY);
        match operation {
            "ListFirewalls" => subject.related.firewall_id = None,
            "DescribeVpcEndpoints" => subject.related.vpc_endpoint_id = None,
            _ => return Err(std::io::Error::other("unexpected fixture operation").into()),
        }
        let wrong = observation(FIREWALL_POLICY, subject, interval(FIREWALL_POLICY))?;
        assert_eq!(
            wrong,
            ObservationEvidence::Rejected(ObservationRejection::InvalidSource),
            "{operation}"
        );
    }
    Ok(())
}

#[test]
fn admitted_firewall_records_determine_attachment_only_in_complete_scope()
-> Result<(), Box<dyn Error>> {
    let detached_records = admitted_firewall_records(false)?;
    let detached =
        firewall_observation_with_records(ScopeOutcome::Complete, &detached_records, None)?;
    let mut input = firewall()?;
    input.observation = Some(detached);
    let result = assess(&input);
    assert_eq!(
        result.signal(),
        Some(Signal::Firewall(AttachmentState::Unattached))
    );
    assert!(result.savings().is_some());

    let attached_records = admitted_firewall_records(true)?;
    let attached =
        firewall_observation_with_records(ScopeOutcome::Complete, &attached_records, None)?;
    input.observation = Some(attached);
    let next_result = assess(&input);
    assert_eq!(
        next_result.signal(),
        Some(Signal::Firewall(AttachmentState::Attached))
    );
    assert!(next_result.savings().is_none());

    let partial =
        firewall_observation_with_records(ScopeOutcome::Partial, &detached_records, None)?;
    input.observation = Some(partial);
    let pending_signal = assess(&input);
    assert_eq!(
        pending_signal.signal(),
        Some(Signal::Firewall(AttachmentState::Unknown))
    );
    assert!(pending_signal.savings().is_none());
    Ok(())
}

fn route_catalog() -> Result<RuntimeCatalog<'static>, Box<dyn Error>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../../../catalog/aws-api.catalog"
    ))?)
}

fn route_table_record(
    catalog: &RuntimeCatalog<'_>,
    routes: Option<&[(&str, &str, &str)]>,
) -> Result<Observation, Box<dyn Error>> {
    let key = |name: &str| -> Result<Key, Box<dyn Error>> {
        Ok(Key::Field(required(
            catalog.catalog().field_id(name)?,
            "missing route field",
        )?))
    };
    let text = |value: &str| Value::Text(value.to_owned());
    let mut fields = std::collections::BTreeMap::from([
        (key("RouteTableId")?, text("rtb-1")),
        (key("VpcId")?, text("vpc-1")),
    ]);
    if let Some(present_routes) = routes {
        let mut rows = Vec::new();
        for (destination, target, state) in present_routes {
            rows.push(Value::Map(std::collections::BTreeMap::from([
                (key("DestinationCidrBlock")?, text(destination)),
                (key("GatewayId")?, text(target)),
                (key("State")?, text(state)),
            ])));
        }
        fields.insert(key("Routes")?, Value::List(rows));
    }
    Ok(Observation::new(
        ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::EC2::RouteTable")?,
            id: ResourceId::parse("rtb-1")?,
        },
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        None,
    )?)
}

#[test]
fn firewall_route_tables_decide_attachment() -> Result<(), Box<dyn Error>> {
    let catalog = route_catalog()?;
    let resolved = RouteTableFields::resolve(catalog.catalog())
        .map_err(|_| std::io::Error::other("route fields did not resolve"))?;
    let active = Some(("10.1.0.0/16", "vpce-1", "active"));
    let default = Some(("0.0.0.0/0", "vpce-1", "active"));
    let blackhole = Some(("10.1.0.0/16", "vpce-1", "blackhole"));
    let elsewhere = Some(("10.1.0.0/16", "vpce-2", "active"));
    let attached = CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample);
    let unattached = CoreDecision::Priced { amount: 100 };
    let cases = [
        (vec![active], Some(resolved), AttachmentState::Attached),
        (
            vec![
                default,
                active.map(|(_, target, state)| ("10.2.0.0/16", target, state)),
            ],
            Some(resolved),
            AttachmentState::Attached,
        ),
        (vec![default], Some(resolved), AttachmentState::Unknown),
        (vec![blackhole], Some(resolved), AttachmentState::Unknown),
        (vec![elsewhere], Some(resolved), AttachmentState::Unattached),
        (vec![], Some(resolved), AttachmentState::Unattached),
        (vec![None], Some(resolved), AttachmentState::Unknown),
        (vec![elsewhere], None, AttachmentState::Unknown),
    ];
    for (index, (routes, fields, expected)) in cases.into_iter().enumerate() {
        let routes_iter: Option<Vec<_>> = routes.into_iter().collect();
        let mut records = admitted_firewall_records(false)?;
        records.push(route_table_record(&catalog, routes_iter.as_deref())?);
        let mut input = firewall()?;
        input.observation = Some(firewall_observation_with_records(
            ScopeOutcome::Complete,
            &records,
            fields,
        )?);
        let result = assess(&input);
        assert_eq!(
            result.signal(),
            Some(Signal::Firewall(expected)),
            "case {index}"
        );
        match expected {
            AttachmentState::Attached => assert_eq!(result.decision(), attached, "case {index}"),
            AttachmentState::Unattached => {
                assert_eq!(result.decision(), unattached, "case {index}");
            }
            AttachmentState::Unknown => assert!(
                matches!(result.decision(), CoreDecision::NotAssessed(_)),
                "case {index}: {:?}",
                result.decision()
            ),
        }
        assert_eq!(
            result.savings().is_some(),
            expected == AttachmentState::Unattached,
            "case {index}"
        );
    }
    Ok(())
}

#[test]
fn complete_firewall_scope_without_bound_response_is_unknown() -> Result<(), Box<dyn Error>> {
    let input = firewall()?;
    let result = assess(&input);
    assert_eq!(
        result.signal(),
        Some(Signal::Firewall(AttachmentState::Unknown))
    );
    assert_eq!(
        result.decision(),
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
    );
    assert_eq!(result.component(), None);
    assert_eq!(result.savings(), None);
    assert_eq!(result.cleanup_guidance(), CleanupGuidance::Withheld);

    let partial = observation_with_service_override(
        FIREWALL_POLICY,
        required(input.subject, "fixture missing subject")?,
        interval(FIREWALL_POLICY),
        ScopeOutcome::Partial,
        7,
        false,
        false,
        None,
    )?;
    let mut incomplete = input;
    incomplete.observation = Some(partial);
    assert_eq!(assess(&incomplete).component(), None);
    assert_eq!(assess(&incomplete).savings(), None);
    Ok(())
}

#[test]
fn complete_empty_accelerator_inventory_is_eligible_without_child_ids() -> Result<(), Box<dyn Error>>
{
    let input = accelerator()?;
    let subject = required(input.subject, "fixture missing subject")?;
    assert_eq!(subject.related.listener_id, None);
    assert_eq!(subject.related.endpoint_group_id, None);
    assert!(matches!(
        input.observation,
        Some(ObservationEvidence::Bound(_))
    ));
    let assessment = assess(&input);
    let actual_sources = assessment
        .sources()
        .get(..3)
        .ok_or_else(|| std::io::Error::other("assessment missing required sources"))?;
    let expected_sources = ACCELERATOR_POLICY
        .sources()
        .get(..3)
        .ok_or_else(|| std::io::Error::other("policy missing required sources"))?;
    assert_eq!(actual_sources, expected_sources);
    assert_eq!(assessment.decision(), CoreDecision::Priced { amount: 100 });
    assert_eq!(assessment.savings(), Some(100));
    Ok(())
}

#[test]
fn endpoint_group_evidence_requires_an_actual_listener() -> Result<(), Box<dyn Error>> {
    let subject = fixture_subject(ACCELERATOR_POLICY);
    let interval = interval(ACCELERATOR_POLICY);
    let injected = observation_with_service_override(
        ACCELERATOR_POLICY,
        subject,
        interval,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        Some(ScopeOverride {
            operation: "ListEndpointGroups",
            service: None,
            kind: Some("AWS::GlobalAccelerator::Listener"),
            id: Some("listener-1"),
        }),
    )?;
    assert_eq!(
        injected,
        ObservationEvidence::Rejected(ObservationRejection::InvalidSource)
    );

    Ok(())
}

#[test]
fn complete_present_accelerator_path_rejects_asserted_unused() -> Result<(), Box<dyn Error>> {
    let mut input = accelerator()?;
    let subject = present_accelerator_subject();
    let interval = interval(ACCELERATOR_POLICY);
    input.subject = Some(subject);
    let series = active_traffic_series()?;
    input.observation = Some(observation_with_traffic(
        ACCELERATOR_POLICY,
        subject,
        interval,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        None,
        Some(AcceleratorTraffic {
            accelerator_id: subject.resource_id,
            interval,
            series: &series,
            standby_or_burst_reserve: Some(false),
        }),
    )?);
    input.price = Some(price(ACCELERATOR_POLICY, subject, interval, 100));
    input.signal = Some(Signal::Accelerator(AcceleratorState::Unused));
    let assessment = assess(&input);
    assert_eq!(assessment.sources(), ACCELERATOR_POLICY.sources());
    assert_eq!(
        assessment.decision(),
        CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
    assert_eq!(assessment.savings(), None);
    Ok(())
}

fn active_traffic_series() -> Result<Vec<TrafficSeries>, Box<dyn Error>> {
    traffic_series_active_at(
        TrafficMetric::ProcessedBytesOut,
        TrafficDimension::EndpointGroup,
        TRAFFIC_DAYS - 1,
    )
}

fn traffic_series_active_at(
    metric: TrafficMetric,
    dimension: TrafficDimension,
    day: usize,
) -> Result<Vec<TrafficSeries>, Box<dyn Error>> {
    let mut series = complete_traffic_series(0);
    let slot = series
        .iter_mut()
        .find(|item| item.metric == metric && item.dimension == dimension)
        .and_then(|item| item.daily_sums.get_mut(day));
    *required(slot, "missing traffic slot")? = Some(1);
    Ok(series)
}

fn accelerator_input_with_traffic(
    series: &[TrafficSeries],
    standby_or_burst_reserve: Option<bool>,
) -> Result<NetworkEvidence<'static>, Box<dyn Error>> {
    let subject = present_accelerator_subject();
    let interval = interval(ACCELERATOR_POLICY);
    let mut input = accelerator()?;
    input.subject = Some(subject);
    input.observation = Some(observation_with_traffic(
        ACCELERATOR_POLICY,
        subject,
        interval,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        None,
        Some(AcceleratorTraffic {
            accelerator_id: subject.resource_id,
            interval,
            series,
            standby_or_burst_reserve,
        }),
    )?);
    input.price = Some(price(ACCELERATOR_POLICY, subject, interval, 100));
    Ok(input)
}

fn bound_provenance(observation: ObservationEvidence<'_>) -> Result<[u8; 32], Box<dyn Error>> {
    match observation {
        ObservationEvidence::Bound(bound) => Ok(bound.provenance()),
        _ => Err(std::io::Error::other("observation is not bound").into()),
    }
}

#[test]
fn accelerator_traffic_decides_only_from_complete_validated_series() -> Result<(), Box<dyn Error>> {
    let zero = complete_traffic_series(0);
    let priced = assess(&accelerator_input_with_traffic(&zero, Some(false))?);
    assert_eq!(priced.decision(), CoreDecision::Priced { amount: 100 });
    assert_eq!(priced.savings(), Some(100));

    for item in &zero {
        for day in 0..TRAFFIC_DAYS {
            let series = traffic_series_active_at(item.metric, item.dimension, day)?;
            let active = assess(&accelerator_input_with_traffic(&series, Some(false))?);
            assert_eq!(
                active.decision(),
                CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample),
                "{:?} {:?} day {day}",
                item.metric,
                item.dimension
            );
            assert_eq!(active.savings(), None);
        }
    }

    let reserved = assess(&accelerator_input_with_traffic(&zero, Some(true))?);
    assert_eq!(
        reserved.decision(),
        CoreDecision::NoMatch(NoMatchReason::IneligibleSignal)
    );
    assert_eq!(reserved.savings(), None);
    Ok(())
}

#[test]
fn accelerator_traffic_missing_or_duplicate_series_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let mut missing_day = complete_traffic_series(0);
    if let Some(day) = missing_day
        .first_mut()
        .and_then(|item| item.daily_sums.last_mut())
    {
        *day = None;
    }
    let missing_series: Vec<TrafficSeries> =
        complete_traffic_series(0).into_iter().skip(1).collect();
    let mut duplicate = complete_traffic_series(0);
    if let (Some(first), Some(last)) = (duplicate.first().copied(), duplicate.last_mut()) {
        *last = first;
    }
    for series in [missing_day, missing_series, duplicate] {
        let input = accelerator_input_with_traffic(&series, Some(false))?;
        assert_eq!(
            input.observation,
            Some(ObservationEvidence::Rejected(
                ObservationRejection::MissingScope
            ))
        );
        assert_eq!(
            assess(&input).decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
    }
    Ok(())
}

#[test]
fn accelerator_traffic_must_name_the_subject_and_window() -> Result<(), Box<dyn Error>> {
    let subject = present_accelerator_subject();
    let interval = interval(ACCELERATOR_POLICY);
    let series = complete_traffic_series(0);
    let wrong_accelerator = observation_with_traffic(
        ACCELERATOR_POLICY,
        subject,
        interval,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        None,
        Some(AcceleratorTraffic {
            accelerator_id: "accelerator-2",
            interval,
            series: &series,
            standby_or_burst_reserve: Some(false),
        }),
    )?;
    assert_eq!(
        wrong_accelerator,
        ObservationEvidence::Rejected(ObservationRejection::InvalidSource)
    );
    let wrong_window = observation_with_traffic(
        ACCELERATOR_POLICY,
        subject,
        interval,
        ScopeOutcome::Complete,
        7,
        false,
        false,
        None,
        Some(AcceleratorTraffic {
            accelerator_id: subject.resource_id,
            interval: Interval {
                start_ms: interval.start_ms,
                end_ms: interval.end_ms + 1,
            },
            series: &series,
            standby_or_burst_reserve: Some(false),
        }),
    )?;
    assert_eq!(
        wrong_window,
        ObservationEvidence::Rejected(ObservationRejection::InvalidSource)
    );
    Ok(())
}

#[test]
fn accelerator_traffic_provenance_binds_every_daily_sum_in_canonical_order()
-> Result<(), Box<dyn Error>> {
    let subject = present_accelerator_subject();
    let interval = interval(ACCELERATOR_POLICY);
    let base = complete_traffic_series(5);
    let mut changed = base.clone();
    if let Some(day) = changed
        .last_mut()
        .and_then(|item| item.daily_sums.last_mut())
    {
        *day = Some(6);
    }
    let mut reversed = base.clone();
    reversed.reverse();
    let provenance = |series: &[TrafficSeries]| -> Result<[u8; 32], Box<dyn Error>> {
        bound_provenance(observation_with_traffic(
            ACCELERATOR_POLICY,
            subject,
            interval,
            ScopeOutcome::Complete,
            7,
            false,
            false,
            None,
            Some(AcceleratorTraffic {
                accelerator_id: subject.resource_id,
                interval,
                series,
                standby_or_burst_reserve: Some(false),
            }),
        )?)
    };
    let base_provenance = provenance(&base)?;
    assert_ne!(base_provenance, provenance(&changed)?);
    assert_eq!(base_provenance, provenance(&reversed)?);
    Ok(())
}

#[test]
fn observation_identity_includes_related_resources() -> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        let mut input = evidence(policy)?;
        let mut changed = required(input.subject, "fixture missing subject")?;
        let expected = match policy.id {
            CheckId::FirewallEndpoint => {
                changed.related.firewall_id = Some("firewall-2");
                NotAssessedReason::InvalidProvenance
            }
            CheckId::Accelerator => {
                changed.related.listener_id = Some("listener-2");
                NotAssessedReason::InvalidSource
            }
        };
        input.subject = Some(changed);
        assert_eq!(
            assess(&input).decision(),
            CoreDecision::NotAssessed(expected)
        );
        assert_eq!(assess(&input).savings(), None);
    }
    Ok(())
}

#[test]
fn batch_publishes_unknown_and_no_match_and_rejects_oversized_inputs() -> Result<(), Box<dyn Error>>
{
    let mut missing = firewall()?;
    missing.subject = None;
    let unknown = evaluate(&[missing])
        .map_err(|error| std::io::Error::other(format!("batch evaluation failed: {error:?}")))?;
    let unknown_result = at(&unknown, 0)?;
    assert_eq!(unknown.len(), 1);
    assert_eq!(
        unknown_result.decision(),
        CoreDecision::NotAssessed(NotAssessedReason::MissingSubject)
    );
    assert_eq!(unknown_result.savings(), None);

    let mut unsupported = firewall()?;
    if let Some(subject) = &mut unsupported.subject {
        subject.kind = NetworkKind::Other;
    }
    let no_match = evaluate(&[unsupported])
        .map_err(|error| std::io::Error::other(format!("batch evaluation failed: {error:?}")))?;
    let no_match_result = at(&no_match, 0)?;
    assert_eq!(
        no_match_result.decision(),
        CoreDecision::NoMatch(NoMatchReason::IneligibleKind)
    );
    assert_eq!(no_match_result.savings(), None);

    let fixture = firewall()?;
    let rows = vec![fixture; MAX_BATCH_EVIDENCE + 1];
    assert_eq!(evaluate(&rows), Err(BatchError::TooManyEvidence));
    Ok(())
}

#[test]
fn policy_table_binds_kind_source_units_lookback_exclusions_and_remediation()
-> Result<(), Box<dyn Error>> {
    assert_ne!(
        FIREWALL_POLICY.id.stable_id(),
        ACCELERATOR_POLICY.id.stable_id()
    );
    for policy in POLICIES {
        assert_eq!(policy_for_kind(policy.kind), Some(policy));
        assert!(!policy.sources().is_empty());
        assert!(!policy.unit().is_empty());
        assert!(!policy.evidenced_signal().is_empty());
        assert!(!policy.dependency_scope().is_empty());
        assert!(!policy.exclusions().is_empty());
        assert!(!policy.remediation().is_empty());
        assert!(policy.threshold_minor > 0);
        assert!(policy.lookback_ms > 0);
    }
    assert_eq!(FIREWALL_POLICY.lookback_ms, 86_400_000);
    assert_eq!(ACCELERATOR_POLICY.lookback_ms, 2_592_000_000);
    Ok(())
}

#[test]
fn core_distinguishes_missing_amount_negative_amount_and_credible_zero()
-> Result<(), Box<dyn Error>> {
    for policy in POLICIES {
        assert_eq!(
            finish(policy, PriceState::Valid, None),
            CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
        );
        assert_eq!(
            finish(policy, PriceState::Valid, Some(-1)),
            CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
        );
        assert_eq!(
            finish(policy, PriceState::Valid, Some(0)),
            CoreDecision::CredibleZero
        );
        assert_eq!(savings_amount(CoreDecision::CredibleZero), None);
        assert_eq!(
            savings_amount(CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)),
            None
        );
    }
    Ok(())
}
