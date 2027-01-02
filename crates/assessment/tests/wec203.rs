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

use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::status::SectionStatus;
use inventory_assessment::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput, ViewBuilder,
};
use inventory_assessment::finance::b27::{ReadBounds, read_cur2_from_local_manifest_with};
use inventory_assessment::finance::cur_line::BillingPeriod as CurBillingPeriod;
use inventory_assessment::finance::cur2_adapter::Cur2CostColumn;
use inventory_assessment::prices::p01::{
    Currency, DecimalScaled, Money, PriceDate, Rate, Unit, UsageQuantity, price_quantity,
};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p04::{
    EC2_FAMILY, LicenseModel, OperatingSystem, Platform, Tenancy,
};
use inventory_assessment::waste::wec203::core::{
    Classification, NotAssessedReason, ObservationWindow, PolicyConfig, SizeCode,
};
use inventory_assessment::waste::wec203::{
    self, BillingPeriod as Wec203BillingPeriod, CheckId, CreditCharge, Ec2Evidence, Exclusion,
    Unpriced,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_core::record::{Exclusions, FieldId, KeyRef, MAX_DEPTH, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use parquet::basic::Compression;
use parquet::data_type::{ByteArray, ByteArrayType};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use proptest::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(std::io::Error::other(format!("assertion failed: left `{:?}` does not equal right `{:?}`", left, right)).into());
        }
    }};
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(std::io::Error::other(format!($($arg)+)).into());
        }
    }};
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(std::io::Error::other("assertion failed: condition is false").into());
        }
    }};
    ($condition:expr, $($arg:tt)+) => {{
        if !$condition {
            return Err(std::io::Error::other(format!($($arg)+)).into());
        }
    }};
}

#[path = "wec203/recovery.rs"]
mod recovery;

const PUBLICATION: &str = "2026-03-01T00:00:00Z";
const AT: &str = "2026-02-15T00:00:00Z";
const LEGACY_SKU: &str = "SYNLEGACY";
const CURRENT_SKU: &str = "SYNCURRENT";
const BURSTABLE_SKU: &str = "SYNBURSTABLE";
const BURSTABLE_ALTERNATIVE_SKU: &str = "SYNBURSTALTERNATIVE";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const UNIT_SCALED: i128 = 10_000_000_000;
const UNBOUND_QUOTE_SCALED: i128 = 2_000_000_000;
const LEGACY_RATE: &str = "0.1330000000";
const CURRENT_RATE: &str = "0.0960000000";

fn write_credit_manifest(root: &Path) -> Result<(), Box<dyn Error>> {
    let columns = [
        "bill_billing_period_start_date",
        "bill_payer_account_id",
        "line_item_line_item_type",
        "line_item_usage_account_id",
        "line_item_usage_start_date",
        "line_item_usage_end_date",
        "line_item_usage_amount",
        "line_item_currency_code",
        "line_item_usage_type",
        "product_servicecode",
        "product_region",
        "line_item_availability_zone",
        "line_item_resource_id",
        "line_item_unblended_cost",
    ];
    let schema_fields = columns
        .iter()
        .map(|column| format!("OPTIONAL BYTE_ARRAY {column} (UTF8);"))
        .collect::<Vec<_>>()
        .join(" ");
    let schema = Arc::new(parse_message_type(&format!(
        "message cur {{ {schema_fields} }}"
    ))?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::UNCOMPRESSED)
            .build(),
    );
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut row_group = writer.next_row_group()?;
    for column in columns {
        let value = match column {
            "bill_billing_period_start_date" => "2026-01-01T00:00:00Z",
            "bill_payer_account_id" | "line_item_usage_account_id" => "123456789012",
            "line_item_line_item_type" => "Usage",
            "line_item_usage_start_date" => "2026-01-01T00:00:00Z",
            "line_item_usage_end_date" => "2026-01-31T00:00:00Z",
            "line_item_usage_amount" => "720",
            "line_item_currency_code" => "USD",
            "line_item_usage_type" => "CPUSurplusCredits",
            "product_servicecode" => "AmazonEC2",
            "product_region" => "us-east-1",
            "line_item_availability_zone" => "us-east-1a",
            "line_item_resource_id" => "i-0abc1234",
            "line_item_unblended_cost" => "0.5000000000",
            _ => return Err("unknown CUR2 fixture column".into()),
        };
        let mut column_writer = row_group
            .next_column()?
            .ok_or("Parquet writer ended before its schema")?;
        column_writer.typed::<ByteArrayType>().write_batch(
            &[ByteArray::from(value)],
            Some(&[1]),
            None,
        )?;
        column_writer.close()?;
    }
    row_group.close()?;
    writer.close()?;
    let length = u64::try_from(bytes.len())?;
    let mut hasher = Sha256::new();
    hasher.update(b"inventory-assessment-cur2-shard-v1");
    hasher.update(length.to_le_bytes());
    hasher.update(&bytes);
    let checksum = hasher.finalize();
    let digest = checksum
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    fs::write(root.join("credit.parquet"), &bytes)?;
    fs::write(
        root.join("manifest.json"),
        format!(
            "{{\"format_version\":1,\"billing_period\":\"2026-01\",\"current_version\":1,\"expected_shards\":1,\"shards\":[{{\"partition\":\"credit-partition\",\"path\":\"credit.parquet\",\"sha256\":\"{digest}\",\"bytes\":{length},\"version\":1}}]}}"
        ),
    )?;
    Ok(())
}

fn stage<T, E: std::fmt::Display>(result: Result<T, E>, label: &str) -> Result<T, Box<dyn Error>> {
    result.map_err(|error| std::io::Error::other(format!("{label}: {error}")).into())
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    })
}

fn instance_observation(
    resource: &ResourceKey,
    instance_type: &str,
) -> Result<std::sync::Arc<inventory_core::inventory::Observation>, Box<dyn Error>> {
    let mut builder = RecordBuilder::new(1024, 3, MAX_DEPTH)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(13_214)?)),
        ValueRef::Text(resource.id.as_str()),
    )?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(13_296)?)),
        ValueRef::Text(instance_type),
    )?;
    builder.end()?;
    let record = builder.finish()?;
    Ok(std::sync::Arc::new(
        inventory_core::inventory::Observation::new(
            resource.clone(),
            record,
            &Exclusions::none(),
            None,
        )?,
    ))
}

fn finding_for_check(
    check: CheckId,
    source: &[u8],
    subject: &[u8],
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    let rule_id = match check {
        CheckId::LegacyGenerationPriceGap => b"ec2.legacy_generation_price_gap".as_slice(),
        CheckId::BurstableCreditPremium => b"ec2.burstable_credit_premium".as_slice(),
    };
    finding_with_rule(rule_id, source, subject, period)
}

fn finding(source: &[u8], subject: &[u8], period: u64) -> Result<Finding, Box<dyn Error>> {
    finding_with_rule(b"ec2.legacy_generation_price_gap", source, subject, period)
}

fn finding_with_rule(
    rule_id: &[u8],
    source: &[u8],
    subject: &[u8],
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    finding_with_rule_and_scope(rule_id, source, subject, period, b"aws/123456789012")
}

fn finding_with_rule_and_scope(
    rule_id: &[u8],
    source: &[u8],
    subject: &[u8],
    period: u64,
    scope: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 10 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id,
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period,
            envelope,
        },
    )?)
}

fn view_of<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
) -> Result<
    (
        inventory_assessment::evidence::view::AssessmentView<'a>,
        inventory_assessment::evidence::view::FindingView<'a>,
    ),
    Box<dyn Error>,
> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "savings",
        status: SectionStatus::Complete,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    let view = builder.finish();
    let bound = view
        .findings()
        .next()
        .ok_or("expected one finding in the section view")?;
    Ok((view, bound))
}

fn view_of_findings<'a>(
    findings: &'a [Finding],
    keys: &'a [ResourceKey],
    source: &'a [u8],
) -> Result<inventory_assessment::evidence::view::AssessmentView<'a>, Box<dyn Error>> {
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, source))
        .collect::<Vec<_>>();
    let source_links = keys.iter().map(|key| (key, source)).collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let eligible_resource_count = u32::try_from(keys.len())?;
    builder.add_section(SectionInput {
        id: "savings",
        status: SectionStatus::Complete,
        findings: &finding_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: eligible_resource_count,
            observed: eligible_resource_count,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    Ok(builder.finish())
}

fn safe_report_of<'a>(
    view: &'a inventory_assessment::evidence::view::AssessmentView<'a>,
) -> Result<inventory_assessment::report::redaction::ShareSafeReport<'a>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = inventory_assessment::report::redaction::RedactionPolicy::new(
        &accounts, &resources, &contacts,
    )
    .with_cost_consent();
    Ok(inventory_assessment::report::redaction::share_view(
        view, &policy,
    )?)
}

