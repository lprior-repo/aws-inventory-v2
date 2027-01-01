use super::*;

const CN_NORTH_SCOPE: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x0acn-north-1\0\0\0\x02s3\0\0\0\x0bListBuckets\0";
const CN_NORTHWEST_SCOPE: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x0ecn-northwest-1\0\0\0\x02s3\0\0\0\x0bListBuckets\0";
const US_EAST_SCOPE: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x09us-east-1\0\0\0\x02s3\0\0\0\x0bListBuckets\0";
const US_WEST_SCOPE: &[u8] =
    b"\0\0\0\x0c123456789012\0\0\0\x09us-west-2\0\0\0\x02s3\0\0\0\x0bListBuckets\0";

pub(super) fn authority_snapshot(
    observed_at: i64,
) -> Result<AuthoritySnapshot<'static>, Box<dyn Error>> {
    authority_snapshot_for_scopes(
        observed_at,
        b"cn-north-1/ListBuckets",
        b"cn-northwest-1/ListBuckets",
        "arn:aws-cn:s3:::bucket/",
        "arn:aws-cn:s3:::bucket/child/",
    )
}

pub(super) fn authority_snapshot_for_scopes<'a>(
    observed_at: i64,
    first_scope_key: &'a [u8],
    second_scope_key: &'a [u8],
    first_prefix: &'a str,
    second_prefix: &'a str,
) -> Result<AuthoritySnapshot<'a>, Box<dyn Error>> {
    let (first_region, second_region) = native_scope_regions(first_scope_key, second_scope_key)?;
    let first_key = native_scope_key(first_region)?;
    let second_key = native_scope_key(second_region)?;
    let generation = u64::try_from(observed_at)?;
    let child_generation = generation
        .checked_add(1)
        .ok_or_else(|| io::Error::other("fixture generation overflow"))?;
    let seen = SweepEvidence {
        observed_sweep: "sweep-0001",
        completed_sweeps: Vec::new(),
        missing_complete: 0,
    };
    let missed = SweepEvidence {
        observed_sweep: "sweep-0000",
        completed_sweeps: vec!["sweep-0001"],
        missing_complete: 1,
    };
    let snapshot = AuthoritySnapshot {
        resource_count: 3,
        scopes: vec![
            authority_scope(
                first_key,
                authority_sweeps(
                    first_prefix,
                    generation,
                    generation,
                    RecordOutcome::Complete,
                ),
                vec![
                    ScopeMember {
                        child_scope: 1,
                        member_id: "bucket-1",
                        activated_sweep: "sweep-0000",
                        evidence: seen,
                    },
                    ScopeMember {
                        child_scope: 1,
                        member_id: "bucket-2",
                        activated_sweep: "sweep-0000",
                        evidence: missed,
                    },
                ],
            ),
            authority_scope(
                second_key,
                authority_sweeps(
                    second_prefix,
                    child_generation,
                    generation,
                    RecordOutcome::Partial,
                ),
                Vec::new(),
            ),
        ],
        parent_links: vec![ParentLink {
            parent_scope: 0,
            child_scope: 1,
        }],
        retirement_members: vec![
            ResourceScope {
                scope: 0,
                resource: 1,
                last_seen: 100,
                evidence: SweepEvidence {
                    observed_sweep: "sweep-0000",
                    completed_sweeps: vec!["sweep-0001"],
                    missing_complete: 1,
                },
                edge_retirement: None,
                parent_identity: None,
            },
            ResourceScope {
                scope: 1,
                resource: 2,
                last_seen: observed_at,
                evidence: SweepEvidence {
                    observed_sweep: "sweep-0001",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
                edge_retirement: None,
                parent_identity: None,
            },
        ],
    };
    snapshot.validate()?;
    Ok(snapshot)
}

fn authority_scope<'a>(
    key: &'static [u8],
    sweeps: Vec<inventory_assessment::snapshot::s06::SweepOutcome<'a>>,
    members: Vec<ScopeMember<'a>>,
) -> AuthorityScope<'a> {
    AuthorityScope {
        key,
        sweeps,
        members,
        retired_members: Vec::new(),
    }
}

