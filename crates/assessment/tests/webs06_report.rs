use std::error::Error;

use inventory_assessment::evidence::fact::{
    CoverageClass, Eligibility, EvidenceContext, EvidenceReference, Finding, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::PriceDate;
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SavingsAmount, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::webs06::NotAssessedReason;
use inventory_assessment::waste::webs06::{
    CheckId, Classification, EbsRates, FilesystemObservation, Guidance, IntakeError,
    PricingAuthority, Protection, VolumeEvidence, VolumeId, VolumeType, Webs06Identity, classify,
    current_savings_recommendation, evaluate_webs06, finding_for,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

const STANDARD_SKU: &str = "STORAGE-CAPACITY-STANDARD";
const GP3_SKU: &str = "STORAGE-CAPACITY-GP3";
const AWS_REGION: &str = "us-east-1";

fn offer_product(
    sku: &str,
    volume_api_name: &str,
    usage_type: &str,
    region: &str,
) -> serde_json::Value {
    serde_json::json!({
        "sku": sku,
        "attributes": {
            "regionCode": region,
            "servicecode": "AmazonEC2",
            "volumeApiName": volume_api_name,
            "usagetype": usage_type
        },
        "productFamily": "Storage"
    })
}

fn offer_term(sku: &str, unit: &str, currency: &str, amount: &str) -> serde_json::Value {
    let rate_code = format!("{sku}.TERM.CAPACITY-RATE");
    serde_json::json!({
        "sku": sku,
        "offerTermCode": "TERM",
        "effectiveDate": "2026-01-01T00:00:00Z",
        "termAttributes": {},
        "priceDimensions": {(rate_code.clone()): {
            "rateCode": rate_code,
            "description": "capacity",
            "unit": unit,
            "beginRange": "0",
            "endRange": "Inf",
            "appliesTo": [],
            "pricePerUnit": {(currency): amount}
        }}
    })
}

fn storage_index(
    currency: &str,
    standard_unit: &str,
    region: &str,
) -> Result<inventory_assessment::prices::p02::PriceIndex, Box<dyn Error>> {
    let products = serde_json::json!({
        (STANDARD_SKU): offer_product(STANDARD_SKU, "standard", "EBS:VolumeUsage", region),
        (GP3_SKU): offer_product(GP3_SKU, "gp3", "EBS:VolumeUsage.gp3", region)
    });
    let terms = serde_json::json!({
        "OnDemand": {
            (STANDARD_SKU): {(format!("{STANDARD_SKU}.TERM")): offer_term(STANDARD_SKU, standard_unit, currency, "0.10")},
            (GP3_SKU): {(format!("{GP3_SKU}.TERM")): offer_term(GP3_SKU, "GB-Mo", currency, "0.08")}
        }
    });
    let bytes = serde_json::to_vec(&serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-01-15T00:00:00Z",
        "products": products,
        "terms": terms
    }))?;
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(region)?,
        &bytes,
    )?)
}

fn standard_volume() -> VolumeEvidence {
    VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Standard,
        provisioned_gib: 100,
        guest_filesystem: None,
        lookback_hours: 24,
        protection: Protection::Unprotected,
    }
}

fn price_date_text(date: PriceDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

fn price_evidence_source(
    index: &inventory_assessment::prices::p02::PriceIndex,
    check: CheckId,
    region: &Region,
) -> Vec<u8> {
    let mut source = Vec::new();
    source.extend_from_slice(b"aws-price-index/");
    source.extend_from_slice(index.publication_timestamp().as_bytes());
    source.push(b'/');
    source.extend_from_slice(price_date_text(index.source_date()).as_bytes());
    source.push(b'/');
    source.extend_from_slice(region.as_str().as_bytes());
    source.push(b'/');
    source.extend_from_slice(check.as_str().as_bytes());
    source.extend_from_slice(b"/cur://e");
    source
}
fn pricing_authority(
    check: CheckId,
    volume: VolumeEvidence,
) -> Result<PricingAuthority<'static>, Box<dyn Error>> {
    pricing_authority_with_index(check, volume, storage_index("USD", "GB-Mo", AWS_REGION)?)
}

fn pricing_authority_with_index(
    check: CheckId,
    volume: VolumeEvidence,
    index: inventory_assessment::prices::p02::PriceIndex,
) -> Result<PricingAuthority<'static>, Box<dyn Error>> {
    let region = Region::parse(AWS_REGION)?;
    let subject_key: &'static [u8] = SUBJECT_KEY;
    Ok(PricingAuthority {
        index,
        region,
        at: PriceInstant::midnight(PriceDate::new(2026, 1, 15)?),
        check,
        subject_key,
        volume,
        threshold_micros: 100,
    })
}

fn rates_from_index(currency: &str) -> Result<EbsRates, Box<dyn Error>> {
    let region = Region::parse(AWS_REGION)?;
    let index = storage_index(currency, "GB-Mo", AWS_REGION)?;
    let at = PriceInstant::midnight(PriceDate::new(2026, 1, 15)?);
    Ok(EbsRates::from_price_index(&index, &region, at))
}

const SAVINGS_CSV_HEADER: &str = "account,amount,currency,period,coverage\r\n";
const RULE_VERSION: &[u8] = b"2";