fn hours(quantity: i128) -> Result<UsageQuantity, Box<dyn Error>> {
    let scaled = quantity
        .checked_mul(UNIT_SCALED)
        .ok_or("hour quantity overflows the scaled unit bound")?;
    Ok(UsageQuantity::new(
        Unit::Hours,
        DecimalScaled::from_scaled(scaled),
    )?)
}

fn credit_charge(
    hours: UsageQuantity,
    hourly_rate_scaled: i128,
    currency: Currency,
    cost_unit: Unit,
) -> Result<CreditCharge, Box<dyn Error>> {
    let cost_quantity = UsageQuantity::new(cost_unit, hours.amount())?;
    let rate = Rate::new(
        Money::new(hourly_rate_scaled, currency),
        cost_unit,
        PriceDate::parse("2026-02-15")?,
    );
    Ok(CreditCharge {
        hours,
        amount: price_quantity(rate, cost_quantity)?,
    })
}

fn product(sku: &str, instance_type: &str) -> Value {
    json!({
        "sku": sku,
        "productFamily": EC2_FAMILY,
        "attributes": {
            "instanceType": instance_type,
            "operatingSystem": "Linux",
            "platform": "NA",
            "regionCode": "us-east-1",
            "tenancy": "Shared",
            "licenseModel": "No License required",
            "servicecode": "AmazonEC2"
        }
    })
}

fn term(sku: &str, price: &str) -> Value {
    let code = "JRTCKXETXF";
    let dimension = format!("{sku}.{code}.hourly");
    json!({
        "sku": sku, "offerTermCode": code, "effectiveDate": "2026-01-01T00:00:00Z",
        "termAttributes": {}, "priceDimensions": {(dimension.clone()): {
            "rateCode": dimension, "description": "EC2 on demand",
            "unit": "Hrs", "beginRange": "0", "endRange": "Inf",
            "appliesTo": [], "pricePerUnit": {"USD": price}
        }}
    })
}

fn index_for<const N: usize>(
    region: &Region,
    types: [(&str, &str, &str); N],
) -> Result<PriceIndex, Box<dyn Error>> {
    let mut products = serde_json::Map::new();
    let mut terms = serde_json::Map::new();
    for (sku, instance_type, price) in types {
        products.insert(sku.to_string(), product(sku, instance_type));
        terms.insert(
            sku.to_string(),
            json!({ (format!("{sku}.JRTCKXETXF")): term(sku, price) }),
        );
    }
    let document = json!({
        "formatVersion": "v1.0",
        "publicationDate": PUBLICATION,
        "products": products,
        "terms": {"OnDemand": terms},
    });
    let bytes = stage(serde_json::to_vec(&document), "serialize offer")?;
    stage(
        ingest_offer_file(Partition::Aws, region.clone(), &bytes),
        "ingest offer file",
    )
}

const LEGACY_TYPE: &str = "m3.large";
const CURRENT_TYPE: &str = "m5.large";
const BURSTABLE_TYPE: &str = "t3.small";
const BURSTABLE_RATE: &str = "0.0208000000";
const BURSTABLE_ALTERNATIVE_TYPE: &str = "m5.small";
const BURSTABLE_ALTERNATIVE_RATE: &str = "0.0100000000";

fn legacy_pricing<'a>(
    index: &'a PriceIndex,
    region: &'a Region,
) -> Result<wec203::LegacyPricing<'a>, Box<dyn Error>> {
    Ok(wec203::LegacyPricing {
        index,
        region,
        partition: Partition::Aws,
        platform: Platform::Linux,
        operating_system: OperatingSystem::Linux,
        tenancy: Tenancy::Shared,
        license_model: LicenseModel::NoLicenseRequired,
        currency: Currency::USD,
        at: stage(PriceInstant::parse(AT), "parse price instant")?,
    })
}

struct Case<'a> {
    index: &'a PriceIndex,
    region: &'a Region,
}

struct EvidenceSubject<'a> {
    resource: &'a ResourceKey,
    deployed: &'a str,
}

impl<'a> Case<'a> {
    fn evidence(
        &self,
        subject: EvidenceSubject<'a>,
        target: Option<&'a str>,
        window: Option<ObservationWindow>,
        billed: Option<UsageQuantity>,
        credit: Option<CreditCharge>,
        exclusion: Option<Exclusion>,
    ) -> Result<Ec2Evidence<'a>, Box<dyn Error>> {
        Ok(Ec2Evidence {
            inventory_observation: instance_observation(subject.resource, subject.deployed)?,
            resource: subject.resource,
            subject_key: subject.resource.id.as_str(),
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            evidence_period: 17,
            deployed_instance_type: subject.deployed,
            target_instance_type: target,
            observation: window,
            billed_hours: billed,
            legacy_pricing: Some(legacy_pricing(self.index, self.region)?),
            credit,
            exclusion,
        })
    }
}

fn legacy_window() -> ObservationWindow {
    ObservationWindow {
        start_ms: 0,
        end_ms: 2_592_000_000,
    }
}

fn full_legacy<'a>(
    case: &Case<'a>,
    resource: &'a ResourceKey,
) -> Result<Ec2Evidence<'a>, Box<dyn Error>> {
    case.evidence(
        EvidenceSubject {
            resource,
            deployed: LEGACY_TYPE,
        },
        Some(CURRENT_TYPE),
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )
}

fn full_burstable<'a>(
    case: &Case<'a>,
    resource: &'a ResourceKey,
) -> Result<Ec2Evidence<'a>, Box<dyn Error>> {
    case.evidence(
        EvidenceSubject {
            resource,
            deployed: BURSTABLE_TYPE,
        },
        Some(BURSTABLE_ALTERNATIVE_TYPE),
        Some(ObservationWindow {
            start_ms: 1_767_225_600_000,
            end_ms: 1_769_817_600_000,
        }),
        Some(hours(720)?),
        None,
        None,
    )
}

const CONFIG: PolicyConfig = PolicyConfig {
    required_lookback_hours: 720,
    savings_threshold_scaled: UNIT_SCALED,
};

fn savings_of(outcome: &wec203::AssessmentOutcome<'_>) -> Option<i128> {
    outcome.savings_scaled()
}

