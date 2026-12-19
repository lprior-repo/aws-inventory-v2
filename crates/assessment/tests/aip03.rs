use inventory_assessment::prices::p01::{
    Currency, Money, PriceDate, PriceError, Unit, UsageQuantity, parse_decimal,
};
use inventory_assessment::prices::p02::{
    OfferListError, PriceIndex, PriceInstant, ingest_offer_file,
};
use inventory_assessment::prices::p03::{TieredPriceError, price_tiered_usage};
use inventory_assessment::prices::quote::{
    ItemPricingError, ItemRateQuery, RateCandidate, price_item_tiered_quantity,
};
use inventory_assessment::prices::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, json};

const SKU: &str = "AIP03-SKU";
const REGION: &str = "us-east-1";
const REQUEST_DIMENSIONS: [(&str, &str); 1] = [("regionCode", REGION)];
const FIRST_CODE: &str = "AIP03-SKU.TERM1.SharedRate";
const SECOND_CODE: &str = "AIP03-SKU.TERM2.SharedRate";
const EARLY_FIRST_CODE: &str = "AIP03-SKU.EARLY-FIRST.SharedRate";
const EARLY_SECOND_CODE: &str = "AIP03-SKU.EARLY-SECOND.SharedRate";
const LATE_FIRST_CODE: &str = "AIP03-SKU.LATE-FIRST.SharedRate";
const LATE_SECOND_CODE: &str = "AIP03-SKU.LATE-SECOND.SharedRate";
const SERVICE: &str = "AIP03Service";
const ITEM_DIMENSIONS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", SERVICE)];

fn tiered_item_index() -> PriceIndex {
    let mut terms = Map::new();
    for (term_code, begin, end, amount) in [
        ("TERM1", "0", "100", "0.001"),
        ("TERM2", "100", "Inf", "0.0005"),
    ] {
        let code = format!("{SKU}.{term_code}.SharedRate");
        terms.insert(
            format!("{SKU}.{term_code}"),
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "progressive metered requests",
                    "unit": "Requests",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "regionCode": REGION,
            "servicecode": SERVICE
        }}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))
    .expect("item offer serializes");
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &bytes,
    )
    .expect("item offer indexes progressive tier siblings")
}

fn fixture_bytes(
    first_unit: &str,
    second_unit: &str,
    first_amount: &str,
    second_amount: &str,
) -> Vec<u8> {
    fixture_bytes_with_bounds(
        first_unit,
        second_unit,
        first_amount,
        second_amount,
        ("0", "100"),
        ("100", "Inf"),
    )
}

fn fixture_bytes_with_bounds(
    first_unit: &str,
    second_unit: &str,
    first_amount: &str,
    second_amount: &str,
    first_bounds: (&str, &str),
    second_bounds: (&str, &str),
) -> Vec<u8> {
    let mut terms = Map::new();
    for (term_code, (unit, begin, end, amount)) in [
        (
            "TERM1",
            (first_unit, first_bounds.0, first_bounds.1, first_amount),
        ),
        (
            "TERM2",
            (second_unit, second_bounds.0, second_bounds.1, second_amount),
        ),
    ] {
        let dimension_code = format!("{SKU}.{term_code}.SharedRate");
        let term = json!({
            "sku": SKU,
            "offerTermCode": term_code,
            "effectiveDate": "2025-01-01T00:00:00Z",
            "termAttributes": {"purchaseOption": "Standard"},
            "priceDimensions": {
                (dimension_code.clone()): {
                    "rateCode": dimension_code,
                    "description": "progressive metered usage",
                    "unit": unit,
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }
            }
        });
        terms.insert(format!("{SKU}.{term_code}"), term);
    }
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {
            (SKU): {"sku": SKU, "attributes": {"regionCode": REGION}}
        },
        "terms": {"OnDemand": {(SKU): terms}}
    }))
    .expect("test offer serializes")
}