fn ensure(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

#[test]
fn report_claim_uses_exactly_the_resolved_price_offer_and_period() -> Result<(), Box<dyn Error>> {
    let region = Region::parse(AWS_REGION)?;
    let index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let at = PriceInstant::midnight(PriceDate::new(2026, 1, 15)?);
    let rates = EbsRates::from_price_index(&index, &region, at);
    let source_offer = index
        .products()
        .iter()
        .find(|offer| offer.sku() == STANDARD_SKU)
        .ok_or("standard price offer")?;
    let source_rate = source_offer
        .rates()
        .iter()
        .find(|rate| rate.term_type() == "OnDemand")
        .ok_or("standard price dimension")?;
    let target_offer = index
        .products()
        .iter()
        .find(|offer| offer.sku() == GP3_SKU)
        .ok_or("gp3 price offer")?;
    let target_rate = target_offer
        .rates()
        .iter()
        .find(|rate| rate.term_type() == "OnDemand")
        .ok_or("gp3 price dimension")?;
    let evidence_reference = EvidenceReference::from_bytes(*index.source_sha256());
    let price_source = price_evidence_source(&index, CheckId::LegacyMagneticRateGap, &region);
    let volume = VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Standard,
        provisioned_gib: 100,
        guest_filesystem: None,
        lookback_hours: 24,
        protection: Protection::Unprotected,
    };
    let emitted = finding_for(CheckId::LegacyMagneticRateGap, volume, rates, 100);
    ensure(
        emitted.priced_monthly == Some(2_000_000),
        "computed monthly amount differs",
    )?;
    ensure(
        source_rate.effective_interval().contains_instant(at),
        "source offer is not effective at the observation instant",
    )?;
    ensure(
        target_rate.effective_interval().contains_instant(at),
        "target offer is not effective at the observation instant",
    )?;
    let source = price_source.as_slice();
    let finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        emitted.priced_monthly.map(u64::try_from).transpose()?,
        source,
        evidence_reference,
        None,
    )?;
    let key = resource_key()?;
    let view = view_for(&finding, &key, source, SectionStatus::Complete)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority_with_index(CheckId::LegacyMagneticRateGap, volume, index.clone())?,
        &mut amount,
    )?;
    let safe = safe_report(&view, true)?;
    ensure(
        encode_savings_csv(&view, &safe, &[recommendation])?
            == format!("{SAVINGS_CSV_HEADER}123456789012,2.000000,USD,monthly,known\r\n"),
        "CSV did not retain the resolved monthly price",
    )?;
    Ok(())
}

#[test]
fn ebs_rates_require_authoritative_region_currency_unit_and_effective_date()
-> Result<(), Box<dyn Error>> {
    let region = Region::parse(AWS_REGION)?;
    let at = PriceInstant::midnight(PriceDate::new(2026, 1, 15)?);

    let eur = storage_index("EUR", "GB-Mo", AWS_REGION)?;
    let rates = EbsRates::from_price_index(&eur, &region, at);
    let legacy = classify(
        CheckId::LegacyMagneticRateGap,
        standard_volume(),
        rates,
        100,
    );
    let oversized_volume = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        provisioned_gib: 1000,
        guest_filesystem: Some(FilesystemObservation {
            used_gib: 100,
            window_complete: true,
        }),
        ..standard_volume()
    };
    let oversized = classify(CheckId::OversizedFilesystem, oversized_volume, rates, 100);
    ensure(
        legacy == Classification::NotAssessed(NotAssessedReason::MissingSourceRate),
        "EUR source rate must remain unavailable",
    )?;
    ensure(
        oversized == Classification::NotAssessed(NotAssessedReason::MissingTargetRate),
        "EUR target rate must remain unavailable",
    )?;

    let hourly = storage_index("USD", "Hrs", AWS_REGION)?;
    let rates = EbsRates::from_price_index(&hourly, &region, at);
    ensure(
        classify(
            CheckId::LegacyMagneticRateGap,
            standard_volume(),
            rates,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingSourceRate),
        "hourly-only source rate must remain unavailable",
    )?;
    ensure(
        classify(CheckId::OversizedFilesystem, oversized_volume, rates, 100)
            == Classification::Priced {
                monthly_savings: 70_800_000,
                guidance: Guidance::Actionable,
            },
        "hourly input unit must not invalidate monthly target price",
    )?;

    let wrong_region = Region::parse("us-west-2")?;
    let regional_index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let rates = EbsRates::from_price_index(&regional_index, &wrong_region, at);
    ensure(
        classify(
            CheckId::LegacyMagneticRateGap,
            standard_volume(),
            rates,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingSourceRate),
        "wrong region source price must remain unavailable",
    )?;
    ensure(
        classify(CheckId::OversizedFilesystem, oversized_volume, rates, 100)
            == Classification::NotAssessed(NotAssessedReason::MissingTargetRate),
        "wrong region target price must remain unavailable",
    )?;
    Ok(())
}
const SUBJECT_KEY: &[u8] = b"vol-0abc1234";
const SUBJECT_VOLUME_ID: i128 = 0x0abc1234;
const PERIOD: u64 = 17;
const SECTION_ID: &str = "savings";

fn identity_for(check: CheckId) -> Webs06Identity<'static> {
    Webs06Identity::new(check, RULE_VERSION, SUBJECT_KEY, PERIOD)
}

fn identity() -> Webs06Identity<'static> {
    identity_for(CheckId::LegacyMagneticRateGap)
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse("vol-0abc1234")?,
    })
}

fn evidence_finding(
    check: CheckId,
    amount_micros: Option<u64>,
    source: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    let evidence_reference = EvidenceReference::from_bytes([23; 32]);
    let (evidence_source, price_reference) = if amount_micros.is_some() {
        let index = storage_index("USD", "GB-Mo", AWS_REGION)?;
        let region = Region::parse(AWS_REGION)?;
        let mut evidence_source = price_evidence_source(&index, check, &region);
        evidence_source.push(b'/');
        evidence_source.extend_from_slice(source);
        (
            evidence_source,
            Some(EvidenceReference::from_bytes(*index.source_sha256())),
        )
    } else {
        (source.to_vec(), None)
    };
    evidence_finding_bound(
        check,
        amount_micros,
        &evidence_source,
        evidence_reference,
        price_reference,
    )
}