fn authority_sweeps<'a>(
    prefix: &'a str,
    generation: u64,
    authority_generation: u64,
    outcome: RecordOutcome,
) -> Vec<inventory_assessment::snapshot::s06::SweepOutcome<'a>> {
    ["sweep-0000", "sweep-0001"]
        .into_iter()
        .zip([1, 2])
        .map(|(sweep_id, sequence)| {
            authority_sweep(
                sweep_id,
                sequence,
                outcome,
                prefix,
                generation,
                authority_generation,
            )
        })
        .collect()
}

fn authority_sweep<'a>(
    sweep_id: &'static str,
    sequence: u64,
    outcome: RecordOutcome,
    prefix: &'a str,
    generation: u64,
    authority_generation: u64,
) -> inventory_assessment::snapshot::s06::SweepOutcome<'a> {
    inventory_assessment::snapshot::s06::SweepOutcome {
        sweep_id,
        sequence,
        outcome,
        authority_complete: outcome == RecordOutcome::Complete,
        selected_prefixes: vec![prefix],
        generation,
        authority_generation,
    }
}

fn native_scope_regions(
    first: &[u8],
    second: &[u8],
) -> Result<(&'static str, &'static str), Box<dyn Error>> {
    if first == b"cn-north-1/ListBuckets" && second == b"cn-northwest-1/ListBuckets" {
        Ok(("cn-north-1", "cn-northwest-1"))
    } else if first == b"us-east-1/ListBuckets" && second == b"us-west-2/ListBuckets" {
        Ok(("us-east-1", "us-west-2"))
    } else {
        Err(io::Error::other("unknown authority scope fixture").into())
    }
}

fn native_scope_key(region: &str) -> Result<&'static [u8], Box<dyn Error>> {
    match region {
        "cn-north-1" => Ok(CN_NORTH_SCOPE),
        "cn-northwest-1" => Ok(CN_NORTHWEST_SCOPE),
        "us-east-1" => Ok(US_EAST_SCOPE),
        "us-west-2" => Ok(US_WEST_SCOPE),
        _ => Err(io::Error::other("unknown authority scope fixture").into()),
    }
}
fn native_scope_regions_from_keys(
    first: &[u8],
    second: &[u8],
) -> Result<(&'static str, &'static str), Box<dyn Error>> {
    let regions = [
        (CN_NORTH_SCOPE, "cn-north-1"),
        (CN_NORTHWEST_SCOPE, "cn-northwest-1"),
        (US_EAST_SCOPE, "us-east-1"),
        (US_WEST_SCOPE, "us-west-2"),
    ];
    let inner_first = regions
        .iter()
        .find(|(key, _)| *key == first)
        .map(|(_, region)| *region)
        .ok_or_else(|| io::Error::other("unknown native authority scope"))?;
    let inner_second = regions
        .iter()
        .find(|(key, _)| *key == second)
        .map(|(_, region)| *region)
        .ok_or_else(|| io::Error::other("unknown native authority scope"))?;
    Ok((inner_first, inner_second))
}

fn authority_expectations(
    first_region: &str,
    second_region: &str,
) -> Result<(&'static [u8], &'static [u8], &'static str, &'static str), Box<dyn Error>> {
    match (first_region, second_region) {
        ("cn-north-1", "cn-northwest-1") => Ok((
            CN_NORTH_SCOPE,
            CN_NORTHWEST_SCOPE,
            "arn:aws-cn:s3:::bucket/",
            "arn:aws-cn:s3:::bucket/child/",
        )),
        ("us-east-1", "us-west-2") => Ok((
            US_EAST_SCOPE,
            US_WEST_SCOPE,
            "arn:aws:s3:::bucket/",
            "arn:aws:s3:::bucket/child/",
        )),
        _ => Err(io::Error::other("unknown authority scope expectations").into()),
    }
}