fn dated_fixture_bytes(early: (&str, &str), late: (&str, &str)) -> Vec<u8> {
    let mut terms = Map::new();
    for (term_code, date, begin, end, amount) in [
        ("EARLY-FIRST", "2025-01-01T00:00:00Z", "0", "100", early.0),
        (
            "EARLY-SECOND",
            "2025-01-01T00:00:00Z",
            "100",
            "Inf",
            early.1,
        ),
        ("LATE-FIRST", "2026-01-01T00:00:00Z", "0", "100", late.0),
        ("LATE-SECOND", "2026-01-01T00:00:00Z", "100", "Inf", late.1),
    ] {
        let term_key = format!("{SKU}.{term_code}");
        let code = format!("{term_key}.SharedRate");
        terms.insert(
            term_key,
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": date,
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "dated progressive request rate",
                    "unit": "Requests",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "regionCode": REGION,
            "servicecode": SERVICE
        }}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))
    .expect("dated fixture offer serializes")
}

fn indexed_dates(early: (&str, &str), late: (&str, &str)) -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &dated_fixture_bytes(early, late),
    )
    .expect("dated fixture offer is valid")
}
fn indexed(
    first_unit: &str,
    second_unit: &str,
    first_amount: &str,
    second_amount: &str,
) -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &fixture_bytes(first_unit, second_unit, first_amount, second_amount),
    )
    .expect("fixture offer is valid")
}

fn instant(value: &str) -> PriceInstant {
    PriceInstant::parse(value).expect("fixture instant is valid")
}

fn resolved<'a>(index: &'a PriceIndex, code: &str, tier: u64) -> ResolvedRate<'a> {
    resolved_dimension(index, code, tier, "2025-06-01T00:00:00Z")
}

fn resolved_at<'a>(index: &'a PriceIndex, code: &str, tier: u64, at: &str) -> ResolvedRate<'a> {
    let term_code = match (at.starts_with("2025-"), code == FIRST_CODE) {
        (true, true) => "EARLY-FIRST",
        (true, false) => "EARLY-SECOND",
        (false, true) => "LATE-FIRST",
        (false, false) => "LATE-SECOND",
    };
    let dimension_code = format!("{SKU}.{term_code}.SharedRate");
    resolved_dimension_with_dimensions(index, &dimension_code, tier, at, &ITEM_DIMENSIONS)
}

fn resolved_dimension<'a>(
    index: &'a PriceIndex,
    dimension_code: &str,
    tier: u64,
    at: &str,
) -> ResolvedRate<'a> {
    resolved_dimension_with_dimensions(index, dimension_code, tier, at, &REQUEST_DIMENSIONS)
}

fn resolved_dimension_with_dimensions<'a>(
    index: &'a PriceIndex,
    dimension_code: &str,
    tier: u64,
    at: &str,
    dimensions: &[(&str, &str)],
) -> ResolvedRate<'a> {
    let region = Region::parse(REGION).expect("fixture region is valid");
    resolve_rate(
        index,
        RateQuery {
            region: &region,
            sku: SKU,
            dimensions,
            term_type: "OnDemand",
            dimension_code,
            currency: Currency::USD,
            at: instant(at),
            tier,
        },
    )
    .expect("fixture rate resolves")
}

fn quantity(unit: Unit, value: &str) -> UsageQuantity {
    UsageQuantity::new(
        unit,
        parse_decimal(value).expect("fixture quantity is exact"),
    )
    .expect("fixture quantity is nonnegative")
}

fn tiers<'a>(index: &'a PriceIndex) -> [ResolvedRate<'a>; 2] {
    [
        resolved(index, FIRST_CODE, 0),
        resolved(index, SECOND_CODE, 100),
    ]
}

