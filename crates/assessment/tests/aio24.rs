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

use inventory_assessment::ops::calendar::MilestoneKind;
use inventory_assessment::ops::o24::{
    AssessmentInputError, ConditionalReason, EnrollmentState, ExtendedSupportAssessment,
    ExtendedSupportRequest, ExtendedSupportTier, MAX_SUPPORT_EVIDENCE_ID_BYTES, SupportEnrollment,
    SupportRateItem, SupportTierEvidence, SupportTierWindow, SupportUsageEvidence,
    SupportUsageSegment, SupportUsageWindow, assess_extended_support,
};
use inventory_assessment::ops::rds_exposure::{RdsDeployment, RdsDeploymentError};
use inventory_assessment::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, RdsMilestone, parse_rds_milestone,
};
use inventory_assessment::prices::p01::{
    Currency, DecimalScaled, Money, PriceDate, Unit, UsageQuantity,
};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p05::CUR_USAGE_TYPE_ATTRIBUTE;
use inventory_assessment::prices::quote::{
    ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, price_item_quantity,
    resolve_item_rate_for_quantity,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use serde_json::json;

macro_rules! check {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(format!(
                "assertion failed: `(left == right)`\n left: `{:?}`\nright: `{:?}`",
                left, right
            )
            .into());
        }
    }};
}

#[path = "aio24/version_lookup.rs"]
mod version_lookup;

const REGION: &str = "us-east-1";
const FIRST_USAGE: &str = "ExtendedSupport:Yr1-Yr2:MySQL5.7";
const THIRD_USAGE: &str = "ExtendedSupport:Yr3:MySQL5.7";
const FIRST_SKU: &str = "UMFCFZSDUDYBGTKN";
const THIRD_SKU: &str = "R7MU59ZFHN93NJAJ";

const FIRST_RATE: &str = "UMFCFZSDUDYBGTKN.JRTCKXETXF.6YS6EN2CT7";
const THIRD_RATE: &str = "R7MU59ZFHN93NJAJ.JRTCKXETXF.6YS6EN2CT7";
const SUPPORT_START: &str = "2024-03-01T00:00:00Z";
const CAPTURED_RDS_PRICES: &[u8] = include_bytes!("aio24/rds_us_east_1_20261218.json");

const FIRST_TIER_END: &str = "2026-03-01T00:00:00Z";
const SUPPORT_EXCLUSIVE_END: &str = "2029-07-01T00:00:00Z";

const FIRST_DIMENSIONS: [(&str, &str); 8] = [
    ("regionCode", REGION),
    ("servicecode", "AmazonRDS"),
    ("engineCode", "2"),
    ("databaseEngine", "MySQL"),
    ("engineMajorVersion", "5.7"),
    ("extendedSupportPricingYear", "Year 1, Year 2"),
    (CUR_USAGE_TYPE_ATTRIBUTE, FIRST_USAGE),
    ("operation", "CreateDBInstance:0002"),
];

const THIRD_DIMENSIONS: [(&str, &str); 8] = [
    ("regionCode", REGION),
    ("servicecode", "AmazonRDS"),
    ("engineCode", "2"),
    ("databaseEngine", "MySQL"),
    ("engineMajorVersion", "5.7"),
    ("extendedSupportPricingYear", "Year 3"),
    (CUR_USAGE_TYPE_ATTRIBUTE, THIRD_USAGE),
    ("operation", "CreateDBInstance:0002"),
];

const OFFICIAL_THIRD_DIMENSIONS: [(&str, &str); 11] = [
    ("regionCode", REGION),
    ("servicecode", "AmazonRDS"),
    ("location", "US East (N. Virginia)"),
    ("locationType", "AWS Region"),
    ("engineCode", "2"),
    ("databaseEngine", "MySQL"),
    (CUR_USAGE_TYPE_ATTRIBUTE, THIRD_USAGE),
    ("operation", "CreateDBInstance:0002"),
    ("engineMajorVersion", "5.7"),
    ("extendedSupportPricingYear", "Year 3"),
    ("servicename", "Amazon Relational Database Service"),
];

fn source_with_effective_dates(
    first_effective: &str,
    third_effective: &str,
) -> Result<Vec<u8>, serde_json::Error> {
    let product = |sku: &str, usage: &str, year: &str| {
        json!({
            "sku": sku,
            "attributes": {
                "regionCode": REGION,
                "servicecode": "AmazonRDS",
                "engineCode": "2",
                "databaseEngine": "MySQL",
                "engineMajorVersion": "5.7",
                "extendedSupportPricingYear": year,
                "usagetype": usage,
                "operation": "CreateDBInstance:0002"
            }
        })
    };
    let term = |sku: &str, rate: &str, effective: &str, amount: &str| {
        json!({
            "sku": sku,
            "offerTermCode": "JRTCKXETXF",
            "effectiveDate": effective,
            "termAttributes": {},
            "priceDimensions": {(rate): {
                "rateCode": rate,
                "description": "AWS RDS Extended Support vCPU-hour for MySQL 5.7",
                "unit": "vCPU-hour",
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": amount}
            }}
        })
    };
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-17T23:09:13Z",
        "products": {
            (FIRST_SKU): product(FIRST_SKU, FIRST_USAGE, "Year 1, Year 2"),
            (THIRD_SKU): product(THIRD_SKU, THIRD_USAGE, "Year 3")
        },
        "terms": {"OnDemand": {
            (FIRST_SKU): {(format!("{FIRST_SKU}.JRTCKXETXF")): term(FIRST_SKU, FIRST_RATE, first_effective, "0.1000000000")},
            (THIRD_SKU): {(format!("{THIRD_SKU}.JRTCKXETXF")): term(THIRD_SKU, THIRD_RATE, third_effective, "0.2000000000")}
        }}
    }))
}

