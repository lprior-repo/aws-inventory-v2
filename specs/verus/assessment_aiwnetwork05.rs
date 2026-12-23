#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wnetwork05.rs"]
mod wnetwork05;

use vstd::prelude::*;
use wnetwork05::*;

verus! {

pub closed spec fn interval() -> Interval {
    Interval { start_ms: 1_700_000_000_000, end_ms: 1_700_003_600_000, as_of_ms: 1_700_003_600_000 }
}

pub closed spec fn ipam_quantity(value: u64) -> ProvenQuantity<'static> {
    ProvenQuantity {
        subject: "ipam-allocation-1",
        value,
        unit: Unit::Address,
        source: AwsSource::Ec2DescribeIpamPoolAllocations,
        provenance: Provenance::AllocationCidr,
    }
}

pub closed spec fn endpoint_quantity(value: u64) -> ProvenQuantity<'static> {
    ProvenQuantity {
        subject: "vpce-1",
        value,
        unit: Unit::Endpoint,
        source: AwsSource::Ec2DescribeVpcEndpoints,
        provenance: Provenance::EndpointInventory,
    }
}

pub closed spec fn aws_region_bytes() -> [u8; 64] {
    [
        117,
        115,
        45,
        101,
        97,
        115,
        116,
        45,
        49,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ]
}

fn exec_aws_region_bytes() -> (result: [u8; 64])
    ensures
        result == aws_region_bytes(),
{
    [
        117,
        115,
        45,
        101,
        97,
        115,
        116,
        45,
        49,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ]
}

fn exec_interval() -> (result: Interval)
    ensures
        result == interval(),
{
    Interval { start_ms: 1_700_000_000_000, end_ms: 1_700_003_600_000, as_of_ms: 1_700_003_600_000 }
}

fn exec_ipam_quantity(value: u64) -> (result: ProvenQuantity<'static>)
    ensures
        result == ipam_quantity(value),
{
    ProvenQuantity {
        subject: "ipam-allocation-1",
        value,
        unit: Unit::Address,
        source: AwsSource::Ec2DescribeIpamPoolAllocations,
        provenance: Provenance::AllocationCidr,
    }
}

fn exec_endpoint_quantity(value: u64) -> (result: ProvenQuantity<'static>)
    ensures
        result == endpoint_quantity(value),
{
    ProvenQuantity {
        subject: "vpce-1",
        value,
        unit: Unit::Endpoint,
        source: AwsSource::Ec2DescribeVpcEndpoints,
        provenance: Provenance::EndpointInventory,
    }
}

fn exec_aws_price(unit: Unit, rate: u64) -> (result: PriceQuote)
    ensures
        result == aws_price(unit, rate),
{
    PriceQuote {
        unit,
        micro_usd_per_unit_hour: rate,
        source: PriceSource::AwsPricing,
        queried_at_ms: 0,
        effective_start_ms: 0,
        effective_end_ms: None,
        partition_code: 0,
        region_bytes: exec_aws_region_bytes(),
        region_len: 9,
    }
}

fn exec_bounded_price(
    queried_at_ms: u64,
    effective_start_ms: u64,
    effective_end_ms: Option<u64>,
) -> (result: PriceQuote)
    ensures
        result == bounded_price(queried_at_ms, effective_start_ms, effective_end_ms),
{
    PriceQuote {
        unit: Unit::Endpoint,
        micro_usd_per_unit_hour: 1_000_000,
        source: PriceSource::AwsPricing,
        queried_at_ms,
        effective_start_ms,
        effective_end_ms,
        partition_code: 0,
        region_bytes: exec_aws_region_bytes(),
        region_len: 9,
    }
}

pub closed spec fn aws_price(unit: Unit, rate: u64) -> PriceQuote {
    PriceQuote {
        unit,
        micro_usd_per_unit_hour: rate,
        source: PriceSource::AwsPricing,
        queried_at_ms: 0,
        effective_start_ms: 0,
        effective_end_ms: None,
        partition_code: 0,
        region_bytes: aws_region_bytes(),
        region_len: 9,
    }
}

pub closed spec fn bounded_price(
    queried_at_ms: u64,
    effective_start_ms: u64,
    effective_end_ms: Option<u64>,
) -> PriceQuote {
    PriceQuote {
        unit: Unit::Endpoint,
        micro_usd_per_unit_hour: 1_000_000,
        source: PriceSource::AwsPricing,
        queried_at_ms,
        effective_start_ms,
        effective_end_ms,
        partition_code: 0,
        region_bytes: aws_region_bytes(),
        region_len: 9,
    }
}

pub closed spec fn observation(
    id: PolicyId,
    subject: Option<&'static str>,
    kind: Option<NetworkKind>,
    source: Option<AwsSource>,
    observed_interval: Option<Interval>,
    scope: Option<bool>,
    signal: Option<Signal<'static>>,
    quantity: Option<ProvenQuantity<'static>>,
    price: Option<PriceQuote>,
    active: bool,
    protected: bool,
    retention: bool,
) -> NetworkObservation<'static> {
    NetworkObservation {
        id,
        subject,
        resource_identity: None,
        kind,
        source,
        interval: observed_interval,
        dependency_scope_complete: scope,
        signal,
        quantity,
        price,
        protected,
        retention_blocks_cleanup: retention,
        active_counterexample: active,
    }
}

pub closed spec fn ipam() -> NetworkObservation<'static> {
    NetworkObservation {
        resource_identity: Some(("123456789012", "us-east-1", "ipam-allocation-1")),
        quantity: Some(ipam_quantity(256)),
        ..observation(
            PolicyId::UnassociatedIpamAllocationCost,
            Some("ipam-allocation-1"),
            Some(NetworkKind::IpamPoolAllocation),
            Some(AwsSource::Ec2DescribeIpamPoolAllocations),
            Some(interval()),
            Some(true),
            Some(Signal::IpamAllocation { resource_id: Some(None) }),
            Some(ipam_quantity(256)),
            None,
            false,
            false,
            false,
        )
    }
}