fn evidence_finding_bound(
    check: CheckId,
    amount_micros: Option<u64>,
    source: &[u8],
    evidence_reference: EvidenceReference,
    price_evidence_reference: Option<EvidenceReference>,
) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, &aws_scope("123456789012"))?;
    let amount_basis = match amount_micros {
        Some(usd_micros) => inventory_assessment::evidence::fact::AmountBasis::Gross { usd_micros },
        None => inventory_assessment::evidence::fact::AmountBasis::Absent,
    };
    let envelope = inventory_assessment::evidence::fact::Envelope::new(
        context,
        if amount_micros.is_some() {
            CoverageClass::Fresh
        } else {
            CoverageClass::NoCoverage
        },
        if amount_micros.is_some() {
            ReasonCode::None
        } else {
            ReasonCode::FieldAbsent
        },
        1_735_689_600_000,
        1000,
        amount_basis,
    )?;
    let price_evidence_reference = match price_evidence_reference {
        Some(reference) => reference,
        None if amount_micros.is_some() => EvidenceReference::from_bytes(
            *storage_index("USD", "GB-Mo", AWS_REGION)?.source_sha256(),
        ),
        None => evidence_reference,
    };
    let finding = Finding::new(
        identity_for(check).rule_id,
        RULE_VERSION,
        SUBJECT_KEY,
        source,
        price_evidence_reference,
        PERIOD,
        envelope,
    )?;
    Ok(finding)
}

fn aws_scope(account: &str) -> Vec<u8> {
    let mut scope = Vec::new();
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(account.as_bytes());
    scope
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: SECTION_ID,
        status,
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
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
    cost_consent: bool,
) -> Result<inventory_assessment::report::redaction::ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &policy)?)
}

#[test]
fn computed_webs06_priced_delta_projects_through_the_public_savings_csv()
-> Result<(), Box<dyn Error>> {
    let rates = rates_from_index("USD")?;
    let volume = inventory_assessment::waste::webs06::VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Standard,
        provisioned_gib: 100,
        guest_filesystem: None,
        lookback_hours: 24,
        protection: Protection::Unprotected,
    };
    let classified = classify(CheckId::LegacyMagneticRateGap, volume, rates, 100);
    if identity().rule_id != CheckId::LegacyMagneticRateGap.as_str().as_bytes() {
        return Err("legacy identity must use the stable legacy check ID".into());
    }
    if classified
        != (Classification::Priced {
            monthly_savings: 2_000_000,
            guidance: Guidance::Actionable,
        })
    {
        return Err("legacy 100 GiB rate-gap classification must be exactly priced".into());
    }
    let emitted = finding_for(CheckId::LegacyMagneticRateGap, volume, rates, 100);
    if emitted.priced_monthly != Some(2_000_000) {
        return Err("legacy finding must emit its computed 2,000,000 micro-USD amount".into());
    }

    let key = resource_key()?;
    let index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let region = Region::parse(AWS_REGION)?;
    let source = price_evidence_source(&index, CheckId::LegacyMagneticRateGap, &region);

    let amount_micros = u64::try_from(emitted.priced_monthly.ok_or("computed price is present")?)?;
    let finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        Some(amount_micros),
        &source,
        EvidenceReference::from_bytes([23; 32]),
        Some(EvidenceReference::from_bytes(*index.source_sha256())),
    )?;
    let view = view_for(&finding, &key, &source, SectionStatus::Complete)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, volume)?,
        &mut amount,
    )?;
    if recommendation.amount().map(SavingsAmount::as_str) != Some("2.000000") {
        return Err("bound finding must yield its exact monthly savings".into());
    }
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    if csv != format!("{SAVINGS_CSV_HEADER}123456789012,2.000000,USD,monthly,known\r\n") {
        return Err("CSV must retain the exact bound amount and coverage".into());
    }

    let boundary_volume = VolumeEvidence {
        provisioned_gib: 50,
        ..volume
    };
    let boundary_finding_data =
        finding_for(CheckId::LegacyMagneticRateGap, boundary_volume, rates, 100);
    if boundary_finding_data.priced_monthly != Some(1_000_000) {
        return Err("legacy exact-threshold evidence must price 50 GiB at 1,000,000 micros".into());
    }
    let boundary_source = price_evidence_source(&index, CheckId::LegacyMagneticRateGap, &region);
    let boundary_finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        Some(1_000_000),
        &boundary_source,
        EvidenceReference::from_bytes([24; 32]),
        Some(EvidenceReference::from_bytes(*index.source_sha256())),
    )?;
    let boundary_view = view_for(
        &boundary_finding,
        &key,
        &boundary_source,
        SectionStatus::Complete,
    )?;
    let boundary = current_savings_recommendation(
        &boundary_view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        {
            let mut authority = pricing_authority(CheckId::LegacyMagneticRateGap, boundary_volume)?;
            authority.threshold_micros = 1_000_000;
            authority
        },
        &mut amount,
    )?;
    if boundary.amount().map(SavingsAmount::as_str) != Some("1.000000") {
        return Err("legacy public projection must include the exact-threshold amount".into());
    }
    let boundary_safe = safe_report(&boundary_view, true)?;
    let boundary_csv = encode_savings_csv(&boundary_view, &boundary_safe, &[boundary])?;
    if boundary_csv != format!("{SAVINGS_CSV_HEADER}123456789012,1.000000,USD,monthly,known\r\n") {
        return Err("legacy exact-threshold CSV must retain the 100-micro amount".into());
    }

    let mut rejected_amount = String::new();
    let other_id = current_savings_recommendation(
        &view,
        &identity_for(CheckId::OversizedFilesystem),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::OversizedFilesystem, volume)?,
        &mut rejected_amount,
    );
    if other_id != Err(IntakeError::IdentityNotBound) {
        return Err("legacy finding must reject the other check identity".into());
    }
    let mut recovered_amount = String::new();
    let recovered = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, volume)?,
        &mut recovered_amount,
    )?;
    if recovered.finding_id() != finding.stable_id()
        || recovered.amount().map(SavingsAmount::as_str) != Some("2.000000")
    {
        return Err("legacy recovery must preserve its exact finding and amount".into());
    }

    let mut rejected_amount = String::new();
    let undersized_volume = VolumeEvidence {
        provisioned_gib: 99,
        ..volume
    };
    let rejected = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, undersized_volume)?,
        &mut rejected_amount,
    );
    if rejected != Err(IntakeError::UnbackedSavings) {
        return Err(
            "legacy projection must reject a consumer authority with a stale computed amount"
                .into(),
        );
    }
    let recovered = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, volume)?,
        &mut recovered_amount,
    )?;
    if recovered.finding_id() != finding.stable_id()
        || recovered.amount().map(SavingsAmount::as_str) != Some("2.000000")
    {
        return Err("legacy projection must recover after rejecting the stale authority".into());
    }
    Ok(())
}