fn price_index() -> Result<PriceIndex, Box<dyn std::error::Error>> {
    price_index_with_effective_dates("2024-03-01", "2026-03-01")
}

fn price_index_with_effective_dates(
    first_effective: &str,
    third_effective: &str,
) -> Result<PriceIndex, Box<dyn std::error::Error>> {
    let offer = source_with_effective_dates(first_effective, third_effective)?;
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &offer,
    )?)
}

fn deployment() -> Result<(ResourceKey, EngineId, EngineVersion), Box<dyn std::error::Error>> {
    Ok((
        ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse(REGION)?,
            kind: Kind::parse("AWS::RDS::DBInstance")?,
            id: ResourceId::parse("db-prod")?,
        },
        EngineId::parse("mysql")?,
        EngineVersion::parse("mysql", "5.7.44-RDS.20240208.R2")?,
    ))
}

fn deployment_ref<'a>(
    resource: &'a ResourceKey,
    engine: &'a EngineId,
    version: &'a EngineVersion,
) -> Result<RdsDeployment<'a>, RdsDeploymentError> {
    RdsDeployment::new(resource, engine, version)
}

fn instant(value: &str) -> Result<PriceInstant, Box<dyn std::error::Error>> {
    Ok(PriceInstant::parse(value)?)
}

fn vcpu_hours(value: &str) -> Result<UsageQuantity, Box<dyn std::error::Error>> {
    Ok(UsageQuantity::new(
        Unit::VcpuHours,
        DecimalScaled::parse(value)?,
    )?)
}

fn item<'a>(
    usage: &'static str,
    region: &'a Region,
) -> Result<SupportRateItem<'a>, AssessmentInputError> {
    let dimensions = match usage {
        FIRST_USAGE => &FIRST_DIMENSIONS,
        THIRD_USAGE => &THIRD_DIMENSIONS,
        _ => return Err(AssessmentInputError::ItemMismatch),
    };
    Ok(SupportRateItem {
        partition: Partition::Aws,
        region,
        dimensions,
        currency: Currency::USD,
    })
}

fn lifecycle_for_version(
    version: &'static str,
    standard_end: &'static str,
    extended_end: &'static str,
    standard_source: &'static str,
    extended_source: &'static str,
) -> Result<[RdsMilestone; 2], Box<dyn std::error::Error>> {
    Ok([
        parse_rds_milestone(&RdsCalendarRow {
            engine: "mysql",
            version,
            kind: MilestoneKind::StandardSupportEnd,
            date: standard_end,
            source_id: standard_source,
        })?,
        parse_rds_milestone(&RdsCalendarRow {
            engine: "mysql",
            version,
            kind: MilestoneKind::ExtendedSupportEnd,
            date: extended_end,
            source_id: extended_source,
        })?,
    ])
}

fn tier_windows(region: &Region) -> Result<[SupportTierWindow<'_>; 2], Box<dyn std::error::Error>> {
    Ok([
        SupportTierWindow::new(
            ExtendedSupportTier::YearsOneAndTwo,
            instant(SUPPORT_START)?,
            instant(FIRST_TIER_END)?,
            SupportTierEvidence {
                usage_type: FIRST_USAGE,
                source_id: "pricing-tier:1-2",
                item: item(FIRST_USAGE, region)?,
            },
        )?,
        SupportTierWindow::new(
            ExtendedSupportTier::YearThree,
            instant(FIRST_TIER_END)?,
            instant(SUPPORT_EXCLUSIVE_END)?,
            SupportTierEvidence {
                usage_type: THIRD_USAGE,
                source_id: "pricing-tier:3",
                item: item(THIRD_USAGE, region)?,
            },
        )?,
    ])
}

fn usage_segments<'a>(
    deployment: &'a RdsDeployment<'a>,
    windows: &'a [SupportTierWindow<'a>; 2],
) -> Result<[SupportUsageSegment<'a>; 3], Box<dyn std::error::Error>> {
    let _first = windows
        .first()
        .ok_or(AssessmentInputError::IncompleteCoverage)?;
    let third = windows
        .get(1)
        .ok_or(AssessmentInputError::IncompleteCoverage)?;
    Ok([
        SupportUsageSegment::new(
            deployment,
            instant("2027-01-01T00:00:00Z")?,
            instant("2027-01-01T02:00:00Z")?,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("4")?,
                tier_window: third,
                source_id: "usage:window:1a",
            },
        )?,
        SupportUsageSegment::new(
            deployment,
            instant("2027-01-01T02:00:00Z")?,
            instant("2027-01-01T05:00:00Z")?,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("6")?,
                tier_window: third,
                source_id: "usage:window:1b",
            },
        )?,
        SupportUsageSegment::new(
            deployment,
            instant("2027-01-01T05:00:00Z")?,
            instant("2027-01-01T06:00:00Z")?,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: third,
                source_id: "usage:window:2",
            },
        )?,
    ])
}