pub closed spec fn ipam_missing_kind() -> NetworkObservation<'static> {
    NetworkObservation { kind: None, ..ipam() }
}

pub closed spec fn ipam_conflict() -> NetworkObservation<'static> {
    NetworkObservation { dependency_scope_complete: Some(false), ..ipam() }
}

pub closed spec fn endpoint() -> NetworkObservation<'static> {
    NetworkObservation {
        resource_identity: Some(("123456789012", "us-east-1", "vpce-1")),
        ..observation(
            PolicyId::OrphanedInterfaceEndpoint,
            Some("vpce-1"),
            Some(NetworkKind::VpcEndpoint),
            Some(AwsSource::Ec2DescribeVpcEndpoints),
            Some(interval()),
            Some(true),
            Some(
                Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    state: Some(EndpointState::Available),
                    network_interface_count: Some(0),
                },
            ),
            Some(endpoint_quantity(1)),
            Some(aws_price(Unit::Endpoint, 1_000_000)),
            false,
            false,
            false,
        )
    }
}

pub closed spec fn endpoint_missing_quantity() -> NetworkObservation<'static> {
    NetworkObservation { quantity: None, ..endpoint() }
}

pub closed spec fn endpoint_missing_price() -> NetworkObservation<'static> {
    NetworkObservation { price: None, ..endpoint() }
}

pub closed spec fn endpoint_with_quantity(value: u64) -> NetworkObservation<'static> {
    NetworkObservation { quantity: Some(endpoint_quantity(value)), ..endpoint() }
}

