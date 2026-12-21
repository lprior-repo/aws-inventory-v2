use super::*;

#[test]
fn mismatched_policy_source_cannot_publish_and_recovers_same_subject() {
    let mut rds = old_manual_p_evidence();
    assert!(matches!(
        evaluate_wbackup01(&rds).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));

    rds.evidence_source = "ec2:DescribeSnapshots";
    let rejected_rds = evaluate_wbackup01(&rds);
    assert_eq!(rejected_rds.id, CheckId::OldManualDbSnapshot);
    assert_eq!(
        rejected_rds.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: "rds:DescribeDBSnapshots",
            observed_source: "ec2:DescribeSnapshots",
        })
    );
    assert_eq!(rejected_rds.evidence.age_days, None);
    assert_eq!(rejected_rds.economic_effect, no_verified_opportunity());
    assert_eq!(rejected_rds.remediation, None);

    rds.evidence_source = "rds:DescribeDBSnapshots";
    let recovered_rds = evaluate_wbackup01(&rds);
    assert!(matches!(
        recovered_rds.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));
    assert_eq!(
        recovered_rds.remediation,
        Some(Remediation::OwnerReviewExpiryAndRetention)
    );

    let mut ebs = ebs_p_evidence();
    assert!(matches!(
        evaluate_wbackup01(&ebs).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));

    ebs.evidence_source = "ec2:DescribeSnapshots";
    let rejected_snapshot_only = evaluate_wbackup01(&ebs);
    assert_eq!(rejected_snapshot_only.id, CheckId::UnreferencedEbsSnapshot);
    assert_eq!(
        rejected_snapshot_only.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: EBS_SCOPE_SOURCE,
            observed_source: "ec2:DescribeSnapshots",
        })
    );
    assert_eq!(rejected_snapshot_only.evidence.age_days, None);
    assert_eq!(rejected_snapshot_only.evidence.size_bytes, None);
    assert_eq!(
        rejected_snapshot_only.economic_effect,
        no_verified_opportunity()
    );
    assert_eq!(rejected_snapshot_only.remediation, None);

    ebs.evidence_source = "ec2:DescribeVolumes";
    let rejected_ebs_operation = evaluate_wbackup01(&ebs);
    assert_eq!(
        rejected_ebs_operation.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: EBS_SCOPE_SOURCE,
            observed_source: "ec2:DescribeVolumes",
        })
    );
    assert_eq!(rejected_ebs_operation.evidence.age_days, None);
    assert_eq!(rejected_ebs_operation.evidence.size_bytes, None);
    assert_eq!(
        rejected_ebs_operation.economic_effect,
        no_verified_opportunity()
    );
    assert_eq!(rejected_ebs_operation.remediation, None);

    ebs.evidence_source = "rds:DescribeDBSnapshots";
    let rejected_ebs = evaluate_wbackup01(&ebs);
    assert_eq!(rejected_ebs.id, CheckId::UnreferencedEbsSnapshot);
    assert_eq!(
        rejected_ebs.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: EBS_SCOPE_SOURCE,
            observed_source: "rds:DescribeDBSnapshots",
        })
    );
    assert_eq!(rejected_ebs.evidence.age_days, None);
    assert_eq!(rejected_ebs.evidence.size_bytes, None);
    assert_eq!(rejected_ebs.economic_effect, no_verified_opportunity());
    assert_eq!(rejected_ebs.remediation, None);

    ebs.evidence_source = EBS_SCOPE_SOURCE;
    let recovered_ebs = evaluate_wbackup01(&ebs);
    assert!(matches!(
        recovered_ebs.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));
    assert_eq!(
        recovered_ebs.remediation,
        Some(Remediation::OwnerReviewReferenceClosure)
    );
}
