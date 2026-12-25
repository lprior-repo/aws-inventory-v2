#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[path = "../../crates/assessment/src/waste/wnetwork03.rs"]
mod production;

use production::*;
use production::consumer;
use consumer::{ProvenRate, Request};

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
        result.amount_scaled_spec() == 50_000_000_000,
        result.currency_spec() == *b"USD",
        result.unit_spec() == Unit::Hours,
        result.rate_year_spec() == 2026,
        result.rate_month_spec() == 12,
        result.rate_day_spec() == 19,
        result.source_spec() == EvidenceSource::BillingHoursLedger,
        result.provenance_spec() == provenance,
        result.scope_spec() == scope_spec(),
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
        assert(result == consumer::proven_rate_spec(
            50_000_000_000,
            *b"USD",
            Unit::Hours,
            2026,
            12,
            19,
            EvidenceSource::BillingHoursLedger,
            provenance,
            scope_spec(),
        ));
    }
    result
}

pub open spec fn sample_spec(day: u32) -> VpnSample {
    VpnSample { day_offset: day, tunnels_up: 2, traffic_bytes: 0 }
}

pub open spec fn negative_tunnel_series_spec() -> VpnSeries {
    VpnSeries {
        samples: [
            VpnSample { day_offset: 0, tunnels_up: -1i64, traffic_bytes: 0 },
            sample_spec(1), sample_spec(2), sample_spec(3), sample_spec(4),
            sample_spec(5), sample_spec(6), sample_spec(7), sample_spec(8), sample_spec(9),
            sample_spec(10), sample_spec(11), sample_spec(12), sample_spec(13), sample_spec(14),
            sample_spec(15), sample_spec(16), sample_spec(17), sample_spec(18), sample_spec(19),
            sample_spec(20), sample_spec(21), sample_spec(22), sample_spec(23), sample_spec(24),
            sample_spec(25), sample_spec(26), sample_spec(27), sample_spec(28), sample_spec(29),
        ],
        present: [true;production::VPN_SERIES_DAYS],
    }
}

proof fn negative_series_facts()
    ensures
        production::series_complete_spec(negative_tunnel_series_spec()),
        !production::series_values_valid_spec(negative_tunnel_series_spec()),
{
    reveal(negative_tunnel_series_spec);
    reveal(sample_spec);
    reveal_with_fuel(production::series_complete_partial_spec, 31);
    reveal_with_fuel(production::series_values_valid_partial_spec, 31);
    reveal_with_fuel(production::series_all_up_partial_spec, 31);
    reveal_with_fuel(production::series_partial_total_spec, 31);
    reveal(production::series_complete_spec);
    reveal(production::series_complete_partial_spec);
    reveal(production::series_values_valid_spec);
    reveal(production::series_values_valid_partial_spec);
    reveal(production::series_complete_partial_spec);
    reveal(production::series_values_valid_partial_spec);
    assert(forall|i: int| 0 <= i < 30 ==> negative_tunnel_series_spec().present[i]);
    assert(forall|i: int|
        0 <= i < 30 ==> negative_tunnel_series_spec().samples[i].day_offset as int == i);
    assert(forall|i: int|
        0 <= i < 30 ==> negative_tunnel_series_spec().samples[i].traffic_bytes >= 0);
    assert(negative_tunnel_series_spec().samples[0].tunnels_up == -1);
    assert(negative_tunnel_series_spec().samples[29].tunnels_up == 2);
    assert(production::series_complete_spec(negative_tunnel_series_spec()));
    assert(!production::series_values_valid_spec(negative_tunnel_series_spec()));
}

proof fn reveal_rule(id: PolicyId)
    requires
        id == PolicyId::EmptyTransitGateway || id == PolicyId::VpnSustainedIdle,
    ensures
        production::rule_for_spec(id) == production::RULES[if id == PolicyId::EmptyTransitGateway {
            0
        } else {
            1
        }],
{
    reveal(production::rule_for_spec);
    reveal(production::RULES);
    if id == PolicyId::EmptyTransitGateway {
        assert(production::rule_for_spec(id) == production::RULES[0]);
    } else {
        assert(production::rule_for_spec(id) == production::RULES[1]);
    }
}