fn total(outcomes: &[wec203::AssessmentOutcome<'_>]) -> Option<i128> {
    wec203::total_savings_scaled(outcomes)
}

fn any_priced(outcomes: &[wec203::AssessmentOutcome<'_>]) -> bool {
    outcomes
        .iter()
        .any(|outcome| outcome.savings_scaled().is_some())
}

fn csv_for_check(
    check: CheckId,
    evidence: &Ec2Evidence<'_>,
    key: &ResourceKey,
    source: &[u8],
) -> Result<String, Box<dyn Error>> {
    let outcome = wec203::assess_one(check, evidence);
    let finding = finding_for_check(
        check,
        source,
        outcome.subject_key().as_bytes(),
        outcome.evidence_period(),
    )?;
    let (view, _) = view_of(&finding, key, source)?;
    let safe = safe_report_of(&view)?;
    Ok(wec203::encode_assessment_batch(
        &view,
        &safe,
        std::slice::from_ref(evidence),
        "USD",
        Wec203BillingPeriod::Monthly,
    )?)
}

fn cleanup_guidance(
    outcomes: &[wec203::AssessmentOutcome<'_>],
) -> Option<wec203::core::Remediation> {
    outcomes.iter().find_map(|outcome| outcome.remediation())
}

#[test]
fn legacy_gap_prices_only_the_price_gap_id() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let priced = stage(
        wec203::priced_component(CheckId::LegacyGenerationPriceGap, &evidence)
            .ok_or("priced legacy gap should resolve"),
        "resolve priced component",
    )?;
    ensure_eq!(priced.amount().scaled_units(), 185_000_000_000);
    ensure_eq!(priced.currency(), Currency::USD);
    ensure_eq!(priced.unit(), "hourly-cost");
    ensure_eq!(priced.source(), "inventory+price-index");
    let other = wec203::assess_one(CheckId::BurstableCreditPremium, &evidence);
    ensure_eq!(other.classification(), Classification::NotEligible);
    Ok(())
}

#[test]
fn cur2_credit_status_retains_verified_source_provenance() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (BURSTABLE_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
            (
                BURSTABLE_ALTERNATIVE_SKU,
                BURSTABLE_ALTERNATIVE_TYPE,
                BURSTABLE_ALTERNATIVE_RATE,
            ),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_burstable(&case, &key)?;
    let source: &[u8] = b"aws.ec2.instance-description+aws.cur.line-item";
    let finding = finding_for_check(
        CheckId::BurstableCreditPremium,
        source,
        key.id.as_str().as_bytes(),
        evidence.evidence_period,
    )?;
    let (view, _) = view_of(&finding, &key, source)?;
    let safe = safe_report_of(&view)?;
    let root = tempfile::tempdir()?;
    write_credit_manifest(root.path())?;
    let period = CurBillingPeriod::parse("2026-01")?;
    let (read, projected) = read_cur2_from_local_manifest_with(
        root.path(),
        Path::new("manifest.json"),
        &period,
        &ReadBounds::standard(),
        |billing, costs| {
            wec203::project_assessment_batch_with_cur2(
                &view,
                &safe,
                std::slice::from_ref(&evidence),
                billing,
                costs,
                "USD",
                Wec203BillingPeriod::Monthly,
            )
            .map_err(Box::<dyn Error>::from)
        },
    )?;
    ensure_eq!(
        read.coverage(),
        inventory_assessment::finance::b27::Cur2Coverage::CompleteProvisional
    );
    let projection = projected
        .ok_or("complete CUR2 manifest did not invoke the consumer")?
        .map_err(|error| format!("CUR2 consumer projection failed: {error}"))?;
    let outcome = projection
        .outcomes()
        .iter()
        .find(|outcome| outcome.check_id() == CheckId::BurstableCreditPremium)
        .ok_or("consumer omitted the burstable premium outcome")?;
    ensure_eq!(
        outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours)
    );
    match outcome.credit_evidence() {
        Some(wec203::CreditEvidenceStatus::QualifyingUnpriced {
            source_file_id,
            row_number,
            cost_column,
            ..
        }) => {
            ensure_eq!(source_file_id, "credit-partition");
            ensure_eq!(*row_number, 1);
            ensure_eq!(*cost_column, Cur2CostColumn::UnblendedCost);
        }
        other => return Err(format!("expected bound CUR2 provenance, got {other:?}").into()),
    }
    ensure!(
        projection
            .csv()
            .ends_with("123456789012,,USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn burstable_requires_approved_same_size_alternative() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(&region, [(BURSTABLE_SKU, BURSTABLE_TYPE, BURSTABLE_RATE)])?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        None,
        Some(legacy_window()),
        Some(hours(720)?),
        None,
        None,
    )?;
    ensure_eq!(
        wec203::assess_one(CheckId::BurstableCreditPremium, &evidence).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingTargetType),
    );
    let wrong_family = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        Some(BURSTABLE_TYPE),
        Some(legacy_window()),
        Some(hours(720)?),
        None,
        None,
    )?;
    ensure_eq!(
        wec203::assess_one(CheckId::BurstableCreditPremium, &wrong_family).classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidTarget),
    );
    Ok(())
}

#[test]
fn burstable_without_subject_bound_cur_charge_stays_unpriced() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
            (
                BURSTABLE_ALTERNATIVE_SKU,
                BURSTABLE_ALTERNATIVE_TYPE,
                BURSTABLE_ALTERNATIVE_RATE,
            ),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_burstable(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::BurstableCreditPremium, &evidence);
    ensure_eq!(
        outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(outcome.savings_scaled(), None);
    ensure_eq!(outcome.currency(), None);
    ensure_eq!(
        wec203::priced_component(CheckId::BurstableCreditPremium, &evidence),
        None
    );
    let other = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    ensure_eq!(other.classification(), Classification::NotEligible);
    Ok(())
}

#[test]
fn caller_supplied_credit_quote_is_not_authoritative_billing_evidence() -> Result<(), Box<dyn Error>>
{
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
            (
                BURSTABLE_ALTERNATIVE_SKU,
                BURSTABLE_ALTERNATIVE_TYPE,
                BURSTABLE_ALTERNATIVE_RATE,
            ),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        Some(BURSTABLE_ALTERNATIVE_TYPE),
        Some(legacy_window()),
        None,
        Some(credit_charge(
            hours(40)?,
            UNBOUND_QUOTE_SCALED,
            Currency::USD,
            Unit::Requests,
        )?),
        None,
    )?;
    let outcome = wec203::assess_one(CheckId::BurstableCreditPremium, &evidence);
    ensure_eq!(
        outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(outcome.currency(), None);
    ensure_eq!(
        wec203::priced_component(CheckId::BurstableCreditPremium, &evidence),
        None,
    );
    Ok(())
}

fn public_policy_ids_case(
    billed_hours: i128,
    caller_hours: i128,
    caller_rate_scaled: i128,
    caller_eur: bool,
    requests_unit: bool,
) -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
            ("SYNBURSTABLE", BURSTABLE_TYPE, BURSTABLE_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let legacy = full_legacy(&case, &key).and_then(|mut evidence| {
        evidence.billed_hours = Some(hours(billed_hours)?);
        Ok(evidence)
    })?;

    let legacy_outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &legacy);
    let expected_gap = billed_hours
        .checked_mul(370_000_000)
        .ok_or("oracle savings overflow")?;
    ensure_eq!(legacy_outcome.savings_scaled(), Some(expected_gap));
    let legacy_component = wec203::priced_component(CheckId::LegacyGenerationPriceGap, &legacy)
        .ok_or("legacy gap lacks priced component")?;
    ensure_eq!(legacy_component.amount().scaled_units(), expected_gap);
    ensure_eq!(legacy_component.currency(), Currency::USD);
    ensure_eq!(legacy_component.unit(), "hourly-cost");
    ensure_eq!(legacy_component.source(), "inventory+price-index");
    let legacy_csv = csv_for_check(
        CheckId::LegacyGenerationPriceGap,
        &legacy,
        &key,
        b"aws.ec2.instance-description+aws.pricing.offer-file",
    )?;
    let expected_whole = expected_gap
        .checked_div(UNIT_SCALED)
        .ok_or("oracle whole-unit division failed")?;
    let expected_fraction = expected_gap
        .checked_rem(UNIT_SCALED)
        .ok_or("oracle fractional remainder failed")?;
    let expected_amount = format!("{expected_whole}.{expected_fraction:010}");
    ensure!(
        legacy_csv.ends_with(&format!(
            "123456789012,{expected_amount},USD,monthly,known\r\n"
        )),
        "legacy CSV did not carry the independently calculated amount: {legacy_csv}"
    );
    ensure_eq!(
        wec203::assess_one(CheckId::BurstableCreditPremium, &legacy).classification(),
        Classification::NotEligible,
    );

    let cost_unit = if requests_unit {
        Unit::Requests
    } else {
        Unit::Hours
    };
    let caller_currency = if caller_eur {
        Currency::parse("EUR")?
    } else {
        Currency::USD
    };
    let burst = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        Some(BURSTABLE_ALTERNATIVE_TYPE),
        Some(legacy_window()),
        None,
        Some(credit_charge(
            hours(caller_hours)?,
            caller_rate_scaled,
            caller_currency,
            cost_unit,
        )?),
        None,
    )?;
    let burst_outcome = wec203::assess_one(CheckId::BurstableCreditPremium, &burst);
    ensure_eq!(
        burst_outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(burst_outcome.savings_scaled(), None);
    ensure_eq!(burst_outcome.currency(), None);
    ensure_eq!(
        wec203::priced_component(CheckId::BurstableCreditPremium, &burst),
        None
    );
    let burst_csv = csv_for_check(
        CheckId::BurstableCreditPremium,
        &burst,
        &key,
        b"aws.ec2.instance-description+aws.cur.line-item",
    )?;
    ensure!(
        burst_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "burstable CSV published caller-supplied credit savings: {burst_csv}"
    );
    let all_outcomes = wec203::assess_all(&burst);
    ensure_eq!(all_outcomes.len(), 2);
    ensure!(
        all_outcomes
            .iter()
            .any(|outcome| outcome.check_id() == CheckId::LegacyGenerationPriceGap)
    );
    ensure!(
        all_outcomes
            .iter()
            .any(|outcome| outcome.check_id() == CheckId::BurstableCreditPremium)
    );
    ensure_eq!(
        wec203::assess_one(CheckId::LegacyGenerationPriceGap, &burst).classification(),
        Classification::NotEligible,
    );
    Ok(())
}

#[test]
fn public_policy_ids_minimized_regression_case_is_rejected_by_the_oracle()
-> Result<(), Box<dyn Error>> {
    public_policy_ids_case(28, 100, 100_000_000, false, false)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0203),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_policy_ids_preserve_price_gap_and_reject_unbound_credit_quotes(
        billed_hours in 28i128..=720,
        caller_hours in 100i128..=720,
        caller_rate_scaled in 100_000_000i128..=10_000_000_000,
        caller_eur in any::<bool>(),
        requests_unit in any::<bool>(),
    ) {
        public_policy_ids_case(billed_hours, caller_hours, caller_rate_scaled, caller_eur, requests_unit)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
    }
}

