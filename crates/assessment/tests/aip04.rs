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

use inventory_assessment::prices::{
    p01::{Currency, DecimalScaled, Money, PriceError, Unit, UsageQuantity},
    p02::{OfferListError, PriceIndex, PriceInstant, ingest_offer_file},
    p03::TieredPriceError,
    p04::{
        EC2_FAMILY, Ec2PriceError, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy,
        price_ec2_hours,
    },
    quote::{ItemPricingError, ItemRateQuery, RateCandidate, price_item_tiered_quantity},
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use serde_json::{Value, json};

const EARLY: &str = "2026-01-01T00:00:00Z";
const LATE: &str = "2026-02-01T00:00:00Z";
const PUBLICATION: &str = "2026-03-01T00:00:00Z";
const SKU_LINUX: &str = "SYNEC2LINUX";
const SKU_WINDOWS: &str = "SYNEC2WINDOWS";

fn parse_region(value: &str) -> Result<Region, Box<dyn std::error::Error>> {
    Ok(Region::parse(value)?)
}

fn stage<T, E: std::fmt::Display>(
    result: Result<T, E>,
    label: &str,
) -> Result<T, Box<dyn std::error::Error>> {
    result.map_err(|error| std::io::Error::other(format!("{label}: {error}")).into())
}

fn assert_malformed_json_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let region = stage(parse_region("us-east-1"), "parse malformed-input region")?;
    let malformed = ingest_offer_file(Partition::Aws, region, b"{");
    assert!(
        matches!(malformed, Err(OfferListError::Malformed)),
        "malformed JSON ingestion should be Malformed; got {malformed:?}"
    );
    Ok(())
}

fn assert_zero_hours_before_first_rate_is_unpriced(
    region: &Region,
) -> Result<(), Box<dyn std::error::Error>> {
    let future_index = stage(
        index(false, Some(EC2_FAMILY), false),
        "ingest future-dated offer",
    )?;
    let query = stage(
        query_quantity(
            region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            0,
            "2025-12-15T00:00:00Z",
        ),
        "build before-effective-date zero-hour query",
    )?;
    assert!(matches!(
        price_ec2_hours(&future_index, query),
        Err(Ec2PriceError::Unpriced),
    ));
    Ok(())
}

fn term(sku: &str, code: &str, date: &str, price: &str) -> Value {
    let dimension = format!("{sku}.{code}.hourly");
    json!({
        "sku": sku, "offerTermCode": code, "effectiveDate": date,
        "termAttributes": {}, "priceDimensions": {(dimension.clone()): {
            "rateCode": dimension, "description": "EC2 on demand",
            "unit": "Hrs", "beginRange": "0", "endRange": "Inf",
            "appliesTo": [], "pricePerUnit": {"USD": price}
        }}
    })
}

fn product(sku: &str, os: &str, license: &str, family: Option<&str>) -> Value {
    let mut value = json!({"sku": sku, "attributes": {
        "instanceType": "syn.small", "operatingSystem": os,
        "platform": if os == "Linux" { "NA" } else { "Windows" },
        "regionCode": "us-east-1", "tenancy": "Shared",
        "licenseModel": license, "servicecode": "AmazonEC2"
    }});
    if let Some(present_family) = family {
        value["productFamily"] = json!(present_family);
    }
    value
}

fn document(ambiguous: bool, family: Option<&str>, conflicting: bool) -> Value {
    let mut products = serde_json::Map::new();
    products.insert(
        SKU_LINUX.into(),
        product(SKU_LINUX, "Linux", "No License required", family),
    );
    products.insert(
        SKU_WINDOWS.into(),
        product(SKU_WINDOWS, "Windows", "License included", family),
    );
    if ambiguous {
        products.insert(
            "SYNEC2LINUXALT".into(),
            product("SYNEC2LINUXALT", "Linux", "No License required", family),
        );
    }
    if conflicting {
        let conflict = product("SYNEC2LICENSECONFLICT", "Linux", "License included", family);
        products.insert("SYNEC2LICENSECONFLICT".into(), conflict);
    }
    let mut terms = serde_json::Map::new();
    for (sku, early, late) in [
        (SKU_LINUX, "0.1000000000", "0.1500000000"),
        (SKU_WINDOWS, "0.2000000000", "0.2500000000"),
        ("SYNEC2LINUXALT", "0.1100000000", "0.1600000000"),
        ("SYNEC2LICENSECONFLICT", "0.1200000000", "0.1700000000"),
    ] {
        if products.contains_key(sku) {
            terms.insert(
                sku.into(),
                json!({
                    format!("{sku}.EARLY"): term(sku, "EARLY", EARLY, early),
                    format!("{sku}.LATE"): term(sku, "LATE", LATE, late)
                }),
            );
        }
    }
    json!({"formatVersion":"v1.0", "publicationDate":PUBLICATION,
        "products": products, "terms":{"OnDemand":terms}})
}