pub open spec fn idle_series_spec() -> VpnSeries {
    VpnSeries {
        samples: [
            sample_spec(0), sample_spec(1), sample_spec(2), sample_spec(3), sample_spec(4),
            sample_spec(5), sample_spec(6), sample_spec(7), sample_spec(8), sample_spec(9),
            sample_spec(10), sample_spec(11), sample_spec(12), sample_spec(13), sample_spec(14),
            sample_spec(15), sample_spec(16), sample_spec(17), sample_spec(18), sample_spec(19),
            sample_spec(20), sample_spec(21), sample_spec(22), sample_spec(23), sample_spec(24),
            sample_spec(25), sample_spec(26), sample_spec(27), sample_spec(28), sample_spec(29),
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
            VpnSample { day_offset: 0, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 1, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 2, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 3, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 4, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 5, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 6, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 7, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 8, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 9, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 10, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 11, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 12, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 13, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 14, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 15, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 16, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 17, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 18, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 19, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 20, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 21, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 22, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 23, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 24, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 25, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 26, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 27, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 28, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 29, tunnels_up: 2, traffic_bytes: 0 },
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
            VpnSample { day_offset: 0, tunnels_up: -1i64, traffic_bytes: 0 },
            VpnSample { day_offset: 1, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 2, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 3, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 4, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 5, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 6, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 7, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 8, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 9, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 10, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 11, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 12, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 13, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 14, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 15, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 16, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 17, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 18, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 19, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 20, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 21, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 22, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 23, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 24, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 25, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 26, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 27, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 28, tunnels_up: 2, traffic_bytes: 0 },
            VpnSample { day_offset: 29, tunnels_up: 2, traffic_bytes: 0 },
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
        interval: Some(Interval { start_ms: 1_000, end_ms: 2_592_001_000 }),
        subject_scope: Some(scope_spec()),
        dependency_scope: Some(scope_spec()),
        provenance: Some(Provenance::AwsEc2Api),
        attachments: Some(0),
        routes: Some(0),
        bytes: Some(0),
        series: None,
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity_spec(
                PolicyId::EmptyTransitGateway,
                101,
                Interval { start_ms: 1_000, end_ms: 2_592_001_000 },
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
        interval: Some(Interval { start_ms: 1_000, end_ms: 2_592_001_000 }),
        subject_scope: Some(scope()),
        dependency_scope: Some(scope()),
        provenance: Some(Provenance::AwsEc2Api),
        attachments: Some(0),
        routes: Some(0),
        bytes: Some(0),
        series: None,
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity(
                PolicyId::EmptyTransitGateway,
                101,
                Interval { start_ms: 1_000, end_ms: 2_592_001_000 },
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
        interval: Some(Interval { start_ms: 1_000, end_ms: 2_592_001_000 }),
        subject_scope: Some(scope_spec()),
        dependency_scope: Some(scope_spec()),
        provenance: Some(Provenance::AwsCloudWatch),
        attachments: None,
        routes: None,
        bytes: None,
        series: Some(idle_series_spec()),
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity_spec(
                PolicyId::VpnSustainedIdle,
                202,
                Interval { start_ms: 1_000, end_ms: 2_592_001_000 },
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
        interval: Some(Interval { start_ms: 1_000, end_ms: 2_592_001_000 }),
        subject_scope: Some(scope()),
        dependency_scope: Some(scope()),
        provenance: Some(Provenance::AwsCloudWatch),
        attachments: None,
        routes: None,
        bytes: None,
        series: Some(idle_series()),
        protection: Some(Protection::Unprotected),
        quantity: Some(
            quantity(
                PolicyId::VpnSustainedIdle,
                202,
                Interval { start_ms: 1_000, end_ms: 2_592_001_000 },
            ),
        ),
    }
}

proof fn reveal_common() {
    reveal(scope_spec);
    reveal(production::RULES);
    reveal(production::Evaluation::matches_observation);
    reveal(transit_spec);
    reveal(vpn_spec);
    reveal(idle_series_spec);
    reveal(sample_spec);
    reveal(negative_tunnel_series_spec);
    reveal(quantity_spec);
    reveal(rate_spec);
    reveal(production::rule_for_spec);
    reveal(consumer::price_admissible);
    reveal(production::classification);
    reveal(production::series_complete_partial_spec);
    reveal(production::series_values_valid_partial_spec);
    reveal(production::series_all_up_partial_spec);
    reveal(production::series_partial_total_spec);
    reveal(production::interval_admits_spec);
    reveal(production::series_complete_spec);
    reveal(production::series_values_valid_spec);
    reveal(production::series_all_up_spec);
    reveal(production::series_total_spec);
    reveal(production::vpn_signal_is_idle_spec);
}

fn real_assess_derives_transit_price_from_independent_billing_rate() {
    let proven_rate = rate(Provenance::AwsBilling);
    let rate_amount = proven_rate.amount_scaled();
    let rate_currency = proven_rate.currency();
    let rate_unit = proven_rate.unit();
    let rate_year = proven_rate.rate_year();
    let rate_month = proven_rate.rate_month();
    let rate_day = proven_rate.rate_day();
    let rate_source = proven_rate.source();
    let rate_provenance = proven_rate.provenance();
    let rate_scope = proven_rate.scope();
    let deployed_scale = production::price_scale();
    let request = Request { observation: transit(), rate: Some(proven_rate) };
    let rule = production::rule_for(request.observation.policy);
    let classified = production::classify(request.observation, rule);
    let evaluated = production::evaluate(request.observation, rule);
    let result = consumer::assess(request);
    proof {
        reveal_common();
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_all_up_partial_spec);
        reveal(production::series_partial_total_spec);
        reveal(consumer::price_admissible);
        reveal(consumer::valid_price);
        reveal(production::rule_for_spec);
        reveal(rate_spec);
        reveal(quantity_spec);
        reveal(transit_spec);
        assert(request.observation == transit_spec());
        assert(request.observation.quantity.get_Some_0() == quantity_spec(
            PolicyId::EmptyTransitGateway,
            101,
            Interval { start_ms: 1_000, end_ms: 2_592_001_000 },
        ));
        assert(request.rate == Some(rate_spec(Provenance::AwsBilling)));
        assert(rule == production::RULES[0]);
        reveal_rule(request.observation.policy);
        assert(rule == production::rule_for_spec(request.observation.policy));
        assert(classified == production::classification(request.observation, rule));
        assert(classified == Decision::Match);
        assert(request.observation.subject.is_some());
        assert(request.observation.kind == Some(rule.kind));
        assert(request.observation.source == Some(rule.source));
        assert(request.observation.unit == Some(rule.signal_unit));
        assert(request.observation.interval.is_some());
        assert(request.observation.interval.get_Some_0().end_ms as int
            - request.observation.interval.get_Some_0().start_ms as int == 2_592_000_000int);
        assert(rule.lookback_ms as int == 2_592_000_000int);
        assert(production::interval_admits_spec(2_592_000_000int, rule.lookback_ms as int));
        assert(request.observation.subject_scope == request.observation.dependency_scope);
        assert(request.observation.provenance == Some(rule.provenance));
        assert(request.observation.protection.is_some());
        assert(rule.signal == RuleSignal::EmptyAttachments);
        assert(request.observation.attachments == Some(0));
        assert(request.observation.routes == Some(0));
        assert(request.observation.bytes == Some(0));
        assert(request.observation.quantity.is_some());
        assert(request.rate.is_some());
        assert(request.observation.quantity.get_Some_0().scope == scope_spec());
        assert(request.observation.dependency_scope == Some(scope_spec()));
        assert(request.observation.quantity.get_Some_0().partition.policy
            == request.observation.policy);
        assert(Some(request.observation.quantity.get_Some_0().partition.subject)
            == request.observation.subject);
        assert(Some(request.observation.quantity.get_Some_0().partition.interval)
            == request.observation.interval);
        assert(Some(request.observation.quantity.get_Some_0().partition.scope)
            == request.observation.dependency_scope);
        let quantity_scaled = request.observation.quantity.get_Some_0().amount_scaled as int;
        assert(quantity_scaled == 10_000_000_000int);
        assert(rate_amount == 50_000_000_000);
        assert(proven_rate.amount_scaled_spec() == rate_amount);
        let rate_scaled = rate_amount as int;
        let scale = deployed_scale;
        assert(scale == 10_000_000_000);
        let price_product = rate_scaled * quantity_scaled;
        assert(price_product == 500_000_000_000_000_000_000int);
        assert(price_product == 50_000_000_000int * 10_000_000_000int);
        assert(price_product == scale as int * 50_000_000_000int);
        assert(scale as int > 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            price_product,
            scale as int,
            50_000_000_000int,
            0,
        );
        assert(price_product % scale as int == 0);
        assert(scale as int == production::price_scale_spec());
        assert(rate_amount as int * request.observation.quantity.get_Some_0().amount_scaled as int
            == price_product);
        assert((request.rate.get_Some_0().amount_scaled_spec() as int
            * request.observation.quantity.get_Some_0().amount_scaled as int)
            % production::price_scale_spec() == 0);
        assert(0 <= (request.rate.get_Some_0().amount_scaled_spec() as int
            * request.observation.quantity.get_Some_0().amount_scaled as int)
            / production::price_scale_spec() <= i128::MAX as int);
        assert(price_product / scale as int == 50_000_000_000int);
        assert(request.observation.quantity.get_Some_0().source == rule.price_source);
        assert(request.observation.quantity.get_Some_0().provenance == rule.price_provenance);
        assert(request.observation.quantity.get_Some_0().unit == rule.price_unit);
        assert(rate_currency == *b"USD");
        assert(rate_unit == rule.price_unit);
        assert(rate_source == rule.price_source);
        assert(rate_provenance == rule.price_provenance);
        assert(rate_scope == request.observation.quantity.get_Some_0().scope);
        assert(rate_year == rule.rate_year);
        assert(rate_month == rule.rate_month);
        assert(rate_day == rule.rate_day);
        assert(price_product % scale as int == 0);
        assert(0 <= price_product / scale as int <= i128::MAX as int);
        consumer::price_admissible_true_if_valid(request, rule);
        assert(consumer::price_admissible(request, rule));
        assert(classified == production::classification(request.observation, rule));
        reveal(production::series_complete_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_all_up_spec);
        reveal(production::series_total_spec);
        reveal(production::classification);
        assert(classified == Decision::Match);
        reveal(production::Evaluation::matches_observation);
        assert(evaluated.decision_spec() == classified);
        assert(result.decision == Decision::Match);
        assert(result.savings matches Savings::Priced(_));
    }
    let amount = match result.savings {
        Savings::Priced(amount) => amount,
        _ => unreachable!(),
    };
    proof {
        assert(amount.minor_spec() == 50_000_000_000);
        assert(amount.minor_spec() as int == (50_000_000_000int * 10_000_000_000int)
            / 10_000_000_000int);
        assert(amount.rate_scaled_spec() == 50_000_000_000);
        assert(amount.quantity_scaled_spec() == 10_000_000_000);
        assert(amount.source_spec() == EvidenceSource::BillingHoursLedger);
        assert(amount.provenance_spec() == Provenance::AwsBilling);
        assert(amount.currency_spec() == *b"USD");
    }
}

fn real_assess_accepts_only_a_complete_idle_vpn_series() {
    let request = Request { observation: vpn(), rate: Some(rate(Provenance::AwsBilling)) };
    let rule = production::rule_for(request.observation.policy);
    let classified = production::classify(request.observation, rule);
    let evaluated = production::evaluate(request.observation, rule);
    let result = consumer::assess(request);
    let idle_signal = production::vpn_signal_is_idle(true, 0, rule.threshold);
    proof {
        reveal(vpn_spec);
        reveal(idle_series_spec);
        reveal(sample_spec);
        reveal_common();
        reveal(production::classification);
        assert(request.observation == vpn_spec());
        reveal(quantity_spec);
        assert(request.observation.series.get_Some_0() == idle_series_spec());
        reveal(consumer::price_admissible);
        reveal(consumer::valid_price);
        assert(rule == production::rule_for_spec(PolicyId::VpnSustainedIdle));
        assert(request.observation.quantity.get_Some_0() == quantity_spec(
            PolicyId::VpnSustainedIdle,
            202,
            Interval { start_ms: 1_000, end_ms: 2_592_001_000 },
        ));
        assert(request.rate == Some(rate_spec(Provenance::AwsBilling)));
        assert(consumer::price_admissible(request, rule));
        reveal(production::series_complete_spec);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_all_up_spec);
        reveal(production::series_all_up_partial_spec);
        reveal(production::series_total_spec);
        reveal(production::series_partial_total_spec);
        reveal(production::classification);
        reveal_with_fuel(production::series_complete_partial_spec, 31);
        reveal_with_fuel(production::series_values_valid_partial_spec, 31);
        reveal_with_fuel(production::series_all_up_partial_spec, 31);
        reveal_with_fuel(production::series_partial_total_spec, 31);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_all_up_partial_spec);
        reveal(production::series_partial_total_spec);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().present[i]);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].day_offset as int == i);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].tunnels_up == 2);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].traffic_bytes == 0);
        assert(production::series_complete_spec(idle_series_spec()));
        assert(production::series_values_valid_spec(idle_series_spec()));
        assert(production::series_all_up_spec(idle_series_spec()));
        reveal(production::series_partial_total_spec);
        assert(production::series_total_spec(idle_series_spec()) == 0);
        reveal(consumer::quantity_proven_spec);
        reveal(consumer::valid_price);
        reveal(consumer::price_admissible);
        reveal_with_fuel(production::series_complete_partial_spec, 31);
        reveal_with_fuel(production::series_values_valid_partial_spec, 31);
        reveal_with_fuel(production::series_all_up_partial_spec, 31);
        reveal_with_fuel(production::series_partial_total_spec, 31);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_all_up_partial_spec);
        reveal(production::series_partial_total_spec);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().present[i]);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].day_offset as int == i);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].tunnels_up == 2);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].traffic_bytes == 0);
        assert(production::series_complete_spec(idle_series_spec()));
        assert(production::series_values_valid_spec(idle_series_spec()));
        assert(production::series_all_up_spec(idle_series_spec()));
        reveal(production::series_partial_total_spec);
        assert(production::series_total_spec(idle_series_spec()) == 0);
        assert(rule.threshold == production::VPN_IDLE_BYTE_THRESHOLD);
        assert(production::series_total_spec(idle_series_spec()) as i128 == 0);
        assert(production::series_total_spec(idle_series_spec()) as i128
            == production::VPN_IDLE_BYTE_THRESHOLD);
        assert(idle_signal);
            reveal(production::vpn_signal_is_idle_spec);
        assert(production::vpn_signal_is_idle_spec(
            production::series_all_up_spec(idle_series_spec()),
            production::series_total_spec(idle_series_spec()) as i128,
            rule.threshold,
        ));
        reveal(production::classification);
        reveal(production::series_complete_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_all_up_spec);
        reveal(production::series_total_spec);
        assert(request.observation.subject.is_some());
        assert(request.observation.kind == Some(rule.kind));
        assert(request.observation.source == Some(rule.source));
        assert(request.observation.unit == Some(rule.signal_unit));
        assert(request.observation.interval.is_some());
        assert(rule.lookback_ms as int == 2_592_000_000int);
        assert(production::interval_admits_spec(2_592_000_000int, rule.lookback_ms as int));
        assert(request.observation.subject_scope == request.observation.dependency_scope);
        assert(request.observation.provenance == Some(rule.provenance));
        assert(request.observation.protection.is_some());
        assert(request.observation.series.is_some());
        assert(rule.signal == RuleSignal::SustainedIdleVpn);
        assert(request.observation.series.get_Some_0() == idle_series_spec());
        assert(classified == production::classification(request.observation, rule));
        reveal_rule(request.observation.policy);
        assert(rule == production::rule_for_spec(request.observation.policy));
        assert(rule == production::RULES[1]);
        assert(rule.threshold == production::VPN_IDLE_BYTE_THRESHOLD);
        assert(request.observation.interval.get_Some_0().start_ms == 1_000);
        assert(request.observation.interval.get_Some_0().end_ms == 2_592_001_000);
        assert(rule.lookback_ms as int == 2_592_000_000int);
        assert(request.observation.interval.get_Some_0().end_ms as int
            - request.observation.interval.get_Some_0().start_ms as int == rule.lookback_ms as int);
        assert(classified == production::classification(request.observation, rule));
        reveal(production::classification);
        reveal(production::series_complete_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_all_up_spec);
        reveal(production::series_total_spec);
        assert(request.observation.series.get_Some_0().samples[0].traffic_bytes == 0);
        assert(request.observation.series.get_Some_0().present[0]);
        reveal_with_fuel(production::series_complete_partial_spec, 31);
        reveal_with_fuel(production::series_values_valid_partial_spec, 31);
        reveal_with_fuel(production::series_all_up_partial_spec, 31);
        reveal_with_fuel(production::series_partial_total_spec, 31);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_all_up_partial_spec);
        reveal(production::series_partial_total_spec);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().present[i]);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].day_offset as int == i);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].tunnels_up == 2);
        assert(forall|i: int| 0 <= i < 30 ==> idle_series_spec().samples[i].traffic_bytes == 0);
        assert(production::series_complete_spec(idle_series_spec()));
        assert(production::series_values_valid_spec(idle_series_spec()));
        assert(production::series_all_up_spec(idle_series_spec()));
        reveal(production::series_partial_total_spec);
        assert(production::series_total_spec(idle_series_spec()) == 0);
        assert(classified == Decision::Match);
        reveal(production::Evaluation::matches_observation);
        assert(evaluated.decision_spec() == classified);
        assert(result.decision == Decision::Match);
        assert(result.savings matches Savings::Priced(_));
    }
}

