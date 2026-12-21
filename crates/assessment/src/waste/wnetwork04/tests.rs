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
use crate::prices::p01::{Currency, Unit};
use crate::prices::p02::{PriceInstant, ingest_offer_file};
use crate::prices::quote::{ItemRateQuery, RateCandidate};
use crate::report::csv::savings::SAVINGS_CSV_HEADER;
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use inventory_core::record::ContentHash;
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use std::error::Error;

const HOUR: i128 = 10_000_000_000;
const START_MS: i64 = 1_767_225_600_000;
const START: &str = "2026-01-01T00:00:00Z";
const FIREWALL_END: &str = "2026-01-02T00:00:00Z";
const ACCELERATOR_END: &str = "2026-01-08T00:00:00Z";

fn decimal(scaled: i128) -> String {
    let negative = scaled < 0;
    let magnitude = scaled.unsigned_abs();
    format!(
        "{}{}.{:010}",
        if negative { "-" } else { "" },
        magnitude / HOUR as u128,
        magnitude % HOUR as u128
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

fn present_accelerator_subject() -> Subject<'static> {
    let mut subject = subject(ACCELERATOR_POLICY);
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

fn unit_text(unit: Unit) -> &'static str {
    match unit {
        Unit::Hours => "Hrs",
        Unit::Requests => "Requests",
        _ => panic!("unsupported test unit"),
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
    let result = (|| -> Result<PriceEvidence<'static>, Box<dyn Error>> {
        let region = Region::parse("us-east-1")?;
        let rate_text = decimal(rate_scaled);
        let quantity_text = decimal(quantity_scaled);
        let offer = format!(
            "{{\"formatVersion\":\"v1.0\",\"publicationDate\":\"2026-02-01T00:00:00Z\",\"products\":{{\"S\":{{\"sku\":\"S\",\"attributes\":{{\"regionCode\":\"us-east-1\",\"servicecode\":\"{}\"}}}}}},\"terms\":{{\"OnDemand\":{{\"S\":{{\"S.T\":{{\"offerTermCode\":\"T\",\"sku\":\"S\",\"effectiveDate\":\"{effective_date}\",\"termAttributes\":{{}},\"priceDimensions\":{{\"S.T.RATE\":{{\"rateCode\":\"S.T.RATE\",\"description\":\"hourly\",\"unit\":\"{}\",\"beginRange\":\"0\",\"endRange\":\"Inf\",\"appliesTo\":[],\"pricePerUnit\":{{\"USD\":\"{rate_text}\"}}}}}}}}}}}}}}}}",
            service_code,
            unit_text(rate_unit),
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
) -> ObservationEvidence<'static> {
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

fn observation_with_service_override(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
    outcome: ScopeOutcome,
    provenance_byte: u8,
    reverse: bool,
    forged: bool,
    override_scope: Option<ScopeOverride>,
) -> ObservationEvidence<'static> {
    let region = Region::parse(subject.region).unwrap();
    let mut scopes = Vec::new();
    for source in policy.sources() {
        let (source_service, operation) = source.split_once(':').unwrap();
        let mutation = override_scope.filter(|item| item.operation == operation);
        if policy.id == CheckId::Accelerator
            && operation == "ListEndpointGroups"
            && subject.related.listener_id.is_none()
            && mutation.is_none()
        {
            continue;
        }
        let service = mutation
            .and_then(|item| item.service)
            .unwrap_or(source_service);
        let (default_kind, default_id) = match (policy.id, operation) {
            (CheckId::FirewallEndpoint, "ListFirewalls") => (
                "AWS::NetworkFirewall::Firewall",
                subject.related.firewall_id.unwrap_or("missing-related"),
            ),
            (CheckId::FirewallEndpoint, "ListVpcEndpointAssociations") => (
                "AWS::NetworkFirewall::VpcEndpointAssociation",
                subject.resource_id,
            ),
            (CheckId::FirewallEndpoint, "DescribeVpcEndpoints") => (
                "AWS::EC2::VPCEndpoint",
                subject.related.vpc_endpoint_id.unwrap_or("missing-related"),
            ),
            (CheckId::Accelerator, "ListAccelerators" | "DescribeAccelerator") => {
                ("AWS::GlobalAccelerator::Accelerator", subject.resource_id)
            }
            (CheckId::Accelerator, "ListListeners") => {
                ("AWS::GlobalAccelerator::Accelerator", subject.resource_id)
            }
            (CheckId::Accelerator, "ListEndpointGroups") => (
                "AWS::GlobalAccelerator::Listener",
                subject.related.listener_id.unwrap_or("missing-related"),
            ),
            _ => panic!("unsupported test operation"),
        };
        let kind = mutation.and_then(|item| item.kind).unwrap_or(default_kind);
        let id = mutation.and_then(|item| item.id).unwrap_or(default_id);
        let parent = ResourceKey {
            account: AccountId::parse(subject.account).unwrap(),
            region: region.clone(),
            kind: Kind::parse(kind).unwrap(),
            id: ResourceId::parse(id).unwrap(),
        };
        scopes.push(
            ScopeKey::new(
                AccountId::parse(subject.account).unwrap(),
                region.clone(),
                ServiceId::parse(service).unwrap(),
                OperationId::parse(operation).unwrap(),
                Some(parent),
            )
            .unwrap()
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
    ObservationEvidence::from_scopes(policy.id, subject, interval, &rows)
}

fn observation(
    policy: Policy,
    subject: Subject<'static>,
    interval: Interval,
) -> ObservationEvidence<'static> {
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

fn evidence(policy: Policy) -> NetworkEvidence<'static> {
    let subject = subject(policy);
    let interval = interval(policy);
    let signal = match policy.id {
        CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Unattached),
        CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Unused),
    };
    NetworkEvidence {
        check_id: policy.id,
        subject: Some(subject),
        signal: Some(signal),
        observation: Some(observation(policy, subject, interval)),
        interval: Some(interval),
        protection: Some(Protection::Unprotected),
        price: Some(price(policy, subject, interval, 100)),
    }
}

fn firewall() -> NetworkEvidence<'static> {
    evidence(FIREWALL_POLICY)
}

fn accelerator() -> NetworkEvidence<'static> {
    evidence(ACCELERATOR_POLICY)
}

