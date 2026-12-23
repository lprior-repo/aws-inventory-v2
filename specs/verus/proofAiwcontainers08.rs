#[path = "../../crates/assessment/src/waste/wcontainers08/flux_core.rs"]
#[allow(dead_code)]
mod flux_core;
#[path = "../../crates/assessment/src/waste/wcontainers08/decision.rs"]
mod production_decision;
use production_decision::{PreviewFindingInputs, preview_stack_finding};
use vstd::prelude::*;

verus! {
    pub proof fn production_boundary_accepts_exact_day_and_rejects_near_miss()
        ensures
            production_decision::preview_stack_finding_spec(PreviewFindingInputs {
                deployed: true,
                preview: true,
                complete: true,
                ownership: true,
                owner_present: true,
                references: true,
                expires_at_ms: 1_000,
                now_ms: 86_401_000,
                retain: false,
                legal_hold: false,
            })
            && !production_decision::preview_stack_finding_spec(PreviewFindingInputs {
                deployed: true,
                preview: true,
                complete: true,
                ownership: true,
                owner_present: true,
                references: true,
                expires_at_ms: 1_000,
                now_ms: 86_400_999,
                retain: false,
                legal_hold: false,
            })
            && !production_decision::preview_stack_finding_spec(PreviewFindingInputs {
                deployed: true,
                preview: false,
                complete: true,
                ownership: true,
                owner_present: true,
                references: true,
                expires_at_ms: 1_000,
                now_ms: 86_401_000,
                retain: false,
                legal_hold: false,
            })
            && !production_decision::preview_stack_finding_spec(PreviewFindingInputs {
                deployed: true,
                preview: true,
                complete: true,
                ownership: true,
                owner_present: true,
                references: true,
                expires_at_ms: 1_000,
                now_ms: 86_401_000,
                retain: true,
                legal_hold: false,
            }),
    {
        let exact_day = PreviewFindingInputs {
            deployed: true,
            preview: true,
            complete: true,
            ownership: true,
            owner_present: true,
            references: true,
            expires_at_ms: 1_000,
            now_ms: 86_401_000,
            retain: false,
            legal_hold: false,
        };
        let near_miss = PreviewFindingInputs {
            now_ms: 86_400_999,
            ..exact_day
        };
        let not_preview = PreviewFindingInputs {
            preview: false,
            ..exact_day
        };
        let retained = PreviewFindingInputs {
            retain: true,
            ..exact_day
        };

        assert(preview_stack_finding(exact_day));
        assert(!preview_stack_finding(near_miss));
        assert(!preview_stack_finding(not_preview));
        assert(!preview_stack_finding(retained));
    }
}
