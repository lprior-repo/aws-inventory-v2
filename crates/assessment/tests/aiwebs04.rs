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

use inventory_assessment::evidence::fact::AmountBasis;
use inventory_assessment::waste::wbackup01::{EconomicEffect, NoEconomicClaimReason};
use inventory_assessment::waste::webs04::{
    CheckId, Disposition, EbsVolumeInput, Guidance, NoFindingReason, NotAssessedReason,
    ProtectionState, VolumeEvidence, VolumeState, VolumeType, build_webs04_view, evaluate_webs04,
    evaluate_webs04_report_csv,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

fn volume(
    id: &'static str,
    volume_type: VolumeType,
    provisioned_iops: Option<i128>,
    p95: Option<i128>,
    mounted: Option<bool>,
    unmounted_days: Option<i128>,
    protection: ProtectionState,
) -> Result<EbsVolumeInput, Box<dyn std::error::Error>> {
    Ok(EbsVolumeInput {
        partition: Partition::Aws,
        period: 1,
        observed_at_ms: 1_000,
        resource: ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::EC2::Volume")?,
            id: ResourceId::parse(id)?,
        },
        evidence: VolumeEvidence {
            volume_id: id,
            volume_type,
            state: VolumeState::InUse,
            attached: Some(true),
            provisioned_gib: Some(100),
            provisioned_iops,
            observed_iops_p95: p95.map(|item_p95| {
                inventory_assessment::waste::webs04::UtilizationObservation {
                    p95: item_p95,
                    window_complete_30d: true,
                }
            }),
            guest_filesystem_mounted: mounted,
            guest_unmounted_days: unmounted_days,
            raw_device_consumer: Some(false),
            protection,
        },
    })
}