#[test]
fn assess_one_carries_id_evidence_and_priced_component() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    ensure_eq!(outcome.check_id(), CheckId::LegacyGenerationPriceGap);
    ensure_eq!(outcome.lookback_hours(), Some(720));
    ensure_eq!(savings_of(&outcome), Some(185_000_000_000));
    ensure_eq!(outcome.currency(), Some(Currency::USD));
    ensure_eq!(outcome.unpriced(), None);
    Ok(())
}

#[test]
fn assess_all_yields_one_item_per_subject_and_id() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcomes = wec203::assess_all(&evidence);
    let [legacy_outcome, burstable_outcome] = outcomes.as_slice() else {
        return Err("expected one outcome per policy ID".into());
    };
    ensure_eq!(legacy_outcome.check_id(), CheckId::LegacyGenerationPriceGap);
    ensure_eq!(savings_of(legacy_outcome), Some(185_000_000_000));
    ensure_eq!(
        burstable_outcome.check_id(),
        CheckId::BurstableCreditPremium
    );
    ensure_eq!(savings_of(burstable_outcome), None);
    ensure_eq!(burstable_outcome.unpriced(), Some(Unpriced::NotEligible));
    let again = wec203::assess_all(&evidence);
    ensure_eq!(
        outcomes
            .iter()
            .map(|outcome| outcome.check_id())
            .collect::<Vec<_>>(),
        again
            .iter()
            .map(|outcome| outcome.check_id())
            .collect::<Vec<_>>(),
    );
    ensure_eq!(total(&outcomes), Some(185_000_000_000));
    ensure!(any_priced(&outcomes));
    Ok(())
}

#[test]
fn check_table_and_registration_are_stable() -> Result<(), Box<dyn Error>> {
    ensure_eq!(wec203::registration_entries().len(), 2);
    let legacy = wec203::spec_for(CheckId::LegacyGenerationPriceGap);
    ensure_eq!(legacy.check_id.as_str(), "legacy-generation-price-gap");
    let legacy_finding =
        finding_for_check(CheckId::LegacyGenerationPriceGap, b"source", b"subject", 1)?;
    ensure_eq!(legacy_finding.rule_id(), b"ec2.legacy_generation_price_gap",);
    ensure_eq!(legacy.source, "inventory+price-index");
    ensure_eq!(legacy.unit, "hourly-cost");
    ensure_eq!(
        legacy.signal,
        "legacy-generation hourly rate above the same-size current-generation rate",
    );
    ensure_eq!(legacy.default_threshold_scaled, UNIT_SCALED);
    ensure_eq!(legacy.default_lookback_hours, 720);
    ensure_eq!(legacy.exclusions_blocked, "protection|retention");
    ensure!(!legacy.remediation.is_empty());
    let burstable = wec203::spec_for(CheckId::BurstableCreditPremium);
    ensure_eq!(burstable.check_id.as_str(), "burstable-credit-premium");
    let burstable_finding =
        finding_for_check(CheckId::BurstableCreditPremium, b"source", b"subject", 1)?;
    ensure_eq!(burstable_finding.rule_id(), b"ec2.burstable_credit_premium",);
    ensure_eq!(burstable.source, "billing-ledger");
    ensure_eq!(burstable.unit, "credit-charge");
    ensure_eq!(
        burstable.signal,
        "billed surplus (unbanked) CPU credits over the proven window",
    );
    ensure_eq!(burstable.default_threshold_scaled, UNIT_SCALED);
    ensure_eq!(burstable.default_lookback_hours, 720);
    ensure_eq!(burstable.exclusions_blocked, "protection|retention");
    ensure!(!burstable.remediation.is_empty());
    Ok(())
}

fn priced_legacy_gap(
    index: &PriceIndex,
    region: &Region,
    key: &ResourceKey,
    deployed: &str,
    target: &str,
) -> Result<Classification, Box<dyn Error>> {
    let case = Case { index, region };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: key,
            deployed,
        },
        Some(target),
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )?;
    Ok(wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence).classification())
}

fn legacy_gap_classification(
    index: &PriceIndex,
    region: &Region,
    key: &ResourceKey,
    billed_hours: i128,
) -> Result<Classification, Box<dyn Error>> {
    let case = Case { index, region };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: key,
            deployed: LEGACY_TYPE,
        },
        Some(CURRENT_TYPE),
        Some(legacy_window()),
        Some(hours(billed_hours)?),
        None,
        None,
    )?;
    Ok(wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence).classification())
}

#[test]
fn instance_size_parser_preserves_full_token_for_target_matching() -> Result<(), Box<dyn Error>> {
    let micro = wec203::profile_for("m3.micro").ok_or("known legacy type was rejected")?;
    let medium = wec203::profile_for("m5.medium").ok_or("known current type was rejected")?;
    ensure_eq!(micro.size_code, SizeCode::Micro);
    ensure_eq!(medium.size_code, SizeCode::Medium);
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, "m3.micro", "0.0222"),
            (CURRENT_SKU, "m5.medium", "0.0464"),
        ],
    )?;
    let key = resource_key()?;
    let classification = priced_legacy_gap(&index, &region, &key, "m3.micro", "m5.medium")?;
    ensure_eq!(
        classification,
        Classification::NotAssessed(NotAssessedReason::InvalidTarget),
    );
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: "m3.micro",
        },
        Some("m5.medium"),
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )?;
    ensure_eq!(
        wec203::priced_component(CheckId::LegacyGenerationPriceGap, &evidence),
        None,
    );
    ensure_eq!(wec203::profile_for("m3.weirdsize"), None);
    ensure_eq!(wec203::profile_for("m3.large.extra"), None);
    Ok(())
}

#[test]
fn threshold_exact_equality_flags() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, "0.0040000000"),
            (CURRENT_SKU, CURRENT_TYPE, "0.0000000000"),
        ],
    )?;
    let key = resource_key()?;
    let classification = legacy_gap_classification(&index, &region, &key, 250)?;
    ensure_eq!(
        classification,
        Classification::Priced {
            savings_scaled: UNIT_SCALED,
        }
    );
    Ok(())
}

#[test]
fn threshold_one_below_does_not_flag() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, "0.0040000000"),
            (CURRENT_SKU, CURRENT_TYPE, "0.0000000000"),
        ],
    )?;
    let key = resource_key()?;
    let classification = legacy_gap_classification(&index, &region, &key, 249)?;
    ensure!(matches!(
        classification,
        Classification::BelowThreshold { .. }
    ));
    Ok(())
}

#[test]
fn threshold_one_above_flags() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, "0.0040000000"),
            (CURRENT_SKU, CURRENT_TYPE, "0.0000000000"),
        ],
    )?;
    let key = resource_key()?;
    let classification = legacy_gap_classification(&index, &region, &key, 251)?;
    ensure!(matches!(classification, Classification::Priced { .. }));
    Ok(())
}

#[test]
fn zero_and_negative_delta_never_flag() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, LEGACY_RATE),
        ],
    )?;
    let key = resource_key()?;
    let same = legacy_gap_classification(&index, &region, &key, 720)?;
    ensure!(matches!(same, Classification::BelowThreshold { .. }));
    let pricier = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, "0.2000000000"),
        ],
    )?;
    let loss = legacy_gap_classification(&pricier, &region, &key, 720)?;
    ensure!(matches!(loss, Classification::BelowThreshold { .. }));
    Ok(())
}

#[test]
fn caller_supplied_zero_credit_quote_is_still_unassessed() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
            (
                BURSTABLE_ALTERNATIVE_SKU,
                BURSTABLE_ALTERNATIVE_TYPE,
                BURSTABLE_ALTERNATIVE_RATE,
            ),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        Some(BURSTABLE_ALTERNATIVE_TYPE),
        Some(legacy_window()),
        Some(hours(40)?),
        Some(credit_charge(
            hours(40)?,
            UNBOUND_QUOTE_SCALED,
            Currency::USD,
            Unit::Hours,
        )?),
        None,
    )?;
    let classification =
        wec203::assess_one(CheckId::BurstableCreditPremium, &evidence).classification();
    ensure_eq!(
        classification,
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    Ok(())
}

#[test]
fn missing_observation_window_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
            (BURSTABLE_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let legacy = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        Some(CURRENT_TYPE),
        None,
        Some(hours(500)?),
        None,
        None,
    )?;
    ensure_eq!(
        wec203::assess_one(CheckId::LegacyGenerationPriceGap, &legacy).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let burstable = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        None,
        None,
        None,
        Some(credit_charge(
            hours(40)?,
            UNBOUND_QUOTE_SCALED,
            Currency::USD,
            Unit::Hours,
        )?),
        None,
    )?;
    ensure_eq!(
        wec203::assess_one(CheckId::BurstableCreditPremium, &burstable).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    Ok(())
}

