#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[path = "../../crates/assessment/src/waste/wnetwork03.rs"]
mod production;

use production::consumer;

pub open spec fn scope_spec() -> DependencyScope {
    DependencyScope { account: 42, region: 7 }
}

fn scope() -> (result: DependencyScope)
    ensures
        result == scope_spec(),
{
    DependencyScope { account: 42, region: 7 }
}

pub open spec fn quantity_spec(
    policy: PolicyId,
    subject: u64,
    interval: Interval,
) -> ProvenQuantity {
    ProvenQuantity {
        amount_scaled: 10_000_000_000,
        unit: Unit::Hours,
        source: EvidenceSource::BillingHoursLedger,
        provenance: Provenance::AwsBilling,
        scope: scope_spec(),
        partition: BillingPartition { policy, subject, interval, scope: scope_spec() },
    }
}

fn quantity(policy: PolicyId, subject: u64, interval: Interval) -> (result: ProvenQuantity)
    ensures
        result == quantity_spec(policy, subject, interval),
{
    ProvenQuantity {
        amount_scaled: 10_000_000_000,
        unit: Unit::Hours,
        source: EvidenceSource::BillingHoursLedger,
        provenance: Provenance::AwsBilling,
        scope: scope(),
        partition: BillingPartition { policy, subject, interval, scope: scope() },
    }
}

pub open spec fn rate_spec(provenance: Provenance) -> ProvenRate {
    consumer::proven_rate_spec(
        50_000_000_000,
        *b"USD",
        Unit::Hours,
        2026,
        12,
        19,
        EvidenceSource::BillingHoursLedger,
        provenance,
        scope_spec(),
    )
}

fn rate(provenance: Provenance) -> (result: ProvenRate)
    ensures
        result == rate_spec(provenance),
{
    let result = ProvenRate::new(
        50_000_000_000,
        *b"USD",
        Unit::Hours,
        2026,
        12,
        19,
        EvidenceSource::BillingHoursLedger,
        provenance,
        scope(),
    );
    proof {
        reveal(rate_spec);
        reveal(consumer::proven_rate_spec);
    }
    result
}

pub open spec fn sample_spec(day: u32) -> VpnSample {
    VpnSample { day_offset: day, tunnels_up: 0, traffic_bytes: 0 }
}

pub open spec fn negative_tunnel_series_spec() -> VpnSeries {
    VpnSeries {
        samples: [
            VpnSample { day_offset: 0, tunnels_up: -1, traffic_bytes: 0 },
            sample_spec(1),
            sample_spec(2),
            sample_spec(3),
            sample_spec(4),
            sample_spec(5),
            sample_spec(6),
            sample_spec(7),
            sample_spec(8),
            sample_spec(9),
            sample_spec(10),
            sample_spec(11),
            sample_spec(12),
            sample_spec(13),
        ],
        present: [true;production::VPN_SERIES_DAYS],
    }
}

pub open spec fn idle_series_spec() -> VpnSeries {
    VpnSeries {
        samples: [
            sample_spec(0),
            sample_spec(1),
            sample_spec(2),
            sample_spec(3),
            sample_spec(4),
            sample_spec(5),
            sample_spec(6),
            sample_spec(7),
            sample_spec(8),
            sample_spec(9),
            sample_spec(10),
            sample_spec(11),
            sample_spec(12),
            sample_spec(13),
        ],
        present: [true;production::VPN_SERIES_DAYS],
    }
}

fn idle_series() -> (result: VpnSeries)
    ensures
        result == idle_series_spec(),
{
    VpnSeries {
        samples: [
            VpnSample { day_offset: 0, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 1, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 2, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 3, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 4, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 5, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 6, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 7, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 8, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 9, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 10, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 11, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 12, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 13, tunnels_up: 0, traffic_bytes: 0 },
        ],
        present: [true;production::VPN_SERIES_DAYS],
    }
}

fn negative_tunnel_series() -> (result: VpnSeries)
    ensures
        result == negative_tunnel_series_spec(),
{
    VpnSeries {
        samples: [
            VpnSample { day_offset: 0, tunnels_up: -1, traffic_bytes: 0 },
            VpnSample { day_offset: 1, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 2, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 3, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 4, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 5, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 6, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 7, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 8, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 9, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 10, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 11, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 12, tunnels_up: 0, traffic_bytes: 0 },
            VpnSample { day_offset: 13, tunnels_up: 0, traffic_bytes: 0 },
        ],
        present: [true;production::VPN_SERIES_DAYS],
    }
}