fn index(
    ambiguous: bool,
    family: Option<&str>,
    conflicting: bool,
) -> Result<inventory_assessment::prices::p02::PriceIndex, Box<dyn std::error::Error>> {
    let bytes = serde_json::to_vec(&document(ambiguous, family, conflicting))?;
    Ok(ingest_offer_file(
        Partition::Aws,
        parse_region("us-east-1")?,
        &bytes,
    )?)
}

fn numeric_tier_index_with_zero_spelling(
    begin: &str,
) -> Result<PriceIndex, Box<dyn std::error::Error>> {
    numeric_tier_index_with_schedule(begin, true, "0.1000000000")
}

fn numeric_tier_index_with_schedule(
    begin: &str,
    include_open_tier: bool,
    zero_rate: &str,
) -> Result<PriceIndex, Box<dyn std::error::Error>> {
    let mut tiers = serde_json::Map::new();
    for (term_code, tier_begin, end, price) in [
        ("ZERO", begin, "2", zero_rate),
        ("TEN", "10", "Inf", "0.3000000000"),
        ("TWO", "2", "10", "0.2000000000"),
    ] {
        if term_code == "TEN" && !include_open_tier {
            continue;
        }
        let term_key = format!("{SKU_LINUX}.{term_code}");
        let dimension = format!("{term_key}.hourly");
        tiers.insert(
            term_key.clone(),
            json!({
                "sku": SKU_LINUX,
                "offerTermCode": term_code,
                "effectiveDate": EARLY,
                "termAttributes": {},
                "priceDimensions": {(dimension.clone()): {
                    "rateCode": dimension.clone(),
                    "description": "EC2 progressive hourly rate",
                    "unit": "Hrs",
                    "beginRange": tier_begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": price}
                }}
            }),
        );
    }
    let document = json!({
        "formatVersion": "v1.0",
        "publicationDate": PUBLICATION,
        "products": {(SKU_LINUX): product(SKU_LINUX, "Linux", "No License required", Some(EC2_FAMILY))},
        "terms": {"OnDemand": {(SKU_LINUX): tiers}}
    });
    Ok(ingest_offer_file(
        Partition::Aws,
        parse_region("us-east-1")?,
        &serde_json::to_vec(&document)?,
    )?)
}

fn numeric_tier_index() -> Result<PriceIndex, Box<dyn std::error::Error>> {
    numeric_tier_index_with_zero_spelling("0")
}

fn quote_tier_total(
    index: &PriceIndex,
    region: &Region,
    hours: i128,
) -> Result<Money, Box<dyn std::error::Error>> {
    let dimension_code = format!("{SKU_LINUX}.ZERO.hourly");
    let candidate = RateCandidate {
        sku: SKU_LINUX,
        dimension_code: &dimension_code,
    };
    let dimensions = [
        ("instanceType", "syn.small"),
        ("operatingSystem", "Linux"),
        ("platform", "NA"),
        ("regionCode", region.as_str()),
        ("tenancy", "Shared"),
        ("licenseModel", "No License required"),
        ("servicecode", "AmazonEC2"),
    ];
    let query = item_tier_query(
        region,
        &candidate,
        &dimensions,
        PriceInstant::parse("2026-01-15T00:00:00Z")?,
    );
    let scaled_hours = hours
        .checked_mul(10_000_000_000)
        .ok_or(PriceError::Overflow)?;
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(scaled_hours))?;
    Ok(price_item_tiered_quantity(index, query, quantity)?
        .priced()
        .total())
}