fn rebuild_price(
    evidence: &mut NetworkEvidence<'static>,
    rate_scaled: i128,
    quantity_scaled: i128,
    rate_unit: Unit,
    quantity_unit: Unit,
    effective_date: &str,
) {
    let policy = policy(evidence.check_id);
    let Some(subject) = evidence.subject else {
        return;
    };
    let Some(interval) = evidence.interval else {
        return;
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
}

fn set_amount(evidence: &mut NetworkEvidence<'static>, amount: i128) {
    rebuild_price(
        evidence,
        amount,
        HOUR,
        Unit::Hours,
        Unit::Hours,
        "2025-12-31",
    );
}

fn current_rate(evidence: &NetworkEvidence<'static>) -> i128 {
    match evidence.price {
        Some(PriceEvidence::Bound(price)) => price.rate_scaled(),
        _ => 100,
    }
}

#[derive(Clone, Copy)]
enum Mutation {
    None,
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

#[derive(Clone, Copy)]
enum Expected {
    Priced(i128),
    Below(i128),
    Zero,
    NoMatch(NoMatchReason),
    Unknown(NotAssessedReason),
}

#[derive(Clone, Copy)]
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

use Expected::*;
use Mutation::*;

// Twenty positive/near-miss/boundary rows plus twenty adverse rows at three
// otherwise-valid amounts = 80 fresh cases per ID, 160 independent controls.
const CONTROLS: [Control; 80] = [
    control(100, None, Priced(100)),
    control(99, None, Below(99)),
    control(101, None, Priced(101)),
    control(100, ZeroRate, Zero),
    control(100, ZeroQuantity, Zero),
    control(100, HalfQuantity, Below(50)),
    control(1, None, Below(1)),
    control(100, Protected, Priced(100)),
    control(100, Retained, Priced(100)),
    control(
        100,
        DifferentAccount,
        Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(100, ReverseSources, Priced(100)),
    control(
        100,
        DifferentProvenance,
        Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        100,
        DifferentInterval,
        Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(50, QuantityTwo, Priced(100)),
    control(49, QuantityTwo, Below(98)),
    control(51, QuantityTwo, Priced(102)),
    control(0, QuantityTwo, Zero),
    control(
        100,
        DifferentPriceDate,
        Unknown(NotAssessedReason::InvalidPrice),
    ),
    control(
        100,
        DifferentPriceSource,
        Unknown(NotAssessedReason::InvalidPrice),
    ),
    control(
        100,
        DifferentResource,
        Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        99,
        MissingSubject,
        Unknown(NotAssessedReason::MissingSubject),
    ),
    control(
        100,
        MissingSubject,
        Unknown(NotAssessedReason::MissingSubject),
    ),
    control(
        101,
        MissingSubject,
        Unknown(NotAssessedReason::MissingSubject),
    ),
    control(99, MissingSignal, Unknown(NotAssessedReason::MissingSignal)),
    control(
        100,
        MissingSignal,
        Unknown(NotAssessedReason::MissingSignal),
    ),
    control(
        101,
        MissingSignal,
        Unknown(NotAssessedReason::MissingSignal),
    ),
    control(99, UnknownSignal, Unknown(NotAssessedReason::UnknownSignal)),
    control(
        100,
        UnknownSignal,
        Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(
        101,
        UnknownSignal,
        Unknown(NotAssessedReason::UnknownSignal),
    ),
    control(99, Active, NoMatch(NoMatchReason::ActiveCounterexample)),
    control(100, Active, NoMatch(NoMatchReason::ActiveCounterexample)),
    control(101, Active, NoMatch(NoMatchReason::ActiveCounterexample)),
    control(99, WrongSignal, NoMatch(NoMatchReason::IneligibleKind)),
    control(100, WrongSignal, NoMatch(NoMatchReason::IneligibleKind)),
    control(101, WrongSignal, NoMatch(NoMatchReason::IneligibleKind)),
    control(
        99,
        MissingSources,
        Unknown(NotAssessedReason::MissingSource),
    ),
    control(
        100,
        MissingSources,
        Unknown(NotAssessedReason::MissingSource),
    ),
    control(
        101,
        MissingSources,
        Unknown(NotAssessedReason::MissingSource),
    ),
    control(
        99,
        InvalidSources,
        Unknown(NotAssessedReason::InvalidSource),
    ),
    control(
        100,
        InvalidSources,
        Unknown(NotAssessedReason::InvalidSource),
    ),
    control(
        101,
        InvalidSources,
        Unknown(NotAssessedReason::InvalidSource),
    ),
    control(
        99,
        MissingProvenance,
        Unknown(NotAssessedReason::MissingProvenance),
    ),
    control(
        100,
        MissingProvenance,
        Unknown(NotAssessedReason::MissingProvenance),
    ),
    control(
        101,
        MissingProvenance,
        Unknown(NotAssessedReason::MissingProvenance),
    ),
    control(
        99,
        EmptyProvenance,
        Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        100,
        EmptyProvenance,
        Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        101,
        EmptyProvenance,
        Unknown(NotAssessedReason::InvalidProvenance),
    ),
    control(
        99,
        MissingInterval,
        Unknown(NotAssessedReason::MissingInterval),
    ),
    control(
        100,
        MissingInterval,
        Unknown(NotAssessedReason::MissingInterval),
    ),
    control(
        101,
        MissingInterval,
        Unknown(NotAssessedReason::MissingInterval),
    ),
    control(
        99,
        InvalidInterval,
        Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(
        100,
        InvalidInterval,
        Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(
        101,
        InvalidInterval,
        Unknown(NotAssessedReason::InvalidInterval),
    ),
    control(
        99,
        MissingScope,
        Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        100,
        MissingScope,
        Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        101,
        MissingScope,
        Unknown(NotAssessedReason::MissingDependencyScope),
    ),
    control(
        99,
        PartialScope,
        Unknown(NotAssessedReason::IncompleteDependencyScope),
    ),
    control(
        100,
        PartialScope,
        Unknown(NotAssessedReason::IncompleteDependencyScope),
    ),
    control(
        101,
        PartialScope,
        Unknown(NotAssessedReason::IncompleteDependencyScope),
    ),
    control(
        99,
        UnknownScope,
        Unknown(NotAssessedReason::IncompleteDependencyScope),
    ),
    control(
        100,
        UnknownScope,
        Unknown(NotAssessedReason::IncompleteDependencyScope),
    ),
    control(
        101,
        UnknownScope,
        Unknown(NotAssessedReason::IncompleteDependencyScope),
    ),
    control(
        99,
        MissingProtection,
        Unknown(NotAssessedReason::MissingProtection),
    ),
    control(
        100,
        MissingProtection,
        Unknown(NotAssessedReason::MissingProtection),
    ),
    control(
        101,
        MissingProtection,
        Unknown(NotAssessedReason::MissingProtection),
    ),
    control(
        99,
        MissingQuantity,
        Unknown(NotAssessedReason::MissingQuantity),
    ),
    control(
        100,
        MissingQuantity,
        Unknown(NotAssessedReason::MissingQuantity),
    ),
    control(
        101,
        MissingQuantity,
        Unknown(NotAssessedReason::MissingQuantity),
    ),
    control(
        99,
        WrongQuantityUnit,
        Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        100,
        WrongQuantityUnit,
        Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(
        101,
        WrongQuantityUnit,
        Unknown(NotAssessedReason::InvalidUnit),
    ),
    control(99, MissingPrice, Unknown(NotAssessedReason::MissingPrice)),
    control(100, MissingPrice, Unknown(NotAssessedReason::MissingPrice)),
    control(101, MissingPrice, Unknown(NotAssessedReason::MissingPrice)),
    control(99, WrongPriceUnit, Unknown(NotAssessedReason::InvalidUnit)),
    control(100, WrongPriceUnit, Unknown(NotAssessedReason::InvalidUnit)),
    control(101, WrongPriceUnit, Unknown(NotAssessedReason::InvalidUnit)),
    control(99, NegativeRate, Unknown(NotAssessedReason::InvalidPrice)),
    control(100, NegativeRate, Unknown(NotAssessedReason::InvalidPrice)),
    control(101, NegativeRate, Unknown(NotAssessedReason::InvalidPrice)),
];

fn apply(policy: Policy, mutation: Mutation, evidence: &mut NetworkEvidence<'static>) {
    match mutation {
        None => {}
        ZeroRate => set_amount(evidence, 0),
        ZeroQuantity => {
            let rate = current_rate(evidence);
            rebuild_price(evidence, rate, 0, Unit::Hours, Unit::Hours, "2025-12-31");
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
            );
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
            );
        }
        Protected => evidence.protection = Some(Protection::Protected),
        Retained => evidence.protection = Some(Protection::Retained),
        ReverseSources => {
            let subject = evidence.subject.unwrap();
            let interval = evidence.interval.unwrap();
            evidence.observation = Some(observation_with(
                policy,
                subject,
                interval,
                ScopeOutcome::Complete,
                7,
                true,
                false,
            ));
        }
        DifferentProvenance => {
            let subject = evidence.subject.unwrap();
            let interval = evidence.interval.unwrap();
            evidence.observation = Some(observation_with(
                policy,
                subject,
                interval,
                ScopeOutcome::Complete,
                7,
                false,
                true,
            ));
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
            rebuild_price(evidence, rate, HOUR, Unit::Hours, Unit::Hours, "2026-01-02");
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
        MissingSignal => evidence.signal = None,
        UnknownSignal => {
            evidence.signal = Some(match policy.id {
                CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Unknown),
                CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Unknown),
            });
        }
        Active => {
            evidence.signal = Some(match policy.id {
                CheckId::FirewallEndpoint => Signal::Firewall(AttachmentState::Attached),
                CheckId::Accelerator => Signal::Accelerator(AcceleratorState::Active),
            });
        }
        WrongSignal => {
            evidence.signal = Some(match policy.id {
                CheckId::FirewallEndpoint => Signal::Accelerator(AcceleratorState::Unused),
                CheckId::Accelerator => Signal::Firewall(AttachmentState::Unattached),
            });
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
            let subject = evidence.subject.unwrap();
            let interval = evidence.interval.unwrap();
            let outcome = if matches!(mutation, PartialScope) {
                ScopeOutcome::Partial
            } else {
                ScopeOutcome::Failed
            };
            evidence.observation = Some(observation_with(
                policy, subject, interval, outcome, 7, false, false,
            ));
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
            );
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
            );
        }
        NegativeRate => {
            rebuild_price(evidence, -1, HOUR, Unit::Hours, Unit::Hours, "2025-12-31");
        }
    }
}

fn expected_decision(expected: Expected) -> CoreDecision {
    match expected {
        Priced(amount) => CoreDecision::Priced { amount },
        Below(amount) => CoreDecision::BelowThreshold { amount },
        Zero => CoreDecision::CredibleZero,
        NoMatch(reason) => CoreDecision::NoMatch(reason),
        Unknown(reason) => CoreDecision::NotAssessed(reason),
    }
}

#[test]
fn independent_control_matrix_160() {
    let mut executed = 0;
    for policy in POLICIES {
        for (index, control) in CONTROLS.iter().copied().enumerate() {
            let mut input = evidence(policy);
            set_amount(&mut input, control.amount);
            apply(policy, control.mutation, &mut input);
            let result = assess(&input);
            let expected = if policy.id == CheckId::FirewallEndpoint {
                match control.mutation {
                    MissingSubject => Unknown(NotAssessedReason::MissingSubject),
                    DifferentProvenance | EmptyProvenance => {
                        Unknown(NotAssessedReason::InvalidProvenance)
                    }
                    DifferentResource | DifferentAccount => {
                        Unknown(NotAssessedReason::InvalidProvenance)
                    }
                    MissingSources => Unknown(NotAssessedReason::MissingSource),
                    InvalidSources => Unknown(NotAssessedReason::InvalidSource),
                    MissingProvenance => Unknown(NotAssessedReason::MissingProvenance),
                    MissingScope => Unknown(NotAssessedReason::MissingDependencyScope),
                    PartialScope | UnknownScope => {
                        Unknown(NotAssessedReason::IncompleteDependencyScope)
                    }
                    _ => Unknown(NotAssessedReason::UnknownSignal),
                }
            } else {
                control.expected
            };
            assert_eq!(
                result.decision(),
                expected_decision(expected),
                "control {index} for {}",
                policy.id.stable_id()
            );
            assert_eq!(result.check_id(), policy.id);
            match expected {
                Priced(amount) => {
                    assert_eq!(result.savings(), Some(amount));
                    assert_eq!(
                        result.component().map(|component| component.amount()),
                        Some(amount)
                    );
                }
                Below(amount) => {
                    assert_eq!(result.savings(), None);
                    assert_eq!(
                        result.component().map(|component| component.amount()),
                        Some(amount)
                    );
                }
                Zero => {
                    assert_eq!(result.savings(), None);
                    assert_eq!(
                        result.component().map(|component| component.amount()),
                        Some(0)
                    );
                }
                NoMatch(_) | Unknown(_) => {
                    assert_eq!(result.savings(), None);
                    assert_eq!(result.component(), None);
                    assert_eq!(result.cleanup_guidance(), CleanupGuidance::Withheld);
                }
            }
            executed += 1;
        }
    }
    assert_eq!(executed, 160);
}

fn report_finding<'a>(
    check: CheckId,
    input: &NetworkEvidence<'a>,
    subject: Subject<'a>,
) -> Result<Finding, Box<dyn Error>> {
    let provenance = match input.observation {
        Some(ObservationEvidence::Bound(observation)) => *observation.provenance(),
        _ => return Err("network observation did not bind report provenance".into()),
    };
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let amount_micros = input
        .price
        .and_then(|price| match price {
            PriceEvidence::Bound(price) => Some(price.amount() / 10_000),
            _ => None,
        })
        .ok_or("missing bound price")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_767_225_600_000,
        1000,
        AmountBasis::Gross {
            usd_micros: amount_micros,
        },
    )?;
    Ok(Finding::new(
        check.finding_rule_id(),
        b"1",
        subject.resource_id.as_bytes(),
        b"aws:network",
        EvidenceReference::from_bytes(provenance),
        u64::try_from(input.interval.ok_or("missing interval")?.start_ms)?,
        envelope,
    )?)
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
    let source_links: Vec<_> = keys
        .iter()
        .map(|key| (key, b"aws:network" as &[u8]))
        .collect();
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
        let subject = subject(policy);
        let interval = interval(policy);
        let outcome = if partial_scope { ScopeOutcome::Partial } else { ScopeOutcome::Complete };
        let mut canonical = evidence(policy);
        canonical.observation = Some(observation_with(
            policy, subject, interval, outcome, provenance_byte, false, false,
        ));
        let mut reordered = evidence(policy);
        reordered.observation = Some(observation_with(
            policy, subject, interval, outcome, provenance_byte, true, false,
        ));
        let mut changed_source = evidence(policy);
        changed_source.observation = Some(observation_with(
            policy, subject, interval, outcome, provenance_byte.wrapping_add(1), false, false,
        ));
        let mut changed_outcome = evidence(policy);
        changed_outcome.observation = Some(observation_with(
            policy,
            subject,
            interval,
            if partial_scope { ScopeOutcome::Complete } else { ScopeOutcome::Partial },
            provenance_byte,
            false,
            false,
        ));

        let expected_decision = match (policy.id, partial_scope) {
            (CheckId::FirewallEndpoint, false) => {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            }
            (CheckId::Accelerator, false) => CoreDecision::Priced { amount: 100 },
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
        prop_assert_ne!(canonical_assessment.provenance(), changed_assessment.provenance());
        prop_assert_ne!(
            canonical_assessment.provenance(),
            assess(&changed_outcome).provenance(),
        );

        let batch = if reverse_batch_order {
            evaluate(&[reordered, canonical])
        } else {
            evaluate(&[canonical, reordered])
        };
        let batch = batch.unwrap();
        prop_assert_eq!(batch.len(), 1);
        prop_assert_eq!(batch[0].stable_id(), expected_id);
        prop_assert_eq!(batch[0].decision(), expected_decision);
        prop_assert_eq!(batch[0].savings(), expected_savings);
        prop_assert_eq!(batch[0].provenance(), canonical_assessment.provenance());
        prop_assert!(matches!(
            evaluate(&[canonical, changed_source]),
            Err(BatchError::ConflictingEvidence { check_id, .. }) if check_id == policy.id
        ));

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
        let expected_detached = CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance);
        prop_assert_eq!(detached_result.decision(), expected_detached);
        prop_assert_eq!(detached_result.component(), None);
        prop_assert_eq!(detached_result.savings(), None);
        }
    }
}

