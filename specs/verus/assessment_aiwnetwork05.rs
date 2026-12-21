#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wnetwork05.rs"]
mod wnetwork05;

use vstd::prelude::*;
use wnetwork05::*;

verus! {

pub open spec fn interval() -> Interval {
    Interval {
        start_ms: 1_700_000_000_000,
        end_ms: 1_700_000_003_600_000,
        as_of_ms: 1_700_000_003_600_000,
    }
}

pub open spec fn ipam_quantity(value: u64) -> ProvenQuantity<'static> {
    ProvenQuantity {
        subject: "ipam-allocation-1",
        value,
        unit: Unit::Address,
        source: AwsSource::Ec2DescribeIpamPoolAllocations,
        provenance: Provenance::AllocationCidr,
    }
}

pub open spec fn endpoint_quantity(value: u64) -> ProvenQuantity<'static> {
    ProvenQuantity {
        subject: "endpoint-1",
        value,
        unit: Unit::Endpoint,
        source: AwsSource::Ec2DescribeVpcEndpoints,
        provenance: Provenance::EndpointInventory,
    }
}

pub open spec fn aws_price(unit: Unit, rate: u64) -> PriceQuote {
    PriceQuote {
        unit,
        micro_usd_per_unit_hour: rate,
        source: PriceSource::AwsPricing,
        queried_at_ms: 0,
        effective_start_ms: 0,
        effective_end_ms: None,
        partition_code: 0,
        region_bytes: [0;64],
        region_len: 9,
    }
}

pub open spec fn bounded_price(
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
        region_bytes: [0;64],
        region_len: 9,
    }
}

pub open spec fn observation(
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

pub open spec fn ipam() -> NetworkObservation<'static> {
    observation(
        PolicyId::UnassociatedIpamAllocationCost,
        Some("ipam-allocation-1"),
        Some(NetworkKind::IpamPoolAllocation),
        Some(AwsSource::Ec2DescribeIpamPoolAllocations),
        Some(interval()),
        Some(true),
        Some(Signal::IpamAllocation { resource_id: Some(None) }),
        Some(ipam_quantity(1000)),
        None,
        false,
        false,
        false,
    )
}

pub open spec fn ipam_missing_kind() -> NetworkObservation<'static> {
    observation(
        PolicyId::UnassociatedIpamAllocationCost,
        Some("ipam-allocation-1"),
        None,
        Some(AwsSource::Ec2DescribeIpamPoolAllocations),
        Some(interval()),
        Some(true),
        Some(Signal::IpamAllocation { resource_id: Some(None) }),
        Some(ipam_quantity(1000)),
        None,
        false,
        false,
        false,
    )
}

pub open spec fn ipam_conflict() -> NetworkObservation<'static> {
    observation(
        PolicyId::UnassociatedIpamAllocationCost,
        Some("ipam-allocation-1"),
        Some(NetworkKind::IpamPoolAllocation),
        Some(AwsSource::Ec2DescribeIpamPoolAllocations),
        Some(interval()),
        Some(false),
        Some(Signal::IpamAllocation { resource_id: Some(None) }),
        Some(ipam_quantity(1000)),
        None,
        false,
        false,
        false,
    )
}

pub open spec fn endpoint() -> NetworkObservation<'static> {
    observation(
        PolicyId::OrphanedInterfaceEndpoint,
        Some("endpoint-1"),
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

pub open spec fn endpoint_with_quantity(value: u64) -> NetworkObservation<'static> {
    observation(
        PolicyId::OrphanedInterfaceEndpoint,
        Some("endpoint-1"),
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
        Some(endpoint_quantity(value)),
        Some(aws_price(Unit::Endpoint, 1_000_000)),
        false,
        false,
        false,
    )
}