fn item_tier_query<'a>(
    region: &'a Region,
    candidate: &'a RateCandidate<'a>,
    dimensions: &'a [(&'a str, &'a str)],
    at: PriceInstant,
) -> ItemRateQuery<'a> {
    ItemRateQuery {
        partition: Partition::Aws,
        region,
        service_code: "AmazonEC2",
        dimensions,
        candidates: std::slice::from_ref(candidate),
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at,
        tier: 0,
    }
}

fn query_quantity<'a>(
    region: &'a Region,
    os: OperatingSystem,
    license: LicenseModel,
    tenancy: Tenancy,
    hours: i128,
    at: &str,
) -> Result<Ec2Query<'a>, Box<dyn std::error::Error>> {
    let amount = hours
        .checked_mul(10_000_000_000)
        .ok_or(PriceError::Overflow)?;
    query_scaled(
        region,
        os,
        license,
        tenancy,
        DecimalScaled::from_scaled(amount),
        at,
    )
}

fn assert_wrong_unit_is_rejected(region: &Region) -> Result<(), Box<dyn std::error::Error>> {
    let query = stage(
        query_scaled(
            region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            DecimalScaled::from_scaled(1_000_000_000),
            "2026-01-15T00:00:00Z",
        ),
        "build wrong-unit query",
    )?;
    let index = offer_with_linux_early_unit(region, "GB-Mo", "bad unit")?;
    let result = price_ec2_hours(&index, query);
    assert!(
        matches!(result, Err(Ec2PriceError::UnitMismatch)),
        "wrong-unit pricing should be UnitMismatch; got {result:?}"
    );
    Ok(())
}

fn offer_with_linux_early_unit(
    region: &Region,
    unit: &str,
    description: &str,
) -> Result<PriceIndex, Box<dyn std::error::Error>> {
    let mut offer = document(false, Some(EC2_FAMILY), false);
    let term_key = format!("{SKU_LINUX}.EARLY");
    let dimension_code = format!("{term_key}.hourly");
    let dimensions = offer
        .get_mut("terms")
        .and_then(|terms| terms.get_mut("OnDemand"))
        .and_then(|terms| terms.get_mut(SKU_LINUX))
        .and_then(|terms| terms.get_mut(&term_key))
        .and_then(|term| term.get_mut("priceDimensions"))
        .ok_or("valid offer is missing Linux early price dimensions")?;
    let dimension = dimensions
        .get_mut(&dimension_code)
        .ok_or("valid offer is missing Linux early hourly dimension")?;
    *dimension
        .get_mut("unit")
        .ok_or("hourly dimension has no unit")? = json!(unit);
    *dimension
        .get_mut("description")
        .ok_or("hourly dimension has no description")? = json!(description);
    let offer_bytes = stage(serde_json::to_vec(&offer), "serialize unit-variant offer")?;
    let ingest_region = stage(parse_region(region.as_str()), "parse unit-variant region")?;
    stage(
        ingest_offer_file(Partition::Aws, ingest_region, &offer_bytes),
        "ingest unit-variant offer",
    )
}
fn query_scaled<'a>(
    region: &'a Region,
    os: OperatingSystem,
    license: LicenseModel,
    tenancy: Tenancy,
    amount: DecimalScaled,
    at: &str,
) -> Result<Ec2Query<'a>, Box<dyn std::error::Error>> {
    Ok(Ec2Query {
        partition: Partition::Aws,
        family: EC2_FAMILY,
        instance_type: "syn.small",
        platform: match os {
            OperatingSystem::Linux => Platform::Linux,
            OperatingSystem::Windows => Platform::Windows,
        },
        region,
        operating_system: os,
        tenancy,
        license_model: license,
        hours: UsageQuantity::new(Unit::Hours, amount)?,
        currency: Currency::USD,
        at: PriceInstant::parse(at)?,
    })
}

