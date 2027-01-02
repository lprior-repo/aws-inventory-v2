#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::ops::calendar::MilestoneKind;
use inventory_assessment::ops::o24::{
    AssessmentInputError, EnrollmentState, ExtendedSupportAssessment, ExtendedSupportRequest,
    ExtendedSupportTier, SupportEnrollment, SupportRateItem, SupportTierEvidence,
    SupportTierWindow, SupportUsageEvidence, SupportUsageSegment, SupportUsageWindow,
    assess_extended_support,
};
use inventory_assessment::ops::rds_exposure::{RdsDeployment, assess_rds_cost_report};
use inventory_assessment::ops::rds_lifecycle::{
    EngineId, EngineVersion, RdsCalendarRow, RdsMilestone, parse_rds_milestone,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::PriceInstant;
use inventory_assessment::report::json::encode_with_rds_support;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, ScopeOutcome};
use inventory_fleet_core::Partition;
use libfuzzer_sys::fuzz_target;

const REGION: &str = "us-east-1";
const DIMENSIONS: [(&str, &str); 8] = [
    ("regionCode", REGION),
    ("servicecode", "AmazonRDS"),
    ("engineCode", "2"),
    ("databaseEngine", "MySQL"),
    ("engineMajorVersion", "5.7"),
    ("extendedSupportPricingYear", "Year 1, Year 2"),
    ("usagetype", "ExtendedSupport:Yr1-Yr2:MySQL5.7"),
    ("operation", "CreateDBInstance:0002"),
];
const YEAR_THREE_DIMENSIONS: [(&str, &str); 8] = [
    ("regionCode", REGION),
    ("servicecode", "AmazonRDS"),
    ("engineCode", "2"),
    ("databaseEngine", "MySQL"),
    ("engineMajorVersion", "5.7"),
    ("extendedSupportPricingYear", "Year 3"),
    ("usagetype", "ExtendedSupport:Yr3:MySQL5.7"),
    ("operation", "CreateDBInstance:0002"),
];

fuzz_target!(|data: &[u8]| {
    if data.len() > 512 {
        return;
    }
    let Some((&mode, input)) = data.split_first() else {
        return;
    };
    match mode % 5 {
        0 => assert_milestone_contract(input),
        1 => assert_enrollment_contract(input),
        2 => assert_tier_contract(input),
        3 => assert_pricing_contract(input),
        _ => assert_report_codec(input),
    }
});

fn assert_milestone_contract(data: &[u8]) {
    let Ok(text) = core::str::from_utf8(data) else {
        return;
    };
    let row = RdsCalendarRow {
        engine: "mysql",
        version: "5.7.44-RDS.20240208.R2",
        kind: MilestoneKind::StandardSupportEnd,
        date: text,
        source_id: "fuzz:lifecycle",
    };
    if let Ok(milestone) = parse_rds_milestone(&row) {
        assert_eq!(milestone.engine().as_str(), "mysql");
        assert_eq!(milestone.version().as_str(), "5.7.44-RDS.20240208.R2");
        assert_eq!(milestone.kind(), MilestoneKind::StandardSupportEnd);
        assert_eq!(milestone.source_id(), "fuzz:lifecycle");
    }
}

fn assert_enrollment_contract(data: &[u8]) {
    let Some((resource, engine, version)) = deployment() else {
        return;
    };
    let Ok(deployment) = RdsDeployment::new(&resource, &engine, &version) else {
        return;
    };
    let Ok(source) = core::str::from_utf8(data) else {
        return;
    };
    match SupportEnrollment::new(&deployment, EnrollmentState::Unknown, source) {
        Ok(enrollment) => {
            assert_eq!(enrollment.state(), EnrollmentState::Unknown);
            assert!(!enrollment.source_id().is_empty());
            assert!(enrollment.source_id().len() <= 4096);
        }
        Err(AssessmentInputError::MissingProvenance) => assert!(source.is_empty()),
        Err(AssessmentInputError::ProvenanceTooLong) => assert!(source.len() > 4096),
        Err(_) => {}
    }
}