fn exec_ipam() -> (result: NetworkObservation<'static>)
    ensures
        result == ipam(),
{
    let result = NetworkObservation {
        id: PolicyId::UnassociatedIpamAllocationCost,
        subject: Some("ipam-allocation-1"),
        resource_identity: None,
        kind: Some(NetworkKind::IpamPoolAllocation),
        source: Some(AwsSource::Ec2DescribeIpamPoolAllocations),
        interval: Some(
            Interval {
                start_ms: 1_700_000_000_000,
                end_ms: 1_700_000_003_600_000,
                as_of_ms: 1_700_000_003_600_000,
            },
        ),
        dependency_scope_complete: Some(true),
        signal: Some(Signal::IpamAllocation { resource_id: Some(None) }),
        quantity: Some(
            ProvenQuantity {
                subject: "ipam-allocation-1",
                value: 1000,
                unit: Unit::Address,
                source: AwsSource::Ec2DescribeIpamPoolAllocations,
                provenance: Provenance::AllocationCidr,
            },
        ),
        price: None,
        protected: false,
        retention_blocks_cleanup: false,
        active_counterexample: false,
    };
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
    let result = NetworkObservation {
        id: PolicyId::OrphanedInterfaceEndpoint,
        subject: Some("endpoint-1"),
        resource_identity: None,
        kind: Some(NetworkKind::VpcEndpoint),
        source: Some(AwsSource::Ec2DescribeVpcEndpoints),
        interval: Some(
            Interval {
                start_ms: 1_700_000_000_000,
                end_ms: 1_700_000_003_600_000,
                as_of_ms: 1_700_000_003_600_000,
            },
        ),
        dependency_scope_complete: Some(true),
        signal: Some(
            Signal::InterfaceEndpoint {
                endpoint_type: Some(EndpointType::Interface),
                state: Some(EndpointState::Available),
                network_interface_count: Some(0),
            },
        ),
        quantity: Some(
            ProvenQuantity {
                subject: "endpoint-1",
                value: 1,
                unit: Unit::Endpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                provenance: Provenance::EndpointInventory,
            },
        ),
        price: Some(
            PriceQuote {
                unit: Unit::Endpoint,
                micro_usd_per_unit_hour: 1_000_000,
                source: PriceSource::AwsPricing,
                queried_at_ms: 0,
                effective_start_ms: 0,
                effective_end_ms: None,
                partition_code: 0,
                region_bytes: [0;64],
                region_len: 9,
            },
        ),
        protected: false,
        retention_blocks_cleanup: false,
        active_counterexample: false,
    };
    proof {
        reveal(endpoint);
        reveal(observation);
        reveal(interval);
        reveal(endpoint_quantity);
        reveal(aws_price);
        assert(result == endpoint());
    }
    result
}

pub open spec fn expected_match(
    observed: NetworkObservation<'static>,
    decision: CostDecision,
    remediation: Option<Remediation>,
) -> Assessment<'static> {
    Assessment::Match {
        id: observed.id,
        evidence: Evidence {
            subject: observed.subject->Some_0,
            kind: observed.kind->Some_0,
            source: observed.source->Some_0,
            interval: observed.interval->Some_0,
            hours: 1,
            quantity: observed.quantity->Some_0,
            price: observed.price,
            signal: observed.signal->Some_0,
        },
        decision,
        remediation,
    }
}

pub open spec fn expected_ipam() -> Assessment<'static> {
    expected_match(
        ipam(),
        CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
        Some(Remediation::ReviewAndReleaseIpamAllocation),
    )
}

pub open spec fn expected_endpoint() -> Assessment<'static> {
    expected_match(
        endpoint(),
        CostDecision::Priced { amount_micro_usd: 1_000_000 },
        Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
    )
}

proof fn deployed_ipam_spec()
    ensures
        assess_spec(ipam()) == expected_ipam(),
{
    reveal(ipam);
    reveal(observation);
    reveal(interval);
    reveal(ipam_quantity);
    reveal(aws_price);
    reveal(expected_ipam);
    reveal(expected_match);
    reveal(assess_spec);
    reveal(assess_interval_spec);
    reveal(assess_proven_spec);
    reveal(assess_signal_spec);
    reveal(assess_quantity_spec);
    reveal(assess_pricing_spec);
    reveal(price_covers_interval_spec);
    reveal(interval_hours_detailed_spec);
    reveal(interval_hours_spec);
    reveal(interval_failure_spec);
    reveal(policy_spec_spec);
    reveal(priced_amount_spec);
    reveal(threshold_met_spec);
}