fn with_fixture<T>(
    run: impl FnOnce(Fixture<'_>) -> Result<T, Box<dyn std::error::Error>>,
) -> Result<T, Box<dyn std::error::Error>> {
    let index = price_index()?;
    let (resource, engine, version) = deployment()?;
    let deployment = deployment_ref(&resource, &engine, &version)
        .map_err(|error| std::io::Error::other(format!("invalid fixture deployment: {error:?}")))?;
    let region = Region::parse(REGION)?;
    let lifecycle = lifecycle_for_version(
        "5.7",
        "2024-02-29",
        "2029-06-30",
        "calendar:mysql57-standard",
        "calendar:mysql57-extended",
    )?;
    let enrollment =
        SupportEnrollment::new(&deployment, EnrollmentState::Enrolled, "support:db-prod")?;
    let windows = tier_windows(&region)?;
    let segments = usage_segments(&deployment, &windows)?;
    let usage_window = SupportUsageWindow::new(
        instant("2027-01-01T00:00:00Z")?,
        instant("2027-01-01T06:00:00Z")?,
    )?;
    run(Fixture {
        index: &index,
        deployment: &deployment,
        lifecycle: &lifecycle,
        enrollment,
        windows: &windows,
        usage_window,
        segments: &segments,
    })
}

struct Fixture<'a> {
    index: &'a PriceIndex,
    deployment: &'a RdsDeployment<'a>,
    lifecycle: &'a [RdsMilestone; 2],
    enrollment: SupportEnrollment<'a>,
    windows: &'a [SupportTierWindow<'a>; 2],
    usage_window: SupportUsageWindow,
    segments: &'a [SupportUsageSegment<'a>; 3],
}

fn request<'input, 'data: 'input>(
    fixture: &Fixture<'data>,
    enrollment: SupportEnrollment<'data>,
    segments: &'input [SupportUsageSegment<'data>],
) -> ExtendedSupportRequest<'input> {
    ExtendedSupportRequest {
        deployment: fixture.deployment,
        lifecycle: fixture.lifecycle,
        enrollment,
        tier_windows: fixture.windows,
        usage_window: fixture.usage_window,
        segments,
        index: fixture.index,
    }
}

#[test]
fn caller_prices_actual_extended_support_skus_with_provenance()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let result =
            assess_extended_support(request(&fixture, fixture.enrollment, fixture.segments))?;
        let ExtendedSupportAssessment::Charged(cost) = result else {
            return Err("expected a charge".into());
        };
        let [first, second, third] = cost.charges() else {
            return Err("expected three charges".into());
        };
        check_eq!(cost.total(), Money::new(22_000_000_000, Currency::USD));
        check_eq!(first.total, Money::new(8_000_000_000, Currency::USD));
        check_eq!(second.total, Money::new(12_000_000_000, Currency::USD));
        check_eq!(third.total, Money::new(2_000_000_000, Currency::USD));
        check_eq!(first.sku, THIRD_SKU);
        check_eq!(second.sku, THIRD_SKU);
        check_eq!(third.sku, THIRD_SKU);
        check_eq!(first.rate_code, THIRD_RATE);
        check_eq!(second.rate_code, THIRD_RATE);
        check_eq!(first.rate_source_sha256, second.rate_source_sha256);
        check_eq!(third.rate_source_sha256, first.rate_source_sha256);
        check_eq!(first.rate_effective_start, instant("2026-03-01T00:00:00Z")?);
        check_eq!(
            second.rate_effective_start,
            instant("2026-03-01T00:00:00Z")?
        );
        check_eq!(first.rate_effective_end, None);
        check_eq!(third.rate_effective_end, None);
        check_eq!(first.usage_type, THIRD_USAGE);
        check_eq!(third.usage_type, THIRD_USAGE);
        check_eq!(first.rate_source_date, PriceDate::parse("2026-12-17")?);
        check_eq!(second.rate_source_date, PriceDate::parse("2026-12-17")?);
        check_eq!(third.rate_source_date, PriceDate::parse("2026-12-17")?);
        check_eq!(third.rate_effective_start, instant("2026-03-01T00:00:00Z")?);
        check_eq!(first.vcpu_hours, vcpu_hours("4")?);
        check_eq!(second.vcpu_hours, vcpu_hours("6")?);
        check_eq!(third.vcpu_hours, vcpu_hours("1")?);
        check_eq!(first.enrollment_source_id, "support:db-prod");
        check_eq!(
            first.lifecycle_source_ids,
            ["calendar:mysql57-standard", "calendar:mysql57-extended"]
        );
        check_eq!(third.tier_source_id, "pricing-tier:3");
        check_eq!(third.usage_source_id, "usage:window:2");
        Ok(())
    })
}

