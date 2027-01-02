use std::io::Write as _;
use vstd::prelude::*;

verus! {
    fn projected_receipt(guard_broadcasts: bool) -> (r: (bool, bool, bool))
        ensures
            guard_broadcasts ==> r.0 && !r.1,
            !guard_broadcasts ==> !r.0 && r.1,
            r.2,
    {
        let cancelled_prior_ordered_join = guard_broadcasts;
        let earlier_observed_in_runner = cancelled_prior_ordered_join;
        let extra_runner_after_earlier_sample = !cancelled_prior_ordered_join;
        (earlier_observed_in_runner, extra_runner_after_earlier_sample, true)
    }

    proof fn late_join_cannot_explain_earlier_observation(
        observation: nat, earlier_exit: nat, earlier_join: nat, later_join: nat,
    )
        requires observation < earlier_exit, earlier_exit <= earlier_join,
                 earlier_join < later_join,
        ensures observation < later_join,
    {}
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() {
    for arm in [true, false] {
        let (a, b, c) = projected_receipt(arm);
        emit(format_args!("FLEET_UNWIND_RECEIPT {a} {b} {c}"));
    }
}
