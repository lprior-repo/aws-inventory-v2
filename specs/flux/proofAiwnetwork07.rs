#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork07.rs"]
mod wnetwork07;

#[flux::sig(fn() -> bool[true])]
pub fn exact_threshold_is_priced() -> bool {
    wnetwork07::priced(100, 100)
}
#[flux::sig(fn() -> bool[true])]
pub fn policy_ids_are_distinct() -> bool {
    wnetwork07::PolicyId::UnreferencedEndpoint.as_str()
        != wnetwork07::PolicyId::DisabledRegionRetainedAddress.as_str()
}

#[flux::sig(fn() -> bool[false])]
pub fn one_below_threshold_is_not_priced() -> bool {
    wnetwork07::priced(99, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_is_never_priced() -> bool {
    wnetwork07::priced(0, 100)
}

#[flux::sig(fn() -> bool[true])]
pub fn above_threshold_is_priced() -> bool {
    wnetwork07::priced(201, 200)
}