fn exec_ipam() -> (result: NetworkObservation<'static>)
    ensures
        result == ipam(),
{
    let result = bind_network_observation(
        PolicyId::UnassociatedIpamAllocationCost,
        Some("ipam-allocation-1"),
        Some(("123456789012", "us-east-1", "ipam-allocation-1")),
        Some(NetworkKind::IpamPoolAllocation),
        Some(AwsSource::Ec2DescribeIpamPoolAllocations),
        Some(exec_interval()),
        Some(true),
        Some(Signal::IpamAllocation { resource_id: Some(None) }),
        Some(exec_ipam_quantity(256)),
        None,
        false,
        false,
        false,
    );
    proof {
        reveal(ipam);
        reveal(observation);
        reveal(interval);
        reveal(ipam_quantity);
        reveal(aws_price);
        assert(result == ipam());
    }
    result
}

fn exec_ipam_missing_kind() -> (result: NetworkObservation<'static>)
    ensures
        result == ipam_missing_kind(),
{
    let mut result = exec_ipam();
    result.kind = None;
    proof {
        reveal(ipam_missing_kind);
        reveal(ipam);
        reveal(observation);
        assert(result == ipam_missing_kind());
    }
    result
}

fn exec_ipam_conflict() -> (result: NetworkObservation<'static>)
    ensures
        result == ipam_conflict(),
{
    let mut result = exec_ipam();
    result.dependency_scope_complete = Some(false);
    proof {
        reveal(ipam_conflict);
        reveal(ipam);
        reveal(observation);
        reveal(interval);
        reveal(ipam_quantity);
        reveal(aws_price);
        assert(result == ipam_conflict());
    }
    result
}

fn exec_endpoint() -> (result: NetworkObservation<'static>)
    ensures
        result == endpoint(),
{
    let result = bind_network_observation(
        PolicyId::OrphanedInterfaceEndpoint,
        Some("vpce-1"),
        Some(("123456789012", "us-east-1", "vpce-1")),
        Some(NetworkKind::VpcEndpoint),
        Some(AwsSource::Ec2DescribeVpcEndpoints),
        Some(exec_interval()),
        Some(true),
        Some(
            Signal::InterfaceEndpoint {
                endpoint_type: Some(EndpointType::Interface),
                state: Some(EndpointState::Available),
                network_interface_count: Some(0),
            },
        ),
        Some(exec_endpoint_quantity(1)),
        Some(exec_aws_price(Unit::Endpoint, 1_000_000)),
        false,
        false,
        false,
    );
    proof {
        reveal(endpoint);
        reveal(observation);
        reveal(interval);
        reveal(endpoint_quantity);
        reveal(aws_price);
        reveal(aws_region_bytes);
        assert(result == endpoint());
    }
    result
}

pub closed spec fn expected_match(
    id: PolicyId,
    subject: &'static str,
    kind: NetworkKind,
    source: AwsSource,
    interval: Interval,
    quantity: ProvenQuantity<'static>,
    price: Option<PriceQuote>,
    signal: Signal<'static>,
    decision: CostDecision,
    remediation: Option<Remediation>,
) -> Assessment<'static> {
    Assessment::Match {
        id,
        evidence: Evidence {
            subject,
            resource_identity: None,
            kind,
            source,
            interval,
            hours: 1,
            quantity,
            price,
            signal,
        },
        decision,
        remediation,
    }
}

fn prevalidated_ipam_assessment() {
    let observed = exec_ipam();
    let result = assess(observed);
    proof {
        assert(observed == ipam());
        assert(result == assess_spec(observed));
        assert(observed == wnetwork05::ipam_assessment_input());
        wnetwork05::prove_ipam_assessment(observed);
        reveal(ipam);
    }
}

fn prevalidated_ipam_conflict_assessment() {
    let observed = exec_ipam_conflict();
    let result = assess(observed);
    proof {
        assert(observed == ipam_conflict());
        assert(result == assess_spec(observed));
        assert(observed == wnetwork05::ipam_conflict_assessment_input());
        wnetwork05::prove_ipam_conflict_assessment(observed);
        assert(assess_spec(observed) == (Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::IncompleteDependencyScope,
        }));
        assert(result == (Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::IncompleteDependencyScope,
        }));
    }
}

fn prevalidated_endpoint_supplied_quote_assessment() {
    let observed = exec_endpoint();
    let result = assess(observed);
    proof {
        assert(observed == endpoint());
        assert(result == assess_spec(observed));
        assert(observed == wnetwork05::endpoint_supplied_quote_assessment_input());
        wnetwork05::prove_endpoint_supplied_quote_assessment(observed);
        reveal(endpoint);
    }
}

fn prevalidated_missing_kind_assessment() {
    let observed = exec_ipam_missing_kind();
    let result = assess(observed);
    proof {
        assert(observed == wnetwork05::ipam_missing_kind_assessment_input());
        wnetwork05::prove_ipam_missing_kind_assessment(observed);
        assert(observed == ipam_missing_kind());
        assert(result == assess_spec(observed));
        reveal(ipam_missing_kind);
        assert(result == (Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingKind,
        }));
    }
}