#[test]
fn deployed_accelerator_projects_through_share_safe_library_report() {
    let mut accelerator = accelerator();
    set_amount(&mut accelerator, 10_000_000_000);
    let subject = accelerator.subject.unwrap();
    let finding = report_finding(CheckId::Accelerator, &accelerator, subject).unwrap();
    let key = ResourceKey {
        account: AccountId::parse(subject.account).unwrap(),
        region: Region::parse(subject.region).unwrap(),
        kind: Kind::parse(subject.kind.aws_kind()).unwrap(),
        id: ResourceId::parse(subject.resource_id).unwrap(),
    };
    let findings = [&finding];
    let keys = [key];
    let (view, safe) = live_network_report(&findings, &keys).unwrap();

    let csv = evaluate_savings_batch(&view, &safe, &[accelerator, accelerator]).unwrap();
    assert!(csv.starts_with(SAVINGS_CSV_HEADER));
    assert_eq!(csv.lines().count(), 2);
    assert!(csv.contains("123456789012,1.0000000000,USD,weekly,known"));
    assert!(!csv.contains("daily"));

    assert_eq!(
        assess(&firewall()).decision(),
        CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
    );
    assert_eq!(assess(&firewall()).savings(), None);

    let mut missing_scope = accelerator;
    missing_scope.observation = Some(ObservationEvidence::Rejected(
        ObservationRejection::MissingScope,
    ));
    assert!(evaluate_savings_batch(&view, &safe, &[missing_scope]).is_err());
}