#[test]
fn item_quote_prices_indexed_tier_siblings_and_recovers_after_unit_mismatch() {
    let index = tiered_item_index();
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidates = [RateCandidate {
        sku: SKU,
        dimension_code: FIRST_CODE,
    }];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE,
        dimensions: &ITEM_DIMENSIONS,
        candidates: &candidates,
        term_attributes: &[("purchaseOption", "Standard")],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: instant("2025-06-01T00:00:00Z"),
        tier: 0,
    };
    let priced = price_item_tiered_quantity(&index, query, quantity(Unit::Requests, "150"))
        .expect("item quote gathers and prices all matching indexed tier siblings");
    assert_eq!(priced.priced().unit(), Unit::Requests);
    assert_eq!(
        priced.priced().total(),
        Money::new(1_250_000_000, Currency::USD)
    );
    assert_eq!(priced.source(), &index);
    assert_eq!(priced.selected().rate().dimension_code(), FIRST_CODE);
    assert_eq!(priced.priced().charges().len(), 2);
    assert_eq!(
        priced.priced().charges()[0].rate().dimension_code(),
        FIRST_CODE
    );
    assert_eq!(
        priced.priced().charges()[1].rate().dimension_code(),
        SECOND_CODE
    );

    assert_eq!(
        price_item_tiered_quantity(&index, query, quantity(Unit::Hours, "150")).map(|_| ()),
        Err(ItemPricingError::Selection(
            inventory_assessment::prices::quote::ItemRateError::UnitMismatch,
        )),
    );
    let recovered = price_item_tiered_quantity(&index, query, quantity(Unit::Requests, "150"))
        .expect("valid item quote recovers after mismatched unit rejection");
    assert_eq!(
        recovered.priced().total(),
        Money::new(1_250_000_000, Currency::USD)
    );
    assert_eq!(
        recovered.source().source_sha256(),
        priced.source().source_sha256()
    );
}

#[test]
fn item_quote_uses_one_effective_interval_at_the_exact_rate_cutover() {
    let index = indexed_dates(("0.001", "0.0005"), ("0.002", "0.001"));
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidates = [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_FIRST_CODE,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: LATE_FIRST_CODE,
        },
    ];
    let query = |at: &str| ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE,
        dimensions: &ITEM_DIMENSIONS,
        candidates: &candidates,
        term_attributes: &[("purchaseOption", "Standard")],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: instant(at),
        tier: 0,
    };
    let old = price_item_tiered_quantity(
        &index,
        query("2025-12-31T23:59:59Z"),
        quantity(Unit::Requests, "150"),
    )
    .expect("before cutover, both old effective tier siblings price");
    assert_eq!(old.priced().total().scaled_units(), 1_250_000_000);
    assert!(old.priced().charges().iter().all(|charge| {
        charge.rate().effective_interval().ends_before()
            == Some(PriceDate::parse("2026-01-01").expect("valid date"))
    }));
    assert_eq!(
        old.priced()
            .charges()
            .iter()
            .map(|charge| charge.rate().dimension_code())
            .collect::<Vec<_>>(),
        [EARLY_FIRST_CODE, EARLY_SECOND_CODE],
    );
    let at_cutover = price_item_tiered_quantity(
        &index,
        query("2026-01-01T00:00:00Z"),
        quantity(Unit::Requests, "150"),
    )
    .expect("at cutover, both new effective tier siblings price");
    assert_eq!(at_cutover.priced().total().scaled_units(), 2_500_000_000);
    assert!(at_cutover.priced().charges().iter().all(|charge| {
        charge.rate().effective_interval().starts_on()
            == PriceDate::parse("2026-01-01").expect("valid date")
    }));
    assert_eq!(
        at_cutover
            .priced()
            .charges()
            .iter()
            .map(|charge| charge.rate().dimension_code())
            .collect::<Vec<_>>(),
        [LATE_FIRST_CODE, LATE_SECOND_CODE],
    );
}