#[test]
fn captured_official_rds_year_three_rate_prices_with_source_provenance()
-> Result<(), Box<dyn std::error::Error>> {
    let index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, CAPTURED_RDS_PRICES)?;
    check_eq!(index.publication_timestamp(), "2026-12-18T17:57:24Z");
    check_eq!(index.source_date(), PriceDate::parse("2026-12-18")?);

    let (resource, engine, version) = deployment()?;
    let deployment = deployment_ref(&resource, &engine, &version)
        .map_err(|error| std::io::Error::other(format!("invalid fixture deployment: {error:?}")))?;
    let region = Region::parse(REGION)?;
    let lifecycle = lifecycle_for_version(
        "5.7",
        "2024-02-29",
        "2029-06-30",
        "calendar:mysql57-standard",
        "calendar:mysql57-extended",
    )?;
    let enrollment =
        SupportEnrollment::new(&deployment, EnrollmentState::Enrolled, "support:db-prod")?;
    let official_third_item = SupportRateItem {
        partition: Partition::Aws,
        region: &region,
        dimensions: &OFFICIAL_THIRD_DIMENSIONS,
        currency: Currency::USD,
    };
    let windows = [
        SupportTierWindow::new(
            ExtendedSupportTier::YearsOneAndTwo,
            instant(SUPPORT_START)?,
            instant(FIRST_TIER_END)?,
            SupportTierEvidence {
                usage_type: FIRST_USAGE,
                source_id: "pricing-tier:1-2",
                item: item(FIRST_USAGE, &region)?,
            },
        )?,
        SupportTierWindow::new(
            ExtendedSupportTier::YearThree,
            instant(FIRST_TIER_END)?,
            instant(SUPPORT_EXCLUSIVE_END)?,
            SupportTierEvidence {
                usage_type: THIRD_USAGE,
                source_id: "pricing-tier:3",
                item: official_third_item,
            },
        )?,
    ];
    let third_tier = windows.get(1).ok_or("missing year-three tier")?;
    let start = instant("2027-01-01T00:00:00Z")?;
    let end = instant("2027-01-01T01:00:00Z")?;
    let segment = SupportUsageSegment::new(
        &deployment,
        start,
        end,
        SupportUsageEvidence {
            vcpu_hours: vcpu_hours("1")?,
            tier_window: third_tier,
            source_id: "usage:captured-official-year-three",
        },
    )?;
    let request = ExtendedSupportRequest {
        deployment: &deployment,
        lifecycle: &lifecycle,
        enrollment,
        tier_windows: &windows,
        usage_window: SupportUsageWindow::new(start, end)?,
        segments: std::slice::from_ref(&segment),
        index: &index,
    };
    let ExtendedSupportAssessment::Charged(cost) = assess_extended_support(request)? else {
        return Err("expected official year-three rate to charge".into());
    };
    let [charge] = cost.charges() else {
        return Err("expected one official year-three charge".into());
    };
    check_eq!(cost.total(), Money::new(2_000_000_000, Currency::USD));
    check_eq!(charge.total, Money::new(2_000_000_000, Currency::USD));
    check_eq!(charge.sku, THIRD_SKU);
    check_eq!(charge.rate_code, THIRD_RATE);
    check_eq!(charge.usage_type, THIRD_USAGE);
    check_eq!(charge.vcpu_hours, vcpu_hours("1")?);
    check_eq!(charge.rate_source_date, PriceDate::parse("2026-12-18")?);
    check_eq!(charge.rate_source_sha256, *index.source_sha256());
    check_eq!(
        charge.rate_effective_start,
        instant("2026-12-01T00:00:00Z")?
    );
    check_eq!(charge.enrollment_source_id, "support:db-prod");
    check_eq!(charge.tier_source_id, "pricing-tier:3");
    check_eq!(charge.usage_source_id, "usage:captured-official-year-three");
    Ok(())
}

#[test]
fn tier_transition_prices_each_adjacent_rate_at_the_exact_cutoff()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let first = fixture.windows.first().ok_or("missing first tier")?;
        let third = fixture.windows.get(1).ok_or("missing third tier")?;
        let boundary = instant(FIRST_TIER_END)?;
        let start = instant("2026-02-28T23:00:00Z")?;
        let end = instant("2026-03-01T01:00:00Z")?;
        let segments = [
            SupportUsageSegment::new(
                fixture.deployment,
                start,
                boundary,
                SupportUsageEvidence {
                    vcpu_hours: vcpu_hours("1")?,
                    tier_window: first,
                    source_id: "usage:first-before-cutoff",
                },
            )?,
            SupportUsageSegment::new(
                fixture.deployment,
                boundary,
                end,
                SupportUsageEvidence {
                    vcpu_hours: vcpu_hours("1")?,
                    tier_window: third,
                    source_id: "usage:third-after-cutoff",
                },
            )?,
        ];
        let request = ExtendedSupportRequest {
            deployment: fixture.deployment,
            lifecycle: fixture.lifecycle,
            enrollment: fixture.enrollment,
            tier_windows: fixture.windows,
            usage_window: SupportUsageWindow::new(start, end)?,
            segments: &segments,
            index: fixture.index,
        };
        let ExtendedSupportAssessment::Charged(cost) = assess_extended_support(request)? else {
            return Err("expected both adjacent tier rates to price".into());
        };
        let [first_charge, third_charge] = cost.charges() else {
            return Err("expected one charge from each tier".into());
        };
        check_eq!(cost.total(), Money::new(3_000_000_000, Currency::USD));
        check_eq!(
            (first_charge.sku, first_charge.rate_code, first_charge.total),
            (
                FIRST_SKU,
                FIRST_RATE,
                Money::new(1_000_000_000, Currency::USD)
            )
        );
        check_eq!(
            (third_charge.sku, third_charge.rate_code, third_charge.total),
            (
                THIRD_SKU,
                THIRD_RATE,
                Money::new(2_000_000_000, Currency::USD)
            )
        );
        check_eq!(first_charge.end, boundary);
        check_eq!(third_charge.start, boundary);
        Ok(())
    })
}