#[test]
fn short_observation_window_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let short_window = ObservationWindow {
        start_ms: 0,
        end_ms: 2_588_400_000,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        Some(CURRENT_TYPE),
        Some(short_window),
        Some(hours(500)?),
        None,
        None,
    )?;
    ensure_eq!(
        wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence).classification(),
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
    );
    Ok(())
}

#[test]
fn legacy_pricing_must_match_deployed_resource_region() -> Result<(), Box<dyn Error>> {
    let resource_region = stage(Region::parse("us-east-1"), "parse resource region")?;
    let other_region = stage(Region::parse("us-west-2"), "parse price region")?;
    let index = index_for(
        &other_region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &other_region,
    };
    let mut evidence = full_legacy(&case, &key)?;
    let pricing = evidence
        .legacy_pricing
        .ok_or("missing legacy pricing fixture")?;
    evidence.legacy_pricing = Some(wec203::LegacyPricing {
        region: &other_region,
        ..pricing
    });
    ensure_eq!(key.region, resource_region);
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    ensure_eq!(
        outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSourcePrice),
    );
    ensure_eq!(outcome.savings_scaled(), None);
    ensure_eq!(
        wec203::priced_component(CheckId::LegacyGenerationPriceGap, &evidence),
        None
    );
    let csv = csv_for_check(
        CheckId::LegacyGenerationPriceGap,
        &evidence,
        &key,
        b"aws.ec2.instance-description+aws.pricing.offer-file",
    )?;
    ensure_eq!(csv.lines().count(), 2, "header plus one unknown row: {csv}");
    ensure!(csv.ends_with("123456789012,,USD,monthly,unknown\r\n"));
    Ok(())
}

#[test]
fn missing_required_fields_are_unknown_no_savings() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let no_target = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        None,
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )?;
    ensure!(matches!(
        wec203::assess_one(CheckId::LegacyGenerationPriceGap, &no_target).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingTargetPrice)
            | Classification::NotAssessed(NotAssessedReason::MissingTargetType)
    ));
    let no_hours = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        Some(CURRENT_TYPE),
        Some(legacy_window()),
        None,
        None,
        None,
    )?;
    ensure!(matches!(
        wec203::assess_one(CheckId::LegacyGenerationPriceGap, &no_hours).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingBilledHours)
            | Classification::NotAssessed(NotAssessedReason::MissingSourcePrice)
            | Classification::NotAssessed(NotAssessedReason::MissingTargetPrice)
    ));
    let no_cost = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        Some(BURSTABLE_ALTERNATIVE_TYPE),
        Some(legacy_window()),
        None,
        Some(credit_charge(hours(720)?, 0, Currency::USD, Unit::Hours)?),
        None,
    )?;
    ensure_eq!(
        wec203::assess_one(CheckId::BurstableCreditPremium, &no_cost).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    Ok(())
}

#[test]
fn not_assessed_item_has_no_savings_and_explicit_reason() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        None,
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    ensure_eq!(savings_of(&outcome), None);
    ensure_eq!(
        outcome.unpriced(),
        Some(Unpriced::NotAssessed(NotAssessedReason::MissingTargetType)).or(Some(
            Unpriced::NotAssessed(NotAssessedReason::MissingTargetPrice)
        ))
    );
    let outcomes = wec203::assess_all(&evidence);
    ensure!(total(&outcomes).is_some());
    ensure!(!any_priced(&outcomes));
    ensure_eq!(cleanup_guidance(&outcomes), None);
    Ok(())
}

fn exclusion_case<'a>(
    index: &'a PriceIndex,
    region: &'a Region,
    key: &'a ResourceKey,
    exclusion: Exclusion,
    burstable: bool,
) -> Result<Vec<wec203::AssessmentOutcome<'a>>, Box<dyn Error>> {
    let case = Case { index, region };
    let evidence = if burstable {
        full_burstable(&case, key)?
    } else {
        full_legacy(&case, key)?
    };
    let inner_evidence = Ec2Evidence {
        exclusion: Some(exclusion),
        ..evidence.clone()
    };
    Ok(wec203::assess_all(&inner_evidence))
}

#[test]
fn protection_blocks_cleanup_guidance_and_savings() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let outcomes = exclusion_case(&index, &region, &key, Exclusion::Protection, false)?;
    ensure!(!any_priced(&outcomes));
    ensure_eq!(cleanup_guidance(&outcomes), None);
    let legacy_outcome = outcomes.first().ok_or("missing legacy outcome")?;
    ensure_eq!(legacy_outcome.unpriced(), Some(Unpriced::Excluded));
    Ok(())
}

#[test]
fn inventory_type_mismatch_cannot_price_another_resource_as_legacy() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let valid = full_legacy(&case, &key)?;
    let mismatched = Ec2Evidence {
        inventory_observation: instance_observation(&key, CURRENT_TYPE)?,
        deployed_instance_type: LEGACY_TYPE,
        ..valid.clone()
    };
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &mismatched);
    ensure_eq!(
        outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation),
    );
    ensure_eq!(outcome.savings_scaled(), None);
    ensure_eq!(
        wec203::priced_component(CheckId::LegacyGenerationPriceGap, &mismatched),
        None,
    );
    Ok(())
}

#[test]
fn retention_blocks_cleanup_guidance_and_savings() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
            (
                BURSTABLE_ALTERNATIVE_SKU,
                BURSTABLE_ALTERNATIVE_TYPE,
                BURSTABLE_ALTERNATIVE_RATE,
            ),
        ],
    )?;
    let key = resource_key()?;
    let outcomes = exclusion_case(&index, &region, &key, Exclusion::Retention, true)?;
    ensure!(!any_priced(&outcomes));
    ensure_eq!(cleanup_guidance(&outcomes), None);
    let burstable_outcome = outcomes.get(1).ok_or("missing burstable outcome")?;
    ensure_eq!(burstable_outcome.unpriced(), Some(Unpriced::Excluded));
    Ok(())
}

#[test]
fn priced_legacy_subject_gets_guidance_but_burstable_stays_unpriced() -> Result<(), Box<dyn Error>>
{
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let legacy = full_legacy(&case, &key)?;
    let outcomes = wec203::assess_all(&legacy);
    ensure_eq!(
        cleanup_guidance(&outcomes),
        Some(wec203::core::Remediation::UpgradeLegacyInstance)
    );
    let burstable = full_burstable(&case, &key)?;
    let burstable_outcomes = wec203::assess_all(&burstable);
    ensure_eq!(
        burstable_outcomes.len(),
        wec203::registration_entries().len()
    );
    let legacy_outcome = burstable_outcomes
        .iter()
        .find(|outcome| outcome.check_id() == CheckId::LegacyGenerationPriceGap)
        .ok_or("legacy outcome is missing")?;
    ensure_eq!(legacy_outcome.classification(), Classification::NotEligible);
    let burstable_outcome = burstable_outcomes
        .iter()
        .find(|outcome| outcome.check_id() == CheckId::BurstableCreditPremium)
        .ok_or("burstable outcome is missing")?;
    ensure_eq!(burstable_outcome.lookback_hours(), Some(720));
    ensure_eq!(
        burstable_outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours)
    );
    ensure_eq!(burstable_outcome.remediation(), None);
    ensure_eq!(burstable_outcome.savings_scaled(), None);
    ensure_eq!(burstable_outcome.currency(), None);
    ensure_eq!(cleanup_guidance(&burstable_outcomes), None);
    Ok(())
}

#[test]
fn negative_quantities_are_invalid_not_savings() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: BURSTABLE_TYPE,
        },
        Some(BURSTABLE_ALTERNATIVE_TYPE),
        Some(legacy_window()),
        None,
        Some(credit_charge(
            hours(1)?,
            UNIT_SCALED
                .checked_mul(-5)
                .ok_or("negative quote overflow")?,
            Currency::USD,
            Unit::Hours,
        )?),
        None,
    )?;
    ensure_eq!(
        wec203::assess_one(CheckId::BurstableCreditPremium, &evidence).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours)
    );
    Ok(())
}