#[test]
fn public_findings_are_evidence_only_and_keep_their_stable_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let io2 = volume(
        "vol-io2-public",
        VolumeType::Io2,
        Some(4_000),
        Some(1_000),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let unmounted = volume(
        "vol-unmounted-public",
        VolumeType::Other,
        None,
        None,
        Some(false),
        Some(30),
        ProtectionState::Unprotected,
    )?;
    let baseline = evaluate_webs04(&[io2.clone(), unmounted.clone()])?;
    let missing_iops = EbsVolumeInput {
        evidence: inventory_assessment::waste::webs04::VolumeEvidence {
            observed_iops_p95: None,
            ..io2.evidence
        },
        ..io2.clone()
    };
    let missing_iops_assessment = evaluate_webs04(&[missing_iops])?;
    assert!(
        missing_iops_assessment
            .findings
            .iter()
            .any(|finding| finding.check == CheckId::UnderusedIo2Iops
                && finding.disposition
                    == Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence))
    );
    assert!(
        missing_iops_assessment
            .missing_producers
            .iter()
            .any(|missing| missing.check == CheckId::UnderusedIo2Iops
                && missing.producer
                    == inventory_assessment::waste::webs04::Producer::CloudWatchVolumeOps)
    );
    let raw_device = EbsVolumeInput {
        evidence: inventory_assessment::waste::webs04::VolumeEvidence {
            raw_device_consumer: Some(true),
            ..unmounted.evidence
        },
        ..unmounted.clone()
    };
    let raw_device_assessment = evaluate_webs04(&[raw_device])?;
    assert!(
        raw_device_assessment
            .findings
            .iter()
            .any(
                |finding| finding.check == CheckId::UnmountedProvisionedCapacity
                    && finding.disposition
                        == Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
            )
    );
    let unknown_raw_device = EbsVolumeInput {
        evidence: inventory_assessment::waste::webs04::VolumeEvidence {
            raw_device_consumer: None,
            ..unmounted.evidence
        },
        ..unmounted.clone()
    };
    let unknown_raw_assessment = evaluate_webs04(&[unknown_raw_device])?;
    assert!(
        unknown_raw_assessment
            .findings
            .iter()
            .any(
                |finding| finding.check == CheckId::UnmountedProvisionedCapacity
                    && finding.disposition
                        == Disposition::NotAssessed(NotAssessedReason::MissingRawDeviceEvidence)
            )
    );
    let next_period = EbsVolumeInput {
        period: 2,
        observed_at_ms: 2_000,
        ..io2.clone()
    };
    let multi_period = evaluate_webs04(&[io2.clone(), next_period])?;
    let io2_periods: Vec<_> = multi_period
        .findings
        .iter()
        .filter(|finding| finding.check == CheckId::UnderusedIo2Iops)
        .map(|finding| finding.fact.period())
        .collect();
    assert_eq!(io2_periods, [1, 2]);
    let assessment = evaluate_webs04(&[io2.clone(), unmounted.clone()])?;
    assert_eq!(baseline.findings, assessment.findings);
    assert_eq!(baseline.missing_producers, assessment.missing_producers);
    let findings = &assessment.findings;
    assert_eq!(findings.len(), 3);
    assert_eq!(assessment.finding_log.len(), 3);
    assert_eq!(assessment.missing_producers.len(), 1);
    assert_eq!(
        assessment.missing_producers[0].producer,
        inventory_assessment::waste::webs04::Producer::GuestFilesystemTelemetry
    );
    assert_eq!(findings[0].check, CheckId::UnderusedIo2Iops);
    assert_eq!(findings[0].volume_id, io2.evidence.volume_id);
    assert_eq!(findings[0].check.as_str(), "ebs.underused_io2_iops");
    assert_eq!(
        findings[0].disposition,
        Disposition::Finding {
            removable_quantity: 3_000,
            guidance: Guidance::Available,
        }
    );
    assert_eq!(findings[1].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(findings[1].volume_id, io2.evidence.volume_id);
    assert_eq!(
        findings[1].check.as_str(),
        "ebs.unmounted_provisioned_capacity"
    );
    assert_eq!(
        findings[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(findings[2].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(findings[2].volume_id, unmounted.evidence.volume_id);
    assert_eq!(
        findings[2].check.as_str(),
        "ebs.unmounted_provisioned_capacity"
    );
    assert_eq!(
        findings[2].disposition,
        Disposition::Finding {
            removable_quantity: 100,
            guidance: Guidance::Available,
        }
    );
    for finding in findings {
        assert_eq!(finding.resource.id.as_str(), finding.volume_id);
        assert_eq!(
            finding.fact.subject_key(),
            finding.resource.id.as_str().as_bytes()
        );
        assert_eq!(finding.fact.period(), 1);
        assert_eq!(
            finding.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
        );
    }
    Ok(())
}

#[test]
fn public_evaluation_reaches_the_savings_report_consumer() -> Result<(), Box<dyn std::error::Error>>
{
    let report_volume = volume(
        "vol-report-public",
        VolumeType::Io2,
        Some(4_000),
        Some(1_000),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let high_p95_near_miss = volume(
        "vol-p95-near-miss-public",
        VolumeType::Io2,
        Some(4_000),
        Some(1_001),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let high_p95_assessment = evaluate_webs04(&[high_p95_near_miss])?;
    let high_p95_view = build_webs04_view(&high_p95_assessment)?;
    let high_p95_safe = inventory_assessment::report::redaction::share_view(
        &high_p95_view,
        &inventory_assessment::report::redaction::RedactionPolicy::new(&[], &[], &[]),
    )?;
    let high_p95_csv =
        evaluate_webs04_report_csv(&high_p95_assessment, &high_p95_view, &high_p95_safe)?;
    assert_eq!(high_p95_csv.lines().count(), 1);
    let high_p95_finding = high_p95_assessment
        .findings
        .iter()
        .find(|finding| finding.check == CheckId::UnderusedIo2Iops)
        .ok_or("missing high-p95 assessment")?;
    assert_eq!(
        high_p95_finding.disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let (id, provisioned_iops, p95) = ("vol-low-provision-public", 2_000, 1);
    let near_miss_volume = volume(
        id,
        VolumeType::Io2,
        Some(provisioned_iops),
        Some(p95),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let near_miss_assessment = evaluate_webs04(&[near_miss_volume])?;
    let iops_finding = near_miss_assessment
        .findings
        .iter()
        .find(|finding| finding.check == CheckId::UnderusedIo2Iops)
        .ok_or("missing io2 assessment")?;
    assert_eq!(
        iops_finding.disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(
        iops_finding.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    let near_miss_view = build_webs04_view(&near_miss_assessment)?;
    let near_miss_safe = inventory_assessment::report::redaction::share_view(
        &near_miss_view,
        &inventory_assessment::report::redaction::RedactionPolicy::new(&[], &[], &[]),
    )?;
    let csv = evaluate_webs04_report_csv(&near_miss_assessment, &near_miss_view, &near_miss_safe)?;
    assert_eq!(
        csv.lines().count(),
        1,
        "non-finding evidence must not become a savings recommendation"
    );
    let assessment = evaluate_webs04(&[report_volume])?;
    let view = build_webs04_view(&assessment)?;
    let safe = inventory_assessment::report::redaction::share_view(
        &view,
        &inventory_assessment::report::redaction::RedactionPolicy::new(&[], &[], &[]),
    )?;
    let resolved_csv = evaluate_webs04_report_csv(&assessment, &view, &safe)?;
    assert!(
        resolved_csv.starts_with(inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER)
    );
    assert!(resolved_csv.contains("123456789012,,USD,monthly,unknown\r\n"));
    let section = view
        .sections()
        .iter()
        .find(|section| section.id() == CheckId::UnderusedIo2Iops.as_str())
        .expect("io2 section is published");
    assert_eq!(
        section.status(),
        inventory_assessment::evidence::view::SectionStatus::Partial
    );
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        section.findings()[0].amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        assessment.findings[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    Ok(())
}

#[test]
fn adverse_evidence_after_a_finding_never_carries_stale_economic_claim()
-> Result<(), Box<dyn std::error::Error>> {
    let valid = volume(
        "vol-recovery",
        VolumeType::Io2,
        Some(4_000),
        Some(1_000),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let accepted = evaluate_webs04(&[valid.clone()])?;
    assert_eq!(accepted.findings.len(), 2);
    assert_eq!(accepted.findings[0].check, CheckId::UnderusedIo2Iops);
    assert_eq!(
        accepted.findings[0].disposition,
        Disposition::Finding {
            removable_quantity: 3_000,
            guidance: Guidance::Available,
        }
    );
    assert_eq!(
        accepted.findings[1].check,
        CheckId::UnmountedProvisionedCapacity
    );
    assert_eq!(
        accepted.findings[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        accepted.findings[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );

    let incomplete = EbsVolumeInput {
        evidence: VolumeEvidence {
            observed_iops_p95: Some(
                inventory_assessment::waste::webs04::UtilizationObservation {
                    p95: 1_000,
                    window_complete_30d: false,
                },
            ),
            ..valid.evidence
        },
        ..valid.clone()
    };
    let rejected = evaluate_webs04(&[incomplete])?;
    assert_eq!(rejected.findings.len(), 2);
    assert_eq!(
        rejected.findings[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
    assert_eq!(
        rejected.findings[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        rejected.findings[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    assert_eq!(
        rejected.findings[1].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    assert_eq!(rejected.findings[0].resource.id.as_str(), "vol-recovery");
    Ok(())
}

#[test]
fn exact_negative_and_protection_controls_survive_public_boundary()
-> Result<(), Box<dyn std::error::Error>> {
    let mounted = volume(
        "vol-mounted-public",
        VolumeType::Other,
        None,
        None,
        Some(true),
        Some(30),
        ProtectionState::Unprotected,
    )?;
    let p95_near_miss = volume(
        "vol-p95-near-miss",
        VolumeType::Io2,
        Some(4_000),
        Some(1_001),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let low_provisioned = volume(
        "vol-low-provisioned",
        VolumeType::Io2,
        Some(2_000),
        Some(1),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let protected = volume(
        "vol-protected-public",
        VolumeType::Io2,
        Some(8_000),
        Some(1_000),
        None,
        None,
        ProtectionState::Protected,
    )?;
    let assessment = evaluate_webs04(&[mounted, p95_near_miss, low_provisioned, protected])?;
    let findings = &assessment.findings;
    assert_eq!(findings.len(), 7);
    assert_eq!(findings[0].volume_id, "vol-mounted-public");
    assert_eq!(findings[1].volume_id, "vol-p95-near-miss");
    assert_eq!(findings[2].volume_id, "vol-p95-near-miss");
    assert_eq!(findings[3].volume_id, "vol-low-provisioned");
    assert_eq!(findings[4].volume_id, "vol-low-provisioned");
    assert_eq!(findings[5].volume_id, "vol-protected-public");
    assert_eq!(findings[6].volume_id, "vol-protected-public");
    assert_eq!(
        findings[0].disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(
        findings[1].disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(
        findings[2].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        findings[3].disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(
        findings[4].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        findings[5].disposition,
        Disposition::Finding {
            removable_quantity: 7_000,
            guidance: Guidance::BlockedBy(ProtectionState::Protected),
        }
    );
    assert_eq!(
        findings[6].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    Ok(())
}