#[test]
fn vcpu_hour_rate_does_not_match_ordinary_hours() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let candidates = [RateCandidate {
            sku: FIRST_SKU,
            dimension_code: FIRST_RATE,
        }];
        let query = ItemRateQuery {
            partition: Partition::Aws,
            region: fixture
                .windows
                .first()
                .ok_or("missing first tier")?
                .item()
                .region,
            service_code: "AmazonRDS",
            dimensions: &FIRST_DIMENSIONS,
            candidates: &candidates,
            term_attributes: &[],
            applicable_to: &[],
            term_type: "OnDemand",
            currency: Currency::USD,
            at: instant("2024-03-01T00:00:00Z")?,
            tier: 0,
        };
        check!(resolve_item_rate_for_quantity(fixture.index, query, Unit::VcpuHours).is_ok());
        let priced = price_item_quantity(fixture.index, query, vcpu_hours("1")?)?;
        check_eq!(
            priced.priced().amount(),
            Money::new(1_000_000_000, Currency::USD)
        );
        let doubled = price_item_quantity(fixture.index, query, vcpu_hours("2")?)?;
        check_eq!(
            doubled.priced().amount(),
            Money::new(2_000_000_000, Currency::USD)
        );
        check!(matches!(
            price_item_quantity(
                fixture.index,
                query,
                UsageQuantity::new(Unit::Hours, DecimalScaled::parse("1")?)?
            ),
            Err(ItemPricingError::Selection(ItemRateError::UnitMismatch)),
        ));
        check_eq!(
            resolve_item_rate_for_quantity(fixture.index, query, Unit::Hours).err(),
            Some(ItemRateError::UnitMismatch),
        );
        Ok(())
    })
}

#[test]
fn exact_boundary_and_usage_coverage_gaps_never_price() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let Some(third_window) = fixture.windows.get(1) else {
            return Err("missing third-year tier".into());
        };
        let before = [SupportUsageSegment::new(
            fixture.deployment,
            instant("2027-01-01T00:00:00Z")?,
            instant("2027-01-01T00:30:00Z")?,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: third_window,
                source_id: "usage:before",
            },
        )?];
        check_eq!(
            assess_extended_support(request(&fixture, fixture.enrollment, &before))?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::UsageUndercovered,
                source_id: "support:db-prod",
            },
        );
        let Some(first_segment) = fixture.segments.first() else {
            return Err("missing fixture segment".into());
        };
        let missing_second = [*first_segment];
        check_eq!(
            assess_extended_support(request(&fixture, fixture.enrollment, &missing_second))?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::UsageUndercovered,
                source_id: "support:db-prod",
            },
        );
        check_eq!(
            SupportUsageSegment::new(
                fixture.deployment,
                instant("2027-01-01T00:00:00Z")?,
                instant("2027-01-01T00:30:00Z")?,
                SupportUsageEvidence {
                    vcpu_hours: UsageQuantity::new(Unit::Requests, DecimalScaled::parse("1")?,)?,
                    tier_window: fixture.windows.first().ok_or("missing fixture tier")?,
                    source_id: "usage:bad-unit",
                },
            )
            .err(),
            Some(AssessmentInputError::UnitMismatch),
        );
        Ok(())
    })
}

#[test]
fn reversed_usage_segments_are_not_priced() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let Some(first) = fixture.segments.first() else {
            return Err("missing first segment".into());
        };
        let Some(second) = fixture.segments.get(1) else {
            return Err("missing second segment".into());
        };
        let Some(third) = fixture.segments.get(2) else {
            return Err("missing third segment".into());
        };
        let reversed = [*third, *second, *first];
        check_eq!(
            assess_extended_support(request(&fixture, fixture.enrollment, &reversed))?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::UsageUndercovered,
                source_id: "support:db-prod",
            },
        );
        Ok(())
    })
}

#[test]
fn missing_price_at_usage_start_is_conditional() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let third_window = fixture.windows.get(1).ok_or("missing third-year tier")?;
        let index = price_index_with_effective_dates("2027-01-01", "2027-01-01")?;
        let rate = index
            .sku(THIRD_SKU, &THIRD_DIMENSIONS)
            .and_then(|offer| offer.rates().first())
            .ok_or("candidate SKU rate missing from price index")?;
        check_eq!(
            rate.effective_interval().starts_on(),
            PriceDate::parse("2027-01-01")?
        );
        check_eq!(
            rate.as_rate().map(|item_rate| item_rate.unit()),
            Some(Unit::VcpuHours)
        );
        let start = instant("2026-12-31T23:00:00Z")?;
        let end = instant("2027-01-01T00:00:00Z")?;
        let segments = [SupportUsageSegment::new(
            fixture.deployment,
            start,
            end,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: third_window,
                source_id: "usage:before-rate-effective-date",
            },
        )?];
        let request = ExtendedSupportRequest {
            deployment: fixture.deployment,
            lifecycle: fixture.lifecycle,
            enrollment: fixture.enrollment,
            tier_windows: fixture.windows,
            usage_window: SupportUsageWindow::new(start, end)?,
            segments: &segments,
            index: &index,
        };
        check_eq!(
            assess_extended_support(request)?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::TierUnproven,
                source_id: "support:db-prod",
            },
        );
        Ok(())
    })
}