#[test]
fn item_quote_indexes_and_prices_fractional_tier_siblings() {
    let mut terms = Map::new();
    for (term_code, begin, end, amount) in [
        ("TERM1", "0", "0.5", "0.001"),
        ("TERM2", "0.5", "Inf", "0.0005"),
    ] {
        let code = format!("{SKU}.{term_code}.SharedRate");
        terms.insert(
            format!("{SKU}.{term_code}"),
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "fractional progressive request rate",
                    "unit": "Requests",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "regionCode": REGION,
            "servicecode": SERVICE
        }}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))
    .expect("item offer serializes");
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &bytes,
    )
    .expect("fractional indexed tiers ingest");
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidates = [RateCandidate {
        sku: SKU,
        dimension_code: FIRST_CODE,
    }];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE,
        dimensions: &ITEM_DIMENSIONS,
        candidates: &candidates,
        term_attributes: &[("purchaseOption", "Standard")],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: instant("2025-06-01T00:00:00Z"),
        tier: 0,
    };
    let priced = price_item_tiered_quantity(&index, query, quantity(Unit::Requests, "0.75"))
        .expect("fractional boundary partitions the item usage");
    assert_eq!(priced.priced().unit(), Unit::Requests);
    assert_eq!(
        priced.priced().total(),
        Money::new(6_250_000, Currency::USD)
    );
    assert_eq!(priced.priced().charges().len(), 2);
    assert_eq!(
        priced.priced().charges()[0].quantity().scaled_units(),
        5_000_000_000
    );
    assert_eq!(
        priced.priced().charges()[1].quantity().scaled_units(),
        2_500_000_000
    );
}

#[test]
fn public_api_prices_two_request_tiers_exactly_and_preserves_source() {
    let index = indexed("Requests", "Requests", "0.001", "0.0005");
    let original = index.clone();
    let priced = price_tiered_usage(&tiers(&index), quantity(Unit::Requests, "150"))
        .expect("both request tiers price usage");

    assert_eq!(priced.total(), Money::new(1_250_000_000, Currency::USD));
    assert_eq!(priced.source(), &index);
    assert_eq!(
        priced.source().source_date(),
        PriceDate::parse("2026-03-01").expect("valid date")
    );
    assert_eq!(
        priced.source().publication_timestamp(),
        "2026-03-01T12:30:45Z"
    );
    assert_eq!(priced.charges().len(), 2);
    assert_eq!(priced.charges()[0].rate().dimension_code(), FIRST_CODE);
    assert_eq!(
        priced.charges()[0].quantity().scaled_units(),
        1_000_000_000_000
    );
    assert_eq!(
        priced.charges()[0]
            .amount()
            .expect("first tier amount is exact")
            .scaled_units(),
        1_000_000_000,
    );
    assert_eq!(priced.charges()[1].rate().dimension_code(), SECOND_CODE);
    assert_eq!(
        priced.charges()[1].quantity().scaled_units(),
        500_000_000_000
    );
    assert_eq!(
        priced.charges()[1]
            .amount()
            .expect("second tier amount is exact")
            .scaled_units(),
        250_000_000,
    );
    assert_eq!(index, original);
}

#[test]
fn exact_threshold_and_fractional_quantum_are_not_rounded_early() {
    let index = indexed("Requests", "Requests", "0.001", "0.0005");
    let tiers = tiers(&index);
    let exact = price_tiered_usage(&tiers, quantity(Unit::Requests, "100"))
        .expect("exact tier boundary is covered");
    assert_eq!(exact.total().scaled_units(), 1_000_000_000);
    assert_eq!(exact.charges().len(), 1);
    assert_eq!(exact.charges()[0].rate().dimension_code(), FIRST_CODE);

    assert_eq!(
        price_tiered_usage(&tiers, quantity(Unit::Requests, "100.0000000001")),
        Err(TieredPriceError::Price(PriceError::InexactAmount)),
    );
}