fn production_ipam_witness() {
    let observed = exec_ipam();
    let result = assess(observed);
    proof {
        assert(observed == wnetwork05::ipam_assessment_input());
        wnetwork05::prove_ipam_assessment(observed);
        reveal(wnetwork05::ipam_assessment_expected);
        assert(result == assess_spec(observed));
        assert(matches!(result, Assessment::Match { id: PolicyId::UnassociatedIpamAllocationCost, .. }));
        assert(result == Assessment::Match {
            id: PolicyId::UnassociatedIpamAllocationCost,
            evidence: Evidence {
                subject: "ipam-allocation-1",
                resource_identity: Some(("123456789012", "us-east-1", "ipam-allocation-1")),
                kind: NetworkKind::IpamPoolAllocation,
                source: AwsSource::Ec2DescribeIpamPoolAllocations,
                interval: interval(),
                hours: 1,
                quantity: ipam_quantity(256),
                price: None,
                signal: Signal::IpamAllocation { resource_id: Some(None) },
            },
            decision: CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
            remediation: Some(Remediation::ReviewAndReleaseIpamAllocation),
        });
    }
}

fn supplied_endpoint_quote_assessment_witness() {
    let observed = exec_endpoint();
    let result = assess(observed);
    proof {
        assert(observed == wnetwork05::endpoint_supplied_quote_assessment_input());
        wnetwork05::prove_endpoint_supplied_quote_assessment(observed);
        reveal(wnetwork05::endpoint_supplied_quote_assessment_expected);
        assert(result == assess_spec(observed));
        assert(result == Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                subject: "vpce-1",
                resource_identity: Some(("123456789012", "us-east-1", "vpce-1")),
                kind: NetworkKind::VpcEndpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                interval: interval(),
                hours: 1,
                quantity: endpoint_quantity(1),
                price: Some(aws_price(Unit::Endpoint, 1_000_000)),
                signal: Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    state: Some(EndpointState::Available),
                    network_interface_count: Some(0),
                },
            },
            decision: CostDecision::Priced { amount_micro_usd: 1_000_000 },
            remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
        });
    }
}

fn production_adverse_witnesses() {
    let mut missing_field = exec_ipam();
    missing_field.kind = None;
    let mut missing_interval = exec_ipam();
    missing_interval.interval = None;
    let mut missing_scope = exec_endpoint();
    missing_scope.dependency_scope_complete = None;
    let mut active = exec_endpoint();
    active.active_counterexample = true;

    let missing_field_result = assess(missing_field);
    let missing_interval_result = assess(missing_interval);
    let missing_scope_result = assess(missing_scope);
    let active_result = assess(active);
    proof {
        reveal(ipam);
        reveal(endpoint);
        reveal(observation);
        reveal(interval);
        reveal(ipam_quantity);
        reveal(endpoint_quantity);
        reveal(aws_price);
        assert(missing_field_result == (Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingKind,
        }));
        assert(missing_interval_result == (Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingInterval,
        }));
        assert(missing_scope_result == (Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::IncompleteDependencyScope,
        }));
        assert(active_result == Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::ActiveCounterexample,
        });
    }
}

fn production_consume_ipam_witness() {
    let observed = exec_ipam();
    let single = consume(&[observed]);
    let duplicate = consume(&[observed, observed]);
    proof {
        assert(single@ == consume_spec(seq![observed]));
        assert(duplicate@ == consume_spec(seq![observed, observed]));
        wnetwork05::publish_single_spec(observed);
        wnetwork05::publish_duplicate_spec(observed);
        reveal(publish_subjects_spec);
        assert(single@ == seq![assess_spec(observed)]);
        assert(duplicate@ == seq![assess_spec(observed)]);
    }
}