proof fn deployed_ipam_conflict_spec()
    ensures
        assess_spec(ipam_conflict()) == (Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::IncompleteDependencyScope,
        }),
{
    reveal(ipam_conflict);
    reveal(observation);
    reveal(interval);
    reveal(ipam_quantity);
    reveal(expected_match);
    reveal(assess_spec);
    reveal(assess_interval_spec);
    reveal(assess_proven_spec);
    reveal(assess_signal_spec);
    reveal(assess_quantity_spec);
    reveal(assess_pricing_spec);
    reveal(price_covers_interval_spec);
    reveal(interval_hours_detailed_spec);
    reveal(interval_hours_spec);
    reveal(interval_failure_spec);
    reveal(policy_spec_spec);
    reveal(priced_amount_spec);
    reveal(threshold_met_spec);
}

proof fn deployed_endpoint_spec()
    ensures
        assess_spec(endpoint()) == expected_endpoint(),
{
    reveal(endpoint);
    reveal(observation);
    reveal(interval);
    reveal(endpoint_quantity);
    reveal(aws_price);
    reveal(expected_endpoint);
    reveal(expected_match);
    reveal(assess_spec);
    reveal(assess_interval_spec);
    reveal(assess_proven_spec);
    reveal(assess_signal_spec);
    reveal(assess_quantity_spec);
    reveal(assess_pricing_spec);
    reveal(price_covers_interval_spec);
    reveal(interval_hours_detailed_spec);
    reveal(interval_hours_spec);
    reveal(interval_failure_spec);
    reveal(policy_spec_spec);
    reveal(priced_amount_spec);
    reveal(threshold_met_spec);
}

proof fn deployed_missing_kind_spec()
    ensures
        assess_spec(ipam_missing_kind()) == (Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingKind,
        }),
{
    reveal(ipam_missing_kind);
    reveal(observation);
    reveal(assess_spec);
}

fn production_ipam_witness() {
    let observed = exec_ipam();
    let result = assess(observed);
    proof {
        assert(result == assess_spec(observed));
        deployed_ipam_spec();
        reveal(expected_ipam);
        reveal(expected_match);
        assert(result == expected_ipam());
        assert(result->Match_id == PolicyId::UnassociatedIpamAllocationCost);
        assert(result->Match_decision == CostDecision::Unpriced {
            reason: UnpricedReason::MissingPrice,
        });
    }
}

fn production_endpoint_witness() {
    let observed = exec_endpoint();
    let result = assess(observed);
    proof {
        assert(result == assess_spec(observed));
        deployed_endpoint_spec();
        reveal(expected_endpoint);
        reveal(expected_match);
        assert(result == expected_endpoint());
        assert(result->Match_id == PolicyId::OrphanedInterfaceEndpoint);
        assert(result->Match_decision == CostDecision::Priced { amount_micro_usd: 1_000_000 });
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
        reveal(assess_spec);
        assert(missing_field_result == Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingKind,
        });
        assert(missing_interval_result == Assessment::Unknown {
            id: PolicyId::UnassociatedIpamAllocationCost,
            reason: UnknownReason::MissingInterval,
        });
        reveal(assess_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(interval_failure_spec);
        assert(missing_scope_result == Assessment::Unknown {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: UnknownReason::IncompleteDependencyScope,
        });
        reveal(assess_proven_spec);
        reveal(policy_spec_spec);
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
        publish_single_spec(observed);
        publish_duplicate_spec(observed);
        reveal(consume_spec);
        reveal(publish_subjects_spec);
        reveal(insertion_sort_spec);
        assert(single@ == seq![assess_spec(observed)]);
        assert(duplicate@ == seq![assess_spec(observed)]);
        deployed_ipam_spec();
        reveal(expected_ipam);
        assert(single@ == seq![expected_ipam()]);
        assert(duplicate@ == seq![expected_ipam()]);
    }
}