#[test]
fn effective_rate_boundary_is_half_open_and_prices_only_one_date() {
    let index = indexed_dates(("0.001", "0.0005"), ("0.002", "0.001"));
    let cutover = instant("2026-01-01T00:00:00Z");
    let early = [
        resolved_at(&index, FIRST_CODE, 0, "2025-12-31T23:59:59Z"),
        resolved_at(&index, SECOND_CODE, 100, "2025-12-31T23:59:59Z"),
    ];
    let late = [
        resolved_at(&index, FIRST_CODE, 0, "2026-01-01T00:00:00Z"),
        resolved_at(&index, SECOND_CODE, 100, "2026-01-01T00:00:00Z"),
    ];
    assert_eq!(
        early[0].rate().effective_interval().ends_at(),
        Some(cutover)
    );
    assert_eq!(late[0].rate().effective_interval().starts_at(), cutover);
    assert_eq!(
        price_tiered_usage(&early, quantity(Unit::Requests, "150"))
            .expect("prior interval prices before cutover")
            .total()
            .scaled_units(),
        1_250_000_000,
    );
    assert_eq!(
        price_tiered_usage(&late, quantity(Unit::Requests, "150"))
            .expect("new interval prices at its start")
            .total()
            .scaled_units(),
        2_500_000_000,
    );
    assert_eq!(
        price_tiered_usage(&[early[0], late[1]], quantity(Unit::Requests, "150")),
        Err(TieredPriceError::MixedEffectiveIntervals),
    );
}

#[test]
fn tier_fractions_are_carried_once_before_final_exactness_check() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &fixture_bytes_with_bounds(
            "Requests",
            "Requests",
            "0.0000000001",
            "0.0000000001",
            ("0", "0.5"),
            ("0.5", "Inf"),
        ),
    )
    .expect("one-unit fractional tiers are valid");
    let price = price_tiered_usage(&tiers(&index), quantity(Unit::Requests, "1"))
        .expect("two half-unit tier numerators sum to an exact amount");
    assert_eq!(price.total().scaled_units(), 1);
    assert_eq!(price.charges().len(), 2);
    assert_eq!(price.charges()[0].amount(), Err(PriceError::InexactAmount));
    assert_eq!(price.charges()[1].amount(), Err(PriceError::InexactAmount));
    assert_eq!(price.charges()[0].amount_remainder(), 5_000_000_000);
    assert_eq!(price.charges()[1].amount_remainder(), 5_000_000_000);
}

#[test]
fn hour_gb_month_request_and_provisioned_units_use_explicit_mappings() {
    for (source_unit, quantity_unit) in [
        ("Hrs", Unit::Hours),
        ("GB-Mo", Unit::GBMonth),
        ("Requests", Unit::Requests),
        ("Concurrency", Unit::ProvisionedConcurrency),
        ("Cache", Unit::CacheUnits),
        ("Inference", Unit::InferenceUnits),
        ("DatabaseThroughput", Unit::DatabaseThroughputUnits),
    ] {
        let index = indexed(source_unit, source_unit, "0.001", "0.0005");
        let price = price_tiered_usage(&tiers(&index), quantity(quantity_unit, "150"))
            .expect("matching source unit uses its explicit quantity mapping");
        assert_eq!(price.total().scaled_units(), 1_250_000_000);
    }
}

#[test]
fn fractional_tier_boundary_is_not_coerced_to_whole_units() {
    let fractional = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &fixture_bytes_with_bounds(
            "Requests",
            "Requests",
            "0.001",
            "0.0005",
            ("0", "0.5"),
            ("0.5", "Inf"),
        ),
    )
    .expect("fractional tier fixture is valid");
    let fractional_rates = [
        resolved(&fractional, FIRST_CODE, 0),
        resolved(&fractional, SECOND_CODE, 1),
    ];
    let priced = price_tiered_usage(&fractional_rates, quantity(Unit::Requests, "0.75"))
        .expect("fractional boundary partitions usage exactly");
    assert_eq!(priced.total().scaled_units(), 6_250_000);
    assert_eq!(priced.charges()[0].quantity().scaled_units(), 5_000_000_000);
    assert_eq!(priced.charges()[1].quantity().scaled_units(), 2_500_000_000);
}