fn production_consume_cross_account_identity_witness() {
    let mut first = exec_endpoint();
    first.subject = Some("vpce-1");
    first.resource_identity = Some(("111111111111", "us-east-1", "vpce-1"));
    let mut second = first;
    second.resource_identity = Some(("222222222222", "us-east-1", "vpce-1"));
    let result = consume(&[first, second]);
    proof {
        reveal(publish_spec);
        reveal(publish_subjects_spec);
        reveal(identity_key_spec);
        publish_cross_account_spec(first, second);
        assert(result@ == consume_spec(seq![first, second]));
        assert(result@.len() == 2);
    }
}

fn production_consume_endpoint_adverse_recovery_witness() {
    let valid = exec_endpoint();
    let missing = {
        let mut observation = exec_endpoint();
        observation.interval = None;
        observation
    };
    let accepted = consume(&[valid]);
    let rejected_after_success = consume(&[valid, missing]);
    let recovered = consume(&[valid]);
    proof {
        assert(accepted@ == seq![assess_spec(valid)]);
        assert(rejected_after_success@ == consume_spec(seq![valid, missing]));
        assert(recovered@ == accepted@);
        assert(rejected_after_success@ == seq![
            Assessment::Unknown {
                id: PolicyId::OrphanedInterfaceEndpoint,
                reason: UnknownReason::ConflictingEvidence,
            },
        ]);
        assert(accepted@[0] == assess_spec(valid));
        assert(rejected_after_success@[0] == Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::ConflictingEvidence,
        });
    }
}

fn production_consume_endpoint_threshold_boundary() {
    let exact = exec_endpoint();
    let mut below = exact;
    below.subject = Some("a-below");
    below.quantity = Some(
        ProvenQuantity {
            subject: "a-below",
            value: 1,
            unit: Unit::Endpoint,
            source: AwsSource::Ec2DescribeVpcEndpoints,
            provenance: Provenance::EndpointInventory,
        },
    );
    below.price = Some(exec_aws_price(Unit::Endpoint, 999_999));
    let mut above = exact;
    above.subject = Some("c-above");
    above.quantity = Some(
        ProvenQuantity {
            subject: "c-above",
            value: 1,
            unit: Unit::Endpoint,
            source: AwsSource::Ec2DescribeVpcEndpoints,
            provenance: Provenance::EndpointInventory,
        },
    );
    above.price = Some(exec_aws_price(Unit::Endpoint, 1_000_001));
    let duplicated = consume(&[exact, exact]);
    let results = consume(&[below, exact, above, exact]);
    proof {
        assert(duplicated@.len() == 1);
        assert(results@.len() == 3);
        assert(results@ == consume_spec(seq![below, exact, above, exact]));
        assert(assess_spec(below) == Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::BelowSavingsThreshold,
        });
        assert(assess(exact) == Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                subject: "vpce-1",
                resource_identity: Some(("123456789012", "us-east-1", "vpce-1")),
                kind: NetworkKind::VpcEndpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                interval: interval(),
                hours: 1,
                quantity: endpoint_quantity(1),
                price: Some(aws_price(Unit::Endpoint, 1_000_000)),
                signal: Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    state: Some(EndpointState::Available),
                    network_interface_count: Some(0),
                },
            },
            decision: CostDecision::Priced { amount_micro_usd: 1_000_000 },
            remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
        });
        assert(assess_spec(above) == Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                subject: "c-above",
                resource_identity: Some(("123456789012", "us-east-1", "vpce-1")),
                kind: NetworkKind::VpcEndpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                interval: interval(),
                hours: 1,
                quantity: endpoint_quantity(1),
                price: Some(aws_price(Unit::Endpoint, 1_000_001)),
                signal: Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    state: Some(EndpointState::Available),
                    network_interface_count: Some(0),
                },
            },
            decision: CostDecision::Priced { amount_micro_usd: 1_000_001 },
            remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
        });
        reveal(publish_subjects_spec);
        assert(results@ == seq![assess_spec(below), assess_spec(exact), assess_spec(above)]);
    }
}

