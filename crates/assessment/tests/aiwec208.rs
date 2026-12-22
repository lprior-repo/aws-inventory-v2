use inventory_assessment::{
    evidence::fact::{AmountBasis, EvidenceReference, FactError, Finding, FindingLog, NextAction},
    prices::{
        p01::{Currency, DecimalScaled, Money, Unit, UsageQuantity},
        p02::{PriceIndex, PriceInstant, ingest_offer_file},
        p04::{
            EC2_FAMILY, Ec2Price, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy,
            price_ec2_hours,
        },
    },
    waste::wec208::{
        CheckId, CoverageScope, Cur2UsageEvidence, Evidence, Exclusion, NotAssessedReason,
        ObservedCost, Outcome, PlanKind, PriceEvidence, PublicationError, PublicationMetadata,
        assess, assess_all, publish,
    },
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"S":{"sku":"S","productFamily":"Compute Instance","attributes":{"regionCode":"us-east-1","instanceType":"m7i.large","operatingSystem":"Linux","platform":"NA","tenancy":"Shared","licenseModel":"No License required","servicecode":"AmazonEC2"}}},"terms":{"OnDemand":{"S":{"S.od":{"sku":"S","offerTermCode":"od","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.od.hourly":{"rateCode":"S.od.hourly","description":"Hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.20"}}}}}}}}"#;

fn error(message: &'static str) -> Box<dyn std::error::Error> {
    std::io::Error::other(message).into()
}

fn resource() -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    })
}

fn price_index() -> Result<PriceIndex, Box<dyn std::error::Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        OFFER,
    )?)
}

fn hours() -> Result<UsageQuantity, Box<dyn std::error::Error>> {
    Ok(UsageQuantity::new(
        Unit::Hours,
        DecimalScaled::from_scaled(7_200_000_000_000),
    )?)
}

fn price<'a>(
    index: &'a PriceIndex,
    region: &Region,
    hours: UsageQuantity,
) -> Result<Ec2Price<'a>, Box<dyn std::error::Error>> {
    Ok(price_ec2_hours(
        index,
        Ec2Query {
            partition: Partition::Aws,
            family: EC2_FAMILY,
            instance_type: "m7i.large",
            platform: Platform::Linux,
            region,
            operating_system: OperatingSystem::Linux,
            tenancy: Tenancy::Shared,
            license_model: LicenseModel::NoLicenseRequired,
            hours,
            currency: Currency::USD,
            at: PriceInstant::parse("2026-12-19T00:00:00Z")?,
        },
    )?)
}

fn evidence<'a>(
    resource: &'a ResourceKey,
    hours: UsageQuantity,
    price: Ec2Price<'a>,
    plan_kind: PlanKind,
) -> Result<Evidence<'a>, Box<dyn std::error::Error>> {
    Ok(Evidence {
        resource,
        subject_key: resource.id.as_str(),
        deployed_instance_type: "m7i.large",
        platform: Platform::Linux,
        operating_system: OperatingSystem::Linux,
        tenancy: Tenancy::Shared,
        license_model: LicenseModel::NoLicenseRequired,
        price_partition: Partition::Aws,
        price_at: PriceInstant::parse("2026-12-19T00:00:00Z")?,
        currency: Currency::USD,
        plan_kind,
        coverage_scope: CoverageScope::Unscoped,
        coverage_permille: Some(949),
        lookback_hours: Some(720),
        on_demand_usage: Some(Cur2UsageEvidence {
            resource,
            period: 202612,
            hours,
        }),
        coverage_period: Some(202612),
        price: PriceEvidence { ec2: Some(price) },
        exclusion: None,
    })
}

fn publication(tag: u8, observed_at_ms: u64) -> PublicationMetadata {
    PublicationMetadata {
        evidence_reference: EvidenceReference::from_bytes([tag; 32]),
        period: 202612,
        observed_at_ms,
        confidence_permille: 900,
    }
}

fn csv_field(csv: &str, index: usize) -> Result<&str, Box<dyn std::error::Error>> {
    csv.lines()
        .nth(1)
        .and_then(|line| line.split(',').nth(index))
        .ok_or_else(|| error("missing CSV field"))
}

fn resource_subject_key(resource: &ResourceKey) -> String {
    let digest = resource.digest();
    let mut key = String::with_capacity(digest.as_bytes().len() * 2);
    for byte in digest.as_bytes() {
        use std::fmt::Write as _;
        write!(&mut key, "{byte:02x}").expect("writing to a String cannot fail");
    }
    key
}

fn check_id_text(id: CheckId) -> Result<&'static str, Box<dyn std::error::Error>> {
    Ok(std::str::from_utf8(id.finding_rule_id())?)
}

