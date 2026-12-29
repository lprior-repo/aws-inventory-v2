#![allow(
    dead_code,
    reason = "Integration targets import different subsets of this fixture"
)]

use inventory_assessment::snapshot::s06;

pub(crate) fn complete(resource_count: u32, generation: u64) -> s06::AuthoritySnapshot<'static> {
    let sweeps = [("seen", 1), ("miss1", 2), ("miss2", 3)]
        .into_iter()
        .map(|(sweep_id, sequence)| s06::SweepOutcome {
            sweep_id,
            sequence,
            outcome: s06::RecordOutcome::Complete,
            authority_complete: true,
            selected_prefixes: vec!["arn:aws:"],
            generation,
            authority_generation: generation,
        })
        .collect();
    let retirement_members = (0..resource_count)
        .map(|resource| s06::ResourceScope {
            scope: 0,
            resource,
            last_seen: 1,
            evidence: s06::SweepEvidence {
                observed_sweep: "miss2",
                completed_sweeps: Vec::new(),
                missing_complete: 0,
            },
            edge_retirement: None,
            parent_identity: None,
        })
        .collect();
    s06::AuthoritySnapshot {
        resource_count,
        scopes: vec![s06::AuthorityScope {
            key: b"\0\0\0\x0c123456789012\0\0\0\x09us-east-1\0\0\0\x03ec2\0\0\0\x11DescribeInstances\0",
            sweeps,
            members: Vec::new(),
            retired_members: Vec::new(),
        }],
        parent_links: Vec::new(),
        retirement_members,
    }
}
