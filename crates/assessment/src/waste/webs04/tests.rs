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
            provisioned_gib,
            provisioned_iops,
            observed_iops_p95: p95.map(|(p95, window_complete_30d)| UtilizationObservation {
                p95,
                window_complete_30d,
            }),
            guest_filesystem_mounted: mounted,
            guest_unmounted_days: unmounted_days,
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
        Some((1_000, true)),
        None,
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    assert_eq!(
        classified(&below_provisioned, CheckId::UnderusedIo2Iops),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    let above_p95 = input(
        "vol-io2-above",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(4_000),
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
    let protected = input(
        "vol-io2-protected",
        VolumeType::Io2,
        VolumeState::InUse,
        Some(8_000),
        Some((800, true)),
        None,
        None,
        None,
        ProtectionState::Retained,
    )?;
    assert_eq!(
        classified(&protected, CheckId::UnderusedIo2Iops),
        Disposition::Finding {
            removable_quantity: 7_200,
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
    assert_eq!(
        classified(&exact, CheckId::UnmountedProvisionedCapacity),
        Disposition::Finding {
            removable_quantity: 100,
            guidance: Guidance::Available,
        }
    );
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
    assert_eq!(
        evaluate_webs04(&[first.clone(), other_region]),
        Err(Webs04InputError::MixedScope)
    );
    let mismatch = EbsVolumeInput {
        evidence: VolumeEvidence {
            volume_id: "vol-not-resource",
            ..first.evidence
        },
        ..first.clone()
    };
    assert_eq!(
        evaluate_webs04(&[mismatch]),
        Err(Webs04InputError::ResourceMismatch)
    );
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
    assert_eq!(identical.len(), 2);
    assert_eq!(identical[0].check, CheckId::UnderusedIo2Iops);
    assert_eq!(identical[1].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(
        identical[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        identical[0].economic_effect,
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
    let conflict = evaluate_webs04(&[first, conflicting])?;
    assert_eq!(conflict.len(), 2);
    assert!(conflict.iter().all(|finding| finding.disposition
        == Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)));
    Ok(())
}