fn negative_tunnel_count_fails_closed_through_real_assess() {
    let observation = production::Observation { series: Some(negative_tunnel_series()), ..vpn() };
    let request = Request { observation, rate: Some(rate(Provenance::AwsBilling)) };
    let rule = production::rule_for(observation.policy);
    let classified = production::classify(observation, rule);
    let evaluated = production::evaluate(observation, rule);
    let result = consumer::assess(request);
    let values_valid = production::series_values_valid(&negative_tunnel_series());
    proof {
        reveal_common();
        assert(values_valid == production::series_values_valid_spec(negative_tunnel_series_spec()));
        negative_series_facts();
        assert(!production::series_values_valid_spec(negative_tunnel_series_spec()));
        reveal(production::series_values_valid_partial_spec);
        assert(production::series_values_valid_partial_spec(negative_tunnel_series_spec(), 1) == (
        production::series_values_valid_partial_spec(negative_tunnel_series_spec(), 0) && 0
            <= negative_tunnel_series_spec().samples[0].traffic_bytes <= i64::MAX as int
            && negative_tunnel_series_spec().samples[0].tunnels_up >= 0));
        assert(negative_tunnel_series_spec().samples[0].tunnels_up < 0);
        assert(!production::series_values_valid_spec(negative_tunnel_series_spec()));
        assert(!values_valid);
        reveal(production::classification);
        reveal(production::series_values_valid_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_complete_spec);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_complete_spec);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_spec);
        reveal(production::series_values_valid_partial_spec);
        reveal(production::series_complete_partial_spec);
        reveal(production::series_values_valid_partial_spec);
        assert(classified == Decision::Unknown(UnknownReason::InvalidSignal));
        reveal(production::Evaluation::matches_observation);
        assert(evaluated.decision_spec() == classified);
        assert(result.decision == Decision::Unknown(UnknownReason::InvalidSignal));
        assert(result.evidence.is_none());
        assert(result.savings == Savings::NotAssessed);
    }
}