#[test]
fn deployed_examples_are_isolated_through_public_consumer() {
    let deployed_batch = evaluate(&[firewall(), accelerator()]).unwrap();
    assert_eq!(deployed_batch.len(), 2);
    assert_eq!(deployed_batch[0].check_id(), CheckId::Accelerator);
    assert_eq!(deployed_batch[1].check_id(), CheckId::FirewallEndpoint);
    assert_eq!(deployed_batch[0].savings(), Some(100));
    assert_eq!(deployed_batch[1].savings(), None);
    assert_eq!(deployed_batch[0].component().unwrap().amount(), 100);
    assert_eq!(deployed_batch[1].component(), None);

    for policy in POLICIES {
        let input = evidence(policy);
        let own = assess(&input);
        let other_id = match policy.id {
            CheckId::FirewallEndpoint => CheckId::Accelerator,
            CheckId::Accelerator => CheckId::FirewallEndpoint,
        };
        let mut other_input = input;
        other_input.check_id = other_id;
        let other = assess(&other_input);
        assert_eq!(
            own.decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::Priced { amount: 100 }
            }
        );
        assert_eq!(own.stable_id(), policy.id.stable_id());
        assert_eq!(own.subject(), input.subject);
        assert_eq!(own.interval(), input.interval);
        assert_eq!(own.sources(), policy.sources());
        assert!(own.provenance().is_some());
        assert_eq!(
            other.decision(),
            CoreDecision::NoMatch(NoMatchReason::IneligibleKind)
        );
        assert_eq!(other.component(), None);

        let consumed = evaluate(&[input]).unwrap();
        assert_eq!(consumed.len(), 1);
        assert_eq!(consumed[0], own);
        if policy.id == CheckId::FirewallEndpoint {
            assert_eq!(consumed[0].component(), None);
            assert_eq!(consumed[0].savings(), None);
        } else {
            let component = consumed[0].component().unwrap();
            assert_eq!(component.amount(), 100);
            assert_eq!(component.quantity_scaled(), HOUR);
            assert_eq!(component.rate_scaled(), 100);
            assert_eq!(component.source_row(), 1);
            assert_ne!(component.source_sha256(), &[0; 32]);
            assert!(component.effective_start_ms() <= START_MS);
        }
    }
}