fn assert_tier_contract(data: &[u8]) {
    if data.len() > 256 {
        return;
    }
    let Ok(text) = core::str::from_utf8(data) else {
        return;
    };
    let Ok(region) = Region::parse(REGION) else {
        return;
    };
    let item = SupportRateItem {
        partition: Partition::Aws,
        region: &region,
        dimensions: &DIMENSIONS,
        currency: Currency::USD,
    };
    let Ok(start) = PriceInstant::parse("2024-03-01T00:00:00Z") else {
        return;
    };
    let Ok(end) = PriceInstant::parse("2026-03-01T00:00:00Z") else {
        return;
    };
    let result = SupportTierWindow::new(
        ExtendedSupportTier::YearsOneAndTwo,
        start,
        end,
        SupportTierEvidence {
            usage_type: text,
            source_id: "fuzz:tier",
            item,
        },
    );
    match result {
        Ok(window) => {
            assert_eq!(window.tier(), ExtendedSupportTier::YearsOneAndTwo);
            assert_eq!(window.start(), start);
            assert_eq!(window.end(), end);
            assert_eq!(window.source_id(), "fuzz:tier");
            assert_eq!(window.item().currency, Currency::USD);
        }
        Err(
            AssessmentInputError::UnsupportedUsageType | AssessmentInputError::UsageTierMismatch,
        ) => {}
        Err(_) => {}
    }
}