fn entry_for<'a>(
    log: &'a FindingLog,
    id: CheckId,
    resource: &ResourceKey,
) -> Result<&'a Finding, Box<dyn std::error::Error>> {
    let subject_key = resource_subject_key(resource);
    log.entries()
        .iter()
        .find(|entry| {
            entry.rule_id() == id.finding_rule_id() && entry.subject_key() == subject_key.as_bytes()
        })
        .ok_or_else(|| error("missing finding for check and resource"))
}

fn publish_csv<'a>(
    id: CheckId,
    evidence: &'a Evidence<'a>,
    tag: u8,
    observed_at_ms: u64,
    log: &mut FindingLog,
) -> Result<String, Box<dyn std::error::Error>> {
    publish(id, evidence, publication(tag, observed_at_ms), log)?
        .ok_or_else(|| error("publication produced no CSV row"))
}

fn assert_resource_binding(
    csv: &str,
    resource: &ResourceKey,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(csv_field(csv, 18)?, resource.account.as_str());
    assert_eq!(csv_field(csv, 19)?, resource.region.as_str());
    assert_eq!(csv_field(csv, 20)?, resource.kind.as_str());
    assert_eq!(csv_field(csv, 21)?, resource.id.as_str());
    Ok(())
}

fn assert_priced(
    id: CheckId,
    csv: &str,
    observed_at_ms: u64,
    resource: &ResourceKey,
) -> Result<(), Box<dyn std::error::Error>> {
    let observed = observed_at_ms.to_string();
    assert_eq!(csv_field(csv, 0)?, check_id_text(id)?);
    assert_eq!(csv_field(csv, 2)?, "i-0abc1234");
    assert_eq!(csv_field(csv, 4)?, observed.as_str());
    assert_eq!(csv_field(csv, 7)?, "gross");
    assert_eq!(csv_field(csv, 8)?, "144000000");
    assert_eq!(csv_field(csv, 9)?, "observed_on_demand_cost");
    assert_eq!(csv_field(csv, 10)?, "flagged_priced");
    assert_eq!(csv_field(csv, 15)?, "assess");
    assert_resource_binding(csv, resource)?;
    Ok(())
}

fn assert_adverse(id: CheckId, csv: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(csv_field(csv, 0)?, check_id_text(id)?);
    assert_eq!(csv_field(csv, 7)?, "absent");
    assert_eq!(csv_field(csv, 8)?, "0");
    assert_eq!(csv_field(csv, 10)?, "not_assessed");
    assert_eq!(csv_field(csv, 11)?, "invalid_quantity");
    assert_eq!(csv_field(csv, 15)?, "collect_missing");
    assert!(!csv.contains("flagged_priced"));
    Ok(())
}

fn assert_threshold(id: CheckId, csv: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(csv_field(csv, 0)?, check_id_text(id)?);
    assert_eq!(csv_field(csv, 7)?, "known_zero");
    assert_eq!(csv_field(csv, 8)?, "0");
    assert_eq!(csv_field(csv, 10)?, "below_threshold");
    assert!(!csv.contains("observed_on_demand_cost"));
    Ok(())
}

fn assert_evidence(
    log: &FindingLog,
    id: CheckId,
    resource: &ResourceKey,
    tag: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    let entry = entry_for(log, id, resource)?;
    assert_eq!(
        entry.selected_provenance().evidence_reference().as_bytes(),
        &[tag; 32]
    );
    Ok(())
}

fn assert_basis(
    log: &FindingLog,
    id: CheckId,
    resource: &ResourceKey,
    basis: AmountBasis,
    observed_at_ms: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let entry = entry_for(log, id, resource)?;
    assert_eq!(entry.envelope().amount_basis(), basis);
    assert_eq!(entry.envelope().observed_at_ms(), observed_at_ms);
    Ok(())
}