#[test]
fn unpriced_deployed_examples_have_explicit_reason_and_only_own_id() {
    for policy in POLICIES {
        let mut input = evidence(policy);
        input.price = None;
        let consumed = evaluate(&[input]).unwrap();
        assert_eq!(consumed.len(), 1);
        assert_eq!(consumed[0].check_id(), policy.id);
        assert_eq!(
            consumed[0].decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::MissingPrice)
            }
        );
        assert_eq!(consumed[0].component(), None);
        assert_eq!(consumed[0].savings(), None);
    }
}

#[test]
fn threshold_and_zero_boundaries_survive_the_consuming_boundary() {
    for policy in POLICIES {
        for amount in [0, 99, 100, 101] {
            let mut input = evidence(policy);
            set_amount(&mut input, amount);
            let consumed = evaluate(&[input]).unwrap();
            assert_eq!(consumed.len(), 1);
            let expected = if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                match amount {
                    0 => CoreDecision::CredibleZero,
                    99 => CoreDecision::BelowThreshold { amount },
                    _ => CoreDecision::Priced { amount },
                }
            };
            assert_eq!(consumed[0].decision(), expected);
            assert_eq!(
                consumed[0].component().map(|component| component.amount()),
                (policy.id == CheckId::Accelerator).then_some(amount)
            );
            assert_eq!(
                consumed[0].savings(),
                if policy.id == CheckId::Accelerator && amount >= 100 {
                    Some(amount)
                } else {
                    None
                }
            );
        }
    }
}