pub(super) fn verify_authority(bytes: &[u8], observed_at: i64) -> TestResult {
    let authority = AuthoritySnapshot::decode(bytes)?;
    let generation = u64::try_from(observed_at)?;
    let child_generation = generation
        .checked_add(1)
        .ok_or_else(|| io::Error::other("fixture generation overflow"))?;
    assert_eq!(authority.resource_count, 3);
    let [origin, child] = authority.scopes.as_slice() else {
        return Err("expected both authority scopes".into());
    };
    let (first_region, second_region) = native_scope_regions_from_keys(origin.key, child.key)?;
    let (first_key, second_key, first_prefix, second_prefix) =
        authority_expectations(first_region, second_region)?;
    assert_eq!(origin.key, first_key);
    assert_eq!(child.key, second_key);
    let [origin_first, origin_latest] = origin.sweeps.as_slice() else {
        return Err("expected both origin sweeps".into());
    };
    assert_eq!(origin_first.sweep_id, "sweep-0000");
    assert_eq!(origin_latest.sweep_id, "sweep-0001");
    assert_eq!(origin_first.outcome, RecordOutcome::Complete);
    assert_eq!(origin_latest.outcome, RecordOutcome::Complete);
    assert!(origin_first.authority_complete);
    assert!(origin_latest.authority_complete);
    assert_eq!(origin_first.selected_prefixes, [first_prefix]);
    assert_eq!(origin_latest.selected_prefixes, [first_prefix]);
    assert_eq!(
        (origin_first.generation, origin_first.authority_generation),
        (generation, generation)
    );
    assert_eq!(
        (origin_latest.generation, origin_latest.authority_generation),
        (generation, generation)
    );
    let [child_first, child_latest] = child.sweeps.as_slice() else {
        return Err("expected both child sweeps".into());
    };
    assert_eq!(child_first.sweep_id, "sweep-0000");
    assert_eq!(child_latest.sweep_id, "sweep-0001");
    assert_eq!(child_first.outcome, RecordOutcome::Partial);
    assert_eq!(child_latest.outcome, RecordOutcome::Partial);
    assert!(!child_first.authority_complete);
    assert!(!child_latest.authority_complete);
    assert_eq!(child_first.selected_prefixes, [second_prefix]);
    assert_eq!(child_latest.selected_prefixes, [second_prefix]);
    assert_eq!(
        (child_first.generation, child_first.authority_generation),
        (child_generation, generation)
    );
    assert_eq!(
        (child_latest.generation, child_latest.authority_generation),
        (child_generation, generation)
    );
    assert!(child.members.is_empty());
    let [seen, missed] = origin.members.as_slice() else {
        return Err("expected both child memberships".into());
    };
    assert_eq!((seen.child_scope, seen.member_id), (1, "bucket-1"));
    assert_eq!(seen.activated_sweep, "sweep-0000");
    assert_eq!(seen.evidence.observed_sweep, "sweep-0001");
    assert!(seen.evidence.completed_sweeps.is_empty());
    assert_eq!(seen.evidence.missing_complete, 0);
    assert_eq!((missed.child_scope, missed.member_id), (1, "bucket-2"));
    assert_eq!(missed.activated_sweep, "sweep-0000");
    assert_eq!(missed.evidence.observed_sweep, "sweep-0000");
    assert_eq!(missed.evidence.completed_sweeps, ["sweep-0001"]);
    assert_eq!(missed.evidence.missing_complete, 1);
    assert_eq!(
        authority.parent_links,
        [ParentLink {
            parent_scope: 0,
            child_scope: 1
        }]
    );
    let [prior, partial] = authority.retirement_members.as_slice() else {
        return Err("expected both retirement records".into());
    };
    assert_eq!((prior.scope, prior.resource, prior.last_seen), (0, 1, 100));
    assert_eq!(prior.evidence.observed_sweep, "sweep-0000");
    assert_eq!(prior.evidence.completed_sweeps, ["sweep-0001"]);
    assert_eq!(prior.evidence.missing_complete, 1);
    assert_eq!(
        (partial.scope, partial.resource, partial.last_seen),
        (1, 2, observed_at)
    );
    assert_eq!(partial.evidence.observed_sweep, "sweep-0001");
    assert!(partial.evidence.completed_sweeps.is_empty());
    assert_eq!(partial.evidence.missing_complete, 0);
    Ok(())
}
