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

use super::super::*;
use super::fixtures::*;

type EndpointObservation = NetworkObservation<'static>;
type EndpointScope = NetworkScopeEvidence<'static>;

fn endpoint(change: impl FnOnce(&mut EndpointObservation)) -> EndpointObservation {
    let mut observation = base(PolicyId::OrphanedInterfaceEndpoint);
    change(&mut observation);
    observation
}

fn with_scope(change: impl FnOnce(&mut EndpointScope)) -> EndpointObservation {
    endpoint(|observation| {
        let scope = observation.endpoint_scope.as_mut();
        assert!(scope.is_some(), "endpoint fixture has scope evidence");
        if let Some(present_scope) = scope {
            change(present_scope);
        }
    })
}

fn quote(unit: Unit, micro_usd: u64) -> Option<PriceQuote> {
    let quote = base(PolicyId::OrphanedInterfaceEndpoint)
        .prices
        .eni_hourly
        .map(|hourly| PriceQuote {
            unit,
            micro_usd_per_unit_hour: micro_usd,
            ..hourly
        });
    assert!(quote.is_some(), "endpoint fixture has an hourly quote");
    quote
}

fn two_hours(
    hourly: Option<PriceQuote>,
    data: Option<PriceQuote>,
    data_bytes: Option<u64>,
) -> EndpointObservation {
    let mut observation = with_scope(|scope| {
        scope.interval.end_ms = TWO_HOUR_END_MS;
        scope.interval.as_of_ms = TWO_HOUR_END_MS;
        scope.data_bytes = data_bytes;
    });
    observation.interval = Some(Interval {
        start_ms: START_MS,
        end_ms: TWO_HOUR_END_MS,
        as_of_ms: TWO_HOUR_END_MS,
    });
    observation.prices = EndpointPriceComponents {
        eni_hourly: hourly,
        data_processing: data,
    };
    observation
}

#[test]
fn endpoint_hours_and_data_are_each_charged_once() {
    let hourly = quote(Unit::Endpoint, 400_000);
    let data = quote(Unit::Byte, 2_000);
    for (bytes, expected) in [
        (0, Expect::NoMatch(NoMatchReason::BelowSavingsThreshold)),
        (99, Expect::NoMatch(NoMatchReason::BelowSavingsThreshold)),
        (100, Expect::Priced(1_000_000)),
        (101, Expect::Priced(1_002_000)),
        (1_000, Expect::Priced(2_800_000)),
    ] {
        assert_control(two_hours(hourly, data, Some(bytes)), expected);
    }
    assert_control(
        two_hours(quote(Unit::Endpoint, 0), data, Some(500)),
        Expect::Priced(1_000_000),
    );
}

#[test]
fn endpoint_without_an_hourly_price_stays_unpriced() {
    assert_control(
        two_hours(None, quote(Unit::Byte, 2_000), Some(1_000)),
        Expect::Unpriced,
    );
    assert_control(
        two_hours(None, quote(Unit::Endpoint, 2_000), Some(1_000)),
        Expect::Unknown(UnknownReason::InvalidPrice),
    );
}

#[test]
fn endpoint_data_price_rejects_wrong_unit_and_expired_quote() {
    let hourly = quote(Unit::Endpoint, 1_000_000);
    let expired = quote(Unit::Byte, 2_000).map(|data| PriceQuote {
        effective_end_ms: Some(TWO_HOUR_END_MS - 1),
        ..data
    });
    let current = quote(Unit::Byte, 2_000).map(|data| PriceQuote {
        effective_end_ms: Some(TWO_HOUR_END_MS),
        ..data
    });
    for data in [quote(Unit::Address, 2_000), expired] {
        assert_control(
            two_hours(hourly, data, Some(1)),
            Expect::Unknown(UnknownReason::InvalidPrice),
        );
    }
    assert_control(
        two_hours(hourly, current, Some(1)),
        Expect::Priced(2_002_000),
    );
}

#[test]
fn endpoint_data_price_requires_measured_bytes() {
    let hourly = quote(Unit::Endpoint, 1_000_000);
    assert_control(
        two_hours(hourly, quote(Unit::Byte, 2_000), None),
        Expect::Unknown(UnknownReason::MissingDataBytes),
    );
    assert_control(two_hours(hourly, None, None), Expect::Priced(2_000_000));
}

#[test]
fn endpoint_data_and_total_overflow_are_unknown() {
    let overflow = Expect::Unknown(UnknownReason::AmountOverflow);
    assert_control(
        two_hours(
            quote(Unit::Endpoint, 0),
            quote(Unit::Byte, 2),
            Some(u64::MAX),
        ),
        overflow,
    );
    assert_control(
        two_hours(
            quote(Unit::Endpoint, 1),
            quote(Unit::Byte, u64::MAX),
            Some(1),
        ),
        overflow,
    );
    assert_control(
        two_hours(
            quote(Unit::Endpoint, 1),
            quote(Unit::Byte, u64::MAX - 2),
            Some(1),
        ),
        Expect::Priced(u64::MAX),
    );
}

#[test]
fn any_endpoint_consumer_prevents_an_orphan_finding() {
    let changes: [fn(&mut EndpointScope); 3] = [
        |scope| scope.routes_consumer = true,
        |scope| scope.dns_consumer = true,
        |scope| scope.service_consumer = true,
    ];
    for change in changes {
        assert_control(
            with_scope(change),
            Expect::NoMatch(NoMatchReason::EndpointConsumerPresent),
        );
    }
    assert_control(with_scope(|_| {}), Expect::Priced(1_000_000));
}

#[test]
fn endpoint_scope_evidence_gaps_are_unknown() {
    assert_control(
        endpoint(|observation| observation.endpoint_scope = None),
        Expect::Unknown(UnknownReason::MissingEndpointScope),
    );
    let gaps: [(fn(&mut EndpointScope), UnknownReason); 4] = [
        (
            |scope| scope.interval.start_ms = START_MS + 1,
            UnknownReason::EndpointScopeIntervalMismatch,
        ),
        (
            |scope| scope.interval.end_ms = END_MS - 1,
            UnknownReason::EndpointScopeIntervalMismatch,
        ),
        (
            |scope| scope.evidence_reference = [0; 32],
            UnknownReason::MissingScopeEvidenceReference,
        ),
        (
            |scope| scope.vpc_id = "",
            UnknownReason::InvalidEndpointScopeEvidence,
        ),
    ];
    for (change, reason) in gaps {
        assert_control(with_scope(change), Expect::Unknown(reason));
    }
}
