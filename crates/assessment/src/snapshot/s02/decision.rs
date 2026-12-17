#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntervalGateError {
    Invalid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepMode {
    Full,
    Selected,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IdentityMismatch {
    FieldsDiffer,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectionDecodeError {
    Invalid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IdentityComparisons {
    pub(crate) accounts: bool,
    pub(crate) regions: bool,
    pub(crate) services: bool,
    pub(crate) operations: bool,
    pub(crate) partition: bool,
    pub(crate) mode: bool,
    pub(crate) started_at: bool,
    pub(crate) finished_at: bool,
    pub(crate) completion: bool,
    pub(crate) sweep_id: bool,
}

#[cfg_attr(inventory_verus, verus_spec(code => ensures
    (code == 0) == (mode == SweepMode::Full),
    (code == 1) == (mode == SweepMode::Selected),
))]
pub(crate) fn encode_selection(mode: SweepMode) -> u8 {
    match mode {
        SweepMode::Full => 0,
        SweepMode::Selected => 1,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Ok(SweepMode::Full)) == (code == 0),
    (result == Ok(SweepMode::Selected)) == (code == 1),
    (result == Err(SelectionDecodeError::Invalid)) == (code > 1),
))]
pub(crate) fn decode_selection(code: u8) -> Result<SweepMode, SelectionDecodeError> {
    match code {
        0 => Ok(SweepMode::Full),
        1 => Ok(SweepMode::Selected),
        _ => Err(SelectionDecodeError::Invalid),
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
pub(crate) fn selection_round_trip(mode: SweepMode) -> bool {
    match mode {
        SweepMode::Full => matches!(
            decode_selection(encode_selection(SweepMode::Full)),
            Ok(SweepMode::Full),
        ),
        SweepMode::Selected => matches!(
            decode_selection(encode_selection(SweepMode::Selected)),
            Ok(SweepMode::Selected),
        ),
    }
}

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64) -> bool[0 <= start && start <= end]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (0 <= start && start <= end),
))]
pub(crate) fn interval_valid(start: i64, end: i64) -> bool {
    start >= 0 && start <= end
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Ok(())) == (0 <= start && start <= end),
))]
pub(crate) fn interval_gate(start: i64, end: i64) -> Result<(), IntervalGateError> {
    if interval_valid(start, end) {
        Ok(())
    } else {
        Err(IntervalGateError::Invalid)
    }
}

#[cfg_attr(flux, flux::sig(fn(expected: usize, found: usize, all_complete: bool) -> bool[expected == found && all_complete]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (expected == found && all_complete),
))]
pub(crate) fn complete_coverage(expected: usize, found: usize, all_complete: bool) -> bool {
    expected == found && all_complete
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Ok(())) == (
        comparisons.accounts
            && comparisons.regions
            && comparisons.services
            && comparisons.operations
            && comparisons.partition
            && comparisons.mode
            && comparisons.started_at
            && comparisons.finished_at
            && comparisons.completion
            && comparisons.sweep_id
    ),
))]
pub(crate) fn identity_match(comparisons: IdentityComparisons) -> Result<(), IdentityMismatch> {
    if comparisons.accounts
        && comparisons.regions
        && comparisons.services
        && comparisons.operations
        && comparisons.partition
        && comparisons.mode
        && comparisons.started_at
        && comparisons.finished_at
        && comparisons.completion
        && comparisons.sweep_id
    {
        Ok(())
    } else {
        Err(IdentityMismatch::FieldsDiffer)
    }
}