fn assert_pricing_contract(data: &[u8]) {
    let Ok(quantity_text) = core::str::from_utf8(data) else {
        return;
    };
    let Ok(quantity_scaled) = DecimalScaled::parse(quantity_text) else {
        return;
    };
    let Ok(quantity) = UsageQuantity::new(Unit::VcpuHours, quantity_scaled) else {
        return;
    };
    let Some((resource, engine, version)) = deployment() else {
        return;
    };
    let Ok(deployment) = RdsDeployment::new(&resource, &engine, &version) else {
        return;
    };
    let Ok(region) = Region::parse(REGION) else {
        return;
    };
    static OFFER: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let index_bytes = OFFER.get_or_init(|| serde_json::to_vec(&serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-17T23:09:13Z",
        "products": {
            "R7MU59ZFHN93NJAJ": {"sku":"R7MU59ZFHN93NJAJ", "attributes": {
                "regionCode": REGION, "servicecode":"AmazonRDS", "engineCode":"2",
                "databaseEngine":"MySQL", "engineMajorVersion":"5.7",
                "extendedSupportPricingYear":"Year 3",
                "usagetype":"ExtendedSupport:Yr3:MySQL5.7", "operation":"CreateDBInstance:0002"
            }}
        },
        "terms": {"OnDemand": {"R7MU59ZFHN93NJAJ": {"R7MU59ZFHN93NJAJ.JRTCKXETXF": {
            "sku":"R7MU59ZFHN93NJAJ", "offerTermCode":"JRTCKXETXF", "effectiveDate":"2026-12-01",
            "termAttributes": {}, "priceDimensions": {"R7MU59ZFHN93NJAJ.JRTCKXETXF.6YS6EN2CT7": {
                "rateCode":"R7MU59ZFHN93NJAJ.JRTCKXETXF.6YS6EN2CT7", "description":"Extended support",
                "unit":"vCPU-hour", "beginRange":"0", "endRange":"Inf", "appliesTo":[],
                "pricePerUnit":{"USD":"0.2000000000"}
            }}
        }}}}
    })).expect("fixed offer"));
    let Ok(index) =
        inventory_assessment::prices::p02::ingest_offer_file(Partition::Aws, region, index_bytes)
    else {
        return;
    };
    let item = SupportRateItem {
        partition: Partition::Aws,
        region: &resource.region,
        dimensions: &YEAR_THREE_DIMENSIONS,
        currency: Currency::USD,
    };
    let Ok(tier_start) = PriceInstant::parse("2026-03-01T00:00:00Z") else {
        return;
    };
    let Ok(tier_end) = PriceInstant::parse("2029-07-01T00:00:00Z") else {
        return;
    };
    let Ok(usage_start) = PriceInstant::parse("2027-01-01T00:00:00Z") else {
        return;
    };
    let Ok(usage_end) = PriceInstant::parse("2027-01-01T01:00:00Z") else {
        return;
    };
    let Ok(first_tier_start) = PriceInstant::parse("2024-03-01T00:00:00Z") else {
        return;
    };
    let Ok(first_tier_end) = PriceInstant::parse("2026-03-01T00:00:00Z") else {
        return;
    };
    let first_item = SupportRateItem {
        partition: Partition::Aws,
        region: &resource.region,
        dimensions: &DIMENSIONS,
        currency: Currency::USD,
    };
    let Ok(first_tier) = SupportTierWindow::new(
        ExtendedSupportTier::YearsOneAndTwo,
        first_tier_start,
        first_tier_end,
        SupportTierEvidence {
            usage_type: "ExtendedSupport:Yr1-Yr2:MySQL5.7",
            source_id: "fuzz:first-tier",
            item: first_item,
        },
    ) else {
        return;
    };
    let Ok(tier) = SupportTierWindow::new(
        ExtendedSupportTier::YearThree,
        tier_start,
        tier_end,
        SupportTierEvidence {
            usage_type: "ExtendedSupport:Yr3:MySQL5.7",
            source_id: "fuzz:pricing-tier",
            item,
        },
    ) else {
        return;
    };
    let tier_windows = [first_tier, tier];
    let Some(tier_window) = tier_windows.get(1) else {
        return;
    };
    let Ok(usage_window) = SupportUsageWindow::new(usage_start, usage_end) else {
        return;
    };
    let Ok(segment) = SupportUsageSegment::new(
        &deployment,
        usage_start,
        usage_end,
        SupportUsageEvidence {
            vcpu_hours: quantity,
            tier_window,
            source_id: "fuzz:usage",
        },
    ) else {
        return;
    };
    let Ok(standard) = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "5.7",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2024-02-29",
        source_id: "fuzz:standard",
    }) else {
        return;
    };
    let Ok(extended) = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "5.7",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2029-06-30",
        source_id: "fuzz:extended",
    }) else {
        return;
    };
    let Ok(minor_upgrade) = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "5.7.44-RDS.20240208.R2",
        kind: MilestoneKind::Deprecation,
        date: "2027-12-31",
        source_id: "fuzz:minor-upgrade",
    }) else {
        return;
    };
    let Ok(enrollment) =
        SupportEnrollment::new(&deployment, EnrollmentState::Enrolled, "fuzz:enrollment")
    else {
        return;
    };
    let request = ExtendedSupportRequest {
        deployment: &deployment,
        lifecycle: &[standard, extended, minor_upgrade],
        enrollment,
        tier_windows: &tier_windows,
        usage_window,
        segments: &[segment],
        index: &index,
    };
    if let Ok(ExtendedSupportAssessment::Charged(cost)) = assess_extended_support(request) {
        assert_eq!(cost.charges().len(), 1);
        assert_eq!(
            cost.charges().first().map(|charge| charge.vcpu_hours),
            Some(quantity)
        );
        assert_eq!(
            cost.charges().first().map(|charge| charge.sku),
            Some("R7MU59ZFHN93NJAJ")
        );
        assert_eq!(
            cost.charges()
                .first()
                .map(|charge| charge.lifecycle_source_ids),
            Some(["fuzz:standard", "fuzz:extended"])
        );
    }
}