#[test]
fn public_batch_deduplicates_each_check_for_the_same_subject() -> Result<(), Box<dyn Error>> {
    let rates = rates_from_index("USD")?;
    let mut standard = standard_volume();
    standard.volume_id = VolumeId(11);
    let gp3 = VolumeEvidence {
        volume_id: VolumeId(12),
        volume_type: VolumeType::Gp3,
        provisioned_gib: 1000,
        guest_filesystem: Some(FilesystemObservation {
            used_gib: 100,
            window_complete: true,
        }),
        ..standard
    };
    let emitted = evaluate_webs06(&[standard, standard, gp3, gp3], rates, 100);
    if emitted.len() != 2 {
        return Err(format!("expected two batch findings, got {}", emitted.len()).into());
    }
    let legacy = emitted.first().ok_or("missing legacy finding")?;
    let oversized = emitted.get(1).ok_or("missing oversized finding")?;
    if legacy.volume_id != standard.volume_id
        || legacy.check_id != CheckId::LegacyMagneticRateGap
        || legacy.priced_monthly != Some(2_000_000)
        || legacy.unpriced_reason.is_some()
        || oversized.volume_id != gp3.volume_id
        || oversized.check_id != CheckId::OversizedFilesystem
        || oversized.priced_monthly != Some(70_800_000)
        || oversized.unpriced_reason.is_some()
    {
        return Err(
            "duplicate batch evidence must retain one exact priced result per check".into(),
        );
    }
    Ok(())
}

#[test]
fn public_batch_prices_only_the_independently_qualified_policy() {
    let config = ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(0xA1B0_6001),
        ..ProptestConfig::default()
    };
    let gp3_usage =
        (1i128..101).prop_flat_map(|gp3_gib| (proptest::strategy::Just(gp3_gib), 0i128..=gp3_gib));
    proptest!(config, |(
        standard_gib in 1i128..101,
        gp3_case in gp3_usage,
        threshold in 1i128..1001,
    )| {
        let (gp3_gib, used_gib) = gp3_case;
        let outcome = (|| -> proptest::test_runner::TestCaseResult {
            let rates = rates_from_index("USD")
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            let standard = VolumeEvidence {
                volume_id: VolumeId(101),
                volume_type: VolumeType::Standard,
                provisioned_gib: standard_gib,
                guest_filesystem: None,
                lookback_hours: 24,
                protection: Protection::Unprotected,
            };
            let gp3 = VolumeEvidence {
                volume_id: VolumeId(102),
                volume_type: VolumeType::Gp3,
                provisioned_gib: gp3_gib,
                guest_filesystem: Some(FilesystemObservation {
                    used_gib,
                    window_complete: true,
                }),
                lookback_hours: 24,
                protection: Protection::Unprotected,
            };

            let arithmetic_error = || {
                proptest::test_runner::TestCaseError::fail("bounded oracle arithmetic overflow")
            };
            let legacy_delta = standard_gib.checked_mul(20_000).ok_or_else(arithmetic_error)?;
            let target_gib = used_gib
                .checked_mul(115)
                .and_then(|scaled| scaled.checked_add(99))
                .and_then(|numerator| numerator.checked_div(100))
                .ok_or_else(arithmetic_error)?;
            let removable_gib = gp3_gib.saturating_sub(target_gib);
            let oversized_delta = removable_gib.checked_mul(80_000).ok_or_else(arithmetic_error)?;
            let results = evaluate_webs06(&[standard, gp3], rates, threshold);
            prop_assert!(
                results.len() == 2,
                "expected two batch findings, got {}",
                results.len(),
            );
            let legacy = results.first().ok_or_else(arithmetic_error)?;
            let oversized = results.get(1).ok_or_else(arithmetic_error)?;
            prop_assert!(
                legacy.check_id == CheckId::LegacyMagneticRateGap
                && legacy.volume_id == standard.volume_id
                && legacy.priced_monthly == (legacy_delta >= threshold).then_some(legacy_delta)
                && legacy.unpriced_reason.is_none()
                && oversized.check_id == CheckId::OversizedFilesystem
                && oversized.volume_id == gp3.volume_id
                && oversized.priced_monthly
                    == (removable_gib > 0 && oversized_delta >= threshold).then_some(oversized_delta)
                && oversized.unpriced_reason.is_none(),
                "batch findings differ from the independent bounded pricing oracle",
            );
            Ok(())
        })();
        prop_assert!(outcome.is_ok(), "{outcome:?}");
    });
}

#[test]
fn public_batch_rejects_conflicting_snapshots_regardless_of_order() -> Result<(), Box<dyn Error>> {
    let rates = rates_from_index("USD")?;
    let standard = standard_volume();
    let gp3 = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        provisioned_gib: 1000,
        guest_filesystem: Some(FilesystemObservation {
            used_gib: 100,
            window_complete: true,
        }),
        ..standard
    };

    if !evaluate_webs06(&[standard, gp3], rates, 100).is_empty()
        || !evaluate_webs06(&[gp3, standard], rates, 100).is_empty()
    {
        return Err("conflicting snapshots must be rejected in either order".into());
    }
    Ok(())
}