#[test]
fn tier_sequences_must_be_ordered_contiguous_and_cover_usage() {
    let gap = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &fixture_bytes_with_bounds(
            "Requests",
            "Requests",
            "0.001",
            "0.0005",
            ("0", "90"),
            ("100", "Inf"),
        ),
    )
    .expect("fixture offer is valid");
    assert_eq!(
        price_tiered_usage(&tiers(&gap), quantity(Unit::Requests, "150")),
        Err(TieredPriceError::DiscontinuousTiers),
    );

    let overlap = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &fixture_bytes_with_bounds(
            "Requests",
            "Requests",
            "0.001",
            "0.0005",
            ("0", "101"),
            ("100", "Inf"),
        ),
    );
    assert_eq!(overlap, Err(OfferListError::InvalidRange));

    let ordered = indexed("Requests", "Requests", "0.001", "0.0005");
    let mut reversed = tiers(&ordered);
    reversed.reverse();
    assert_eq!(
        price_tiered_usage(&reversed, quantity(Unit::Requests, "150")),
        Err(TieredPriceError::DiscontinuousTiers),
    );
}

#[test]
fn monthly_storage_units_remain_distinct_and_recover_after_mismatch() {
    let iops = indexed("IOPS-Mo", "IOPS-Mo", "0.001", "0.0005");
    let iops_tiers = tiers(&iops);
    let monthly_iops = price_tiered_usage(&iops_tiers, quantity(Unit::MonthlyIOPS, "150"))
        .expect("monthly IOPS rates price monthly IOPS usage");
    assert_eq!(monthly_iops.total().scaled_units(), 1_250_000_000);
    assert_eq!(
        price_tiered_usage(&iops_tiers, quantity(Unit::IOPS, "150")),
        Err(TieredPriceError::UnitMismatch),
    );
    assert_eq!(
        price_tiered_usage(&iops_tiers, quantity(Unit::MonthlyThroughput, "150")),
        Err(TieredPriceError::UnitMismatch),
    );
    assert_eq!(
        price_tiered_usage(&iops_tiers, quantity(Unit::MonthlyIOPS, "150"))
            .expect("valid replay recovers after mismatched use")
            .total()
            .scaled_units(),
        1_250_000_000,
    );

    let throughput = indexed("MBps-Mo", "MBps-Mo", "0.001", "0.0005");
    let throughput_tiers = tiers(&throughput);
    assert_eq!(
        price_tiered_usage(&throughput_tiers, quantity(Unit::MonthlyThroughput, "150"))
            .expect("monthly throughput rates price monthly throughput usage")
            .total()
            .scaled_units(),
        1_250_000_000,
    );
    assert_eq!(
        price_tiered_usage(&throughput_tiers, quantity(Unit::Throughput, "150")),
        Err(TieredPriceError::UnitMismatch),
    );
    assert_eq!(
        price_tiered_usage(&throughput_tiers, quantity(Unit::MonthlyIOPS, "150")),
        Err(TieredPriceError::UnitMismatch),
    );
    assert_eq!(
        price_tiered_usage(&throughput_tiers, quantity(Unit::MonthlyThroughput, "150"))
            .expect("valid monthly throughput replay recovers after mismatches")
            .total()
            .scaled_units(),
        1_250_000_000,
    );
}