#[test]
fn negative_config_is_invalid_config_not_savings() -> Result<(), Box<dyn Error>> {
    let bad_threshold = PolicyConfig {
        required_lookback_hours: 720,
        savings_threshold_scaled: -1,
    };
    ensure_eq!(
        wec203::core::classify(
            CheckId::LegacyGenerationPriceGap,
            wec203::profile_for(LEGACY_TYPE).ok_or("legacy profile is unknown")?,
            wec203::profile_for(CURRENT_TYPE),
            wec203::core::EvidenceFacts {
                observation: Some(legacy_window()),
                billed_hours_scaled: Some(
                    UNIT_SCALED
                        .checked_mul(500)
                        .ok_or("billed hours overflow")?
                ),
                legacy_cost_scaled: Some(
                    UNIT_SCALED.checked_mul(12).ok_or("legacy cost overflow")?
                ),
                target_cost_scaled: Some(UNIT_SCALED.checked_mul(8).ok_or("target cost overflow")?),
                credit_hours_scaled: None,
                credit_cost_scaled: None,
                exclusion: None,
            },
            bad_threshold,
        )
        .classification,
        Classification::NotAssessed(NotAssessedReason::InvalidConfig)
    );
    Ok(())
}

#[test]
fn burstable_core_requires_billed_charge_and_approved_alternative() -> Result<(), Box<dyn Error>> {
    let deployed = wec203::profile_for(BURSTABLE_TYPE).ok_or("burstable profile is unknown")?;
    let target = wec203::profile_for(BURSTABLE_ALTERNATIVE_TYPE);
    let observation = Some(legacy_window());
    let facts = wec203::core::EvidenceFacts {
        observation,
        legacy_cost_scaled: Some(100 * UNIT_SCALED),
        target_cost_scaled: Some(148 * UNIT_SCALED),
        credit_hours_scaled: None,
        credit_cost_scaled: None,
        ..wec203::core::EvidenceFacts::default()
    };
    let classification = |next_facts, next_target| {
        wec203::core::classify(
            CheckId::BurstableCreditPremium,
            deployed,
            next_target,
            next_facts,
            CONFIG,
        )
        .classification
    };
    ensure_eq!(
        classification(
            wec203::core::EvidenceFacts {
                credit_cost_scaled: None,
                ..facts
            },
            target
        ),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(
        classification(
            wec203::core::EvidenceFacts {
                credit_cost_scaled: Some(0),
                ..facts
            },
            target
        ),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    let known_hours = wec203::core::EvidenceFacts {
        credit_hours_scaled: Some(720 * UNIT_SCALED),
        ..facts
    };
    ensure_eq!(
        classification(known_hours, target),
        Classification::NotAssessed(NotAssessedReason::MissingCreditCharge),
    );
    ensure_eq!(
        classification(facts, None),
        Classification::NotAssessed(NotAssessedReason::MissingTargetType),
    );
    ensure_eq!(
        classification(
            wec203::core::EvidenceFacts {
                target_cost_scaled: None,
                ..facts
            },
            target
        ),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(
        classification(facts, target),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    ensure_eq!(
        classification(
            wec203::core::EvidenceFacts {
                credit_hours_scaled: Some(-1),
                ..facts
            },
            target
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
    Ok(())
}

#[test]
fn overflow_is_not_assessed_not_panicked() -> Result<(), Box<dyn Error>> {
    let legacy = wec203::profile_for(LEGACY_TYPE).ok_or("legacy profile is unknown")?;
    let target = wec203::profile_for(CURRENT_TYPE);
    let facts = wec203::core::EvidenceFacts {
        observation: Some(legacy_window()),
        billed_hours_scaled: Some(i128::MAX),
        legacy_cost_scaled: Some(i128::MAX),
        target_cost_scaled: Some(0),
        credit_hours_scaled: None,
        credit_cost_scaled: None,
        exclusion: None,
    };
    let classification = wec203::core::classify(
        CheckId::LegacyGenerationPriceGap,
        legacy,
        target,
        facts,
        CONFIG,
    )
    .classification;
    ensure!(matches!(
        classification,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
            | Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    ));
    Ok(())
}

#[test]
fn family_and_generation_gate_each_id() -> Result<(), Box<dyn Error>> {
    let current = wec203::profile_for(CURRENT_TYPE).ok_or("current profile is unknown")?;
    let facts = wec203::core::EvidenceFacts::default();
    ensure_eq!(
        wec203::core::classify(
            CheckId::LegacyGenerationPriceGap,
            current,
            Some(current),
            facts,
            CONFIG
        )
        .classification,
        Classification::NotEligible
    );
    let burstable = wec203::profile_for(BURSTABLE_TYPE).ok_or("burstable profile is unknown")?;
    ensure_eq!(
        wec203::core::classify(
            CheckId::LegacyGenerationPriceGap,
            burstable,
            Some(current),
            facts,
            CONFIG,
        )
        .classification,
        Classification::NotEligible
    );
    let legacy = wec203::profile_for(LEGACY_TYPE).ok_or("legacy profile is unknown")?;
    ensure_eq!(
        wec203::core::classify(CheckId::BurstableCreditPremium, legacy, None, facts, CONFIG)
            .classification,
        Classification::NotEligible
    );
    Ok(())
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_id() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
            ("SYNBURSTABLE", BURSTABLE_TYPE, BURSTABLE_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };

    let legacy = full_legacy(&case, &key)?;
    let legacy_outcomes = wec203::assess_many(&[legacy.clone(), legacy])?;
    ensure_eq!(legacy_outcomes.len(), 2);
    for check in [
        CheckId::LegacyGenerationPriceGap,
        CheckId::BurstableCreditPremium,
    ] {
        ensure_eq!(
            legacy_outcomes
                .iter()
                .filter(|outcome| outcome.check_id() == check)
                .count(),
            1,
        );
    }
    ensure_eq!(total(&legacy_outcomes), Some(185_000_000_000));

    let burstable = full_burstable(&case, &key)?;
    let burstable_outcomes = wec203::assess_many(&[burstable.clone(), burstable])?;
    ensure_eq!(burstable_outcomes.len(), 2);
    for check in [
        CheckId::LegacyGenerationPriceGap,
        CheckId::BurstableCreditPremium,
    ] {
        ensure_eq!(
            burstable_outcomes
                .iter()
                .filter(|outcome| outcome.check_id() == check)
                .count(),
            1,
        );
    }
    ensure_eq!(total(&burstable_outcomes), Some(0));
    let burstable_outcome = burstable_outcomes
        .get(1)
        .ok_or("missing burstable outcome")?;
    ensure_eq!(
        burstable_outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours),
    );
    Ok(())
}

#[test]
fn rejected_case_after_valid_case_has_no_stale_success() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let valid = full_legacy(&case, &key)?;
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;
    let safe = safe_report_of(&view)?;
    let accepted = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &valid);
    ensure_eq!(accepted.savings_scaled(), Some(185_000_000_000));
    let accepted_projection =
        wec203::recommendation_projection(&accepted, bound, "USD", Wec203BillingPeriod::Monthly)?;
    ensure_eq!(accepted_projection.amount.as_deref(), Some("18.5000000000"));
    let accepted_csv = wec203::encode_savings_projection(&view, &safe, &accepted_projection)?;
    ensure!(accepted_csv.ends_with("123456789012,18.5000000000,USD,monthly,known\r\n"));

    let rejected = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        Some(CURRENT_TYPE),
        None,
        Some(hours(500)?),
        None,
        None,
    )?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &rejected);
    ensure_eq!(outcome.savings_scaled(), None);
    ensure_eq!(
        outcome.unpriced(),
        Some(Unpriced::NotAssessed(NotAssessedReason::MissingObservation))
    );
    ensure_eq!(cleanup_guidance(&wec203::assess_all(&rejected)), None);
    let rejected_projection =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    ensure!(rejected_projection.amount.is_none());
    let rejected_csv = wec203::encode_savings_projection(&view, &safe, &rejected_projection)?;
    ensure!(
        rejected_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "rejected result after accepted publication must not reuse savings: {rejected_csv}"
    );
    Ok(())
}

#[test]
fn priced_usd_monthly_accepted_eur_and_annual_refused_unpriced_unchanged() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let valid = full_legacy(&case, &key)?;
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;
    let safe = safe_report_of(&view)?;
    let accepted = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &valid);
    ensure_eq!(accepted.savings_scaled(), Some(185_000_000_000));
    let accepted_projection =
        wec203::recommendation_projection(&accepted, bound, "USD", Wec203BillingPeriod::Monthly)?;
    ensure_eq!(accepted_projection.amount.as_deref(), Some("18.5000000000"));
    let accepted_csv = wec203::encode_savings_projection(&view, &safe, &accepted_projection)?;
    ensure!(accepted_csv.ends_with("123456789012,18.5000000000,USD,monthly,known\r\n"));
    let eur_projection =
        wec203::recommendation_projection(&accepted, bound, "EUR", Wec203BillingPeriod::Monthly)?;
    ensure!(matches!(
        wec203::encode_savings_projection(&view, &safe, &eur_projection),
        Err(wec203::ProjectionError::CurrencyMismatch),
    ));
    let annual_projection =
        wec203::recommendation_projection(&accepted, bound, "USD", Wec203BillingPeriod::Annual)?;
    ensure!(matches!(
        wec203::encode_savings_projection(&view, &safe, &annual_projection),
        Err(wec203::ProjectionError::BillingPeriodMismatch),
    ));
    let rejected = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        Some(CURRENT_TYPE),
        None,
        Some(hours(500)?),
        None,
        None,
    )?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &rejected);
    let rejected_projection =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    ensure!(rejected_projection.amount.is_none());
    let rejected_csv = wec203::encode_savings_projection(&view, &safe, &rejected_projection)?;
    ensure!(
        rejected_csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "unpriced result must keep the unknown row: {rejected_csv}"
    );
    Ok(())
}