fn production_consume_endpoint_witness() {
    prevalidated_endpoint_supplied_quote_assessment();
    let observed = exec_endpoint();
    let single = consume(&[observed]);
    let duplicate = consume(&[observed, observed]);
    proof {
        assert(single@ == consume_spec(seq![observed]));
        assert(duplicate@ == consume_spec(seq![observed, observed]));
        wnetwork05::publish_single_spec(observed);
        wnetwork05::publish_duplicate_spec(observed);
        reveal(publish_subjects_spec);
        assert(single@ == seq![assess_spec(observed)]);
        assert(duplicate@ == seq![assess_spec(observed)]);
    }
}

fn production_consume_adverse_witness() {
    prevalidated_missing_kind_assessment();
    let missing = exec_ipam_missing_kind();
    let result = consume(&[missing]);
    proof {
        assert(result@ == consume_spec(seq![missing]));
        wnetwork05::publish_single_spec(missing);
        reveal(publish_subjects_spec);
        assert(result@ == seq![assess_spec(missing)]);
        assert(result@ == seq![
            Assessment::Unknown {
                id: PolicyId::UnassociatedIpamAllocationCost,
                reason: UnknownReason::MissingKind,
            },
        ]);
    }
}

fn production_consume_conflict_witness() {
    let first = exec_ipam();
    let second = exec_ipam_missing_kind();
    let result = consume(&[first, second]);
    proof {
        assert(result@ == consume_spec(seq![first, second]));
        reveal(ipam);
        reveal(ipam_missing_kind);
        reveal(observation);
        reveal(same_key_spec);
        reveal(missing_subject_spec);
        reveal(non_active_assessment_spec);
        reveal(expected_match);
        assert(first.subject is Some);
        assert(!missing_subject_spec(first));
        assert(same_key_spec(first, second));
        assert(first != second);
        assert(non_active_assessment_spec(assess_spec(first)));
        assert(non_active_assessment_spec(assess_spec(second)));
        consume_conflict_nonactive_spec(first, second);
        assert(result@ == seq![
            Assessment::Unknown {
                id: PolicyId::UnassociatedIpamAllocationCost,
                reason: UnknownReason::ConflictingEvidence,
            },
        ]);
    }
}

fn production_consume_scope_conflict_witness() {
    let first = exec_ipam();
    let second = exec_ipam_conflict();
    let result = consume(&[first, second]);
    proof {
        assert(result@ == consume_spec(seq![first, second]));
        reveal(ipam);
        reveal(ipam_conflict);
        reveal(observation);
        reveal(interval);
        reveal(ipam_quantity);
        reveal(same_key_spec);
        reveal(missing_subject_spec);
        reveal(non_active_assessment_spec);
        reveal(expected_match);
        assert(first.subject is Some);
        assert(!missing_subject_spec(first));
        assert(same_key_spec(first, second));
        assert(first != second);
        assert(non_active_assessment_spec(assess_spec(first)));
        assert(non_active_assessment_spec(assess_spec(second)));
        consume_conflict_nonactive_spec(first, second);
        assert(result@ == seq![
            Assessment::Unknown {
                id: PolicyId::UnassociatedIpamAllocationCost,
                reason: UnknownReason::ConflictingEvidence,
            },
        ]);
    }
}

fn production_arithmetic_matches_spec(quantity: u64, hours: u64, price: u64, amount: u64) {
    let calculated = priced_amount(quantity, hours, price);
    let threshold = threshold_met(amount);
    proof {
        assert(calculated == priced_amount_spec(quantity, hours, price));
        assert(threshold == threshold_met_spec(amount));
    }
}

