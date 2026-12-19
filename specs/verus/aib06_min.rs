#[path = "../../crates/assessment/src/finance/orphan_cost/decision.rs"]
mod decision;
use vstd::prelude::*;
verus! {
    /// Smoke witness: complete scope-matching snapshot, historical id absent from
    /// members => Deleted. Mirrors the primary aib06 obligation.
    fn deleted_smoke()
        ensures decision::classify(
            decision::OrphanRow {
                resource_id: "i-123",
                scope: decision::EvidenceScope { account: "210987654321", region: "us-east-1", service: "AmazonEC2" },
                amount_scaled: 300,
            },
            &["i-123"],
            decision::SnapshotEvidence {
                completion: decision::SnapshotCompletion::Complete,
                outcome: decision::SnapshotOutcome::Complete,
                scope: decision::EvidenceScope { account: "210987654321", region: "us-east-1", service: "AmazonEC2" },
                members: &["i-789"],
            },
        ) == decision::Classification::Deleted
    {}
    fn main() {}
}