#[test]
fn exact_duplicates_and_source_reordering_publish_once_without_double_counting() {
    let first = firewall();
    let mut reordered = firewall();
    apply(FIREWALL_POLICY, ReverseSources, &mut reordered);
    let second = accelerator();
    let consumed = evaluate(&[first, reordered, second, second]).unwrap();
    assert_eq!(consumed.len(), 2);
    assert_eq!(consumed[0].check_id(), CheckId::Accelerator);
    assert_eq!(consumed[1].check_id(), CheckId::FirewallEndpoint);
    let total: i128 = consumed.iter().filter_map(Assessment::savings).sum();
    assert_eq!(total, 100);
}

#[test]
fn same_subject_keeps_explicit_ids_independent() {
    let own = firewall();
    let mut other_id = own;
    other_id.check_id = CheckId::Accelerator;
    let consumed = evaluate(&[own, other_id]).unwrap();
    assert_eq!(consumed.len(), 2);
    let firewall_result = consumed
        .iter()
        .find(|result| result.check_id() == CheckId::FirewallEndpoint)
        .unwrap();
    let accelerator_result = consumed
        .iter()
        .find(|result| result.check_id() == CheckId::Accelerator)
        .unwrap();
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
}

#[test]
fn conflicts_reject_the_whole_batch_and_reordering_is_deterministic() {
    let first = firewall();
    let mut conflict = firewall();
    set_amount(&mut conflict, 101);
    assert!(matches!(
        evaluate(&[first, conflict]),
        Err(BatchError::ConflictingEvidence {
            check_id: CheckId::FirewallEndpoint,
            ..
        })
    ));

    let mut related_conflict = firewall();
    related_conflict
        .subject
        .as_mut()
        .unwrap()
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

    let mut other = firewall();
    if let Some(subject) = &mut other.subject {
        subject.resource_id = "fw-endpoint-2";
    }
    let forward = evaluate(&[first, other]).unwrap();
    let reverse = evaluate(&[other, first]).unwrap();
    assert_eq!(forward, reverse);

    let mut repeated_source = firewall();
    repeated_source.observation = Some(ObservationEvidence::Rejected(
        ObservationRejection::InvalidSource,
    ));
    let mut distinct_source = firewall();
    distinct_source.observation = Some(ObservationEvidence::Rejected(
        ObservationRejection::InvalidProvenance,
    ));
    assert_ne!(repeated_source, distinct_source);
    assert!(matches!(
        evaluate(&[repeated_source, distinct_source]),
        Err(BatchError::ConflictingEvidence { .. })
    ));
}