pub open spec fn transit_spec() -> production::Observation {
    production::Observation {
        policy: PolicyId::EmptyTransitGateway,
        subject: Some(101),
        kind: Some(NetworkKind::TransitGateway),
        source: Some(EvidenceSource::Ec2TransitGatewayAttachments),
        unit: Some(Unit::Attachments),
        interval: Some(Interval { start_ms: 1_000, end_ms: 604_801_000 }),
        subject_scope: Some(scope_spec()),
        dependency_scope: Some(scope_spec()),
        provenance: Some(Provenance::AwsEc2Api),
        attachments: Some(0),
        series: None,
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity_spec(
                PolicyId::EmptyTransitGateway,
                101,
                Interval { start_ms: 1_000, end_ms: 604_801_000 },
            ),
        ),
    }
}

fn transit() -> (result: production::Observation)
    ensures
        result == transit_spec(),
{
    production::Observation {
        policy: PolicyId::EmptyTransitGateway,
        subject: Some(101),
        kind: Some(NetworkKind::TransitGateway),
        source: Some(EvidenceSource::Ec2TransitGatewayAttachments),
        unit: Some(Unit::Attachments),
        interval: Some(Interval { start_ms: 1_000, end_ms: 604_801_000 }),
        subject_scope: Some(scope()),
        dependency_scope: Some(scope()),
        provenance: Some(Provenance::AwsEc2Api),
        attachments: Some(0),
        series: None,
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity(
                PolicyId::EmptyTransitGateway,
                101,
                Interval { start_ms: 1_000, end_ms: 604_801_000 },
            ),
        ),
    }
}

pub open spec fn vpn_spec() -> production::Observation {
    production::Observation {
        policy: PolicyId::VpnSustainedIdle,
        subject: Some(202),
        kind: Some(NetworkKind::VpnConnection),
        source: Some(EvidenceSource::CloudWatchVpnTunnelMetrics),
        unit: Some(Unit::Bytes),
        interval: Some(Interval { start_ms: 1_000, end_ms: 1_209_601_000 }),
        subject_scope: Some(scope_spec()),
        dependency_scope: Some(scope_spec()),
        provenance: Some(Provenance::AwsCloudWatch),
        attachments: None,
        series: Some(idle_series_spec()),
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity_spec(
                PolicyId::VpnSustainedIdle,
                202,
                Interval { start_ms: 1_000, end_ms: 1_209_601_000 },
            ),
        ),
    }
}

fn vpn() -> (result: production::Observation)
    ensures
        result == vpn_spec(),
{
    production::Observation {
        policy: PolicyId::VpnSustainedIdle,
        subject: Some(202),
        kind: Some(NetworkKind::VpnConnection),
        source: Some(EvidenceSource::CloudWatchVpnTunnelMetrics),
        unit: Some(Unit::Bytes),
        interval: Some(Interval { start_ms: 1_000, end_ms: 1_209_601_000 }),
        subject_scope: Some(scope()),
        dependency_scope: Some(scope()),
        provenance: Some(Provenance::AwsCloudWatch),
        attachments: None,
        series: Some(idle_series()),
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity(
                PolicyId::VpnSustainedIdle,
                202,
                Interval { start_ms: 1_000, end_ms: 1_209_601_000 },
            ),
        ),
    }
}

proof fn reveal_common() {
    reveal(scope_spec);
    reveal(quantity_spec);
    reveal(rate_spec);
    reveal(consumer::proven_rate_spec);
    reveal(consumer::price_admissible);
    reveal(production::classification);
    reveal(production::interval_admits_spec);
}