fn assert_report_codec(data: &[u8]) {
    if data.len() > 64 {
        return;
    }
    let Ok(quantity_text) = core::str::from_utf8(data) else {
        return;
    };
    let Ok(quantity_scaled) = DecimalScaled::parse(quantity_text) else {
        return;
    };
    let Ok(quantity) = UsageQuantity::new(Unit::VcpuHours, quantity_scaled) else {
        return;
    };
    if quantity.amount().scaled_units() == 0 {
        return;
    }
    let Some((resource, engine, version)) = deployment() else {
        return;
    };
    let Ok(deployment) = RdsDeployment::new(&resource, &engine, &version) else {
        return;
    };
    let Ok(region) = Region::parse(REGION) else {
        return;
    };
    static OFFER: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let index_bytes = OFFER.get_or_init(|| codec_offer_bytes().expect("fixed offer"));
    let Ok(index) =
        inventory_assessment::prices::p02::ingest_offer_file(Partition::Aws, region, index_bytes)
    else {
        return;
    };
    let Some(tier_windows) = codec_tier_windows(&resource) else {
        return;
    };
    let Some(year_three) = tier_windows.get(1) else {
        return;
    };
    let Ok(start) = PriceInstant::parse("2027-01-01T00:00:00Z") else {
        return;
    };
    let Ok(end) = PriceInstant::parse("2027-01-01T01:00:00Z") else {
        return;
    };
    let Ok(segment) = SupportUsageSegment::new(
        &deployment,
        start,
        end,
        SupportUsageEvidence {
            vcpu_hours: quantity,
            tier_window: year_three,
            source_id: "fuzz:usage",
        },
    ) else {
        return;
    };
    let Some(lifecycle) = codec_milestones(&version) else {
        return;
    };
    let Ok(enrollment) =
        SupportEnrollment::new(&deployment, EnrollmentState::Enrolled, "fuzz:enrollment")
    else {
        return;
    };
    let Ok(window) = SupportUsageWindow::new(start, end) else {
        return;
    };
    let request = ExtendedSupportRequest {
        deployment: &deployment,
        lifecycle: &lifecycle,
        enrollment,
        tier_windows: &tier_windows,
        usage_window: window,
        segments: &[segment],
        index: &index,
    };
    let as_of = time::Date::from_calendar_date(2027, time::Month::January, 1);
    let Ok(as_of) = as_of else {
        return;
    };
    let Ok(report) =
        assess_rds_cost_report(&deployment, request, as_of, 1095, ScopeOutcome::Complete)
    else {
        return;
    };
    let Ok(encoded) = encode_with_rds_support(&ViewBuilder::new().finish(), &report) else {
        return;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&encoded) else {
        return;
    };
    assert!(matches!(
        report.extended_support(),
        ExtendedSupportAssessment::Charged(_)
    ));
    assert_eq!(value["rds_extended_support"]["status"], "charged");
    assert_eq!(
        value["rds_extended_support"]["lifecycle_status"],
        "complete"
    );
    assert_eq!(
        value["rds_extended_support"]["exposures"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        value["rds_extended_support"]["exposures"][0]["date"],
        "2027-12-30"
    );
    assert_eq!(
        value["rds_extended_support"]["milestones"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        value["rds_extended_support"]["milestones"][0]["source"],
        "fuzz:minor-support-end"
    );
    assert_eq!(
        value["rds_extended_support"]["milestones"][1]["source"],
        "fuzz:minor-upgrade"
    );

    let Ok(unknown_enrollment) = SupportEnrollment::new(
        &deployment,
        EnrollmentState::Unknown,
        "fuzz:unknown-enrollment",
    ) else {
        return;
    };
    let unknown_request = ExtendedSupportRequest {
        deployment: &deployment,
        lifecycle: &lifecycle,
        enrollment: unknown_enrollment,
        tier_windows: &tier_windows,
        usage_window: window,
        segments: &[segment],
        index: &index,
    };
    let Ok(unknown_report) = assess_rds_cost_report(
        &deployment,
        unknown_request,
        as_of,
        1095,
        ScopeOutcome::Complete,
    ) else {
        return;
    };
    let Ok(unknown_encoded) =
        encode_with_rds_support(&ViewBuilder::new().finish(), &unknown_report)
    else {
        return;
    };
    let Ok(unknown_value) = serde_json::from_str::<serde_json::Value>(&unknown_encoded) else {
        return;
    };
    assert!(matches!(
        unknown_report.extended_support(),
        ExtendedSupportAssessment::Conditional {
            reason: inventory_assessment::ops::o24::ConditionalReason::EnrollmentUnknown,
            source_id: "fuzz:unknown-enrollment",
        }
    ));
    assert_eq!(
        unknown_value["rds_extended_support"]["status"],
        "conditional"
    );
    assert_eq!(
        unknown_value["rds_extended_support"]["reason"],
        "enrollment_unknown"
    );
    assert_eq!(
        unknown_value["rds_extended_support"]["enrollment_source"],
        "fuzz:unknown-enrollment"
    );
    assert!(unknown_value["rds_extended_support"].get("total").is_none());
    assert!(
        unknown_value["rds_extended_support"]
            .get("charges")
            .is_none()
    );
}

fn codec_offer_bytes() -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-17T23:09:13Z",
        "products": {"R7MU59ZFHN93NJAJ": {"sku":"R7MU59ZFHN93NJAJ", "attributes": {
            "regionCode": REGION, "servicecode":"AmazonRDS", "engineCode":"2",
            "databaseEngine":"MySQL", "engineMajorVersion":"5.7",
            "extendedSupportPricingYear":"Year 3", "usagetype":"ExtendedSupport:Yr3:MySQL5.7",
            "operation":"CreateDBInstance:0002"
        }}},
        "terms": {"OnDemand": {"R7MU59ZFHN93NJAJ": {"R7MU59ZFHN93NJAJ.JRTCKXETXF": {
            "sku":"R7MU59ZFHN93NJAJ", "offerTermCode":"JRTCKXETXF",
            "effectiveDate":"2026-12-01", "termAttributes": {},
            "priceDimensions":{"R7MU59ZFHN93NJAJ.JRTCKXETXF.6YS6EN2CT7": {
                "rateCode":"R7MU59ZFHN93NJAJ.JRTCKXETXF.6YS6EN2CT7",
                "description":"Extended support", "unit":"vCPU-hour",
                "beginRange":"0", "endRange":"Inf", "appliesTo":[],
                "pricePerUnit":{"USD":"0.2000000000"}
            }}
        }}}}
    }))
}