#[test]
fn unit_mismatch_is_rejected_and_valid_replay_recovers_without_stale_price() {
    let valid_index = indexed("Requests", "Requests", "0.001", "0.0005");
    let valid_tiers = tiers(&valid_index);
    assert_eq!(
        price_tiered_usage(&valid_tiers, quantity(Unit::Requests, "150"))
            .expect("valid usage prices")
            .total()
            .scaled_units(),
        1_250_000_000,
    );

    assert_eq!(
        price_tiered_usage(&valid_tiers, quantity(Unit::Hours, "150")),
        Err(TieredPriceError::UnitMismatch),
    );
    let replay = price_tiered_usage(&valid_tiers, quantity(Unit::Requests, "150"))
        .expect("rejected request does not affect a subsequent calculation");
    assert_eq!(replay.total().scaled_units(), 1_250_000_000);
    assert_eq!(replay.charges()[0].rate().dimension_code(), FIRST_CODE);
}

#[test]
fn malformed_tier_sequences_are_rejected_and_zero_usage_is_known_zero() {
    let gap = indexed("Requests", "Requests", "0.001", "0.0005");
    let gap_rates = [resolved(&gap, FIRST_CODE, 0)];
    assert_eq!(
        price_tiered_usage(&gap_rates, quantity(Unit::Requests, "150")),
        Err(TieredPriceError::NoApplicableTier),
    );

    let mismatch = indexed("Requests", "Hrs", "0.001", "0.0005");
    assert_eq!(
        price_tiered_usage(&tiers(&mismatch), quantity(Unit::Requests, "150")),
        Err(TieredPriceError::UnitMismatch),
    );

    let complete = indexed("Requests", "Requests", "0.001", "0.0005");
    let zero = price_tiered_usage(&tiers(&complete), quantity(Unit::Requests, "0"))
        .expect("zero observed requests with a known schedule prices to zero");
    assert_eq!(zero.total(), Money::new(0, Currency::USD));
    assert!(zero.charges().is_empty());
}

fn numeric_tier_item_index([first, second, third]: [&str; 3], mixed: bool) -> PriceIndex {
    let mut terms = Map::new();
    let tiers = [
        ("TERM0", "0", "2", "0.001", first),
        ("TERM2", "2", "10", "0.0008", second),
        ("TERM10", "10", "Inf", "0.0005", third),
    ];
    let foreign = mixed.then_some(("ALTERNATE", "0", "Inf", "2", "GB-Mo"));
    for (term_code, begin, end, amount, unit) in tiers.into_iter().chain(foreign) {
        let code = format!("{SKU}.{term_code}.SharedRate");
        terms.insert(
            format!("{SKU}.{term_code}"),
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "lexical order differs from numeric tiers",
                    "unit": unit,
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "regionCode": REGION,
            "servicecode": SERVICE
        }}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))
    .expect("numeric tier fixture serializes");
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &bytes,
    )
    .expect("lexically ordered tier fixture is valid")
}

#[test]
fn item_quote_orders_numeric_tier_bounds_instead_of_lexical_rate_codes() {
    let index = numeric_tier_item_index(["Requests"; 3], false);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidates = [RateCandidate {
        sku: SKU,
        dimension_code: "AIP03-SKU.TERM0.SharedRate",
    }];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE,
        dimensions: &ITEM_DIMENSIONS,
        candidates: &candidates,
        term_attributes: &[("purchaseOption", "Standard")],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: instant("2025-06-01T00:00:00Z"),
        tier: 0,
    };
    let priced = price_item_tiered_quantity(&index, query, quantity(Unit::Requests, "12"))
        .expect("numeric tier bounds sort independently of lexical dimension codes");
    assert_eq!(
        priced.priced().total(),
        Money::new(94_000_000, Currency::USD)
    );
    assert_eq!(priced.priced().charges().len(), 3);
    assert_eq!(priced.priced().charges()[0].rate().begin_range(), "0");
    assert_eq!(
        priced.priced().charges()[0].quantity().scaled_units(),
        20_000_000_000
    );
    assert_eq!(priced.priced().charges()[1].rate().begin_range(), "2");
    assert_eq!(
        priced.priced().charges()[1].quantity().scaled_units(),
        80_000_000_000
    );
    assert_eq!(priced.priced().charges()[2].rate().begin_range(), "10");
    assert_eq!(
        priced.priced().charges()[2].quantity().scaled_units(),
        20_000_000_000
    );
}

