#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/finance/orphan_cost/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {

    pub open spec fn scope() -> decision::EvidenceScope<'static> {
        decision::EvidenceScope { account: "210987654321", region: "us-east-1", service: "AmazonEC2" }
    }

    pub open spec fn complete_evidence() -> decision::SnapshotEvidence<'static> {
        decision::SnapshotEvidence {
            completion: decision::SnapshotCompletion::Complete,
            outcome: decision::SnapshotOutcome::Complete,
            scope: scope(),
            members: &["i-789"],
        }
    }

    pub open spec fn failed_evidence() -> decision::SnapshotEvidence<'static> {
        decision::SnapshotEvidence {
            completion: decision::SnapshotCompletion::Complete,
            outcome: decision::SnapshotOutcome::Failed,
            scope: scope(),
            members: &[],
        }
    }

    pub open spec fn unobserved_evidence() -> decision::SnapshotEvidence<'static> {
        decision::SnapshotEvidence {
            completion: decision::SnapshotCompletion::Complete,
            outcome: decision::SnapshotOutcome::Unobserved,
            scope: scope(),
            members: &[],
        }
    }

    pub open spec fn row(resource_id: &'static str, amount: u64) -> decision::OrphanRow<'static> {
        decision::OrphanRow { resource_id, scope: scope(), amount_scaled: amount }
    }

    /// Complete snapshot + historical id absent from members => Deleted.
    fn complete_snapshot_classifies_historical_absent_as_deleted()
        ensures decision::classify(row("i-123", 300), &["i-123"], complete_evidence())
            == decision::Classification::Deleted
    {}

    /// Failed snapshot => Unknown, never Deleted.
    fn failed_snapshot_is_unknown_not_deleted()
        ensures decision::classify(row("i-123", 300), &["i-123"], failed_evidence())
            == decision::Classification::Unknown
    {}

    /// Unobserved snapshot => Unknown, never Deleted.
    fn unobserved_snapshot_is_unknown()
        ensures decision::classify(row("i-123", 300), &["i-123"], unobserved_evidence())
            == decision::Classification::Unknown
    {}

    /// Complete snapshot, member present => Present (not Deleted).
    fn member_present_is_present()
        ensures decision::classify(row("i-789", 100), &["i-123"], complete_evidence())
            == decision::Classification::Present
    {}

    /// Complete snapshot, neither member nor historical => NeverSeen.
    fn absent_from_both_is_never_seen()
        ensures decision::classify(row("i-999", 50), &["i-123"], complete_evidence())
            == decision::Classification::NeverSeen
    {}

    /// Scope mismatch => Unknown regardless of membership.
    fn scope_mismatch_is_unknown()
        ensures decision::classify(
            decision::OrphanRow {
                resource_id: "i-123",
                scope: decision::EvidenceScope { account: "999", region: "us-east-1", service: "AmazonEC2" },
                amount_scaled: 300,
            },
            &["i-123"],
            complete_evidence(),
        ) == decision::Classification::Unknown
    {}

    fn main() {}
}