#[test]
fn dollar_decimal_scale_is_exact_across_the_micros_boundary() -> Result<(), Box<dyn Error>> {
    for (micros, expected) in [
        (999_999u64, "0.999999"),
        (1_000_000, "1.000000"),
        (1_000_001, "1.000001"),
    ] {
        let text =
            inventory_assessment::waste::webs06::amount_text(micros).ok_or("amount must render")?;
        ensure(text == expected, "micro amount did not render exactly")?;
        SavingsAmount::new(&text)?;
    }
    Ok(())
}

#[test]
fn oversized_filesystem_savings_use_the_computed_removal_not_a_placeholder()
-> Result<(), Box<dyn Error>> {
    let rates = rates_from_index("USD")?;
    let volume = inventory_assessment::waste::webs06::VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Gp3,
        provisioned_gib: 1000,
        guest_filesystem: Some(FilesystemObservation {
            used_gib: 100,
            window_complete: true,
        }),
        lookback_hours: 24,
        protection: Protection::Unprotected,
    };
    let emitted = finding_for(CheckId::OversizedFilesystem, volume, rates, 100);
    ensure(
        emitted.priced_monthly == Some(70_800_000),
        "oversized filesystem amount must derive from the removable capacity",
    )?;
    ensure(
        classify(
            CheckId::OversizedFilesystem,
            inventory_assessment::waste::webs06::VolumeEvidence {
                volume_type: VolumeType::Io1,
                ..volume
            },
            rates,
            100,
        ) == Classification::NotEligible,
        "unsupported io1 volumes must remain ineligible",
    )?;

    let key = resource_key()?;
    let index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let region = Region::parse(AWS_REGION)?;
    let source = price_evidence_source(&index, CheckId::OversizedFilesystem, &region);

    let finding = evidence_finding_bound(
        CheckId::OversizedFilesystem,
        emitted.priced_monthly.map(u64::try_from).transpose()?,
        &source,
        EvidenceReference::from_bytes([23; 32]),
        Some(EvidenceReference::from_bytes(*index.source_sha256())),
    )?;
    let view = view_for(&finding, &key, &source, SectionStatus::Complete)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view,
        &identity_for(CheckId::OversizedFilesystem),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::OversizedFilesystem, volume)?,
        &mut amount,
    )?;
    ensure(
        recommendation.finding_id() == finding.stable_id(),
        "recommendation must bind the emitted finding",
    )?;
    ensure(
        finding.rule_id() == CheckId::OversizedFilesystem.as_str().as_bytes(),
        "finding must retain the oversized-filesystem rule ID",
    )?;
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    ensure(
        csv == format!("{SAVINGS_CSV_HEADER}123456789012,70.800000,USD,monthly,known\r\n"),
        "CSV must publish exact removable-capacity savings",
    )?;
    Ok(())
}