#[test]
fn ingested_linux_and_windows_prices_differ_then_ambiguous_license_fails_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let region = parse_region("us-east-1")?;
    let valid = index(false, Some(EC2_FAMILY), false)?;
    let mut wrong_platform_query = query_scaled(
        &region,
        OperatingSystem::Linux,
        LicenseModel::NoLicenseRequired,
        Tenancy::Shared,
        DecimalScaled::from_scaled(24 * 10_000_000_000),
        "2026-01-15T00:00:00Z",
    )?;
    wrong_platform_query.platform = Platform::Windows;
    let wrong_platform = price_ec2_hours(&valid, wrong_platform_query);
    assert!(matches!(
        wrong_platform,
        Err(Ec2PriceError::MissingOperatingSystem)
    ));
    let linux = price_ec2_hours(
        &valid,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            24,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    let windows = price_ec2_hours(
        &valid,
        query_quantity(
            &region,
            OperatingSystem::Windows,
            LicenseModel::LicenseIncluded,
            Tenancy::Shared,
            24,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    assert_eq!(linux.amount(), Money::new(24_000_000_000, Currency::USD));
    assert_eq!(windows.amount(), Money::new(48_000_000_000, Currency::USD));
    assert_ne!(linux.amount(), windows.amount());
    assert_eq!(linux.offer().product_family(), Some(EC2_FAMILY));

    let conflicting_license = index(false, Some(EC2_FAMILY), true)?;
    assert!(matches!(
        price_ec2_hours(
            &conflicting_license,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                24,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::AmbiguousLicensing),
    ));
    let license_recovery = price_ec2_hours(
        &valid,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            24,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    assert_eq!(license_recovery.amount(), linux.amount());

    let ambiguous = index(true, Some(EC2_FAMILY), false)?;
    assert!(matches!(
        price_ec2_hours(
            &ambiguous,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                24,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::AmbiguousProduct),
    ));
    let recovered = price_ec2_hours(
        &valid,
        query_quantity(
            &region,
            OperatingSystem::Windows,
            LicenseModel::LicenseIncluded,
            Tenancy::Shared,
            24,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    assert_eq!(recovered.amount(), windows.amount());
    Ok(())
}

#[test]
fn missing_family_conflicting_license_and_tenancy_are_not_priced()
-> Result<(), Box<dyn std::error::Error>> {
    let region = parse_region("us-east-1")?;
    let wrong_partition = Ec2Query {
        partition: inventory_fleet_core::Partition::AwsCn,
        ..query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            1,
            "2026-01-15T00:00:00Z",
        )?
    };
    assert!(matches!(
        price_ec2_hours(&index(false, Some(EC2_FAMILY), false)?, wrong_partition),
        Err(Ec2PriceError::ScopeMismatch),
    ));
    let absent_family = index(false, None, false)?;
    assert!(matches!(
        price_ec2_hours(
            &absent_family,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                1,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::MissingFamily),
    ));
    let contradictory = index(false, Some(EC2_FAMILY), true)?;
    assert!(matches!(
        price_ec2_hours(
            &contradictory,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                1,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::AmbiguousLicensing),
    ));
    assert!(matches!(
        price_ec2_hours(
            &index(false, Some(EC2_FAMILY), false)?,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Dedicated,
                1,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::UnsupportedTenancy),
    ));
    let wrong_region = parse_region("us-west-2")?;
    assert!(matches!(
        price_ec2_hours(
            &index(false, Some(EC2_FAMILY), false)?,
            query_quantity(
                &wrong_region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                1,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::ScopeMismatch),
    ));
    Ok(())
}

#[test]
fn progressive_tiers_sort_numeric_bounds_and_price_real_ec2_usage()
-> Result<(), Box<dyn std::error::Error>> {
    let region = parse_region("us-east-1")?;
    let index = numeric_tier_index()?;
    assert_eq!(
        quote_tier_total(&index, &region, 0)?,
        Money::new(0, Currency::USD)
    );
    assert_eq!(
        quote_tier_total(&index, &region, 2)?,
        Money::new(2_000_000_000, Currency::USD)
    );
    assert_eq!(
        quote_tier_total(&index, &region, 10)?,
        Money::new(18_000_000_000, Currency::USD)
    );
    let total_twelve = quote_tier_total(&index, &region, 12)?;
    assert_eq!(total_twelve, Money::new(24_000_000_000, Currency::USD));
    let decimal_zero_index = numeric_tier_index_with_zero_spelling("0.0")?;
    assert_eq!(
        quote_tier_total(&decimal_zero_index, &region, 12)?,
        total_twelve
    );
    let decimal_anchor = price_ec2_hours(
        &decimal_zero_index,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            12,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    assert_eq!(decimal_anchor.amount(), total_twelve);
    let caller_price = price_ec2_hours(
        &index,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            12,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    assert_eq!(caller_price.amount(), total_twelve);
    assert_eq!(caller_price.offer().sku(), SKU_LINUX);

    Ok(())
}

#[test]
fn ec2_price_caller_observes_progressive_tier_boundaries() -> Result<(), Box<dyn std::error::Error>>
{
    let region = parse_region("us-east-1")?;
    let index = numeric_tier_index()?;
    for (hours, expected) in [(0, 0), (2, 2_000_000_000), (10, 18_000_000_000)] {
        let result = price_ec2_hours(
            &index,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                hours,
                "2026-01-15T00:00:00Z",
            )?,
        )?;
        assert_eq!(result.amount(), Money::new(expected, Currency::USD));
        assert_eq!(result.offer().sku(), SKU_LINUX);
    }

    let overflow_index =
        numeric_tier_index_with_schedule("0", true, "17014118346046923173168730371.5884105727")?;
    let overflow_result = price_ec2_hours(
        &overflow_index,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            20_000_000_000,
            "2026-01-15T00:00:00Z",
        )?,
    );
    assert!(
        matches!(
            overflow_result,
            Err(Ec2PriceError::Tier(TieredPriceError::Price(
                PriceError::Overflow
            ))),
        ),
        "tier multiplication overflow should be reported by the public EC2 caller; got {overflow_result:?}"
    );

    let uncovered_index = numeric_tier_index_with_schedule("0", false, "0.1000000000")?;
    let uncovered_result = price_ec2_hours(
        &uncovered_index,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            12,
            "2026-01-15T00:00:00Z",
        )?,
    );
    assert!(
        matches!(
            uncovered_result,
            Err(Ec2PriceError::Tier(TieredPriceError::NoApplicableTier)),
        ),
        "incomplete tier schedule should be rejected with exact public error; got {uncovered_result:?}"
    );

    let recovered_price = price_ec2_hours(
        &index,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            12,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    assert_eq!(
        recovered_price.amount(),
        Money::new(24_000_000_000, Currency::USD)
    );
    assert_eq!(
        recovered_price.rate().dimension_code(),
        format!("{SKU_LINUX}.ZERO.hourly")
    );
    assert_eq!(
        recovered_price.rate().amount(),
        Money::new(1_000_000_000, Currency::USD)
    );
    assert_eq!(recovered_price.offer().sku(), SKU_LINUX);
    assert_eq!(recovered_price.source(), &index);
    Ok(())
}

proptest! {
    #[test]
    fn progressive_prices_follow_numeric_tier_boundaries(hours in 0_i128..=100_i128) {
        let region = Region::parse("us-east-1").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let index = numeric_tier_index().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let tiered_total = quote_tier_total(&index, &region, hours)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let first = hours.min(2);
        let second = hours.saturating_sub(2).max(0).min(8);
        let third = hours.saturating_sub(10).max(0);
        prop_assert_eq!(
            tiered_total.scaled_units(),
            first * 1_000_000_000 + second * 2_000_000_000 + third * 3_000_000_000,
        );
        let caller = price_ec2_hours(
            &index,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                hours,
                "2026-01-15T00:00:00Z",
            ).map_err(|error| TestCaseError::fail(error.to_string()))?,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(caller.amount().scaled_units(), tiered_total.scaled_units());
        prop_assert_eq!(caller.rate().begin_range(), "0");
        prop_assert_eq!(caller.rate().amount().scaled_units(), 1_000_000_000);
        prop_assert_eq!(caller.rate().dimension_code(), format!("{SKU_LINUX}.ZERO.hourly"));
    }
}

#[test]
fn zero_hours_requires_a_known_dated_rate_and_preserves_provenance()
-> Result<(), Box<dyn std::error::Error>> {
    let region = stage(parse_region("us-east-1"), "parse region")?;
    let book = stage(
        index(false, Some(EC2_FAMILY), false),
        "ingest baseline offer",
    )?;
    let zero_query = stage(
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            0,
            "2026-01-15T00:00:00Z",
        ),
        "build valid zero-hour query",
    )?;
    let zero = stage(
        price_ec2_hours(&book, zero_query),
        "price valid zero-hour query",
    )?;
    assert_eq!(zero.amount(), Money::new(0, Currency::USD));
    assert_eq!(zero.hourly_rate(), Money::new(1_000_000_000, Currency::USD));
    assert_eq!(zero.source().region(), &region);
    assert_eq!(
        (
            zero.rate_date().year(),
            zero.rate_date().month(),
            zero.rate_date().day()
        ),
        (2026, 1, 1)
    );
    let late_query = stage(
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            24,
            LATE,
        ),
        "build late-date query",
    )?;
    let late = stage(price_ec2_hours(&book, late_query), "price late-date query")?;
    assert_eq!(late.amount(), Money::new(36_000_000_000, Currency::USD));
    assert_eq!(
        (
            late.rate_date().year(),
            late.rate_date().month(),
            late.rate_date().day()
        ),
        (2026, 2, 1)
    );
    assert_malformed_json_is_rejected()?;
    assert_zero_hours_before_first_rate_is_unpriced(&region)?;
    assert_wrong_unit_is_rejected(&region)?;
    let negative_hours = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(-1));
    assert!(
        matches!(negative_hours, Err(PriceError::NegativeQuantity)),
        "negative hours must be rejected; got {negative_hours:?}"
    );
    Ok(())
}

#[test]
fn lowercase_hour_units_are_accepted_by_public_ec2_pricing()
-> Result<(), Box<dyn std::error::Error>> {
    let region = parse_region("us-east-1")?;
    let query = query_quantity(
        &region,
        OperatingSystem::Linux,
        LicenseModel::NoLicenseRequired,
        Tenancy::Shared,
        1,
        "2026-01-15T00:00:00Z",
    )?;
    let index = offer_with_linux_early_unit(&region, "hours", "EC2 on demand")?;
    let priced = price_ec2_hours(&index, query)?;
    assert_eq!(priced.amount(), Money::new(1_000_000_000, Currency::USD));
    assert_eq!(
        priced.hourly_rate(),
        Money::new(1_000_000_000, Currency::USD)
    );
    Ok(())
}

proptest! {
    #[test]
    fn linux_and_windows_hourly_costs_scale_exactly(hours in 0_i128..=1_000_000_i128) {
        let region = Region::parse("us-east-1").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let index = index(false, Some(EC2_FAMILY), false).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let linux_query = query_quantity(&region, OperatingSystem::Linux, LicenseModel::NoLicenseRequired, Tenancy::Shared, hours, "2026-01-15T00:00:00Z").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let windows_query = query_quantity(&region, OperatingSystem::Windows, LicenseModel::LicenseIncluded, Tenancy::Shared, hours, "2026-01-15T00:00:00Z").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let linux = price_ec2_hours(&index, linux_query).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let windows = price_ec2_hours(&index, windows_query).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(linux.amount().scaled_units(), hours * 1_000_000_000);
        prop_assert_eq!(windows.amount().scaled_units(), hours * 2_000_000_000);
        prop_assert_eq!(windows.amount().scaled_units(), linux.amount().scaled_units() * 2);
    }
}

#[test]
fn missing_and_mismatched_families_reject_then_recover_through_ingestion()
-> Result<(), Box<dyn std::error::Error>> {
    let region = parse_region("us-east-1")?;
    let missing = index(false, None, false)?;
    assert_eq!(
        missing
            .products()
            .first()
            .and_then(|offer| offer.product_family()),
        None,
    );
    assert!(matches!(
        price_ec2_hours(
            &missing,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                24,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::MissingFamily),
    ));
    let missing_offer_family = missing.products().first().ok_or("missing parsed product")?;
    assert_eq!(missing_offer_family.product_family(), None);
    let mismatched = index(false, Some("Database Instance"), false)?;
    assert_eq!(
        mismatched
            .products()
            .first()
            .and_then(|offer| offer.product_family()),
        Some("Database Instance"),
    );
    assert!(matches!(
        price_ec2_hours(
            &mismatched,
            query_quantity(
                &region,
                OperatingSystem::Linux,
                LicenseModel::NoLicenseRequired,
                Tenancy::Shared,
                24,
                "2026-01-15T00:00:00Z"
            )?
        ),
        Err(Ec2PriceError::MissingFamily),
    ));
    let restored = index(false, Some(EC2_FAMILY), false)?;
    let priced = price_ec2_hours(
        &restored,
        query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            24,
            "2026-01-15T00:00:00Z",
        )?,
    )?;
    assert_eq!(priced.amount(), Money::new(24_000_000_000, Currency::USD));
    Ok(())
}

#[test]
fn caller_quantity_types_reject_negative_usage_and_keep_hours_distinct()
-> Result<(), Box<dyn std::error::Error>> {
    assert!(matches!(
        UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(-1)),
        Err(PriceError::NegativeQuantity),
    ));
    let index = index(false, Some(EC2_FAMILY), false)?;
    let region = parse_region("us-east-1")?;
    let bytes = Ec2Query {
        hours: UsageQuantity::new(Unit::Bytes, DecimalScaled::from_scaled(10_000_000_000))?,
        ..query_quantity(
            &region,
            OperatingSystem::Linux,
            LicenseModel::NoLicenseRequired,
            Tenancy::Shared,
            1,
            "2026-01-15T00:00:00Z",
        )?
    };
    assert!(matches!(
        price_ec2_hours(&index, bytes),
        Err(Ec2PriceError::UnitMismatch)
    ));
    assert_eq!(
        UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(10_000_000_000))?.unit(),
        Unit::Hours,
    );
    Ok(())
}

