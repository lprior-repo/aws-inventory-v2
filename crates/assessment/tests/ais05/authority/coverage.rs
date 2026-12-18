use super::*;
use crate::support::{KIND, complete_authority};

const WRONG_ACCOUNT_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789013\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0";
const SAME_ACCOUNT_SCOPE_KEY: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x09us-west-2\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0";

#[test]
fn wrong_account_scope_rejects_matching_records_then_valid_authority_recovers() -> TestResult {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let subnet = observation_for_endpoint(
        Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-other")?,
        &reference_with_value("not-i-field-value")?,
    )?;
    let entries = [&source, &target, &subnet].map(|obs| endpoint_evidence(obs, &[]));
    let edges = resolved_claim_bytes()?;
    let mut wrong_account = census::complete(u32::try_from(entries.len())?, 7);
    let [scope] = wrong_account.scopes.as_mut_slice() else {
        return Err("expected one native authority scope".into());
    };
    scope.key = WRONG_ACCOUNT_SCOPE_KEY;
    assert_mixed_authority_rejected(&entries, &edges, &wrong_account)?;

    let authority = complete_authority(entries.len())?;
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let (directory, file) =
        committed_snapshot_with_authority(&entries, &grants, 1, &edges, Some(&authority))?;
    let pins = SnapshotPins::new(&directory)?;
    assert_traceable_edge(&pins.reload(&directory, &file, &entries)?)
}

#[test]
fn prior_pin_rejects_same_account_scope_reassignment_and_original_recovers() -> TestResult {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let subnet = observation_for_endpoint(
        Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-other")?,
        &reference_with_value("not-i-field-value")?,
    )?;
    let entries = [&source, &target, &subnet].map(|obs| endpoint_evidence(obs, &[]));
    let edges = resolved_claim_bytes()?;
    let grants = [wildcard_grant(
        endpoint("i-source")?,
        "attached-to",
        EdgeSource::ReviewedRule,
        &reference()?,
    )?];
    let authority = complete_authority(entries.len())?;
    let (directory, file) =
        committed_snapshot_with_authority(&entries, &grants, 1, &edges, Some(&authority))?;
    let prior_pins = SnapshotPins::new(&directory)?;

    let mut reassigned = authority.clone();
    let mut second_scope = reassigned
        .scopes
        .first()
        .cloned()
        .ok_or(CodecError::Resolution)?;
    second_scope.key = SAME_ACCOUNT_SCOPE_KEY;
    reassigned.scopes.push(second_scope);
    let target_row = reassigned
        .retirement_members
        .iter_mut()
        .find(|row| row.resource == 1)
        .ok_or("missing target census row")?;
    target_row.scope = 1;
    assert!(target_row.parent_identity.is_none());

    let (reassigned_directory, reassigned_file) =
        committed_snapshot_with_authority(&entries, &grants, 1, &edges, Some(&reassigned))?;
    for kind in [SectionKind::Records, SectionKind::Edges] {
        assert_eq!(
            reassigned_directory.verify(kind, &reassigned_file)?,
            directory.verify(kind, &file)?,
        );
    }
    assert_ne!(
        reassigned_directory.verify(SectionKind::Authority, &reassigned_file)?,
        directory.verify(SectionKind::Authority, &file)?,
    );
    assert_eq!(
        prior_pins.reload(&reassigned_directory, &reassigned_file, &entries),
        Err(CodecError::Resolution)
    );
    assert_traceable_edge(&prior_pins.reload(&directory, &file, &entries)?)
}

#[test]
fn complete_census_requires_current_or_retired_scope_membership() -> TestResult {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let subnet = observation_for_endpoint(
        Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-other")?,
        &reference_with_value("not-i-field-value")?,
    )?;
    let entries = [&source, &target, &subnet].map(|obs| endpoint_evidence(obs, &[]));
    let edges = resolved_claim_bytes()?;
    for (observed_sweep, completed_sweeps, missing_complete, accepted) in [
        ("miss2", vec![], 0, true),
        ("miss1", vec![], 0, false),
        ("miss1", vec!["miss2"], 1, false),
        ("seen", vec!["miss1", "miss2"], 2, true),
    ] {
        let mut authority = mixed_generation_authority(entries.len())?;
        authority.parent_links.push(s06::ParentLink {
            parent_scope: 0,
            child_scope: 1,
        });
        let parent = authority.scopes.first_mut().ok_or(CodecError::Resolution)?;
        parent.members.push(s06::ScopeMember {
            child_scope: 1,
            member_id: "child-member",
            activated_sweep: "seen",
            evidence: s06::SweepEvidence {
                observed_sweep,
                completed_sweeps,
                missing_complete,
            },
        });
        if accepted {
            assert_mixed_authority_accepts(&entries, &edges, &authority)?;
        } else {
            assert_mixed_authority_rejected(&entries, &edges, &authority)?;
        }
    }
    Ok(())
}

#[test]
fn parent_identity_must_match_every_endpoint_field() -> TestResult {
    let source = observation("i-source", "source-value")?;
    let target = observation("i-target", "i-field-value")?;
    let subnet = observation_for_endpoint(
        Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "subnet-other")?,
        &reference_with_value("not-i-field-value")?,
    )?;
    let entries = [&source, &target, &subnet].map(|obs| endpoint_evidence(obs, &[]));
    let edges = resolved_claim_bytes()?;
    let mut authority = census::complete(u32::try_from(entries.len())?, 7);
    let matching = s06::ParentResourceIdentity {
        account: ACCOUNT,
        region: REGION,
        kind: KIND,
        id: "i-source",
    };
    let mismatches = [
        s06::ParentResourceIdentity {
            account: ACCOUNT,
            region: "us-west-2",
            kind: KIND,
            id: "i-source",
        },
        s06::ParentResourceIdentity {
            account: ACCOUNT,
            region: REGION,
            kind: OTHER_KIND,
            id: "i-source",
        },
        s06::ParentResourceIdentity {
            account: ACCOUNT,
            region: REGION,
            kind: KIND,
            id: "i-other",
        },
    ];

    for identity in mismatches {
        authority
            .retirement_members
            .first_mut()
            .ok_or("missing resource scope")?
            .parent_identity = Some(identity);
        assert_mixed_authority_rejected(&entries, &edges, &authority)?;
    }
    authority
        .retirement_members
        .first_mut()
        .ok_or("missing resource scope")?
        .parent_identity = Some(s06::ParentResourceIdentity {
        account: "123456789013",
        ..matching
    });
    assert!(authority.encode().is_err());
    authority
        .retirement_members
        .first_mut()
        .ok_or("missing resource scope")?
        .parent_identity = Some(matching);
    assert_mixed_authority_accepts(&entries, &edges, &authority)
}