#[test]
fn oversized_public_projection_rejects_missing_or_incomplete_guest_observation_then_recovers()
-> Result<(), Box<dyn Error>> {
    let volume = VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Gp3,
        provisioned_gib: 1000,
        guest_filesystem: Some(FilesystemObservation {
            used_gib: 100,
            window_complete: true,
        }),
        lookback_hours: 24,
        protection: Protection::Unprotected,
    };
    let index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let region = Region::parse(AWS_REGION)?;
    let rates = EbsRates::from_price_index(
        &index,
        &region,
        PriceInstant::midnight(PriceDate::new(2026, 1, 15)?),
    );
    let finding_data = finding_for(CheckId::OversizedFilesystem, volume, rates, 100);
    ensure(
        finding_data.priced_monthly == Some(70_800_000),
        "gp3 finding must emit exact removable-capacity savings",
    )?;
    let key = resource_key()?;
    let source = price_evidence_source(&index, CheckId::OversizedFilesystem, &region);
    let finding = evidence_finding_bound(
        CheckId::OversizedFilesystem,
        Some(70_800_000),
        &source,
        EvidenceReference::from_bytes([23; 32]),
        Some(EvidenceReference::from_bytes(*index.source_sha256())),
    )?;
    let view = view_for(&finding, &key, &source, SectionStatus::Complete)?;
    let mut amount = String::new();

    let valid = current_savings_recommendation(
        &view,
        &identity_for(CheckId::OversizedFilesystem),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority_with_index(CheckId::OversizedFilesystem, volume, index.clone())?,
        &mut amount,
    )?;
    ensure(
        valid.amount().map(SavingsAmount::as_str) == Some("70.800000"),
        "valid gp3 recommendation must retain its exact amount",
    )?;
    ensure(
        view.findings()
            .find(|finding| finding.stable_id() == valid.finding_id())
            .map(|finding| finding.resource().id.as_str())
            == Some("vol-0abc1234"),
        "valid gp3 recommendation must retain its bound resource identity",
    )?;

    let rejected_source = b"cur://webs06-incomplete-guest-observation";
    let rejected_coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        rejected_source,
    )];
    let mut rejected_builder = ViewBuilder::new();
    rejected_builder.add_section(SectionInput {
        id: SECTION_ID,
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &rejected_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(&key, rejected_source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let rejected_view = rejected_builder.finish();
    ensure(
        rejected_view.findings().next().is_none(),
        "incomplete guest observation must have no projected finding",
    )?;
    ensure(
        current_savings_recommendation(
            &rejected_view,
            &identity_for(CheckId::OversizedFilesystem),
            SECTION_ID,
            "USD",
            BillingPeriod::Monthly,
            pricing_authority_with_index(
                CheckId::OversizedFilesystem,
                VolumeEvidence {
                    guest_filesystem: None,
                    ..volume
                },
                index.clone(),
            )?,
            &mut amount,
        ) == Err(IntakeError::IdentityNotBound),
        "incomplete guest observation must not reuse the prior recommendation",
    )?;
    ensure(
        amount.is_empty(),
        "missing assessment must publish no amount",
    )?;
    let rejected_safe = safe_report(&rejected_view, true)?;
    ensure(
        encode_savings_csv(&rejected_view, &rejected_safe, &[])? == SAVINGS_CSV_HEADER,
        "missing assessment must publish no savings row",
    )?;

    let boundary_volume = VolumeEvidence {
        provisioned_gib: 128,
        ..volume
    };
    let boundary_finding_data = finding_for(
        CheckId::OversizedFilesystem,
        boundary_volume,
        rates,
        1_040_000,
    );
    ensure(
        boundary_finding_data.priced_monthly == Some(1_040_000),
        "boundary gp3 finding must retain exact savings",
    )?;
    let boundary_source = price_evidence_source(&index, CheckId::OversizedFilesystem, &region);
    let boundary_finding = evidence_finding_bound(
        CheckId::OversizedFilesystem,
        Some(1_040_000),
        &boundary_source,
        EvidenceReference::from_bytes([24; 32]),
        Some(EvidenceReference::from_bytes(*index.source_sha256())),
    )?;
    let boundary_view = view_for(
        &boundary_finding,
        &key,
        &boundary_source,
        SectionStatus::Complete,
    )?;
    let mut boundary_authority =
        pricing_authority_with_index(CheckId::OversizedFilesystem, boundary_volume, index.clone())?;
    boundary_authority.threshold_micros = 1_040_000;
    let mut boundary_amount = String::new();
    let boundary = current_savings_recommendation(
        &boundary_view,
        &identity_for(CheckId::OversizedFilesystem),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        boundary_authority,
        &mut boundary_amount,
    )?;
    ensure(
        boundary.amount().map(SavingsAmount::as_str) == Some("1.040000"),
        "boundary recommendation must retain exact amount",
    )?;
    ensure(
        boundary_view
            .findings()
            .find(|finding| finding.stable_id() == boundary.finding_id())
            .map(|finding| finding.resource().id.as_str())
            == Some("vol-0abc1234"),
        "boundary recommendation must retain its bound resource identity",
    )?;
    let boundary_safe = safe_report(&boundary_view, true)?;
    let boundary_csv = encode_savings_csv(&boundary_view, &boundary_safe, &[boundary])?;
    ensure(
        boundary_csv == format!("{SAVINGS_CSV_HEADER}123456789012,1.040000,USD,monthly,known\r\n"),
        "boundary CSV must retain exact amount and known coverage",
    )?;

    for invalid_volume in [
        VolumeEvidence {
            guest_filesystem: None,
            ..volume
        },
        VolumeEvidence {
            guest_filesystem: Some(FilesystemObservation {
                used_gib: 100,
                window_complete: false,
            }),
            ..volume
        },
    ] {
        let invalid_finding = finding_for(CheckId::OversizedFilesystem, invalid_volume, rates, 100);
        ensure(
            invalid_finding.priced_monthly.is_none(),
            "incomplete guest observation must remain unpriced",
        )?;
        ensure(
            invalid_finding.unpriced_reason
                == Some(if invalid_volume.guest_filesystem.is_none() {
                    NotAssessedReason::MissingUsageObservation
                } else {
                    NotAssessedReason::ObservationIncomplete
                }),
            "incomplete guest observation must retain its specific reason",
        )?;
        let rejected = current_savings_recommendation(
            &view,
            &identity_for(CheckId::OversizedFilesystem),
            SECTION_ID,
            "USD",
            BillingPeriod::Monthly,
            pricing_authority_with_index(
                CheckId::OversizedFilesystem,
                invalid_volume,
                index.clone(),
            )?,
            &mut amount,
        );
        ensure(
            rejected == Err(IntakeError::UnbackedSavings),
            "incomplete guest observation must reject public pricing",
        )?;
        ensure(
            amount.is_empty(),
            "rejected projection must clear the prior amount",
        )?;
    }

    let recovered = current_savings_recommendation(
        &view,
        &identity_for(CheckId::OversizedFilesystem),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority_with_index(CheckId::OversizedFilesystem, volume, index)?,
        &mut amount,
    )?;
    if recovered.amount().map(SavingsAmount::as_str) != Some("70.800000") {
        return Err("recovered gp3 recommendation must retain its priced amount".into());
    }
    ensure(
        amount == "70.800000",
        "recovery must republish the exact amount",
    )?;
    Ok(())
}

#[test]
fn unresolved_rate_yields_no_amount_and_no_zero_encoding() -> Result<(), Box<dyn Error>> {
    let rates = rates_from_index("EUR")?;
    let volume = inventory_assessment::waste::webs06::VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Standard,
        provisioned_gib: 100,
        guest_filesystem: None,
        lookback_hours: 24,
        protection: Protection::Unprotected,
    };
    let emitted = finding_for(CheckId::LegacyMagneticRateGap, volume, rates, 100);
    if emitted.classification != Classification::NotAssessed(NotAssessedReason::MissingSourceRate)
        || emitted.priced_monthly.is_some()
        || emitted.unpriced_reason != Some(NotAssessedReason::MissingSourceRate)
    {
        return Err("missing source rate should remain explicitly unpriced".into());
    }

    let key = resource_key()?;
    let price_index = storage_index("EUR", "GB-Mo", AWS_REGION)?;
    let price_authority = pricing_authority(CheckId::LegacyMagneticRateGap, volume)?;
    let evidence_source = price_evidence_source(
        &price_index,
        CheckId::LegacyMagneticRateGap,
        &price_authority.region,
    );

    let finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        None,
        &evidence_source,
        EvidenceReference::from_bytes([23; 32]),
        Some(EvidenceReference::from_bytes(*price_index.source_sha256())),
    )?;
    let view = view_for(&finding, &key, &evidence_source, SectionStatus::Partial)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        price_authority,
        &mut amount,
    )?;
    if recommendation.amount().is_some() {
        return Err("unresolved rate must not produce a savings amount".into());
    }
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    if !csv.contains(SAVINGS_CSV_HEADER)
        || !csv.contains(&format!(",,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}"))
        || csv.contains(",0,")
    {
        return Err("unresolved rate CSV must retain unknown coverage without zero".into());
    }
    Ok(())
}