fn production_consume_cross_account_identity_witness() {
    let mut first = exec_endpoint();
    first.subject = Some("endpoint-1");
    first.resource_identity = Some(("111111111111", "us-east-1", "endpoint-1"));
    let mut second = first;
    second.resource_identity = Some(("222222222222", "us-east-1", "endpoint-1"));
    let result = consume(&[first, second]);
    proof {
        reveal(consume_spec);
        reveal(publish_spec);
        reveal(publish_subjects_spec);
        reveal(insertion_sort_spec);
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
        reveal(assess_spec);
        reveal(assess_interval_spec);
        reveal(assess_proven_spec);
        reveal(assess_signal_spec);
        reveal(assess_quantity_spec);
        reveal(assess_pricing_spec);
        reveal(price_covers_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(interval_failure_spec);
        reveal(policy_spec_spec);
        reveal(priced_amount_spec);
        reveal(threshold_met_spec);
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
    below.price = Some(aws_price(Unit::Endpoint, 999_999));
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
    above.price = Some(aws_price(Unit::Endpoint, 1_000_001));
    let duplicated = consume(&[exact, exact]);
    let results = consume(&[below, exact, above, exact]);
    proof {
        reveal(assess_spec);
        reveal(assess_interval_spec);
        reveal(assess_proven_spec);
        reveal(assess_signal_spec);
        reveal(assess_quantity_spec);
        reveal(assess_pricing_spec);
        reveal(price_covers_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(interval_failure_spec);
        reveal(policy_spec_spec);
        reveal(priced_amount_spec);
        reveal(threshold_met_spec);
        assert(duplicated@.len() == 1);
        assert(results@.len() == 3);
        assert(results@ == consume_spec(seq![below, exact, above, exact]));
        assert(assess_spec(below) == Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::BelowSavingsThreshold,
        });
        assert(assess_spec(exact) == expected_endpoint());
        assert(assess_spec(above) == Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                subject: "c-above",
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
        reveal(consume_spec);
        reveal(publish_subjects_spec);
        reveal(insertion_sort_spec);
        assert(results@ == seq![assess_spec(below), assess_spec(exact), assess_spec(above)]);
    }
}

fn production_consume_endpoint_witness() {
    let observed = exec_endpoint();
    let single = consume(&[observed]);
    let duplicate = consume(&[observed, observed]);
    proof {
        assert(single@ == consume_spec(seq![observed]));
        assert(duplicate@ == consume_spec(seq![observed, observed]));
        publish_single_spec(observed);
        publish_duplicate_spec(observed);
        reveal(consume_spec);
        reveal(publish_subjects_spec);
        reveal(insertion_sort_spec);
        assert(single@ == seq![assess_spec(observed)]);
        assert(duplicate@ == seq![assess_spec(observed)]);
        deployed_endpoint_spec();
        reveal(expected_endpoint);
        assert(single@ == seq![expected_endpoint()]);
        assert(duplicate@ == seq![expected_endpoint()]);
    }
}

fn production_consume_adverse_witness() {
    let missing = exec_ipam_missing_kind();
    let result = consume(&[missing]);
    proof {
        assert(result@ == consume_spec(seq![missing]));
        publish_single_spec(missing);
        reveal(consume_spec);
        reveal(publish_subjects_spec);
        reveal(insertion_sort_spec);
        assert(result@ == seq![assess_spec(missing)]);
        deployed_missing_kind_spec();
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
        reveal(assess_spec);
        reveal(non_active_assessment_spec);
        reveal(expected_ipam);
        reveal(expected_match);
        assert(first.subject is Some);
        assert(!missing_subject_spec(first));
        assert(same_key_spec(first, second));
        assert(first != second);
        deployed_ipam_spec();
        deployed_missing_kind_spec();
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
        reveal(expected_ipam);
        reveal(expected_match);
        assert(first.subject is Some);
        assert(!missing_subject_spec(first));
        assert(same_key_spec(first, second));
        assert(first != second);
        deployed_ipam_spec();
        deployed_ipam_conflict_spec();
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
    let result = NetworkObservation {
        id: PolicyId::OrphanedInterfaceEndpoint,
        subject: Some("endpoint-1"),
        resource_identity: None,
        kind: Some(NetworkKind::VpcEndpoint),
        source: Some(AwsSource::Ec2DescribeVpcEndpoints),
        interval: Some(
            Interval {
                start_ms: 1_700_000_000_000,
                end_ms: 1_700_000_003_600_000,
                as_of_ms: 1_700_000_003_600_000,
            },
        ),
        dependency_scope_complete: Some(true),
        signal: Some(
            Signal::InterfaceEndpoint {
                endpoint_type: Some(EndpointType::Interface),
                state: Some(EndpointState::Available),
                network_interface_count: Some(0),
            },
        ),
        quantity: Some(
            ProvenQuantity {
                subject: "endpoint-1",
                value,
                unit: Unit::Endpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                provenance: Provenance::EndpointInventory,
            },
        ),
        price: Some(
            PriceQuote {
                unit: Unit::Endpoint,
                micro_usd_per_unit_hour: 1_000_000,
                source: PriceSource::AwsPricing,
                queried_at_ms: 0,
                effective_start_ms: 0,
                effective_end_ms: None,
                partition_code: 0,
                region_bytes: [0;64],
                region_len: 9,
            },
        ),
        protected: false,
        retention_blocks_cleanup: false,
        active_counterexample: false,
    };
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

fn production_endpoint_quantity_either_side() {
    let below = assess(exec_endpoint_with_quantity(0));
    let above = assess(exec_endpoint_with_quantity(2));
    proof {
        reveal(assess_spec);
        reveal(assess_interval_spec);
        reveal(assess_proven_spec);
        reveal(assess_signal_spec);
        reveal(assess_quantity_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(interval_failure_spec);
        reveal(policy_spec_spec);
        reveal(endpoint_with_quantity);
        reveal(observation);
        reveal(interval);
        reveal(endpoint_quantity);
        reveal(aws_price);
        assert(below == Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::BelowQuantityThreshold,
        });
        assert(above == Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::BelowQuantityThreshold,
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
    reveal(assess_spec);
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
    reveal(assess_spec);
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
    reveal(assess_spec);
    reveal(assess_interval_spec);
    reveal(interval_hours_detailed_spec);
    reveal(interval_hours_spec);
    reveal(interval_failure_spec);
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
    reveal(assess_spec);
    reveal(assess_interval_spec);
    reveal(assess_proven_spec);
    reveal(assess_signal_spec);
    reveal(interval_hours_detailed_spec);
    reveal(interval_hours_spec);
    reveal(interval_failure_spec);
    reveal(policy_spec_spec);
}

proof fn active_endpoint_is_no_match()
    ensures
        assess_spec(
            observation(
                PolicyId::OrphanedInterfaceEndpoint,
                Some("endpoint-1"),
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
    reveal(assess_spec);
    reveal(assess_interval_spec);
    reveal(assess_proven_spec);
    reveal(assess_signal_spec);
    reveal(interval_hours_detailed_spec);
    reveal(interval_hours_spec);
    reveal(interval_failure_spec);
    reveal(policy_spec_spec);
}

proof fn price_interval_validity_and_recovery()
    ensures
        price_covers_interval_spec(
            bounded_price(interval().start_ms, interval().start_ms, Some(interval().end_ms)),
            interval(),
        ),
        !price_covers_interval_spec(bounded_price(interval().end_ms + 1, 0, None), interval()),
        !price_covers_interval_spec(
            bounded_price(interval().start_ms, 0, Some(interval().end_ms - 1)),
            interval(),
        ),
        price_covers_interval_spec(aws_price(Unit::Endpoint, 1_000_000), interval()),
{
    reveal(interval);
    reveal(bounded_price);
    reveal(aws_price);
    reveal(price_covers_interval_spec);
}

proof fn exact_threshold_and_either_side()
    ensures
        threshold_met_spec(1_000_000),
        !threshold_met_spec(999_999),
        threshold_met_spec(1_000_001),
        priced_amount_spec(1000, 1, 1000) == Some(1_000_000),
        priced_amount_spec(999, 1, 1000) == Some(999_000),
{
    reveal(threshold_met_spec);
    reveal(priced_amount_spec);
}

proof fn credible_zero_is_not_missing_evidence()
    ensures
        priced_amount_spec(1, 1, 0) == Some(0),
        priced_amount_spec(1, 1, 0) != None,
{
    reveal(priced_amount_spec);
}

fn main() {
}

} // verus!