#[test]
fn missing_sources_are_not_echoed_as_observed_evidence() {
    for policy in POLICIES {
        let mut input = evidence(policy);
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
}

#[test]
fn empty_subject_fields_are_missing_not_deployed_identities() {
    for policy in POLICIES {
        for field in 0..3 {
            let mut input = evidence(policy);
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
}

#[test]
fn adverse_input_immediately_clears_success_and_recovery_is_fresh() {
    for policy in POLICIES {
        let valid = evidence(policy);
        let published = evaluate(&[valid]).unwrap();
        assert_eq!(published.len(), 1);
        assert_eq!(
            published[0].savings(),
            (policy.id == CheckId::Accelerator).then_some(100)
        );
        let restore = || {
            let recovered = evaluate(&[valid]).unwrap();
            assert_eq!(recovered, published);
        };

        let mut missing_subject = valid;
        missing_subject.subject = None;
        let unknown = evaluate(&[missing_subject]).unwrap();
        assert_eq!(
            unknown[0].decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingSubject)
        );
        assert_eq!(unknown[0].component(), None);
        assert_eq!(unknown[0].savings(), None);
        restore();

        let mut removed = valid;
        removed.interval = None;
        let adverse = evaluate(&[removed]).unwrap();
        assert_eq!(
            adverse[0].decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::MissingInterval)
            }
        );
        assert_eq!(adverse[0].component(), None);
        assert_eq!(adverse[0].savings(), None);
        restore();

        let mut missing_scope = valid;
        missing_scope.observation = Some(ObservationEvidence::Rejected(
            ObservationRejection::MissingScope,
        ));
        let unknown_scope = evaluate(&[missing_scope]).unwrap();
        assert_eq!(
            unknown_scope[0].decision(),
            CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert_eq!(unknown_scope[0].component(), None);
        assert_eq!(unknown_scope[0].savings(), None);
        restore();

        let mut active = valid;
        apply(policy, Active, &mut active);
        let counterexample = evaluate(&[active]).unwrap();
        assert_eq!(
            counterexample[0].decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)
            }
        );
        assert_eq!(counterexample[0].component(), None);
        assert_eq!(counterexample[0].savings(), None);
        restore();
    }
}

#[test]
fn protection_and_retention_block_only_cleanup_guidance() {
    for (protection, block) in [
        (Protection::Protected, ProtectionBlock::Protected),
        (Protection::Retained, ProtectionBlock::Retained),
    ] {
        for policy in POLICIES {
            let mut input = evidence(policy);
            input.protection = Some(protection);
            let result = assess(&input);
            assert_eq!(
                result.decision(),
                if policy.id == CheckId::FirewallEndpoint {
                    CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
                } else {
                    CoreDecision::Priced { amount: 100 }
                }
            );
            assert_eq!(
                result.cleanup_guidance(),
                if policy.id == CheckId::FirewallEndpoint {
                    CleanupGuidance::Withheld
                } else {
                    CleanupGuidance::Blocked(block)
                }
            );
            assert_eq!(
                result.savings(),
                (policy.id == CheckId::Accelerator).then_some(100)
            );
        }
    }
    for policy in POLICIES {
        let mut input = evidence(policy);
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
    let mut input = firewall();
    input.protection = Some(Protection::Unprotected);
    assert_eq!(assess(&input).cleanup_guidance(), CleanupGuidance::Withheld);
}

#[test]
fn invalid_prices_overflow_and_inexact_amounts_never_publish() {
    for policy in POLICIES {
        let mut overflow = evidence(policy);
        rebuild_price(
            &mut overflow,
            i128::MAX,
            2 * HOUR,
            Unit::Hours,
            Unit::Hours,
            "2025-12-31",
        );
        assert_eq!(
            assess(&overflow).decision(),
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
            }
        );

        let mut inexact = evidence(policy);
        rebuild_price(&mut inexact, 1, 1, Unit::Hours, Unit::Hours, "2025-12-31");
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
}

#[test]
fn forged_detached_and_stale_records_never_publish() {
    for policy in POLICIES {
        let valid = evidence(policy);
        let subject = valid.subject.unwrap();
        let interval = valid.interval.unwrap();

        let mut forged = valid;
        forged.observation = Some(observation_with(
            policy,
            subject,
            interval,
            ScopeOutcome::Complete,
            7,
            false,
            true,
        ));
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
        detached_price.observation = Some(observation(policy, detached_subject, interval));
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
        );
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
            if policy.id == CheckId::FirewallEndpoint {
                CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal)
            } else {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidInterval)
            }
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
}