#[test]
fn a_recommendation_without_subject_proof_is_rejected_then_recovered() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let price_index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let price_region = Region::parse(AWS_REGION)?;
    let source = price_evidence_source(&price_index, CheckId::LegacyMagneticRateGap, &price_region);
    let price_reference = EvidenceReference::from_bytes(*price_index.source_sha256());
    let bound_finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        Some(2_000_000),
        &source,
        EvidenceReference::from_bytes([23; 32]),
        Some(price_reference),
    )?;
    let bound_view = view_for(&bound_finding, &key, &source, SectionStatus::Complete)?;
    let mut amount = String::new();
    let later_period = PERIOD.checked_add(1).ok_or("period boundary overflow")?;
    let valid = current_savings_recommendation(
        &bound_view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    )?;
    if valid.finding_id() != bound_finding.stable_id()
        || valid.evidence_reference() != bound_finding.selected_provenance().evidence_reference()
        || valid.evidence_period() != PERIOD
        || valid.amount().map(SavingsAmount::as_str) != Some("2.000000")
        || bound_view
            .findings()
            .find(|finding| finding.stable_id() == valid.finding_id())
            .map(|finding| finding.resource().id.as_str())
            != Some("vol-0abc1234")
    {
        return Err(
            "valid recommendation must retain its bound identity, proof, period, and amount".into(),
        );
    }
    let safe = safe_report(&bound_view, true)?;
    if encode_savings_csv(&bound_view, &safe, &[valid])?
        != format!("{SAVINGS_CSV_HEADER}123456789012,2.000000,USD,monthly,known\r\n")
    {
        return Err("CSV must preserve the correctly bound amount and coverage".into());
    }

    for (mismatched_identity, section) in [
        (
            Webs06Identity {
                period: later_period,
                ..identity()
            },
            SECTION_ID,
        ),
        (
            Webs06Identity {
                subject_key: b"vol-other",
                ..identity()
            },
            SECTION_ID,
        ),
        (identity(), "missing-section"),
    ] {
        let rejected = current_savings_recommendation(
            &bound_view,
            &mismatched_identity,
            section,
            "USD",
            BillingPeriod::Monthly,
            pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
            &mut amount,
        );
        if rejected != Err(IntakeError::IdentityNotBound) || !amount.is_empty() {
            return Err("rejected projection must clear the prior amount and fail closed".into());
        }
    }
    let sibling_finding = Finding::new(
        b"webs06.other_rule",
        RULE_VERSION,
        SUBJECT_KEY,
        &source,
        EvidenceReference::from_bytes([23; 32]),
        PERIOD,
        inventory_assessment::evidence::fact::Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, &aws_scope("123456789012"))?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            inventory_assessment::evidence::fact::AmountBasis::Gross {
                usd_micros: 999_999,
            },
        )?,
    )?;
    let sibling_view = view_for(&sibling_finding, &key, &source, SectionStatus::Complete)?;
    let sibling_recommendation = current_savings_recommendation(
        &sibling_view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    );
    if sibling_recommendation != Err(IntakeError::IdentityNotBound) || !amount.is_empty() {
        return Err("sibling rule identity must not be selected or leave a stale amount".into());
    }

    let missing_section = current_savings_recommendation(
        &sibling_view,
        &identity(),
        "other-section",
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    );
    if missing_section != Err(IntakeError::IdentityNotBound) || !amount.is_empty() {
        return Err("missing section must fail closed without a stale amount".into());
    }

    let recommendation = current_savings_recommendation(
        &bound_view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    )?;
    let csv = encode_savings_csv(&bound_view, &safe, &[recommendation])?;
    if csv != format!("{SAVINGS_CSV_HEADER}123456789012,2.000000,USD,monthly,known\r\n") {
        return Err("recovered recommendation must retain the exact bound amount".into());
    }

    let foreign_source = b"foreign";
    let foreign_finding = evidence_finding(
        CheckId::LegacyMagneticRateGap,
        Some(999_999),
        foreign_source,
    )?;
    let foreign_view = view_for(
        &foreign_finding,
        &key,
        foreign_finding.evidence_source(),
        SectionStatus::Complete,
    )?;
    let mut foreign_amount = String::new();
    let foreign_recommendation = current_savings_recommendation(
        &foreign_view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut foreign_amount,
    );
    if foreign_recommendation != Err(IntakeError::UnbackedSavings) {
        return Err("foreign price evidence must remain unbacked".into());
    }
    Ok(())
}

#[test]
fn an_invalid_currency_is_rejected_before_any_projection() -> Result<(), Box<dyn Error>> {
    let rates = rates_from_index("USD")?;
    let volume = VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Standard,
        provisioned_gib: 100,
        guest_filesystem: None,
        lookback_hours: 24,
        protection: Protection::Unprotected,
    };
    let emitted = finding_for(CheckId::LegacyMagneticRateGap, volume, rates, 100);
    let key = resource_key()?;
    let index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let region = Region::parse(AWS_REGION)?;
    let source = price_evidence_source(&index, CheckId::LegacyMagneticRateGap, &region);
    let amount_micros = u64::try_from(emitted.priced_monthly.ok_or("computed price is present")?)?;
    let finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        Some(amount_micros),
        &source,
        EvidenceReference::from_bytes([23; 32]),
        Some(EvidenceReference::from_bytes(*index.source_sha256())),
    )?;
    let view = view_for(&finding, &key, &source, SectionStatus::Complete)?;
    let mut amount = String::new();
    let invalid_currency = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "usd",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, volume)?,
        &mut amount,
    );
    if invalid_currency != Err(IntakeError::InvalidCurrency) {
        return Err("invalid currency must be rejected before projection".into());
    }
    let valid = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, volume)?,
        &mut amount,
    )?;
    let safe = safe_report(&view, true)?;
    if encode_savings_csv(&view, &safe, &[valid])?
        != format!("{SAVINGS_CSV_HEADER}123456789012,2.000000,USD,monthly,known\r\n")
    {
        return Err("valid currency recovery must retain exact amount and coverage".into());
    }
    Ok(())
}

