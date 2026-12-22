use super::*;

macro_rules! fallible_assert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let (left, right) = (&$left, &$right);
        if left != right {
            return Err(::std::io::Error::other(format!(
                "assertion failed: left = {left:?}, right = {right:?}"
            ))
            .into());
        }
    }};
}

macro_rules! fallible_assert {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(::std::io::Error::other(concat!(
                "assertion failed: ",
                stringify!($condition)
            ))
            .into());
        }
    }};
}

#[test]
fn mismatched_policy_source_cannot_publish_and_recovers_same_subject() -> Result<(), Box<dyn Error>>
{
    let mut rds = old_manual_p_evidence();
    fallible_assert!(matches!(
        evaluate_wbackup01(&rds).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));

    rds.evidence_source = "ec2:DescribeSnapshots";
    let rejected_rds = evaluate_wbackup01(&rds);
    fallible_assert_eq!(rejected_rds.id, CheckId::OldManualDbSnapshot);
    fallible_assert_eq!(
        rejected_rds.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: "rds:DescribeDBSnapshots",
            observed_source: "ec2:DescribeSnapshots",
        })
    );
    fallible_assert_eq!(rejected_rds.evidence.age_days, None);
    fallible_assert_eq!(rejected_rds.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(rejected_rds.remediation, None);

    rds.evidence_source = "rds:DescribeDBSnapshots";
    let recovered_rds = evaluate_wbackup01(&rds);
    fallible_assert!(matches!(
        recovered_rds.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));
    fallible_assert_eq!(
        recovered_rds.remediation,
        Some(Remediation::OwnerReviewExpiryAndRetention)
    );

    let mut ebs = ebs_p_evidence();
    fallible_assert!(matches!(
        evaluate_wbackup01(&ebs).disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));

    ebs.evidence_source = "ec2:DescribeSnapshots";
    let rejected_snapshot_only = evaluate_wbackup01(&ebs);
    fallible_assert_eq!(rejected_snapshot_only.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(
        rejected_snapshot_only.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: EBS_SCOPE_SOURCE,
            observed_source: "ec2:DescribeSnapshots",
        })
    );
    fallible_assert_eq!(rejected_snapshot_only.evidence.age_days, None);
    fallible_assert_eq!(rejected_snapshot_only.evidence.size_bytes, None);
    fallible_assert_eq!(
        rejected_snapshot_only.economic_effect,
        no_verified_opportunity()
    );
    fallible_assert_eq!(rejected_snapshot_only.remediation, None);

    ebs.evidence_source = "ec2:DescribeVolumes";
    let rejected_ebs_operation = evaluate_wbackup01(&ebs);
    fallible_assert_eq!(
        rejected_ebs_operation.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: EBS_SCOPE_SOURCE,
            observed_source: "ec2:DescribeVolumes",
        })
    );
    fallible_assert_eq!(rejected_ebs_operation.evidence.age_days, None);
    fallible_assert_eq!(rejected_ebs_operation.evidence.size_bytes, None);
    fallible_assert_eq!(
        rejected_ebs_operation.economic_effect,
        no_verified_opportunity()
    );
    fallible_assert_eq!(rejected_ebs_operation.remediation, None);

    ebs.evidence_source = "rds:DescribeDBSnapshots";
    let rejected_ebs = evaluate_wbackup01(&ebs);
    fallible_assert_eq!(rejected_ebs.id, CheckId::UnreferencedEbsSnapshot);
    fallible_assert_eq!(
        rejected_ebs.disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
            expected_policy_source: EBS_SCOPE_SOURCE,
            observed_source: "rds:DescribeDBSnapshots",
        })
    );
    fallible_assert_eq!(rejected_ebs.evidence.age_days, None);
    fallible_assert_eq!(rejected_ebs.evidence.size_bytes, None);
    fallible_assert_eq!(rejected_ebs.economic_effect, no_verified_opportunity());
    fallible_assert_eq!(rejected_ebs.remediation, None);

    ebs.evidence_source = EBS_SCOPE_SOURCE;
    let recovered_ebs = evaluate_wbackup01(&ebs);
    fallible_assert!(matches!(
        recovered_ebs.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    ));
    fallible_assert_eq!(
        recovered_ebs.remediation,
        Some(Remediation::OwnerReviewReferenceClosure)
    );
    Ok(())
}