#[test]
fn ec2_scope_service_is_validated_per_operation() {
    let policy = FIREWALL_POLICY;
    let subject = subject(policy);
    let interval = interval(policy);
    assert!(matches!(
        observation(policy, subject, interval),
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
    );
    assert_eq!(
        wrong,
        ObservationEvidence::Rejected(ObservationRejection::InvalidSource)
    );
    let mut input = evidence(policy);
    input.observation = Some(wrong);
    assert_eq!(
        assess(&input).decision(),
        CoreDecision::NotAssessed(NotAssessedReason::InvalidSource)
    );
    assert_eq!(assess(&input).savings(), None);
}

#[test]
fn operation_parent_types_and_related_ids_are_enforced() {
    let empty_accelerator = subject(ACCELERATOR_POLICY);
    assert!(matches!(
        observation(
            ACCELERATOR_POLICY,
            empty_accelerator,
            interval(ACCELERATOR_POLICY)
        ),
        ObservationEvidence::Bound(_)
    ));
    let present_accelerator = present_accelerator_subject();
    assert!(matches!(
        observation(
            ACCELERATOR_POLICY,
            present_accelerator,
            interval(ACCELERATOR_POLICY)
        ),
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
            subject(policy)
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
        );
        assert_eq!(
            wrong,
            ObservationEvidence::Rejected(ObservationRejection::InvalidSource),
            "{operation}"
        );
    }
}

#[test]
fn missing_firewall_related_links_are_invalid() {
    for operation in ["ListFirewalls", "DescribeVpcEndpoints"] {
        let mut subject = subject(FIREWALL_POLICY);
        match operation {
            "ListFirewalls" => subject.related.firewall_id = None,
            "DescribeVpcEndpoints" => subject.related.vpc_endpoint_id = None,
            _ => unreachable!(),
        }
        let wrong = observation(FIREWALL_POLICY, subject, interval(FIREWALL_POLICY));
        assert_eq!(
            wrong,
            ObservationEvidence::Rejected(ObservationRejection::InvalidSource),
            "{operation}"
        );
    }
}

#[test]
fn complete_firewall_scope_without_bound_response_is_unknown() {
    let input = firewall();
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
        input.subject.unwrap(),
        interval(FIREWALL_POLICY),
        ScopeOutcome::Partial,
        7,
        false,
        false,
        None,
    );
    let mut incomplete = input;
    incomplete.observation = Some(partial);
    assert_eq!(assess(&incomplete).component(), None);
    assert_eq!(assess(&incomplete).savings(), None);
}

#[test]
fn complete_empty_accelerator_inventory_is_eligible_without_child_ids() {
    let input = accelerator();
    let subject = input.subject.unwrap();
    assert_eq!(subject.related.listener_id, None);
    assert_eq!(subject.related.endpoint_group_id, None);
    assert!(matches!(
        input.observation,
        Some(ObservationEvidence::Bound(_))
    ));
    let assessment = assess(&input);
    assert_eq!(assessment.sources(), &ACCELERATOR_POLICY.sources()[..3]);
    assert_eq!(assessment.decision(), CoreDecision::Priced { amount: 100 });
    assert_eq!(assessment.savings(), Some(100));
}

#[test]
fn endpoint_group_evidence_requires_an_actual_listener() {
    let subject = subject(ACCELERATOR_POLICY);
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
    );
    assert_eq!(
        injected,
        ObservationEvidence::Rejected(ObservationRejection::InvalidSource)
    );

    let mut orphaned = subject;
    orphaned.related.endpoint_group_id = Some("endpoint-group-1");
    assert_eq!(
        observation(ACCELERATOR_POLICY, orphaned, interval),
        ObservationEvidence::Rejected(ObservationRejection::InvalidSource)
    );
}

#[test]
fn complete_present_accelerator_path_rejects_asserted_unused() {
    let mut input = accelerator();
    let subject = present_accelerator_subject();
    let interval = interval(ACCELERATOR_POLICY);
    input.subject = Some(subject);
    input.observation = Some(observation(ACCELERATOR_POLICY, subject, interval));
    input.price = Some(price(ACCELERATOR_POLICY, subject, interval, 100));
    input.signal = Some(Signal::Accelerator(AcceleratorState::Unused));
    let assessment = assess(&input);
    assert_eq!(assessment.sources(), ACCELERATOR_POLICY.sources());
    assert_eq!(
        assessment.decision(),
        CoreDecision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
    assert_eq!(assessment.savings(), None);
}

#[test]
fn observation_identity_includes_related_resources() {
    for policy in POLICIES {
        let mut input = evidence(policy);
        let mut changed = input.subject.unwrap();
        match policy.id {
            CheckId::FirewallEndpoint => changed.related.firewall_id = Some("firewall-2"),
            CheckId::Accelerator => changed.related.listener_id = Some("listener-2"),
        }
        input.subject = Some(changed);
        assert_eq!(
            assess(&input).decision(),
            CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance)
        );
        assert_eq!(assess(&input).savings(), None);
    }
}

#[test]
fn batch_publishes_unknown_and_no_match_and_rejects_oversized_inputs() {
    let mut missing = firewall();
    missing.subject = None;
    let unknown = evaluate(&[missing]).unwrap();
    assert_eq!(unknown.len(), 1);
    assert_eq!(
        unknown[0].decision(),
        CoreDecision::NotAssessed(NotAssessedReason::MissingSubject)
    );
    assert_eq!(unknown[0].savings(), None);

    let mut unsupported = firewall();
    if let Some(subject) = &mut unsupported.subject {
        subject.kind = NetworkKind::Other;
    }
    let no_match = evaluate(&[unsupported]).unwrap();
    assert_eq!(
        no_match[0].decision(),
        CoreDecision::NoMatch(NoMatchReason::IneligibleKind)
    );
    assert_eq!(no_match[0].savings(), None);

    let rows = vec![firewall(); MAX_BATCH_EVIDENCE + 1];
    assert_eq!(evaluate(&rows), Err(BatchError::TooManyEvidence));
}

#[test]
fn policy_table_binds_kind_source_units_lookback_exclusions_and_remediation() {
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
    assert_eq!(ACCELERATOR_POLICY.lookback_ms, 604_800_000);
}

#[test]
fn core_distinguishes_missing_amount_negative_amount_and_credible_zero() {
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
}