#[test]
fn unpriced_guidance_blocked_finding_still_projects_without_amount() -> Result<(), Box<dyn Error>> {
    let rates = rates_from_index("USD")?;
    let volume = inventory_assessment::waste::webs06::VolumeEvidence {
        volume_id: VolumeId(SUBJECT_VOLUME_ID),
        volume_type: VolumeType::Standard,
        provisioned_gib: 100,
        guest_filesystem: None,
        lookback_hours: 24,
        protection: Protection::DeletionProtected,
    };
    let emitted = finding_for(CheckId::LegacyMagneticRateGap, volume, rates, 100);
    if emitted.classification
        != (Classification::Priced {
            monthly_savings: 2_000_000,
            guidance: Guidance::Blocked,
        })
    {
        return Err(
            "deletion protection must block guidance without suppressing priced savings".into(),
        );
    }
    let key = resource_key()?;
    let index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let region = Region::parse(AWS_REGION)?;
    let source = price_evidence_source(&index, CheckId::LegacyMagneticRateGap, &region);
    let finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        Some(2_000_000),
        &source,
        EvidenceReference::from_bytes([23; 32]),
        Some(EvidenceReference::from_bytes(*index.source_sha256())),
    )?;
    let view = view_for(&finding, &key, &source, SectionStatus::Complete)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, volume)?,
        &mut amount,
    )?;
    let safe = safe_report(&view, false)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    if csv
        != format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    {
        return Err("blocked guidance without consent must not publish an amount".into());
    }
    Ok(())
}

#[test]
fn check_scope_mismatch_and_price_amount_are_rejected_then_recovered() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let price_index = storage_index("USD", "GB-Mo", AWS_REGION)?;
    let region = Region::parse(AWS_REGION)?;
    let source = price_evidence_source(&price_index, CheckId::LegacyMagneticRateGap, &region);
    let finding = evidence_finding_bound(
        CheckId::LegacyMagneticRateGap,
        Some(2_000_000),
        &source,
        EvidenceReference::from_bytes([23; 32]),
        Some(EvidenceReference::from_bytes(*price_index.source_sha256())),
    )?;
    let view = view_for(&finding, &key, &source, SectionStatus::Complete)?;
    let mut amount = String::new();
    let wrong_amount = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(
            CheckId::LegacyMagneticRateGap,
            VolumeEvidence {
                provisioned_gib: 101,
                ..standard_volume()
            },
        )?,
        &mut amount,
    );
    ensure(
        wrong_amount == Err(IntakeError::UnbackedSavings),
        "amount mismatch must reject the savings projection",
    )?;
    let wrong_scope = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(
            CheckId::LegacyMagneticRateGap,
            VolumeEvidence {
                volume_id: VolumeId(22),
                ..standard_volume()
            },
        )?,
        &mut amount,
    );
    ensure(
        wrong_scope == Err(IntakeError::UnbackedSavings),
        "scope mismatch must reject the savings projection",
    )?;

    let wrong_region_key = ResourceKey {
        region: Region::parse("us-west-2")?,
        ..key.clone()
    };
    let wrong_region_view = view_for(
        &finding,
        &wrong_region_key,
        &source,
        SectionStatus::Complete,
    )?;
    let wrong_region = current_savings_recommendation(
        &wrong_region_view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    );
    ensure(
        wrong_region == Err(IntakeError::UnbackedSavings),
        "region mismatch must reject the savings projection",
    )?;

    let wrong_kind_key = ResourceKey {
        kind: Kind::parse("AWS::RDS::DBInstance")?,
        ..key.clone()
    };
    let wrong_kind_view = view_for(&finding, &wrong_kind_key, &source, SectionStatus::Complete)?;
    let wrong_kind = current_savings_recommendation(
        &wrong_kind_view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    );
    ensure(
        wrong_kind == Err(IntakeError::UnbackedSavings),
        "resource kind mismatch must reject the savings projection",
    )?;

    let wrong_id_key = ResourceKey {
        id: ResourceId::parse("vol-0abc1235")?,
        ..key.clone()
    };
    if view_for(&finding, &wrong_id_key, &source, SectionStatus::Complete).is_ok() {
        return Err("a finding cannot bind to a resource ID different from its subject".into());
    }

    let recovered = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    )?;
    ensure(
        recovered.amount().map(SavingsAmount::as_str) == Some("2.000000"),
        "valid evidence must recover the exact savings amount",
    )?;
    Ok(())
}

#[test]
fn incremental_amount_basis_stays_unpriced_in_the_public_projection() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let source = b"cur://webs06-incremental";
    let context = EvidenceContext::known(Eligibility::Eligible, &aws_scope("123456789012"))?;
    let envelope = inventory_assessment::evidence::fact::Envelope::new(
        context,
        CoverageClass::Partial,
        ReasonCode::PartialCoverage,
        1_735_689_600_000,
        1000,
        inventory_assessment::evidence::fact::AmountBasis::Incremental { usd_micros: 200 },
    )?;
    let finding = Finding::new(
        identity().rule_id,
        RULE_VERSION,
        SUBJECT_KEY,
        source,
        EvidenceReference::from_bytes([23; 32]),
        PERIOD,
        envelope,
    )?;
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view,
        &identity(),
        SECTION_ID,
        "USD",
        BillingPeriod::Monthly,
        pricing_authority(CheckId::LegacyMagneticRateGap, standard_volume())?,
        &mut amount,
    )?;
    if recommendation.amount().is_some() {
        return Err("incremental amount basis must remain unpriced".into());
    }
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    if csv
        != format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    {
        return Err("incremental amount basis CSV must retain unknown coverage".into());
    }
    if !amount.is_empty() {
        return Err("unpriced incremental basis must leave the output buffer empty".into());
    }
    Ok(())
}