#[test]
fn burstable_consumer_preserves_provenance_without_unverified_savings() -> Result<(), Box<dyn Error>>
{
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (CURRENT_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
            (
                BURSTABLE_ALTERNATIVE_SKU,
                BURSTABLE_ALTERNATIVE_TYPE,
                BURSTABLE_ALTERNATIVE_RATE,
            ),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_burstable(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::BurstableCreditPremium, &evidence);
    let source: &[u8] = b"aws.ec2.instance-description+aws.cur.line-item";
    let finding = finding_for_check(CheckId::BurstableCreditPremium, source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;
    ensure_eq!(bound.finding().selected_provenance().source(), source);
    ensure_eq!(
        bound.finding().selected_provenance().evidence_reference(),
        outcome.evidence_reference(),
    );
    let projection =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    ensure_eq!(projection.check_id, CheckId::BurstableCreditPremium);
    ensure_eq!(projection.amount, None);
    ensure_eq!(projection.evidence_reference, outcome.evidence_reference());
    let safe = safe_report_of(&view)?;
    let csv = wec203::encode_savings_projection(&view, &safe, &projection)?;
    ensure_eq!(
        outcome.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingCreditHours)
    );
    ensure!(
        csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "unbound credit quote must remain unknown: {csv}"
    );
    Ok(())
}

#[test]
fn savings_input_error_maps_invalid_known_zero_evidence() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (_view, bound) = view_of(&finding, &key, source)?;

    let error = inventory_assessment::report::csv::savings::SavingsRecommendationInput::known_zero(
        bound,
        "USD",
        Wec203BillingPeriod::Monthly,
    )
    .expect_err("a priced finding cannot be treated as known zero");
    ensure_eq!(
        error,
        inventory_assessment::report::csv::savings::SavingsInputError::InvalidKnownZeroEvidence
    );
    ensure_eq!(
        wec203::ProjectionError::from(error),
        wec203::ProjectionError::TamperedProjection
    );
    Ok(())
}

#[test]
fn recommendation_projection_binds_finding_and_projects_csv() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;
    ensure_eq!(bound.finding().selected_provenance().source(), source);
    ensure_eq!(
        bound.finding().selected_provenance().evidence_reference(),
        outcome.evidence_reference(),
    );
    let projection =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    ensure_eq!(projection.evidence_period, 17);
    ensure_eq!(projection.amount.as_deref(), Some("18.5000000000"));
    let safe = safe_report_of(&view)?;
    let csv = wec203::encode_savings_projection(&view, &safe, &projection)?;
    ensure!(
        csv.ends_with("123456789012,18.5000000000,USD,monthly,known\r\n"),
        "csv should contain the exact priced amount, got {csv}"
    );
    Ok(())
}

#[test]
fn recommendation_projection_rejects_period_not_supported_by_measured_window()
-> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
            (BURSTABLE_SKU, BURSTABLE_TYPE, BURSTABLE_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let source = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;

    let legacy = full_legacy(&case, &key)?;
    let legacy_outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &legacy);
    ensure_eq!(legacy_outcome.lookback_hours(), Some(720));
    ensure!(matches!(
        wec203::recommendation_projection(
            &legacy_outcome,
            bound,
            "USD",
            Wec203BillingPeriod::Annual,
        ),
        Err(wec203::ProjectionError::BillingPeriodMismatch),
    ));
    let legacy_projection = wec203::recommendation_projection(
        &legacy_outcome,
        bound,
        "USD",
        Wec203BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        legacy_projection.finding.finding().rule_id(),
        b"ec2.legacy_generation_price_gap",
    );
    ensure_eq!(legacy_projection.amount.as_deref(), Some("18.5000000000"));

    let burstable = full_burstable(&case, &key)?;
    let burstable_outcome = wec203::assess_one(CheckId::BurstableCreditPremium, &burstable);
    let burstable_source = b"aws.ec2.instance-description+aws.cur.line-item";
    let burstable_finding = finding_with_rule(
        b"ec2.burstable_credit_premium",
        burstable_source,
        b"i-0abc1234",
        17,
    )?;
    let (burstable_view, burstable_bound) = view_of(&burstable_finding, &key, burstable_source)?;
    ensure_eq!(burstable_outcome.lookback_hours(), Some(720));
    let burstable_projection = wec203::recommendation_projection(
        &burstable_outcome,
        burstable_bound,
        "USD",
        Wec203BillingPeriod::Annual,
    )?;
    ensure_eq!(
        burstable_projection.finding.finding().rule_id(),
        b"ec2.burstable_credit_premium",
    );
    ensure_eq!(burstable_projection.amount, None);

    let safe = safe_report_of(&view)?;
    let legacy_csv = wec203::encode_savings_projection(&view, &safe, &legacy_projection)?;
    ensure!(legacy_csv.ends_with("123456789012,18.5000000000,USD,monthly,known\r\n"));
    let burstable_safe = safe_report_of(&burstable_view)?;
    let burstable_csv =
        wec203::encode_savings_projection(&burstable_view, &burstable_safe, &burstable_projection)?;
    ensure!(burstable_csv.ends_with("123456789012,,USD,annual,unknown\r\n"));
    Ok(())
}

#[test]
fn recommendation_projection_rejects_unrelated_rule_with_matching_evidence()
-> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    let source = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let unrelated = finding_with_rule(b"aws.ec2.cost", source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&unrelated, &key, source)?;
    let result =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly);
    ensure!(
        matches!(result, Err(wec203::ProjectionError::RuleIdMismatch)),
        "unrelated finding rule must not carry EC2 check savings: {result:?}"
    );
    let safe = safe_report_of(&view)?;
    ensure!(matches!(
        wec203::encode_assessment_batch(
            &view,
            &safe,
            &[evidence],
            "USD",
            Wec203BillingPeriod::Monthly,
        ),
        Err(wec203::AssessmentReportError::UnboundEvidence),
    ));
    Ok(())
}

#[test]
fn recommendation_projection_rejects_mismatched_subject_after_valid_csv()
-> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let valid_finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&valid_finding, &key, source)?;
    let projection =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    let safe = safe_report_of(&view)?;
    let csv = wec203::encode_savings_projection(&view, &safe, &projection)?;
    ensure!(
        csv.ends_with("123456789012,18.5000000000,USD,monthly,known\r\n"),
        "validated outcome should publish its proven amount before mismatch attempt: {csv}"
    );
    let mismatched = finding(source, b"i-other-subject", 17)?;
    let mismatched_key = ResourceKey {
        account: key.account.clone(),
        region: key.region.clone(),
        kind: key.kind.clone(),
        id: ResourceId::parse("i-other-subject")?,
    };
    let wrong_key_evidence = EvidenceSubject {
        resource: &key,
        deployed: LEGACY_TYPE,
    };
    let mut mismatched_evidence = case.evidence(
        wrong_key_evidence,
        Some(CURRENT_TYPE),
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )?;
    mismatched_evidence.subject_key = "i-other-subject";
    let invalid_identity =
        wec203::assess_one(CheckId::LegacyGenerationPriceGap, &mismatched_evidence);
    ensure_eq!(invalid_identity.savings_scaled(), None);
    ensure!(matches!(
        wec203::recommendation_projection(
            &invalid_identity,
            bound,
            "USD",
            Wec203BillingPeriod::Monthly
        ),
        Err(wec203::ProjectionError::SubjectKeyMismatch)
    ));
    let (_mismatched_view, mismatched_bound) = stage(
        view_of(&mismatched, &mismatched_key, source),
        "bind mismatched-subject finding",
    )?;
    let next_bound = wec203::recommendation_projection(
        &outcome,
        mismatched_bound,
        "USD",
        Wec203BillingPeriod::Monthly,
    );
    ensure!(
        matches!(next_bound, Err(wec203::ProjectionError::SubjectKeyMismatch)),
        "subject mismatch should be SubjectKeyMismatch, got {next_bound:?}"
    );
    let unbound = finding_with_rule_and_scope(
        b"ec2.legacy_generation_price_gap",
        source,
        b"i-0abc1234",
        17,
        b"aws/999999999999",
    )?;
    let other_key = ResourceKey {
        account: AccountId::parse("999999999999")?,
        region: key.region.clone(),
        kind: key.kind.clone(),
        id: key.id.clone(),
    };
    let (_, inner_unbound) = stage(
        view_of(&unbound, &other_key, source),
        "bind same-subject finding to another account",
    )?;
    let wrong_region = ResourceKey {
        account: key.account.clone(),
        region: Region::parse("us-west-2")?,
        kind: key.kind.clone(),
        id: key.id.clone(),
    };
    let wrong_region_finding = finding(source, b"i-0abc1234", 17)?;
    let (_wrong_region_view, wrong_region_bound) = stage(
        view_of(&wrong_region_finding, &wrong_region, source),
        "bind same resource to another region",
    )?;
    ensure!(matches!(
        wec203::recommendation_projection(
            &outcome,
            wrong_region_bound,
            "USD",
            Wec203BillingPeriod::Monthly
        ),
        Err(wec203::ProjectionError::ScopeMismatch)
    ));
    ensure!(
        matches!(
            wec203::recommendation_projection(
                &outcome,
                inner_unbound,
                "USD",
                Wec203BillingPeriod::Monthly,
            ),
            Err(wec203::ProjectionError::ScopeMismatch)
        ),
        "account mismatch must be rejected before subject comparison"
    );
    Ok(())
}