fn exercise_publication(id: CheckId, evidence: &Evidence<'_>, log: &mut FindingLog) -> TestResult {
    let resource = evidence.resource;
    let mut current = *evidence;
    let repeated = publish_csv(id, &current, 2, 2, log)?;
    assert_priced(id, &repeated, 2, resource)?;
    assert_basis(
        log,
        id,
        resource,
        AmountBasis::Gross {
            usd_micros: 144_000_000,
        },
        2,
    )?;
    assert_eq!(log.len(), 2);

    let duplicate = publish(id, &current, publication(2, 2), log);
    assert!(matches!(
        duplicate,
        Err(PublicationError::DuplicateObservation(_))
    ));
    assert_basis(
        log,
        id,
        resource,
        AmountBasis::Gross {
            usd_micros: 144_000_000,
        },
        2,
    )?;

    current.lookback_hours = Some(-1);
    let adverse = publish_csv(id, &current, 3, 3, log)?;
    assert_adverse(id, &adverse)?;
    assert_basis(log, id, resource, AmountBasis::Absent, 3)?;
    assert_evidence(log, id, resource, 3)?;
    assert_eq!(
        entry_for(log, id, resource)?.envelope().next_action(),
        NextAction::CollectMissing
    );
    assert_eq!(log.len(), 2);

    current.lookback_hours = Some(720);
    let recovered = publish_csv(id, &current, 4, 4, log)?;
    assert_priced(id, &recovered, 4, resource)?;
    assert_basis(
        log,
        id,
        resource,
        AmountBasis::Gross {
            usd_micros: 144_000_000,
        },
        4,
    )?;
    assert_evidence(log, id, resource, 4)?;
    assert_eq!(
        entry_for(log, id, resource)?.envelope().next_action(),
        NextAction::Assess
    );

    current.on_demand_usage = None;
    assert_eq!(
        assess(id, &current).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding)
    );
    let missing_usage = publish_csv(id, &current, 5, 5, log)?;
    assert_eq!(csv_field(&missing_usage, 0)?, check_id_text(id)?);
    assert_eq!(csv_field(&missing_usage, 7)?, "absent");
    assert_eq!(csv_field(&missing_usage, 8)?, "0");
    assert_eq!(csv_field(&missing_usage, 10)?, "not_assessed");
    assert_eq!(csv_field(&missing_usage, 11)?, "missing_period_binding");
    assert_eq!(csv_field(&missing_usage, 15)?, "collect_missing");
    assert!(!missing_usage.contains("flagged_priced"));
    assert_basis(log, id, resource, AmountBasis::Absent, 5)?;
    assert_evidence(log, id, resource, 5)?;

    current.on_demand_usage = evidence.on_demand_usage;
    let recovered_after_missing_usage = publish_csv(id, &current, 6, 6, log)?;
    assert_priced(id, &recovered_after_missing_usage, 6, resource)?;
    assert_basis(
        log,
        id,
        resource,
        AmountBasis::Gross {
            usd_micros: 144_000_000,
        },
        6,
    )?;
    assert_evidence(log, id, resource, 6)?;

    current.on_demand_usage = evidence.on_demand_usage;
    current.coverage_permille = Some(950);
    let threshold = publish_csv(id, &current, 7, 7, log)?;
    assert_threshold(id, &threshold)?;
    assert_basis(log, id, resource, AmountBasis::KnownZero, 7)?;
    assert_eq!(log.len(), 2);
    assert_eq!(
        log.entries()
            .iter()
            .filter(|entry| entry.rule_id() == id.finding_rule_id())
            .count(),
        1
    );
    Ok(())
}

