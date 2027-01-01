use super::*;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
use inventory_fleet_core::Partition;

fn input(
    id: &'static str,
    volume_type: VolumeType,
    state: VolumeState,
    provisioned_iops: Option<i128>,
    p95: Option<(i128, bool)>,
    provisioned_gib: Option<i128>,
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
            state,
            attached: Some(state == VolumeState::InUse),
            provisioned_gib,
            provisioned_iops,
            observed_iops_p95: p95.map(|(item_p95, window_complete_30d)| UtilizationObservation {
                p95: item_p95,
                window_complete_30d,
            }),
            guest_filesystem_mounted: mounted,
            guest_unmounted_days: unmounted_days,
            raw_device_consumer: Some(false),
            protection,
        },
    })
}

fn classified(input: &EbsVolumeInput, check: CheckId) -> Disposition {
    classify(check, &input.evidence)
}

#[test]
fn table_and_io2_threshold_are_exact_and_unpriced() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_ne!(CHECK_TABLE[0].id, CHECK_TABLE[1].id);
    assert_eq!(
        CHECK_TABLE[0].remediation,
        Remediation::ReduceProvisionedIops
    );
    assert_eq!(CHECK_TABLE[1].remediation, Remediation::DeleteVolume);
    assert!(
        CHECK_TABLE
            .iter()
            .all(|spec| spec.threshold.contains("no savings claim"))
    );

    let at_threshold = input(
        "vol-io2-at",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(4_000),
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&at_threshold, CheckId::UnderusedIo2Iops),
        Disposition::Finding {
            removable_quantity: 3_000,
            guidance: Guidance::Available,
        }
    );
    let below_provisioned = input(
        "vol-io2-below",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(3_999),
        Some((1, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&below_provisioned, CheckId::UnderusedIo2Iops),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let low_provision_low_p95 = input(
        "vol-io2-low-provision-low-p95",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(2_000),
        Some((1, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&low_provision_low_p95, CheckId::UnderusedIo2Iops),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let above_p95 = input(
        "vol-io2-above",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(8_000),
        Some((1_001, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&above_p95, CheckId::UnderusedIo2Iops),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let unattached_io2 = EbsVolumeInput {
        evidence: VolumeEvidence {
            attached: Some(false),
            ..at_threshold.evidence
        },
        ..at_threshold.clone()
    };
    assert_eq!(
        classified(&unattached_io2, CheckId::UnderusedIo2Iops),
        Disposition::NotEligible
    );
    let unknown_attachment_io2 = EbsVolumeInput {
        evidence: VolumeEvidence {
            attached: None,
            ..at_threshold.evidence
        },
        ..at_threshold.clone()
    };
    assert_eq!(
        classified(&unknown_attachment_io2, CheckId::UnderusedIo2Iops),
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
    let protected = input(
        "vol-io2-protected",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(8_000),
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Retained,
    )?;
    assert_eq!(
        classified(&protected, CheckId::UnderusedIo2Iops),
        Disposition::Finding {
            removable_quantity: 7_000,
            guidance: Guidance::BlockedBy(ProtectionState::Retained),
        }
    );
    Ok(())
}

#[test]
fn unmounted_requires_guest_proof_for_complete_thirty_days()
-> Result<(), Box<dyn std::error::Error>> {
    let exact = input(
        "vol-unmounted-exact",
        VolumeType::Other,
        VolumeState::InUse,
        None,
        None,
        Some(100),
        Some(false),
        Some(30),
        ProtectionState::Unprotected,
    )?;
    let unattached = EbsVolumeInput {
        evidence: VolumeEvidence {
            attached: Some(false),
            ..exact.evidence
        },
        ..exact.clone()
    };
    assert_eq!(
        classified(&unattached, CheckId::UnmountedProvisionedCapacity),
        Disposition::NotEligible
    );
    let unknown_attachment = EbsVolumeInput {
        evidence: VolumeEvidence {
            attached: None,
            ..exact.evidence
        },
        ..exact.clone()
    };
    assert_eq!(
        classified(&unknown_attachment, CheckId::UnmountedProvisionedCapacity),
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
    assert_eq!(
        classified(&exact, CheckId::UnmountedProvisionedCapacity),
        Disposition::Finding {
            removable_quantity: 100,
            guidance: Guidance::Available,
        }
    );
    let raw_device = EbsVolumeInput {
        evidence: VolumeEvidence {
            raw_device_consumer: Some(true),
            ..exact.evidence
        },
        ..exact.clone()
    };
    assert_eq!(
        classified(&raw_device, CheckId::UnmountedProvisionedCapacity),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let unknown_raw_device = EbsVolumeInput {
        evidence: VolumeEvidence {
            raw_device_consumer: None,
            ..exact.evidence
        },
        ..exact.clone()
    };
    assert_eq!(
        classified(&unknown_raw_device, CheckId::UnmountedProvisionedCapacity),
        Disposition::NotAssessed(NotAssessedReason::MissingRawDeviceEvidence)
    );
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
    assert!(
        unknown_raw_assessment
            .missing_producers
            .iter()
            .any(
                |missing| missing.check == CheckId::UnmountedProvisionedCapacity
                    && missing.producer == Producer::GuestFilesystemTelemetry
            )
    );
    let different_disposition = EbsVolumeInput {
        evidence: VolumeEvidence {
            attached: Some(false),
            ..exact.evidence.clone()
        },
        ..exact.clone()
    };
    let mixed_findings = evaluate_webs04(&[exact.clone(), different_disposition])?;
    assert_eq!(mixed_findings.findings.len(), 1);
    assert!(matches!(
        mixed_findings.findings[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)
    ));
    let mixed_view = build_webs04_view(&mixed_findings)?;
    let mixed_safe = crate::report::redaction::share_view(
        &mixed_view,
        &crate::report::redaction::RedactionPolicy::new(&[], &[], &[]),
    )?;
    let mixed_csv = evaluate_webs04_report_csv(&mixed_findings, &mixed_view, &mixed_safe)?;
    assert_eq!(mixed_csv.lines().count(), 1);
    let one_short = input(
        "vol-unmounted-short",
        VolumeType::Other,
        VolumeState::InUse,
        None,
        None,
        Some(100),
        Some(false),
        Some(29),
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&one_short, CheckId::UnmountedProvisionedCapacity),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let mounted = input(
        "vol-mounted",
        VolumeType::Other,
        VolumeState::InUse,
        None,
        None,
        Some(100),
        Some(true),
        Some(30),
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&mounted, CheckId::UnmountedProvisionedCapacity),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let missing_guest = input(
        "vol-no-guest",
        VolumeType::Other,
        VolumeState::InUse,
        None,
        None,
        Some(100),
        None,
        Some(30),
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&missing_guest, CheckId::UnmountedProvisionedCapacity),
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    Ok(())
}

#[test]
fn incomplete_unknown_and_invalid_inputs_never_become_findings()
-> Result<(), Box<dyn std::error::Error>> {
    let incomplete = input(
        "vol-incomplete",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(4_000),
        Some((1_000, false)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&incomplete, CheckId::UnderusedIo2Iops),
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
    let missing = input(
        "vol-missing",
        VolumeType::Io2,
        VolumeState::InUse,
        None,
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&missing, CheckId::UnderusedIo2Iops),
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
    let missing_cloudwatch = input(
        "vol-missing-cloudwatch",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(4_000),
        None,
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&missing_cloudwatch, CheckId::UnderusedIo2Iops),
        Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence)
    );
    let missing_cloudwatch_assessment = evaluate_webs04(&[missing_cloudwatch])?;
    assert_eq!(
        missing_cloudwatch_assessment.findings[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence)
    );
    assert!(
        missing_cloudwatch_assessment
            .missing_producers
            .iter()
            .any(
                |item_missing| item_missing.check == CheckId::UnderusedIo2Iops
                    && item_missing.producer == Producer::CloudWatchVolumeOps
            )
    );
    let unknown = input(
        "vol-unknown",
        VolumeType::Io2,
        VolumeState::Unknown,
        Some(4_000),
        Some((1_000, true)),
        Some(100),
        Some(false),
        Some(30),
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&unknown, CheckId::UnderusedIo2Iops),
        Disposition::NotAssessed(NotAssessedReason::StateUnknown)
    );
    assert_eq!(
        classified(&unknown, CheckId::UnmountedProvisionedCapacity),
        Disposition::NotAssessed(NotAssessedReason::StateUnknown)
    );
    let negative = input(
        "vol-negative",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(-1),
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&negative, CheckId::UnderusedIo2Iops),
        Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    Ok(())
}

#[test]
fn evaluation_rejects_mixed_scope_and_resource_identity() -> Result<(), Box<dyn std::error::Error>>
{
    let first = input(
        "vol-first",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(4_000),
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let other_region = EbsVolumeInput {
        resource: ResourceKey {
            region: Region::parse("us-west-2")?,
            ..first.resource.clone()
        },
        evidence: VolumeEvidence {
            volume_id: "vol-other",
            ..first.evidence
        },
        ..first.clone()
    };
    assert!(matches!(
        evaluate_webs04(&[first.clone(), other_region]),
        Err(Webs04InputError::MixedScope)
    ));
    let mismatch = EbsVolumeInput {
        evidence: VolumeEvidence {
            volume_id: "vol-not-resource",
            ..first.evidence
        },
        ..first.clone()
    };
    assert!(matches!(
        evaluate_webs04(&[mismatch]),
        Err(Webs04InputError::ResourceMismatch)
    ));
    Ok(())
}

#[test]
fn report_consumer_emits_only_unpriced_evidence_bound_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let volume = input(
        "vol-report",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(4_000),
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let assessment = evaluate_webs04(&[volume])?;
    let view = build_webs04_view(&assessment)?;
    let safe = crate::report::redaction::share_view(
        &view,
        &crate::report::redaction::RedactionPolicy::new(&[], &[], &[]),
    )?;
    let csv = evaluate_webs04_report_csv(&assessment, &view, &safe)?;
    assert!(csv.starts_with(crate::report::csv::savings::SAVINGS_CSV_HEADER));
    assert!(csv.contains("123456789012,,USD,monthly,unknown\r\n"));
    assert!(
        view.sections()
            .iter()
            .all(|section| { section.status() == crate::evidence::view::SectionStatus::Partial })
    );
    let io2_section = view.section(CheckId::UnderusedIo2Iops.as_str()).unwrap();
    assert_eq!(io2_section.findings().len(), 1);
    assert_eq!(
        io2_section.findings()[0].amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    let unmounted_section = view
        .section(CheckId::UnmountedProvisionedCapacity.as_str())
        .unwrap();
    assert_eq!(unmounted_section.findings().len(), 1);
    assert_eq!(
        unmounted_section.findings()[0].amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(
        assessment.findings[0].economic_effect,
        crate::waste::wbackup01::EconomicEffect::NoEconomicClaim(
            crate::waste::wbackup01::NoEconomicClaimReason::HygieneOnly
        )
    );
    assert!(!csv.contains("0.000001"));
    Ok(())
}

#[test]
fn duplicate_inputs_emit_each_subject_check_once_and_conflicts_are_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    let first = input(
        "vol-duplicate",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(4_000),
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let identical = evaluate_webs04(&[first.clone(), first.clone()])?;
    assert_eq!(identical.findings.len(), 2);
    assert_eq!(identical.findings[0].check, CheckId::UnderusedIo2Iops);
    assert_eq!(
        identical.findings[1].check,
        CheckId::UnmountedProvisionedCapacity
    );
    assert_eq!(
        identical.findings[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        identical.findings[0].economic_effect,
        crate::waste::wbackup01::EconomicEffect::NoEconomicClaim(
            crate::waste::wbackup01::NoEconomicClaimReason::HygieneOnly
        )
    );
    let conflicting = EbsVolumeInput {
        evidence: VolumeEvidence {
            provisioned_iops: Some(8_000),
            ..first.evidence
        },
        ..first.clone()
    };
    let next_period = EbsVolumeInput {
        period: 2,
        observed_at_ms: 2_000,
        ..first.clone()
    };
    let separate_periods = evaluate_webs04(&[first.clone(), next_period])?;
    let period_findings: Vec<_> = separate_periods
        .findings
        .iter()
        .filter(|finding| finding.check == CheckId::UnderusedIo2Iops)
        .collect();
    assert_eq!(period_findings.len(), 2);
    assert_eq!(period_findings[0].fact.period(), 1);
    assert_eq!(period_findings[1].fact.period(), 2);
    assert_eq!(separate_periods.finding_log.len(), 4);

    let same_period_later_timestamp = EbsVolumeInput {
        observed_at_ms: 2_000,
        ..first.clone()
    };
    let timestamp_conflict = evaluate_webs04(&[first.clone(), same_period_later_timestamp])?;
    assert!(
        timestamp_conflict
            .findings
            .iter()
            .all(|finding| finding.disposition
                == Disposition::NotAssessed(NotAssessedReason::ConflictingObservations))
    );
    let conflict = evaluate_webs04(&[first, conflicting])?;
    assert_eq!(conflict.findings.len(), 2);
    assert!(conflict.findings.iter().all(|finding| finding.disposition
        == Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)));
    Ok(())
}