#[test]
fn assessment_batch_rejects_mixed_account_or_region_scopes() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let other_account = ResourceKey {
        account: AccountId::parse("210987654321")?,
        region: key.region.clone(),
        kind: key.kind.clone(),
        id: ResourceId::parse("i-0abc5678")?,
    };
    let case = Case {
        index: &index,
        region: &region,
    };
    let first = full_legacy(&case, &key)?;
    let second = full_legacy(&case, &other_account)?;
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let first_finding = finding(source, key.id.as_str().as_bytes(), 17)?;
    let second_finding = finding_with_rule_and_scope(
        b"ec2.legacy_generation_price_gap",
        source,
        other_account.id.as_str().as_bytes(),
        17,
        b"aws/210987654321",
    )?;
    let account_findings = [first_finding, second_finding];
    let account_keys = [key.clone(), other_account.clone()];
    let account_view = view_of_findings(&account_findings, &account_keys, source)?;
    let account_safe = safe_report_of(&account_view)?;
    ensure!(matches!(
        wec203::encode_assessment_batch(
            &account_view,
            &account_safe,
            &[first.clone(), second],
            "USD",
            Wec203BillingPeriod::Monthly,
        ),
        Err(wec203::AssessmentReportError::MixedScope)
    ));
    let other_region_key = ResourceKey {
        account: key.account.clone(),
        region: Region::parse("us-west-2")?,
        kind: key.kind.clone(),
        id: ResourceId::parse("i-0abc9012")?,
    };
    let third = full_legacy(&case, &other_region_key)?;
    let region_finding = finding(source, other_region_key.id.as_str().as_bytes(), 17)?;
    let region_findings = [account_findings[0].clone(), region_finding];
    let region_keys = [key.clone(), other_region_key.clone()];
    let region_view = view_of_findings(&region_findings, &region_keys, source)?;
    let region_safe = safe_report_of(&region_view)?;
    ensure!(matches!(
        wec203::encode_assessment_batch(
            &region_view,
            &region_safe,
            &[first, third],
            "USD",
            Wec203BillingPeriod::Monthly,
        ),
        Err(wec203::AssessmentReportError::MixedScope)
    ));
    Ok(())
}

#[test]
fn recommendation_input_rejects_mismatched_period_and_reference() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 99)?;
    let (_view, bound) = view_of(&finding, &key, source)?;
    let inner_bound =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly);
    ensure!(
        matches!(
            inner_bound,
            Err(wec203::ProjectionError::EvidencePeriodMismatch)
        ),
        "period mismatch should be EvidencePeriodMismatch, got {inner_bound:?}"
    );
    let other_reference = finding_other_reference(source, b"i-0abc1234", 17)?;
    let (_other_view, other_bound) = view_of(&other_reference, &key, source)?;
    let next_bound = wec203::recommendation_projection(
        &outcome,
        other_bound,
        "USD",
        Wec203BillingPeriod::Monthly,
    );
    ensure!(
        matches!(
            next_bound,
            Err(wec203::ProjectionError::EvidenceReferenceMismatch)
        ),
        "reference mismatch should be EvidenceReferenceMismatch, got {next_bound:?}"
    );
    Ok(())
}

fn finding_other_reference(
    source: &[u8],
    subject: &[u8],
    period: u64,
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(b"aws/123456789012".len())?;
    scope.extend_from_slice(b"aws/123456789012");
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 10 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([18; 32]),
            period,
            envelope,
        },
    )?)
}

#[test]
fn unpriced_outcome_binds_without_amount() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = case.evidence(
        EvidenceSubject {
            resource: &key,
            deployed: LEGACY_TYPE,
        },
        None,
        Some(legacy_window()),
        Some(hours(500)?),
        None,
        None,
    )?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;
    ensure_eq!(bound.finding().selected_provenance().source(), source);
    ensure_eq!(
        bound.finding().selected_provenance().evidence_reference(),
        outcome.evidence_reference(),
    );
    let projection =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    ensure!(
        projection.amount.is_none(),
        "unpriced outcome must not invent an amount"
    );
    let safe = safe_report_of(&view)?;
    let csv = wec203::encode_savings_projection(&view, &safe, &projection)?;
    ensure!(
        csv.ends_with("123456789012,,USD,monthly,unknown\r\n"),
        "consumer must publish the explicit unknown coverage without a stale amount: {csv}"
    );
    Ok(())
}

#[test]
fn post_validation_amount_and_identity_tampering_are_rejected() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;
    let safe = safe_report_of(&view)?;

    let mut amount_tampered =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    amount_tampered.amount = Some("1.0000000000".to_string());
    let encoded = wec203::encode_savings_projection(&view, &safe, &amount_tampered);
    ensure!(
        matches!(encoded, Err(wec203::ProjectionError::TamperedProjection)),
        "consumer amount substitution must be rejected: {encoded:?}"
    );

    let mut identity_tampered =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    identity_tampered.subject_key = "i-other-subject";
    let next_encoded = wec203::encode_savings_projection(&view, &safe, &identity_tampered);
    ensure!(
        matches!(
            next_encoded,
            Err(wec203::ProjectionError::TamperedProjection)
        ),
        "consumer identity substitution must be rejected: {next_encoded:?}"
    );
    Ok(())
}

#[test]
fn invalid_currency_is_rejected_not_silently_accepted() -> Result<(), Box<dyn Error>> {
    let region = stage(Region::parse("us-east-1"), "parse region")?;
    let index = index_for(
        &region,
        [
            (LEGACY_SKU, LEGACY_TYPE, LEGACY_RATE),
            (CURRENT_SKU, CURRENT_TYPE, CURRENT_RATE),
        ],
    )?;
    let key = resource_key()?;
    let case = Case {
        index: &index,
        region: &region,
    };
    let evidence = full_legacy(&case, &key)?;
    let outcome = wec203::assess_one(CheckId::LegacyGenerationPriceGap, &evidence);
    let source: &[u8] = b"aws.ec2.instance-description+aws.pricing.offer-file";
    let finding = finding(source, b"i-0abc1234", 17)?;
    let (view, bound) = view_of(&finding, &key, source)?;
    let mismatched =
        wec203::recommendation_projection(&outcome, bound, "EUR", Wec203BillingPeriod::Monthly);
    ensure!(
        matches!(mismatched, Err(wec203::ProjectionError::CurrencyMismatch)),
        "USD evidence cannot be relabeled EUR: {mismatched:?}"
    );
    let mut relabeled =
        wec203::recommendation_projection(&outcome, bound, "USD", Wec203BillingPeriod::Monthly)?;
    relabeled.currency = "EUR";
    let safe = safe_report_of(&view)?;
    let encoded = wec203::encode_savings_projection(&view, &safe, &relabeled);
    ensure!(
        matches!(encoded, Err(wec203::ProjectionError::CurrencyMismatch)),
        "encoding must reject post-validation currency relabeling: {encoded:?}"
    );
    let inner_bound =
        wec203::recommendation_projection(&outcome, bound, "us", Wec203BillingPeriod::Monthly);
    ensure!(
        matches!(inner_bound, Err(wec203::ProjectionError::InvalidCurrency)),
        "lowercase currency should be InvalidCurrency, got {inner_bound:?}"
    );
    Ok(())
}