#[test]
fn mismatched_calendar_and_sku_tier_are_conditional_not_costs()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let wrong_engine = [parse_rds_milestone(&RdsCalendarRow {
            engine: "postgres",
            version: "16",
            kind: MilestoneKind::StandardSupportEnd,
            date: "2024-02-29",
            source_id: "calendar:foreign",
        })?];
        let request = ExtendedSupportRequest {
            deployment: fixture.deployment,
            lifecycle: &wrong_engine,
            enrollment: fixture.enrollment,
            tier_windows: fixture.windows,
            usage_window: fixture.usage_window,
            segments: fixture.segments,
            index: fixture.index,
        };
        check_eq!(
            assess_extended_support(request)?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::LifecycleUnavailable,
                source_id: "support:db-prod",
            }
        );
        check_eq!(
            SupportTierWindow::new(
                ExtendedSupportTier::YearsOneAndTwo,
                instant("2024-03-01T00:00:00Z")?,
                instant("2026-03-01T00:00:00Z")?,
                SupportTierEvidence {
                    usage_type: THIRD_USAGE,
                    source_id: "pricing-tier:bad",
                    item: item(THIRD_USAGE, &Region::parse(REGION)?)?,
                },
            )
            .err(),
            Some(AssessmentInputError::UsageTierMismatch),
        );
        Ok(())
    })
}

proptest! {
    #[test]
fn adjacent_covered_intervals_compose(outer_start in -100_i64..100, outer_length in 2_i64..200, split_offset in 1_i64..200) {
        let Some(outer_end) = outer_start.checked_add(outer_length) else { return Ok(()); };
        let Some(max_offset) = outer_length.checked_sub(1) else { return Ok(()); };
        let offset = split_offset.min(max_offset);
        let Some(split) = outer_start.checked_add(offset) else { return Ok(()); };
        prop_assert!(inventory_assessment::ops::o24::interval_covers(outer_start, split, outer_start, outer_end));
        prop_assert!(inventory_assessment::ops::o24::interval_covers(split, outer_end, outer_start, outer_end));
        prop_assert!(inventory_assessment::ops::o24::interval_covers(outer_start, outer_end, outer_start, outer_end));
    }

    #[test]
    fn empty_or_inverted_covered_intervals_are_rejected(start in -100_i64..100, outer_start in -120_i64..120, outer_length in 1_i64..100) {
        let Some(outer_end) = outer_start.checked_add(outer_length) else { return Ok(()); };
        prop_assert!(!inventory_assessment::ops::o24::interval_covers(start, start, outer_start, outer_end));
        prop_assert!(!inventory_assessment::ops::o24::interval_covers(start, start.saturating_sub(1), outer_start, outer_end));
    }
}

#[test]
fn offer_region_must_match_the_selected_offer_dimensions() -> Result<(), Box<dyn std::error::Error>>
{
    with_fixture(|fixture| {
        let wrong_region = Region::parse("us-west-2")?;
        let base_item = item(FIRST_USAGE, &wrong_region)?;
        let mismatched_item = SupportRateItem {
            region: &wrong_region,
            ..base_item
        };
        let windows = [
            SupportTierWindow::new(
                ExtendedSupportTier::YearsOneAndTwo,
                instant("2024-03-01T00:00:00Z")?,
                instant("2026-03-01T00:00:00Z")?,
                SupportTierEvidence {
                    usage_type: FIRST_USAGE,
                    source_id: "pricing-tier:1-2",
                    item: mismatched_item,
                },
            )?,
            *fixture.windows.get(1).ok_or("missing third-year tier")?,
        ];
        let start = instant("2024-03-01T00:00:00Z")?;
        let end = instant("2024-03-01T01:00:00Z")?;
        let first_window = windows.first().ok_or("missing first tier")?;
        let segments = [SupportUsageSegment::new(
            fixture.deployment,
            start,
            end,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: first_window,
                source_id: "usage:wrong-dimensions",
            },
        )?];
        let request = ExtendedSupportRequest {
            deployment: fixture.deployment,
            lifecycle: fixture.lifecycle,
            enrollment: fixture.enrollment,
            tier_windows: &windows,
            usage_window: SupportUsageWindow::new(start, end)?,
            segments: &segments,
            index: fixture.index,
        };
        check_eq!(
            assess_extended_support(request)?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::TierUnproven,
                source_id: "support:db-prod",
            }
        );
        Ok(())
    })
}

#[test]
fn support_segment_bound_accepts_maximum_and_rejects_overflow()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let segment = *fixture.segments.first().ok_or("missing fixture segment")?;
        let exact = [segment; inventory_assessment::ops::o24::MAX_SUPPORT_SEGMENTS];
        check_eq!(
            assess_extended_support(request(&fixture, fixture.enrollment, &exact))?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::UsageUndercovered,
                source_id: "support:db-prod",
            },
        );
        let over_count = inventory_assessment::ops::o24::MAX_SUPPORT_SEGMENTS
            .checked_add(1)
            .ok_or("support segment boundary exceeds usize")?;
        let over = vec![segment; over_count];
        check_eq!(
            assess_extended_support(request(&fixture, fixture.enrollment, &over)),
            Err(AssessmentInputError::TooManyItems),
        );
        Ok(())
    })
}

