use super::{RateQuery, RateResolveError, ResolvedRate, resolve_rate};
use crate::prices::p01::{Currency, Money, PriceDate};
use crate::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

const ADJACENT_TERMS: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"S.t1":{"sku":"S","offerTermCode":"t1","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.t1.S.t1.hourly":{"rateCode":"S.t1.S.t1.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.096"}}}},"S.t2":{"sku":"S","offerTermCode":"t2","effectiveDate":"2026-01-02","termAttributes":{},"priceDimensions":{"S.t2.S.t2.hourly":{"rateCode":"S.t2.S.t2.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.104"}}}}}}}}"#;

fn adjacent_term_index() -> crate::prices::p02::PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        ADJACENT_TERMS,
    )
    .unwrap()
}

fn rate_for<'a>(
    index: &'a crate::prices::p02::PriceIndex,
    region: &'a Region,
    at: PriceInstant,
    dimension_code: &'a str,
    dimensions: &'a [(&'a str, &'a str)],
) -> Result<ResolvedRate<'a>, RateResolveError> {
    resolve_rate(
        index,
        RateQuery {
            region,
            sku: "S",
            dimensions,
            term_type: "OnDemand",
            dimension_code,
            currency: Currency::USD,
            at,
            tier: 0,
        },
    )
}

#[kani::proof]
#[kani::unwind(64)]
fn public_rate_boundary_selects_adjacent_effective_terms_and_rejects_invalid_dates() {
    let index = adjacent_term_index();
    let region = Region::parse("us-east-1").unwrap();
    let dimensions = [("regionCode", "us-east-1")];
    let date_case: u8 = kani::any();
    let date_text = match date_case {
        0 => "2025-12-31",
        1 => "2026-01-01",
        2 => "2026-01-02",
        3 => "2026-01-03",
        4 => "2026-02-30",
        5 => "2026-01-02T24:00:00Z",
        _ => "2026-02-30",
    };
    let parsed = PriceInstant::parse(date_text);
    if date_case >= 4 {
        assert!(parsed.is_err());
        kani::cover!(date_case == 4, "invalid calendar date is rejected");
        kani::cover!(date_case == 5, "invalid UTC time is rejected");
        kani::cover!(date_case == 6, "additional invalid date remains rejected");
        return;
    }
    let at = parsed.unwrap();
    let result = match date_case {
        0 | 3 => rate_for(&index, &region, at, "S.t2.S.t2.hourly", &dimensions),
        1 => rate_for(&index, &region, at, "S.t1.S.t1.hourly", &dimensions),
        _ => rate_for(&index, &region, at, "S.t2.S.t2.hourly", &dimensions),
    };
    match date_case {
        0 => {
            assert!(matches!(result, Err(RateResolveError::Unpriced)));
            kani::cover!(
                date_case == 0,
                "day before first effective term is unpriced"
            );
        }
        1 => {
            let resolved = result.unwrap();
            assert_eq!(
                resolved.rate().amount(),
                Money::new(960_000_000, Currency::USD)
            );
            assert_eq!(resolved.rate().rate_code(), "S.t1.S.t1.hourly");
            assert_eq!(
                resolved.source().source_date(),
                PriceDate::new(2026, 3, 1).unwrap()
            );
            kani::cover!(
                date_case == 1,
                "first effective date selects its local price"
            );
        }
        2 => {
            let resolved = result.unwrap();
            assert_eq!(
                resolved.rate().amount(),
                Money::new(1_040_000_000, Currency::USD)
            );
            assert_eq!(resolved.rate().rate_code(), "S.t2.S.t2.hourly");
            assert_eq!(resolved.rate().effective_interval().starts_at(), at);
            kani::cover!(date_case == 2, "adjacent change date selects the new term");
        }
        _ => {
            let resolved = result.unwrap();
            assert_eq!(
                resolved.rate().amount(),
                Money::new(1_040_000_000, Currency::USD)
            );
            assert_eq!(resolved.rate().rate_code(), "S.t2.S.t2.hourly");
            assert_eq!(
                resolved.rate().effective_interval().starts_at(),
                PriceInstant::parse("2026-01-02").unwrap()
            );
            kani::cover!(date_case == 3, "new term remains selected after cutover");
        }
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn public_rate_boundary_rejects_ambiguous_sku_dimensions_after_a_valid_result() {
    let index = adjacent_term_index();
    let region = Region::parse("us-east-1").unwrap();
    let at = PriceInstant::parse("2026-01-01").unwrap();
    let valid_dimensions = [("regionCode", "us-east-1")];
    let valid = rate_for(&index, &region, at, "S.t1.S.t1.hourly", &valid_dimensions).unwrap();
    assert_eq!(
        valid.rate().amount(),
        Money::new(960_000_000, Currency::USD)
    );

    let ambiguous_dimensions = [("regionCode", "us-east-1"), ("regionCode", "us-east-1")];
    let rejected = rate_for(
        &index,
        &region,
        at,
        "S.t1.S.t1.hourly",
        &ambiguous_dimensions,
    );
    assert!(matches!(rejected, Err(RateResolveError::Unpriced)));
    kani::cover!(valid.rate().amount().scaled_units() == 960_000_000);
    kani::cover!(matches!(rejected, Err(RateResolveError::Unpriced)));
}