#[test]
fn public_assessment_isolates_ids_and_handles_native_boundaries() -> TestResult {
    let resource = resource()?;
    let region = Region::parse("us-east-1")?;
    let index = price_index()?;
    let hours = hours()?;
    let price = price(&index, &region, hours)?;

    for (id, plan_kind) in [
        (CheckId::ComputePlanUnscopedCoverage, PlanKind::Compute),
        (
            CheckId::Ec2InstancePlanUnscopedCoverage,
            PlanKind::Ec2Instance,
        ),
    ] {
        let mut evidence = evidence(&resource, hours, price, plan_kind)?;
        {
            let assessments = assess_all(&evidence);
            let target = assessments
                .iter()
                .find(|assessment| assessment.id == id)
                .ok_or_else(|| error("missing target assessment"))?;
            assert_eq!(target.resource, &resource);
            assert_eq!(target.subject_key, resource.id.as_str());
            assert_eq!(
                target.outcome,
                Outcome::Flagged {
                    observed_on_demand_cost: ObservedCost::Priced(Money::new(
                        1_440_000_000_000,
                        Currency::USD,
                    )),
                }
            );
            let other_id = match id {
                CheckId::ComputePlanUnscopedCoverage => CheckId::Ec2InstancePlanUnscopedCoverage,
                CheckId::Ec2InstancePlanUnscopedCoverage => CheckId::ComputePlanUnscopedCoverage,
            };
            let other = assessments
                .iter()
                .find(|assessment| assessment.id == other_id)
                .ok_or_else(|| error("missing other assessment"))?;
            assert_eq!(other.outcome, Outcome::NotEligible);
        }

        let other_resource = ResourceKey {
            account: resource.account.clone(),
            region: resource.region.clone(),
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse("bucket-0abc1234")?,
        };
        let mut other_evidence = evidence;
        other_evidence.resource = &other_resource;
        other_evidence.subject_key = other_resource.id.as_str();
        assert_eq!(assess(id, &other_evidence).outcome, Outcome::NotEligible);
        let mut other_log = FindingLog::new();
        let other_csv = publish_csv(id, &other_evidence, 9, 9, &mut other_log)?;
        assert_eq!(csv_field(&other_csv, 0)?, check_id_text(id)?);
        assert_eq!(csv_field(&other_csv, 7)?, "uncertain");
        assert_eq!(csv_field(&other_csv, 8)?, "0");
        assert_eq!(csv_field(&other_csv, 10)?, "not_eligible");
        assert!(!other_csv.contains("flagged_priced"));
        assert!(!other_csv.contains("observed_on_demand_cost"));
        assert_eq!(other_log.len(), 1);
        assert_eq!(
            entry_for(&other_log, id, &other_resource)?
                .envelope()
                .eligibility(),
            inventory_assessment::evidence::fact::Eligibility::Unknown,
        );

        evidence.lookback_hours = Some(-1);
        assert_eq!(
            assess(id, &evidence).outcome,
            Outcome::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        evidence.lookback_hours = Some(719);
        assert_eq!(
            assess(id, &evidence).outcome,
            Outcome::NotAssessed(NotAssessedReason::IncompleteLookback)
        );
        evidence.lookback_hours = Some(720);
        evidence.coverage_permille = Some(950);
        assert_eq!(assess(id, &evidence).outcome, Outcome::BelowThreshold);
        evidence.coverage_permille = Some(949);
        evidence.coverage_scope = CoverageScope::SubjectScoped;
        assert_eq!(assess(id, &evidence).outcome, Outcome::NotEligible);
        evidence.coverage_scope = CoverageScope::Unknown;
        assert_eq!(
            assess(id, &evidence).outcome,
            Outcome::NotAssessed(NotAssessedReason::MissingCoverageObservation)
        );
        evidence.coverage_scope = CoverageScope::Unscoped;
        evidence.exclusion = Some(Exclusion::Protection);
        assert_eq!(
            assess(id, &evidence).outcome,
            Outcome::NotAssessed(NotAssessedReason::Protected)
        );
        evidence.exclusion = Some(Exclusion::Retention);
        assert_eq!(
            assess(id, &evidence).outcome,
            Outcome::NotAssessed(NotAssessedReason::Retained)
        );
        evidence.exclusion = None;
        evidence.price.ec2 = None;
        assert_eq!(
            assess(id, &evidence).outcome,
            Outcome::Flagged {
                observed_on_demand_cost: ObservedCost::Unpriced(NotAssessedReason::MissingPrice,),
            }
        );
    }
    Ok(())
}

#[test]
fn public_publication_isolated_by_full_ec2_resource_identity() -> TestResult {
    let first_resource = resource()?;
    let second_resource = ResourceKey {
        account: AccountId::parse("210987654321")?,
        region: first_resource.region.clone(),
        kind: first_resource.kind.clone(),
        id: first_resource.id.clone(),
    };
    assert_eq!(first_resource.id, second_resource.id);
    assert_ne!(first_resource, second_resource);

    let region = Region::parse("us-east-1")?;
    let index = price_index()?;
    let hours = hours()?;
    let price = price(&index, &region, hours)?;
    let first = evidence(&first_resource, hours, price, PlanKind::Compute)?;
    let second = evidence(&second_resource, hours, price, PlanKind::Compute)?;
    let id = CheckId::ComputePlanUnscopedCoverage;
    let mut log = FindingLog::new();

    let first_csv = publish_csv(id, &first, 1, 1, &mut log)?;
    let second_csv = publish_csv(id, &second, 2, 1, &mut log)?;
    assert_eq!(log.len(), 2);
    assert_resource_binding(&first_csv, &first_resource)?;
    assert_resource_binding(&second_csv, &second_resource)?;
    assert_eq!(csv_field(&first_csv, 2)?, first_resource.id.as_str());
    assert_eq!(csv_field(&second_csv, 2)?, second_resource.id.as_str());
    assert_ne!(csv_field(&first_csv, 16)?, csv_field(&second_csv, 16)?);
    assert_ne!(csv_field(&first_csv, 17)?, csv_field(&second_csv, 17)?);
    assert_eq!(
        entry_for(&log, id, &first_resource)?
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        &[1; 32]
    );
    assert_eq!(
        entry_for(&log, id, &second_resource)?
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        &[2; 32]
    );

    let replay = publish(id, &first, publication(1, 1), &mut log);
    assert!(matches!(
        replay,
        Err(PublicationError::DuplicateObservation(_))
    ));
    assert_eq!(log.len(), 2);
    assert_eq!(
        entry_for(&log, id, &first_resource)?
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        &[1; 32]
    );
    assert_eq!(
        entry_for(&log, id, &second_resource)?
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        &[2; 32]
    );

    let mut first_unpriced = first;
    first_unpriced.price.ec2 = None;
    let mut second_unpriced = second;
    second_unpriced.price.ec2 = None;
    for (
        first_observation,
        second_observation,
        first_is_priced,
        second_is_priced,
        first_tag,
        second_tag,
    ) in [
        (&first, &second_unpriced, true, false, 7, 8),
        (&second, &first_unpriced, false, true, 9, 10),
    ] {
        let mut scoped_log = FindingLog::new();
        publish(
            id,
            first_observation,
            publication(first_tag, 3),
            &mut scoped_log,
        )?;
        publish(
            id,
            second_observation,
            publication(second_tag, 3),
            &mut scoped_log,
        )?;
        assert_eq!(scoped_log.len(), 2);
        let first_basis = if first_is_priced {
            AmountBasis::Gross {
                usd_micros: 144_000_000,
            }
        } else {
            AmountBasis::Uncertain { usd_micros: 0 }
        };
        let second_basis = if second_is_priced {
            AmountBasis::Gross {
                usd_micros: 144_000_000,
            }
        } else {
            AmountBasis::Uncertain { usd_micros: 0 }
        };
        assert_basis(&scoped_log, id, &first_resource, first_basis, 3)?;
        assert_basis(&scoped_log, id, &second_resource, second_basis, 3)?;
    }

    let mut unpriced = first;
    unpriced.price.ec2 = None;
    for (initial, conflicting, initial_tag, conflicting_tag) in
        [(&first, &unpriced, 3, 4), (&unpriced, &first, 4, 3)]
    {
        let mut conflicts = FindingLog::new();
        publish(id, initial, publication(initial_tag, 3), &mut conflicts)?;
        assert!(matches!(
            publish(
                id,
                conflicting,
                publication(conflicting_tag, 3),
                &mut conflicts,
            ),
            Err(PublicationError::Fact(
                FactError::ConflictingObservation { .. }
            ))
        ));
        assert_eq!(conflicts.len(), 1);
    }

    let mut adverse = first;
    adverse.lookback_hours = Some(-1);
    let adverse_csv = publish_csv(id, &adverse, 5, 5, &mut log)?;
    assert_adverse(id, &adverse_csv)?;
    assert_basis(&log, id, &first_resource, AmountBasis::Absent, 5)?;
    assert_basis(
        &log,
        id,
        &second_resource,
        AmountBasis::Gross {
            usd_micros: 144_000_000,
        },
        1,
    )?;

    let recovered = publish_csv(id, &first, 6, 6, &mut log)?;
    assert_priced(id, &recovered, 6, &first_resource)?;
    assert_basis(
        &log,
        id,
        &first_resource,
        AmountBasis::Gross {
            usd_micros: 144_000_000,
        },
        6,
    )?;
    assert_basis(
        &log,
        id,
        &second_resource,
        AmountBasis::Gross {
            usd_micros: 144_000_000,
        },
        1,
    )?;
    assert_eq!(log.len(), 2);
    Ok(())
}

#[test]
fn public_publication_replaces_each_id_without_cross_id_clobbering() -> TestResult {
    let resource = resource()?;
    let region = Region::parse("us-east-1")?;
    let index = price_index()?;
    let hours = hours()?;
    let price = price(&index, &region, hours)?;
    let compute = evidence(&resource, hours, price, PlanKind::Compute)?;
    let instance = evidence(&resource, hours, price, PlanKind::Ec2Instance)?;
    let mut log = FindingLog::new();

    let initial_compute = publish_csv(
        CheckId::ComputePlanUnscopedCoverage,
        &compute,
        1,
        1,
        &mut log,
    )?;
    assert_priced(
        CheckId::ComputePlanUnscopedCoverage,
        &initial_compute,
        1,
        &resource,
    )?;
    let initial_instance = publish_csv(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        &instance,
        1,
        1,
        &mut log,
    )?;
    assert_priced(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        &initial_instance,
        1,
        &resource,
    )?;
    assert_eq!(log.len(), 2);

    exercise_publication(CheckId::ComputePlanUnscopedCoverage, &compute, &mut log)?;
    exercise_publication(
        CheckId::Ec2InstancePlanUnscopedCoverage,
        &instance,
        &mut log,
    )?;
    assert_eq!(log.len(), 2);
    Ok(())
}