fn codec_tier_windows<'a>(resource: &'a ResourceKey) -> Option<[SupportTierWindow<'a>; 2]> {
    let region = &resource.region;
    let first_item = SupportRateItem {
        partition: Partition::Aws,
        region,
        dimensions: &DIMENSIONS,
        currency: Currency::USD,
    };
    let third_item = SupportRateItem {
        partition: Partition::Aws,
        region,
        dimensions: &YEAR_THREE_DIMENSIONS,
        currency: Currency::USD,
    };
    let first_start = PriceInstant::parse("2024-03-01T00:00:00Z").ok()?;
    let third_start = PriceInstant::parse("2026-03-01T00:00:00Z").ok()?;
    let support_end = PriceInstant::parse("2029-07-01T00:00:00Z").ok()?;
    Some([
        SupportTierWindow::new(
            ExtendedSupportTier::YearsOneAndTwo,
            first_start,
            third_start,
            SupportTierEvidence {
                usage_type: "ExtendedSupport:Yr1-Yr2:MySQL5.7",
                source_id: "fuzz:first-tier",
                item: first_item,
            },
        )
        .ok()?,
        SupportTierWindow::new(
            ExtendedSupportTier::YearThree,
            third_start,
            support_end,
            SupportTierEvidence {
                usage_type: "ExtendedSupport:Yr3:MySQL5.7",
                source_id: "fuzz:year-three",
                item: third_item,
            },
        )
        .ok()?,
    ])
}

fn codec_milestones(version: &EngineVersion) -> Option<[RdsMilestone; 5]> {
    let version = version.as_str();
    let major_standard = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "5.7",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2024-02-29",
        source_id: "fuzz:major-standard",
    })
    .ok()?;
    let major_extended = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "5.7",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2029-06-30",
        source_id: "fuzz:major-extended",
    })
    .ok()?;
    let minor_standard = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version,
        kind: MilestoneKind::StandardSupportEnd,
        date: "2026-02-28",
        source_id: "fuzz:minor-standard",
    })
    .ok()?;
    let minor_extended = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version,
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2027-12-30",
        source_id: "fuzz:minor-support-end",
    })
    .ok()?;
    let minor_upgrade = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version,
        kind: MilestoneKind::Deprecation,
        date: "2027-12-31",
        source_id: "fuzz:minor-upgrade",
    })
    .ok()?;
    Some([
        major_standard,
        major_extended,
        minor_standard,
        minor_extended,
        minor_upgrade,
    ])
}

fn deployment() -> Option<(ResourceKey, EngineId, EngineVersion)> {
    let resource = ResourceKey {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse(REGION).ok()?,
        kind: Kind::parse("AWS::RDS::DBInstance").ok()?,
        id: ResourceId::parse("db-fuzz").ok()?,
    };
    let engine = EngineId::parse("mysql").ok()?;
    let version = EngineVersion::parse("mysql", "5.7.44-RDS.20240208.R2").ok()?;
    Some((resource, engine, version))
}
