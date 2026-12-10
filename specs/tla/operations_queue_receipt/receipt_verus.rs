use vstd::prelude::*;

verus! {
fn current_queue_report(
    report_present: bool,
    receipt_filter: u8,
    receipt_search: u8,
    selected_filter: u8,
    selected_search: u8,
) -> (available: bool)
    ensures
        available <==> (report_present && receipt_filter == selected_filter
                                       && receipt_search == selected_search),
{
    report_present && receipt_filter == selected_filter && receipt_search == selected_search
}
}
fn main() {}