#[test]
fn item_quote_ignores_foreign_unit_schedule_and_keeps_hour_alias_tiers() {
    let index = numeric_tier_item_index(["Hrs", "Hours", "Hrs"], true);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let foreign_code = "AIP03-SKU.ALTERNATE.SharedRate";
    let hour_code = "AIP03-SKU.TERM0.SharedRate";
    let candidates = [
        RateCandidate {
            sku: SKU,
            dimension_code: foreign_code,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: hour_code,
        },
    ];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE,
        dimensions: &ITEM_DIMENSIONS,
        candidates: &candidates,
        term_attributes: &[("purchaseOption", "Standard")],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: instant("2025-06-01T00:00:00Z"),
        tier: 0,
    };
    let capacity = price_item_tiered_quantity(&index, query, quantity(Unit::GBMonth, "12"))
        .expect("the alternate unit schedule is independently quotable");
    assert_eq!(
        capacity.priced().total(),
        Money::new(240_000_000_000, Currency::USD)
    );
    let hours = price_item_tiered_quantity(&index, query, quantity(Unit::Hours, "12"))
        .expect("the earlier foreign candidate must not shadow any hour tier");
    assert_eq!(
        hours.priced().total(),
        Money::new(94_000_000, Currency::USD)
    );
    assert!(
        hours
            .priced()
            .charges()
            .iter()
            .map(|charge| charge.rate().unit())
            .eq(["Hrs", "Hours", "Hrs"])
    );
}

fn different_tier_identities_bytes() -> Vec<u8> {
    let mut terms = Map::new();
    for (term_code, suffix, begin, end, amount) in [
        ("TERM1", "SharedRate", "0", "100", "0.001"),
        ("TERM2", "UnrelatedRate", "100", "Inf", "0.0005"),
    ] {
        let code = format!("{SKU}.{term_code}.{suffix}");
        terms.insert(
            format!("{SKU}.{term_code}"),
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "rate identity regression",
                    "unit": "Requests",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {"regionCode": REGION}}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))
    .expect("different-identity offer serializes")
}

#[test]
fn different_normalized_rate_identities_cannot_form_one_tier_schedule() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("region fixture is valid"),
        &different_tier_identities_bytes(),
    )
    .expect("different rate identities ingest independently");
    let unrelated_code = format!("{SKU}.TERM2.UnrelatedRate");
    let unrelated = resolved_dimension(&index, &unrelated_code, 100, "2025-06-01T00:00:00Z");
    assert_eq!(
        price_tiered_usage(
            &[resolved(&index, FIRST_CODE, 0), unrelated],
            quantity(Unit::Requests, "150")
        ),
        Err(TieredPriceError::MixedRateIdentities),
    );
}

#[test]
fn resolved_rates_from_different_sources_cannot_form_one_tiered_price() {
    let first = indexed("Requests", "Requests", "0.001", "0.0005");
    let second = indexed("Requests", "Requests", "0.001", "0.0005");
    let foreign = [
        resolved(&first, FIRST_CODE, 0),
        resolved(&second, SECOND_CODE, 100),
    ];
    assert_eq!(
        price_tiered_usage(&foreign, quantity(Unit::Requests, "150")),
        Err(TieredPriceError::MixedSources),
    );
}

#[test]
fn tier_arithmetic_reports_overflow_instead_of_wrapping() {
    let index = indexed(
        "Requests",
        "Requests",
        "17014118346046923173168730371.5884105727",
        "0.0005",
    );
    let one_rate = [resolved(&index, FIRST_CODE, 0)];
    assert_eq!(
        price_tiered_usage(&one_rate, quantity(Unit::Requests, "200")),
        Err(TieredPriceError::Price(PriceError::Overflow)),
    );
}