fn real_assess_derives_transit_price_from_independent_billing_rate() {
    let request = Request { observation: transit(), rate: Some(rate(Provenance::AwsBilling)) };
    let publication = consumer::assess(request);
    proof {
        reveal(transit_spec);
        reveal_common();
        assert(production::classification(
            request.observation,
            production::rule_for(request.observation.policy),
        ) == Decision::Match);
        assert(consumer::price_admissible(
            request,
            production::rule_for(request.observation.policy),
        ));
        assert(publication.decision == Decision::Match);
        assert(publication.savings.is_Priced());
    }
    let amount = match publication.savings {
        Savings::Priced(amount) => amount,
        _ => unreachable!(),
    };
    proof {
        assert(amount.minor() == 50_000_000_000);
        assert(amount.minor() as int == (50_000_000_000int * 10_000_000_000int)
            / production::PRICE_SCALE as int);
        assert(amount.rate_scaled() == 50_000_000_000);
        assert(amount.quantity_scaled() == 10_000_000_000);
        assert(amount.source() == EvidenceSource::BillingHoursLedger);
        assert(amount.provenance() == Provenance::AwsBilling);
        assert(amount.currency() == *b"USD");
    }
}

fn real_assess_accepts_only_a_complete_idle_vpn_series() {
    let request = Request { observation: vpn(), rate: Some(rate(Provenance::AwsBilling)) };
    let publication = consumer::assess(request);
    proof {
        reveal(vpn_spec);
        reveal(idle_series_spec);
        reveal(sample_spec);
        reveal_common();
        reveal(production::series_complete_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_any_up_spec);
        reveal(production::series_total_spec);
        reveal_with_fuel(production::series_complete_partial_spec, 16);
        reveal_with_fuel(production::series_values_valid_partial_spec, 16);
        reveal_with_fuel(production::series_any_up_partial_spec, 16);
        reveal_with_fuel(production::series_partial_total_spec, 16);
        assert(production::series_complete_spec(idle_series_spec()));
        assert(production::series_values_valid_spec(idle_series_spec()));
        assert(!production::series_any_up_spec(idle_series_spec()));
        assert(production::series_total_spec(idle_series_spec()) == 0);
        assert(production::classification(
            request.observation,
            production::rule_for(request.observation.policy),
        ) == Decision::Match);
        assert(consumer::price_admissible(
            request,
            production::rule_for(request.observation.policy),
        ));
        assert(publication.decision == Decision::Match);
        assert(publication.savings.is_Priced());
    }
}

fn negative_tunnel_count_fails_closed_through_real_assess() {
    let observation = production::Observation { series: Some(negative_tunnel_series()), ..vpn() };
    let request = Request { observation, rate: Some(rate(Provenance::AwsBilling)) };
    let publication = consumer::assess(request);
    proof {
        reveal(vpn_spec);
        reveal(negative_tunnel_series_spec);
        reveal(sample_spec);
        reveal_common();
        reveal(production::series_complete_spec);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_values_valid_partial_spec);
        assert(production::series_complete_spec(negative_tunnel_series_spec()));
        assert(!production::series_values_valid_spec(negative_tunnel_series_spec()));
        assert(publication.decision == Decision::Unknown(UnknownReason::InvalidSignal));
        assert(publication.evidence.is_none());
        assert(publication.savings == Savings::NotAssessed);
    }
}

fn incomplete_vpn_series_fails_closed_through_real_assess() {
    let incomplete = VpnSeries { present: [false;production::VPN_SERIES_DAYS], ..idle_series() };
    let observation = production::Observation { series: Some(incomplete), ..vpn() };
    let request = Request { observation, rate: Some(rate(Provenance::AwsBilling)) };
    let publication = consumer::assess(request);
    proof {
        reveal(vpn_spec);
        reveal(idle_series_spec);
        reveal(sample_spec);
        reveal_common();
        reveal(production::series_complete_spec);
        reveal(production::series_complete_partial_spec);
        assert(publication.decision == Decision::Unknown(UnknownReason::IncompleteSeries));
        assert(publication.savings == Savings::NotAssessed);
        assert(!publication.savings.is_Priced());
    }
}

fn hygiene_provenance_cannot_substitute_for_billing_rate_provenance() {
    let request = Request { observation: transit(), rate: Some(rate(Provenance::AwsEc2Api)) };
    let publication = consumer::assess(request);
    proof {
        reveal(transit_spec);
        reveal_common();
        reveal(consumer::valid_price);
        assert(publication.decision == Decision::Match);
        assert(!publication.savings.is_Priced());
    }
}

} // verus!
#[cfg(flux)]
#[path = "../../crates/assessment/src/waste/wnetwork03.rs"]
mod production_flux;