fn exec_endpoint_with_quantity(value: u64) -> (result: NetworkObservation<'static>)
    ensures
        result == endpoint_with_quantity(value),
{
    let result = bind_network_observation(
        PolicyId::OrphanedInterfaceEndpoint,
        Some("vpce-1"),
        Some(("123456789012", "us-east-1", "vpce-1")),
        Some(NetworkKind::VpcEndpoint),
        Some(AwsSource::Ec2DescribeVpcEndpoints),
        Some(exec_interval()),
        Some(true),
        Some(
            Signal::InterfaceEndpoint {
                endpoint_type: Some(EndpointType::Interface),
                state: Some(EndpointState::Available),
                network_interface_count: Some(0),
            },
        ),
        Some(exec_endpoint_quantity(value)),
        Some(exec_aws_price(Unit::Endpoint, 1_000_000)),
        false,
        false,
        false,
    );
    proof {
        reveal(endpoint_with_quantity);
        reveal(observation);
        reveal(interval);
        reveal(endpoint_quantity);
        reveal(aws_price);
        assert(result == endpoint_with_quantity(value));
    }
    result
}

fn exec_endpoint_missing_quantity() -> (result: NetworkObservation<'static>)
    ensures
        result == endpoint_missing_quantity(),
{
    let mut result = exec_endpoint_with_quantity(1);
    result.quantity = None;
    proof {
        reveal(endpoint_missing_quantity);
        reveal(endpoint_with_quantity);
        reveal(observation);
        reveal(interval);
        reveal(endpoint_quantity);
        reveal(aws_price);
        assert(result == endpoint_missing_quantity());
    }
    result
}

fn exec_endpoint_missing_price() -> (result: NetworkObservation<'static>)
    ensures
        result == endpoint_missing_price(),
{
    let mut result = exec_endpoint_with_quantity(1);
    result.price = None;
    proof {
        reveal(endpoint_missing_price);
        reveal(endpoint_with_quantity);
        reveal(observation);
        reveal(interval);
        reveal(endpoint_quantity);
        reveal(aws_price);
        assert(result == endpoint_missing_price());
    }
    result
}

fn production_endpoint_quantity_either_side() {
    let below = assess(exec_endpoint_with_quantity(0));
    let exact = assess(exec_endpoint_with_quantity(1));
    let above = assess(exec_endpoint_with_quantity(2));
    let missing_quantity = exec_endpoint_missing_quantity();
    let missing_price = exec_endpoint_missing_price();
    let missing_quantity_result = assess(missing_quantity);
    let missing_price_result = assess(missing_price);
    proof {
        reveal(endpoint_missing_quantity);
        reveal(endpoint_missing_price);
        reveal(endpoint_with_quantity);
        reveal(endpoint);
        reveal(expected_match);
        reveal(observation);
        reveal(interval);
        reveal(endpoint_quantity);
        reveal(aws_price);
        reveal(aws_region_bytes);
        assert(below == Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::BelowQuantityThreshold,
        });
        assert(exact == Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                subject: "vpce-1",
                resource_identity: Some(("123456789012", "us-east-1", "vpce-1")),
                kind: NetworkKind::VpcEndpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                interval: interval(),
                hours: 1,
                quantity: endpoint_quantity(1),
                price: Some(aws_price(Unit::Endpoint, 1_000_000)),
                signal: Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    state: Some(EndpointState::Available),
                    network_interface_count: Some(0),
                },
            },
            decision: CostDecision::Priced { amount_micro_usd: 1_000_000 },
            remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
        });
        assert(above == Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::BelowQuantityThreshold,
        });
        assert(missing_quantity == endpoint_missing_quantity());
        assert(missing_price == endpoint_missing_price());
        assert(missing_quantity_result == Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::MissingQuantity,
        });
        assert(missing_price_result == Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                subject: "vpce-1",
                resource_identity: Some(("123456789012", "us-east-1", "vpce-1")),
                kind: NetworkKind::VpcEndpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                interval: interval(),
                hours: 1,
                quantity: endpoint_quantity(1),
                price: None,
                signal: Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    state: Some(EndpointState::Available),
                    network_interface_count: Some(0),
                },
            },
            decision: CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
            remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
        });
    }
}