#[test]
fn unenrolled_and_unknown_enrollment_are_distinct_outcomes()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let not_enrolled = SupportEnrollment::new(
            fixture.deployment,
            EnrollmentState::NotEnrolled,
            "support:not-enrolled",
        )?;
        check_eq!(
            assess_extended_support(request(&fixture, not_enrolled, fixture.segments))?,
            ExtendedSupportAssessment::NotEligible {
                source_id: "support:not-enrolled"
            },
        );
        let accepted =
            assess_extended_support(request(&fixture, fixture.enrollment, fixture.segments))?;
        check!(matches!(accepted, ExtendedSupportAssessment::Charged(_)));
        let unknown = SupportEnrollment::new(
            fixture.deployment,
            EnrollmentState::Unknown,
            "support:unknown",
        )?;
        check_eq!(
            assess_extended_support(request(&fixture, unknown, fixture.segments))?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::EnrollmentUnknown,
                source_id: "support:unknown",
            },
        );
        Ok(())
    })
}

#[test]
fn evidence_provenance_accepts_the_exact_byte_limit() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let exact = "e".repeat(MAX_SUPPORT_EVIDENCE_ID_BYTES);
        let accepted =
            SupportEnrollment::new(fixture.deployment, EnrollmentState::Unknown, &exact)?;
        check_eq!(accepted.source_id().len(), MAX_SUPPORT_EVIDENCE_ID_BYTES);
        let oversized = "e".repeat(MAX_SUPPORT_EVIDENCE_ID_BYTES + 1);
        check_eq!(
            SupportEnrollment::new(fixture.deployment, EnrollmentState::Unknown, &oversized),
            Err(AssessmentInputError::ProvenanceTooLong),
        );
        Ok(())
    })
}

#[test]
fn no_cost_before_inclusive_extended_support_boundary() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let Some(first_window) = fixture.windows.first() else {
            return Err("missing first tier".into());
        };
        let start = instant("2024-02-29T23:30:00Z")?;
        let end = instant("2024-03-01T00:30:00Z")?;
        let before = [SupportUsageSegment::new(
            fixture.deployment,
            start,
            end,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: first_window,
                source_id: "usage:before-support-start",
            },
        )?];
        let request = ExtendedSupportRequest {
            deployment: fixture.deployment,
            lifecycle: fixture.lifecycle,
            enrollment: fixture.enrollment,
            tier_windows: fixture.windows,
            usage_window: SupportUsageWindow::new(start, end)?,
            segments: &before,
            index: fixture.index,
        };
        check_eq!(
            assess_extended_support(request)?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::UsageUndercovered,
                source_id: "support:db-prod",
            }
        );
        Ok(())
    })
}

#[test]
fn inclusive_extended_end_date_usage_is_priced() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let tier = fixture.windows.get(1).ok_or("missing final support tier")?;
        let start = instant("2029-06-30T23:00:00Z")?;
        let end = instant("2029-07-01T00:00:00Z")?;
        let segment = [SupportUsageSegment::new(
            fixture.deployment,
            start,
            end,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: tier,
                source_id: "usage:inclusive-support-end",
            },
        )?];
        let inclusive_request = ExtendedSupportRequest {
            deployment: fixture.deployment,
            lifecycle: fixture.lifecycle,
            enrollment: fixture.enrollment,
            tier_windows: fixture.windows,
            usage_window: SupportUsageWindow::new(start, end)?,
            segments: &segment,
            index: fixture.index,
        };
        let assessment = assess_extended_support(inclusive_request)?;
        let ExtendedSupportAssessment::Charged(cost) = assessment else {
            return Err(format!("inclusive support-end outcome rejected after complete support, tier, and rate coverage: {assessment:?}").into());
        };
        check_eq!(cost.total(), Money::new(2_000_000_000, Currency::USD));
        check_eq!(
            cost.charges().first().map(|charge| charge.tier_source_id),
            Some("pricing-tier:3")
        );
        Ok(())
    })
}

#[test]
fn noncalendar_tier_boundary_is_not_priced() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let region = Region::parse(REGION)?;
        let shifted_boundary = instant("2026-03-02T00:00:00Z")?;
        let windows = [
            SupportTierWindow::new(
                ExtendedSupportTier::YearsOneAndTwo,
                instant(SUPPORT_START)?,
                shifted_boundary,
                SupportTierEvidence {
                    usage_type: FIRST_USAGE,
                    source_id: "pricing-tier:shifted-1-2",
                    item: item(FIRST_USAGE, &region)?,
                },
            )?,
            SupportTierWindow::new(
                ExtendedSupportTier::YearThree,
                shifted_boundary,
                instant(SUPPORT_EXCLUSIVE_END)?,
                SupportTierEvidence {
                    usage_type: THIRD_USAGE,
                    source_id: "pricing-tier:shifted-3",
                    item: item(THIRD_USAGE, &region)?,
                },
            )?,
        ];
        let segments = usage_segments(fixture.deployment, &windows)?;
        check_eq!(
            assess_extended_support(ExtendedSupportRequest {
                deployment: fixture.deployment,
                lifecycle: fixture.lifecycle,
                enrollment: fixture.enrollment,
                tier_windows: &windows,
                usage_window: fixture.usage_window,
                segments: &segments,
                index: fixture.index,
            })?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::TierUnproven,
                source_id: "support:db-prod",
            },
        );
        Ok(())
    })
}