fn add_source_attributes(product: &mut Value) {
    let attributes = product["attributes"]
        .as_object_mut()
        .expect("product attributes object");
    attributes.insert("capacitystatus".into(), json!("Used"));
    attributes.insert("physicalProcessor".into(), json!("Intel Xeon Platinum"));
    attributes.insert("vpc".into(), json!("VPC"));
}

#[test]
fn ec2_pricing_supports_rich_provider_attributes_and_keeps_exact_generic_matching()
-> Result<(), Box<dyn std::error::Error>> {
    let region = parse_region("us-east-1")?;
    let query = query_quantity(
        &region,
        OperatingSystem::Linux,
        LicenseModel::NoLicenseRequired,
        Tenancy::Shared,
        24,
        "2026-01-15T00:00:00Z",
    )?;

    let mut rich_document = document(false, Some(EC2_FAMILY), false);
    add_source_attributes(&mut rich_document["products"][SKU_LINUX]);
    let rich = ingest_offer_file(
        Partition::Aws,
        parse_region("us-east-1")?,
        &serde_json::to_vec(&rich_document)?,
    )?;
    assert_eq!(
        price_ec2_hours(&rich, query)?.amount(),
        Money::new(24_000_000_000, Currency::USD)
    );

    let mut ambiguous_document = document(true, Some(EC2_FAMILY), false);
    add_source_attributes(&mut ambiguous_document["products"][SKU_LINUX]);
    add_source_attributes(&mut ambiguous_document["products"]["SYNEC2LINUXALT"]);
    let ambiguous = ingest_offer_file(
        Partition::Aws,
        parse_region("us-east-1")?,
        &serde_json::to_vec(&ambiguous_document)?,
    )?;
    assert!(matches!(
        price_ec2_hours(&ambiguous, query),
        Err(Ec2PriceError::AmbiguousProduct)
    ));

    let dimension_code = format!("{SKU_LINUX}.EARLY.hourly");
    let candidate = RateCandidate {
        sku: SKU_LINUX,
        dimension_code: &dimension_code,
    };
    let dimensions = [
        ("instanceType", "syn.small"),
        ("operatingSystem", "Linux"),
        ("platform", "NA"),
        ("regionCode", region.as_str()),
        ("tenancy", "Shared"),
        ("licenseModel", "No License required"),
        ("servicecode", "AmazonEC2"),
    ];
    let item_query = item_tier_query(
        &region,
        &candidate,
        &dimensions,
        PriceInstant::parse("2026-01-15T00:00:00Z")?,
    );
    let hours = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(24_000_000_000))?;
    assert!(matches!(
        price_item_tiered_quantity(&rich, item_query, hours),
        Err(ItemPricingError::Selection(_))
    ));
    Ok(())
}