proof fn missing_subject_is_unknown(observed: NetworkObservation<'static>)
    requires
        observed == ipam() || observed == endpoint(),
    ensures
        assess_spec(
            observation(
                observed.id,
                None,
                observed.kind,
                observed.source,
                observed.interval,
                observed.dependency_scope_complete,
                observed.signal,
                observed.quantity,
                observed.price,
                observed.active_counterexample,
                observed.protected,
                observed.retention_blocks_cleanup,
            ),
        ) == (Assessment::Unknown { id: observed.id, reason: UnknownReason::MissingSubject }),
{
}

proof fn missing_interval_is_unknown(observed: NetworkObservation<'static>)
    requires
        observed == ipam() || observed == endpoint(),
    ensures
        assess_spec(
            observation(
                observed.id,
                observed.subject,
                observed.kind,
                observed.source,
                None,
                observed.dependency_scope_complete,
                observed.signal,
                observed.quantity,
                observed.price,
                observed.active_counterexample,
                observed.protected,
                observed.retention_blocks_cleanup,
            ),
        ) == (Assessment::Unknown { id: observed.id, reason: UnknownReason::MissingInterval }),
{
    reveal(ipam);
    reveal(endpoint);
    reveal(observation);
}

proof fn missing_scope_is_unknown(observed: NetworkObservation<'static>)
    requires
        observed == ipam() || observed == endpoint(),
    ensures
        assess_spec(
            observation(
                observed.id,
                observed.subject,
                observed.kind,
                observed.source,
                observed.interval,
                None,
                observed.signal,
                observed.quantity,
                observed.price,
                observed.active_counterexample,
                observed.protected,
                observed.retention_blocks_cleanup,
            ),
        ) == (Assessment::Unknown {
            id: observed.id,
            reason: UnknownReason::IncompleteDependencyScope,
        }),
{
    reveal(ipam);
    reveal(endpoint);
    reveal(observation);
    reveal(interval);

}

proof fn active_ipam_is_no_match()
    ensures
        assess_spec(
            observation(
                PolicyId::UnassociatedIpamAllocationCost,
                Some("ipam-allocation-1"),
                Some(NetworkKind::IpamPoolAllocation),
                Some(AwsSource::Ec2DescribeIpamPoolAllocations),
                Some(interval()),
                Some(true),
                Some(Signal::IpamAllocation { resource_id: Some(Some("eni-attached")) }),
                Some(ipam_quantity(1000)),
                None,
                false,
                false,
                false,
            ),
        ) == (Assessment::NoMatch {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: NoMatchReason::ActiveCounterexample,
        }),
{
    reveal(observation);
    reveal(interval);
    reveal(ipam_quantity);
    reveal(aws_price);

}

proof fn active_endpoint_is_no_match()
    ensures
        assess_spec(
            observation(
                PolicyId::OrphanedInterfaceEndpoint,
                Some("vpce-1"),
                Some(NetworkKind::VpcEndpoint),
                Some(AwsSource::Ec2DescribeVpcEndpoints),
                Some(interval()),
                Some(true),
                Some(
                    Signal::InterfaceEndpoint {
                        endpoint_type: Some(EndpointType::Interface),
                        state: Some(EndpointState::Available),
                        network_interface_count: Some(1),
                    },
                ),
                Some(endpoint_quantity(1)),
                Some(aws_price(Unit::Endpoint, 1_000_000)),
                false,
                false,
                false,
            ),
        ) == (Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::ActiveCounterexample,
        }),
{
    reveal(observation);
    reveal(interval);
    reveal(endpoint_quantity);
    reveal(aws_price);

}

proof fn price_interval_validity_and_recovery()
    ensures
        price_covers_interval_spec(
            bounded_price(interval().start_ms, interval().start_ms, Some(interval().end_ms)),
            interval(),
        ),
        !price_covers_interval_spec(bounded_price(1_700_000_003_600_001u64, 0, None), interval()),
        !price_covers_interval_spec(
            bounded_price(1_700_000_000_000u64, 0, Some(1_700_000_003_599_999u64)),
            interval(),
        ),
        price_covers_interval_spec(aws_price(Unit::Endpoint, 1_000_000), interval()),
{
    reveal(interval);
    reveal(bounded_price);
    reveal(aws_price);
}

proof fn exact_threshold_and_either_side()
    ensures
        threshold_met_spec(1_000_000),
        !threshold_met_spec(999_999),
        threshold_met_spec(1_000_001),
        priced_amount_spec(1000, 1, 1000) == Some(1_000_000u64),
        priced_amount_spec(999, 1, 1000) == Some(999_000u64),
{
}

proof fn credible_zero_is_not_missing_evidence()
    ensures
        priced_amount_spec(1, 1, 0) == Some(0u64),
        priced_amount_spec(1, 1, 0) != None,
{
}

fn main() {
}

}
