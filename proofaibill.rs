#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/finance/bill/decision.rs"]
pub mod bill_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn decision_fold_transitions_publish_contiguous_ranges() {
        let start = bill_decision::start_group(0);
        let first_charge = bill_decision::fold_ordered_row(start, true, 8i128);
        assert(first_charge.is_some());
        let first_charge = match first_charge {
            Some(step) => step.state,
            None => return,
        };
        let first_credit = bill_decision::fold_ordered_row(first_charge, true, -3i128);
        assert(first_credit.is_some());
        let first_credit = match first_credit {
            Some(step) => step.state,
            None => return,
        };
        assert(first_credit.start == 0);
        assert(first_credit.end == 2);
        assert(first_credit.charges == 8);
        assert(first_credit.credits == -3);

        let boundary = bill_decision::fold_ordered_row(first_credit, false, 5i128);
        assert(boundary.is_some());
        let boundary = match boundary {
            Some(step) => step,
            None => return,
        };
        let closed_first = match boundary.closed {
            Some(group) => group,
            None => return,
        };
        assert(closed_first.start == 0);
        assert(closed_first.end == 2);
        assert(closed_first.charges == 8);
        assert(closed_first.credits == -3);
        let first_published = bill_decision::publish_group(closed_first);
        assert(first_published.is_some());
        let first_published = match first_published {
            Some(group) => group,
            None => return,
        };
        assert(first_published.start == 0);
        assert(first_published.end == 2);
        assert(first_published.charges == 8);
        assert(first_published.credits == -3);
        assert(first_published.net == 5);

        assert(boundary.state.start == first_published.end);
        assert(boundary.state.end == first_published.end);
        assert(boundary.state.charges == 0);
        assert(boundary.state.credits == 0);
        assert(boundary.state.start == 2);
        assert(boundary.state.end == 2);
        let second_charge = bill_decision::fold_ordered_row(boundary.state, true, 5i128);
        assert(second_charge.is_some());
        let second_charge = match second_charge {
            Some(step) => step.state,
            None => return,
        };
        let second_credit = bill_decision::fold_ordered_row(second_charge, true, -2i128);
        assert(second_credit.is_some());
        let second = match second_credit {
            Some(step) => step.state,
            None => return,
        };
        assert(second.start == first_published.end);
        assert(second.end == 4);
        assert(second.charges == 5);
        assert(second.credits == -2);
        let second_published = bill_decision::publish_group(second);
        assert(second_published.is_some());
        let second_published = match second_published {
            Some(group) => group,
            None => return,
        };
        assert(second_published.start == first_published.end);
        assert(second_published.end == 4);
        assert(second_published.charges == 5);
        assert(second_published.credits == -2);
        assert(second_published.net == 3);
    }
}