fn incomplete_vpn_series_fails_closed_through_real_assess() {
    let incomplete = VpnSeries { present: [false;production::VPN_SERIES_DAYS], ..idle_series() };
    let observation = production::Observation { series: Some(incomplete), ..vpn() };
    let request = Request { observation, rate: Some(rate(Provenance::AwsBilling)) };
    let rule = production::rule_for(observation.policy);
    let classified = production::classify(observation, rule);
    let evaluated = production::evaluate(observation, rule);
    let result = consumer::assess(request);
    proof {
        reveal(vpn_spec);
        reveal(idle_series_spec);
        reveal(sample_spec);
        reveal(production::rule_for_spec);
        reveal(production::classification);
        reveal_common();
        reveal(production::series_complete_spec);
        reveal(production::series_complete_partial_spec);
        reveal(production::classification);
        assert(classified == Decision::Unknown(UnknownReason::IncompleteSeries));
        reveal(production::series_complete_partial_spec);
        reveal(production::Evaluation::matches_observation);
        assert(evaluated.decision_spec() == classified);
        assert(result.decision == Decision::Unknown(UnknownReason::IncompleteSeries));
        assert(result.savings == Savings::NotAssessed);
        assert(!(result.savings matches Savings::Priced(_)));
    }
}

fn negative_transit_gateway_bytes_is_rejected() {
    let mut observation = transit();
    observation.bytes = Some(-1);
    let decision = production::classify(observation, production::rule_for(observation.policy));
    proof {
        reveal_common();
        reveal(production::rule_for_spec);
        assert(decision == Decision::Unknown(UnknownReason::InvalidSignal));
    }
}

fn zero_transit_gateway_signals_match() {
    let observation = transit();
    let decision = production::classify(observation, production::rule_for(observation.policy));
    proof {
        reveal_common();
        reveal(production::rule_for_spec);
        assert(decision == Decision::Match);
    }
}

fn hygiene_provenance_cannot_substitute_for_billing_rate_provenance() {
    let request = Request { observation: transit(), rate: Some(rate(Provenance::AwsEc2Api)) };
    let result = consumer::assess(request);
    proof {
        reveal(transit_spec);
        reveal_common();
        reveal(consumer::valid_price);
        assert(result.decision == Decision::Match);
        assert(!(result.savings matches Savings::Priced(_)));
    }
}

}
#[cfg(flux)]
#[path = "../../crates/assessment/src/waste/wnetwork03.rs"]
mod production_flux;