#[test]
fn no_cost_at_and_after_exclusive_support_end_boundary() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let Some(third_window) = fixture.windows.get(1) else {
            return Err("missing final support tier".into());
        };
        let end = instant("2029-07-01T00:00:00Z")?;
        let after = instant("2029-07-01T00:30:00Z")?;
        for (start, finish, source_id) in [
            (end, after, "usage:at-support-end"),
            (
                after,
                instant("2029-07-01T01:00:00Z")?,
                "usage:after-support-end",
            ),
        ] {
            let segments = [SupportUsageSegment::new(
                fixture.deployment,
                start,
                finish,
                SupportUsageEvidence {
                    vcpu_hours: vcpu_hours("1")?,
                    tier_window: third_window,
                    source_id,
                },
            )?];
            let request = ExtendedSupportRequest {
                deployment: fixture.deployment,
                lifecycle: fixture.lifecycle,
                enrollment: fixture.enrollment,
                tier_windows: fixture.windows,
                usage_window: SupportUsageWindow::new(start, finish)?,
                segments: &segments,
                index: fixture.index,
            };
            check_eq!(
                assess_extended_support(request)?,
                ExtendedSupportAssessment::Conditional {
                    reason: ConditionalReason::UsageUndercovered,
                    source_id: "support:db-prod",
                }
            );
        }
        Ok(())
    })
}

#[test]
fn conflicting_rds_usage_type_alias_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let conflict = [
        ("regionCode", REGION),
        ("servicecode", "AmazonRDS"),
        ("engineCode", "2"),
        ("databaseEngine", "MySQL"),
        ("engineMajorVersion", "5.7"),
        ("extendedSupportPricingYear", "Year 1, Year 2"),
        (CUR_USAGE_TYPE_ATTRIBUTE, FIRST_USAGE),
        ("usageType", "ExtendedSupport:Yr3:MySQL5.7"),
        ("operation", "CreateDBInstance:0002"),
    ];
    let region = Region::parse(REGION)?;
    let base = item(FIRST_USAGE, &region)?;
    let bad_item = SupportRateItem {
        dimensions: &conflict,
        ..base
    };
    check_eq!(
        SupportTierWindow::new(
            ExtendedSupportTier::YearsOneAndTwo,
            instant(SUPPORT_START)?,
            instant(FIRST_TIER_END)?,
            SupportTierEvidence {
                usage_type: FIRST_USAGE,
                source_id: "pricing-tier:conflicting-alias",
                item: bad_item,
            },
        ),
        Err(AssessmentInputError::ItemMismatch),
    );
    Ok(())
}

#[test]
fn region_dimensions_reject_wrong_offer_even_when_region_is_index_region()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let wrong_dimensions = [
            ("regionCode", REGION),
            ("servicecode", "AmazonRDS"),
            ("engineCode", "mysql"),
            ("databaseEngine", "MySQL"),
            ("engineMajorVersion", "5.7"),
            ("extendedSupportPricingYear", "Year 1, Year 2"),
            (CUR_USAGE_TYPE_ATTRIBUTE, FIRST_USAGE),
            ("operation", "CreateDBInstance:0002"),
        ];
        let region = Region::parse(REGION)?;
        let base = item(FIRST_USAGE, &region)?;
        let wrong_item = SupportRateItem {
            dimensions: &wrong_dimensions,
            ..base
        };
        let windows = [
            SupportTierWindow::new(
                ExtendedSupportTier::YearsOneAndTwo,
                instant("2024-03-01T00:00:00Z")?,
                instant("2026-03-01T00:00:00Z")?,
                SupportTierEvidence {
                    usage_type: FIRST_USAGE,
                    source_id: "pricing-tier:1-2",
                    item: wrong_item,
                },
            )?,
            *fixture.windows.get(1).ok_or("missing third-year tier")?,
        ];
        let segments = usage_segments(fixture.deployment, &windows)?;
        check_eq!(
            assess_extended_support(ExtendedSupportRequest {
                deployment: fixture.deployment,
                lifecycle: fixture.lifecycle,
                enrollment: fixture.enrollment,
                tier_windows: &windows,
                usage_window: fixture.usage_window,
                segments: &segments,
                index: fixture.index,
            })?,
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::TierUnproven,
                source_id: "support:db-prod",
            },
        );
        Ok(())
    })
}

#[test]
fn enrollment_and_usage_type_parsing_are_bounded() -> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        check_eq!(
            SupportEnrollment::new(fixture.deployment, EnrollmentState::Unknown, ""),
            Err(AssessmentInputError::MissingProvenance),
        );
        check_eq!(
            SupportTierWindow::new(
                ExtendedSupportTier::YearsOneAndTwo,
                instant("2024-03-01T00:00:00Z")?,
                instant("2026-03-01T00:00:00Z")?,
                SupportTierEvidence {
                    usage_type: "USE1-OrdinaryUsage:Yr1-Yr2:PostgreSQL17",
                    source_id: "pricing-tier:ordinary",
                    item: item(FIRST_USAGE, &Region::parse(REGION)?)?,
                },
            )
            .err(),
            Some(AssessmentInputError::UnsupportedUsageType),
        );
        Ok(())
    })
}
