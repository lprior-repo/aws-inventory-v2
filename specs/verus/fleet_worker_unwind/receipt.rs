use vstd::prelude::*;

verus! {
    // Adapter for the fixed schedule, not an implementation of Tokio.
    // A complete later panic was observed; no external watch or timeout can
    // broadcast fleet cancellation before the earlier worker samples it.
    fn projected_receipt(guard_broadcasts: bool) -> (r: (bool, bool, bool))
        ensures
            guard_broadcasts ==> r.0 && !r.1,
            !guard_broadcasts ==> !r.0 && r.1,
            r.2,
    {
        let cancelled_prior_ordered_join = guard_broadcasts;
        let earlier_observed_in_runner = cancelled_prior_ordered_join;
        let extra_runner_after_earlier_sample = !cancelled_prior_ordered_join;
        // Both scoped worker joins precede reporting the later panic.
        (earlier_observed_in_runner, extra_runner_after_earlier_sample, true)
    }

    // Independently state the causal order that excludes attributing the
    // earlier worker's cancellation receipt to the later join arm.
    proof fn late_join_cannot_explain_earlier_observation(
        observation: nat, earlier_exit: nat, earlier_join: nat, later_join: nat,
    )
        requires observation < earlier_exit, earlier_exit <= earlier_join,
                 earlier_join < later_join,
        ensures observation < later_join,
    {}
    #[verifier::external_body]
    fn main() {
        for arm in [true, false] {
            let (a, b, c) = projected_receipt(arm);
            println!("FLEET_UNWIND_RECEIPT {a} {b} {c}");
        }
    }
}
