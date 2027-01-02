#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

limits! {
    pub const MAX_EVIDENCE_KEYS: usize = 64;
    pub const MAX_CANDIDATES: usize = 64;
    pub const MAX_EVIDENCE_KEY_BYTES: usize = 128;
    pub const MAX_SECTION_ENTRIES: usize = 256;
    pub const MAX_PATH_FIELDS: usize = 8;
    pub const MAX_SCAN_ROWS: usize = 16_384;
    pub const STATUS_RESOLVED: u8 = 1;
    pub const STATUS_AMBIGUOUS: u8 = 2;
    pub const STATUS_UNRESOLVED: u8 = 3;
    pub const PROVENANCE_MODEL: u8 = 1;
    pub const PROVENANCE_REVIEWED_RULE: u8 = 2;
    pub const PROVENANCE_INFERRED_EXACT: u8 = 3;
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code >= 1 && code <= 3]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (code >= 1 && code <= 3),
))]
pub(crate) fn status_admitted(code: u8) -> bool {
    matches!(code, 1..=3)
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code >= 1 && code <= 3]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (code >= 1 && code <= 3),
))]
pub(crate) fn provenance_admitted(code: u8) -> bool {
    matches!(code, 1..=3)
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 4]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (code <= 4),
))]
pub(crate) fn target_mode_admitted(code: u8) -> bool {
    code <= 4
}

#[cfg_attr(flux, flux::sig(fn(mode: u8, length: usize) -> bool[
    ((mode == 0 || mode == 2) && length >= 1 && length <= 8)
    || ((mode == 1 || mode == 3 || mode == 4) && length == 0)
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (((mode == 0 || mode == 2) && length >= 1 && length <= 8)
        || ((mode == 1 || mode == 3 || mode == 4) && length == 0)),
))]
pub(crate) fn path_admitted(mode: u8, length: usize) -> bool {
    ((mode == 0 || mode == 2) && matches!(length, 1..=MAX_PATH_FIELDS))
        || ((mode == 1 || mode == 3 || mode == 4) && length == 0)
}

#[cfg_attr(flux, flux::sig(fn(count: usize, ordered_unique: bool, contains_primary: bool) -> bool[count >= 1 && count <= 64 && ordered_unique && contains_primary]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count >= 1 && count <= 64 && ordered_unique && contains_primary),
))]
pub(crate) fn candidate_kind_admitted(
    count: usize,
    ordered_unique: bool,
    contains_primary: bool,
) -> bool {
    matches!(count, 1..=MAX_CANDIDATES) && ordered_unique && contains_primary
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count >= 1 && count <= 64]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count >= 1 && count <= 64),
))]
pub(crate) fn evidence_count_admitted(count: usize) -> bool {
    matches!(count, 1..=MAX_EVIDENCE_KEYS)
}

#[cfg_attr(flux, flux::sig(fn(count: usize, ordered_unique: bool) -> bool[count >= 1 && count <= 64 && ordered_unique]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count >= 1 && count <= 64 && ordered_unique),
))]
pub(crate) fn evidence_admitted(count: usize, ordered_unique: bool) -> bool {
    evidence_count_admitted(count) && ordered_unique
}

#[cfg_attr(flux, flux::sig(fn(count: usize, ordered_unique: bool) -> bool[count >= 2 && count <= 64 && ordered_unique]))]
#[cfg_attr(inventory_verus, verus_spec(traceable => ensures
    traceable == (count >= 2 && count <= 64 && ordered_unique),
    traceable ==> count >= 2,
))]
pub(crate) fn traceable_sources(count: usize, ordered_unique: bool) -> bool {
    matches!(count, 2..=MAX_EVIDENCE_KEYS) && ordered_unique
}

#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (expected.0@ == actual.0@ && expected.1@ == actual.1@ && allowed_kind),
))]
pub(crate) fn matches_scope(
    expected: &(&str, &str),
    actual: &(&str, &str),
    allowed_kind: bool,
) -> bool {
    expected.0 == actual.0 && expected.1 == actual.1 && allowed_kind
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EndpointKey<'a>(pub &'a str, pub &'a str, pub &'a str, pub &'a str);

#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (match actual { Some(text) => expected@ == text@, None => false }),
))]
pub(crate) fn matches_term(expected: &str, actual: Option<&str>) -> bool {
    match actual {
        Some(text) => expected == text,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_spec(conflict => ensures
    conflict == (modes.0 == modes.1 && paths_overlap
        && (!same_path || left_value@ != right_value@)),
))]
pub(crate) fn terms_conflict(
    modes: (u8, u8),
    paths_overlap: bool,
    same_path: bool,
    left_value: &str,
    right_value: &str,
) -> bool {
    same_selector(modes.0, modes.1, paths_overlap) && (!same_path || left_value != right_value)
}

#[cfg_attr(flux, flux::sig(fn(left: u8, right: u8, paths_overlap: bool) -> bool[left == right && paths_overlap]))]
#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (left == right && paths_overlap),))]
fn same_selector(left: u8, right: u8, paths_overlap: bool) -> bool {
    left == right && paths_overlap
}

#[cfg_attr(flux, flux::sig(fn(count: usize, valid_distinct: bool) -> bool[count >= 2 && count <= 64 && valid_distinct]))]
#[cfg_attr(inventory_verus, verus_spec(ambiguous => ensures
    ambiguous == (count >= 2 && count <= 64 && valid_distinct),
    ambiguous ==> count >= 2,
))]
pub(crate) fn ambiguous_admitted(count: usize, valid_distinct: bool) -> bool {
    matches!(count, 2..=MAX_CANDIDATES) && valid_distinct
}

#[cfg_attr(flux, flux::sig(fn(status: u8, candidates: usize) -> bool[
    (status == 1 && candidates == 1)
    || (status == 2 && candidates >= 2 && candidates <= 64)
    || (status == 3 && candidates == 0)
]))]
#[cfg_attr(inventory_verus, verus_spec(shape => ensures
    shape == (
        (status == 1 && candidates == 1)
        || (status == 2 && candidates >= 2 && candidates <= 64)
        || (status == 3 && candidates == 0)
    ),
    shape ==> (status == 1 || status == 2 || status == 3),
    shape && status == 2 ==> candidates >= 2,
    shape && status == 3 ==> candidates == 0,
    shape && status == 1 ==> candidates == 1,
))]
pub(crate) fn resolution_shape_admitted(status: u8, candidates: usize) -> bool {
    (status == STATUS_RESOLVED && candidates == 1)
        || (status == STATUS_AMBIGUOUS && matches!(candidates, 2..=MAX_CANDIDATES))
        || (status == STATUS_UNRESOLVED && candidates == 0)
}

#[cfg_attr(flux, flux::sig(fn(status: u8, candidates: usize, candidates_valid: bool) -> bool[
    (status == 1 && candidates == 1 && candidates_valid)
    || (status == 2 && candidates >= 2 && candidates <= 64 && candidates_valid)
    || (status == 3 && candidates == 0 && candidates_valid)
]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (
        (status == 1 && candidates == 1 && candidates_valid)
        || (status == 2 && candidates >= 2 && candidates <= 64 && candidates_valid)
        || (status == 3 && candidates == 0 && candidates_valid)
    ),
    admitted ==> (status == 1 || status == 2 || status == 3),
    status == 2 && admitted ==> candidates >= 2,
    status == 3 && admitted ==> candidates == 0,
    status == 1 && admitted ==> candidates == 1,
))]
pub(crate) fn resolution_admitted(status: u8, candidates: usize, candidates_valid: bool) -> bool {
    resolution_shape_admitted(status, candidates) && candidates_valid
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolverOutcome<T, C> {
    Resolved(T),
    Ambiguous(C),
    Unresolved,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct ScanState<'a> {
    total: usize,
    seen: usize,
    first: Option<EndpointKey<'a>>,
    indeterminate: bool,
    #[cfg(inventory_verus)]
    first_index: Ghost<usize>,
    #[cfg(inventory_verus)]
    rows: Ghost<Seq<CensusRow<'a>>>,
}

#[cfg(inventory_verus)]
pub(crate) type CensusRow<'a> = Result<Option<EndpointKey<'a>>, ()>;

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum ScanFailure<E> {
    Indeterminate,
    Fatal(E),
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum ScanProgress<'a, E> {
    Continue(ScanState<'a>),
    NoMatch,
    Multiple,
    Failed(E),
    IndeterminateEnd,
    CensusMismatch,
    Exhausted(ExhaustedScan<'a>),
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct ExhaustedScan<'a> {
    found: EndpointKey<'a>,
    #[cfg(inventory_verus)]
    index: Ghost<usize>,
    #[cfg(inventory_verus)]
    rows: Ghost<Seq<CensusRow<'a>>>,
}

#[cfg(inventory_verus)]
verus! {
    spec fn row_at<'a>(first: Option<(usize, EndpointKey<'a>)>, index: int) -> CensusRow<'a> {
        match first {
            Some((position, found)) if position as int == index => Ok(Some(found)),
            _ => Ok(None),
        }
    }

    spec fn summarizes<'a>(rows: Seq<CensusRow<'a>>, first: Option<(usize, EndpointKey<'a>)>) -> bool {
        &&& (match first { Some((index, _)) => index < rows.len(), None => true })
        &&& forall|i: int| 0 <= i < rows.len() ==> #[trigger] rows[i] == row_at(first, i)
    }

    proof fn summarize_next<'a>(
        rows: Seq<CensusRow<'a>>,
        first: Option<(usize, EndpointKey<'a>)>,
        seen: usize,
        row: Option<EndpointKey<'a>>,
        next: Option<(usize, EndpointKey<'a>)>,
    )
        requires
            summarizes(rows, first),
            seen == rows.len(),
            row.is_none() || first.is_none(),
            next == (match row { Some(found) => Some((seen, found)), None => first }),
        ensures summarizes(rows.push(Ok(row)), next),
    {
        assert(match next {
            Some((index, _)) => index < rows.push(Ok(row)).len(),
            None => true,
        });
        assert forall|i: int| 0 <= i < rows.push(Ok(row)).len()
            implies #[trigger] rows.push(Ok(row))[i] == row_at(next, i) by {
            if i < seen {
                assert(rows.push(Ok(row))[i] == rows[i]);
                assert(rows[i] == row_at(first, i));
                assert(row_at(first, i) == row_at(next, i));
            } else {
                assert(i == seen);
                assert(rows.push(Ok(row))[i] == Ok(row));
                assert(row_at(next, i) == Ok(row));
            }
        };
    }

    spec fn indexed_match<'a>(
        first: Option<EndpointKey<'a>>,
        index: usize,
    ) -> Option<(usize, EndpointKey<'a>)> {
        match first {
            Some(found) => Some((index, found)),
            None => None,
        }
    }

    impl<'a> ScanState<'a> {
        #[verifier::type_invariant]
        spec fn valid(&self) -> bool {
            &&& self.seen <= self.total <= MAX_SCAN_ROWS
            &&& self.rows@.len() == self.seen
            &&& (!self.indeterminate ==>
                summarizes(self.rows@, indexed_match(self.first, self.first_index@)))
        }
    }

    pub(crate) closed spec fn scan_prefix<'a>(state: ScanState<'a>) -> Seq<CensusRow<'a>> {
        state.rows@
    }

    pub(crate) closed spec fn expected_rows(state: ScanState<'_>) -> usize {
        state.total
    }

    pub(crate) closed spec fn exhausted_rows<'a>(scan: ExhaustedScan<'a>) -> Seq<CensusRow<'a>> {
        scan.rows@
    }

    pub(crate) closed spec fn match_index(scan: ExhaustedScan<'_>) -> usize {
        scan.index@
    }

    pub(crate) closed spec fn matched_key<'a>(scan: ExhaustedScan<'a>) -> EndpointKey<'a> {
        scan.found
    }

    impl<'a> ExhaustedScan<'a> {
        #[verifier::type_invariant]
        spec fn valid(&self) -> bool {
            &&& self.rows@.len() <= MAX_SCAN_ROWS
            &&& summarizes(self.rows@, Some((self.index@, self.found)))
        }
    }

    spec fn finish_step<'a, E>(state: ScanState<'a>, step: ScanProgress<'a, E>) -> bool {
        if state.seen != state.total {
            step is CensusMismatch
        } else if state.indeterminate {
            step is IndeterminateEnd
        } else {
            match state.first {
                None => step is NoMatch,
                Some(found) => match step {
                    ScanProgress::Exhausted(scan) => scan.rows@ == state.rows@
                        && scan.rows@.len() == state.total
                        && scan.index@ == state.first_index@ && scan.found == found,
                    _ => false,
                },
            }
        }
    }

    spec fn found_match(row: CensusRow<'_>) -> bool {
        match row {
            Ok(Some(_)) => true,
            _ => false,
        }
    }

    spec fn unknown_match(row: CensusRow<'_>) -> bool {
        match row {
            Err(()) => true,
            _ => false,
        }
    }

    spec fn accumulate_step<'a, E>(
        state: ScanState<'a>,
        row: CensusRow<'a>,
        step: ScanProgress<'a, E>,
    ) -> bool {
        if state.seen >= state.total {
            step is CensusMismatch
        } else if found_match(row) && state.first.is_some() {
            step is Multiple
        } else {
            match step {
                ScanProgress::Continue(next) => {
                    &&& next.total == state.total
                    &&& next.seen as int == state.seen as int + 1
                    &&& next.rows@ == state.rows@.push(row)
                    &&& next.indeterminate == (state.indeterminate || unknown_match(row))
                    &&& next.first == (match row {
                        Ok(Some(found)) => Some(found),
                        _ => state.first,
                    })
                },
                _ => false,
            }
        }
    }

    pub(crate) closed spec fn census_step<'a, E>(
        state: ScanState<'a>,
        observed: Option<Result<Option<EndpointKey<'a>>, ScanFailure<E>>>,
        step: ScanProgress<'a, E>,
    ) -> bool {
        match observed {
            None => finish_step(state, step),
            Some(Ok(row)) => accumulate_step(state, Ok(row), step),
            Some(Err(ScanFailure::Indeterminate)) => accumulate_step(state, Err(()), step),
            Some(Err(ScanFailure::Fatal(error))) => step == ScanProgress::Failed(error),
        }
    }

    pub(crate) closed spec fn same_endpoint_key(left: EndpointKey<'_>, right: EndpointKey<'_>) -> bool {
        left.0@ == right.0@ && left.1@ == right.1@ && left.2@ == right.2@ && left.3@ == right.3@
    }

    pub(crate) closed spec fn unique_census_at(
        rows: Seq<CensusRow<'_>>,
        index: usize,
        expected: EndpointKey<'_>,
    ) -> bool {
        &&& index < rows.len()
        &&& (match rows[index as int] {
            Ok(Some(found)) => same_endpoint_key(expected, found),
            _ => false,
        })
        &&& forall|i: int| 0 <= i < rows.len() && i != index as int
            ==> #[trigger] rows[i] == Ok(None)
    }

    proof fn unique_scan_matches_expected(scan: ExhaustedScan<'_>, expected: EndpointKey<'_>)
        requires
            scan.valid(),
            same_endpoint_key(expected, scan.found),
        ensures unique_census_at(exhausted_rows(scan), match_index(scan), expected),
    {
        let rows = scan.rows@;
        let index = scan.index@;
        let first = Some((index, scan.found));
        assert(index < rows.len());
        assert(rows[index as int] == row_at(first, index as int));
        assert(rows[index as int] == Ok(Some(scan.found)));
        assert forall|i: int| 0 <= i < rows.len() && i != index as int
            implies #[trigger] rows[i] == Ok(None) by {
            assert(rows[i] == row_at(first, i));
        };
    }
}

#[cfg_attr(inventory_verus, verus_spec(state => ensures
    (state is Some) == (eligible_rows <= MAX_SCAN_ROWS),
    state is Some ==> expected_rows(state->Some_0) == eligible_rows
        && scan_prefix(state->Some_0) == Seq::<CensusRow<'a>>::empty(),
))]
pub(crate) fn begin_scan<'a>(eligible_rows: usize) -> Option<ScanState<'a>> {
    if eligible_rows > MAX_SCAN_ROWS {
        return None;
    }
    Some(ScanState {
        total: eligible_rows,
        seen: 0,
        first: None,
        indeterminate: false,
        #[cfg(inventory_verus)]
        first_index: verus_exec_expr! { Ghost(0usize) },
        #[cfg(inventory_verus)]
        rows: verus_exec_expr! { Ghost(Seq::empty()) },
    })
}

#[cfg_attr(inventory_verus, verus_spec(step => ensures
    finish_step(state, step),
    step is Exhausted ==> state.seen == state.total && !state.indeterminate,
    step is IndeterminateEnd ==> state.indeterminate && state.seen == state.total,
))]
fn finish_scan<'a, E>(state: ScanState<'a>) -> ScanProgress<'a, E> {
    if state.seen != state.total {
        return ScanProgress::CensusMismatch;
    }
    if state.indeterminate {
        return ScanProgress::IndeterminateEnd;
    }
    let Some(found) = state.first else {
        return ScanProgress::NoMatch;
    };
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof { use_type_invariant(&state); } };
    ScanProgress::Exhausted(ExhaustedScan {
        found,
        #[cfg(inventory_verus)]
        index: state.first_index,
        #[cfg(inventory_verus)]
        rows: state.rows,
    })
}

#[cfg_attr(inventory_verus, verus_spec(step => ensures accumulate_step(state, *row, step),))]
fn accumulate_row<'a, E>(
    state: ScanState<'a>,
    row: &Result<Option<EndpointKey<'a>>, ()>,
) -> ScanProgress<'a, E> {
    if state.seen >= state.total {
        return ScanProgress::CensusMismatch;
    }
    let Some(seen) = state.seen.checked_add(1) else {
        return ScanProgress::CensusMismatch;
    };
    let first = match *row {
        Ok(Some(_)) if state.first.is_some() => return ScanProgress::Multiple,
        Ok(Some(found)) => Some(found),
        _ => state.first,
    };
    let indeterminate = state.indeterminate || matches!(row, Err(()));
    #[cfg(inventory_verus)]
    let first_index = verus_exec_expr! {
        Ghost(if found_match(*row) { state.seen } else { state.first_index@ })
    };
    #[cfg(inventory_verus)]
    verus_exec_expr! {
        proof {
            use_type_invariant(&state);
            if !indeterminate {
                if let Ok(matched) = *row {
                    summarize_next(
                        state.rows@,
                        indexed_match(state.first, state.first_index@),
                        state.seen,
                        matched,
                        indexed_match(first, first_index@),
                    );
                }
            }
        }
    };
    ScanProgress::Continue(ScanState {
        total: state.total,
        seen,
        first,
        indeterminate,
        #[cfg(inventory_verus)]
        first_index,
        #[cfg(inventory_verus)]
        rows: verus_exec_expr! { Ghost(state.rows@.push(*row)) },
    })
}

#[cfg_attr(inventory_verus, verus_spec(step => ensures
    census_step(state, observed, step),
    match step {
        ScanProgress::Continue(next) =>
            expected_rows(next) == expected_rows(state) && (match observed {
                Some(Ok(row)) => scan_prefix(next) == scan_prefix(state).push(Ok(row)),
                Some(Err(ScanFailure::Indeterminate)) =>
                    scan_prefix(next) == scan_prefix(state).push(Err(())),
                _ => false,
            }),
        ScanProgress::Exhausted(scan) => observed.is_none()
            && exhausted_rows(scan) == scan_prefix(state)
            && exhausted_rows(scan).len() == expected_rows(state),
        _ => true,
    },
    state.indeterminate ==> !(step is Exhausted),
    match observed {
        Some(Err(ScanFailure::Indeterminate)) => !(step is Exhausted),
        _ => true,
    },
    match (observed, step) {
        (Some(Err(ScanFailure::Indeterminate)), ScanProgress::Continue(next)) =>
            next.indeterminate,
        _ => true,
    },
))]
#[inline]
pub(crate) fn advance_scan<'a, E>(
    state: ScanState<'a>,
    observed: Option<Result<Option<EndpointKey<'a>>, ScanFailure<E>>>,
) -> ScanProgress<'a, E> {
    match observed {
        None => finish_scan(state),
        Some(Ok(row)) => accumulate_row(state, &Ok(row)),
        Some(Err(ScanFailure::Indeterminate)) => accumulate_row(state, &Err(())),
        Some(Err(ScanFailure::Fatal(error))) => ScanProgress::Failed(error),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedEndpoint<'a> {
    source: EndpointKey<'a>,
    key: EndpointKey<'a>,
}

impl VerifiedEndpoint<'_> {
    pub(super) fn same_verified_endpoint(&self, other: &Self) -> bool {
        endpoint_eq(&self.source, &other.source) && endpoint_eq(&self.key, &other.key)
    }
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures same == same_endpoint_key(*left, *right),))]
fn endpoint_eq(left: &EndpointKey<'_>, right: &EndpointKey<'_>) -> bool {
    left.0 == right.0 && left.1 == right.1 && left.2 == right.2 && left.3 == right.3
}

#[cfg_attr(inventory_verus, verus_spec(live => ensures
    live.is_some() == (endpoint.0@ == account@
        && (match *parent { Some(key) => same_endpoint_key(*endpoint, key), None => true })
        && (misses == 2 || (misses == 0 && observed@ == latest@))),
    live == Some(true) ==> misses == 0 && observed@ == latest@,
    live == Some(false) ==> misses == 2,
))]
pub(crate) fn coverage_member(
    endpoint: &EndpointKey<'_>,
    parent: &Option<EndpointKey<'_>>,
    account: &str,
    observed: &str,
    latest: &str,
    misses: u8,
) -> Option<bool> {
    if endpoint.0 != account {
        return None;
    }
    match parent {
        Some(key) if !endpoint_eq(endpoint, key) => None,
        _ => sweep_presence(observed, latest, misses),
    }
}

#[cfg_attr(inventory_verus, verus_spec(present => ensures
    present == if misses == 2 { Some(false) }
        else if misses == 0 && observed@ == latest@ { Some(true) }
        else { None },
))]
pub(crate) fn sweep_presence(observed: &str, latest: &str, misses: u8) -> Option<bool> {
    match misses {
        0 if observed == latest => Some(true),
        2 => Some(false),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(retired => ensures
    retired == (covered & !live),
    retired & live == 0,
    retired | (covered & live) == covered,
))]
pub(crate) fn retired_word(covered: u64, live: u64) -> u64 {
    #[cfg(inventory_verus)]
    proof! {
        assert((covered & !live) & live == 0u64) by (bit_vector);
        assert((covered & !live) | (covered & live) == covered) by (bit_vector);
    }
    covered & !live
}

#[cfg_attr(inventory_verus, verus_spec(verified => ensures
    (verified is Some) == (same_endpoint_key(*expected, matched_key(scan))
        && (match *observed_source {
            Some(observed) => same_endpoint_key(*source, observed),
            None => false,
        })),
    verified is Some ==> unique_census_at(exhausted_rows(scan), match_index(scan), *expected)
        && verified->Some_0.source == *source && verified->Some_0.key == *expected
        && same_endpoint_key(verified->Some_0.source, *source)
        && same_endpoint_key(verified->Some_0.key, *expected)
        && (match *observed_source {
            Some(observed) => same_endpoint_key(*source, observed)
                && same_endpoint_key(*expected, matched_key(scan)),
            None => false,
        }),
))]
pub(crate) fn verify_unique_endpoint<'a, 'b>(
    source: &EndpointKey<'a>,
    observed_source: &Option<EndpointKey<'b>>,
    expected: &EndpointKey<'a>,
    scan: ExhaustedScan<'b>,
) -> Option<VerifiedEndpoint<'a>> {
    let observed = observed_source.as_ref()?;
    if endpoint_eq(source, observed) && endpoint_eq(expected, &scan.found) {
        #[cfg(inventory_verus)]
        verus_exec_expr! {
            proof {
                use_type_invariant(&scan);
                unique_scan_matches_expected(scan, *expected);
            }
        };
        Some(VerifiedEndpoint {
            source: *source,
            key: *expected,
        })
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_spec(hit => ensures
    hit == (index < keys@.len() && keys@[index as int]@ == key@),
))]
fn key_at_matches(keys: &[&str], index: usize, key: &str) -> bool {
    match keys.get(index) {
        Some(actual) => matches_term(key, Some(*actual)),
        None => false,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn key_present(keys: Seq<&str>, key: &str) -> bool {
        exists|i: int| 0 <= i < keys.len() && #[trigger] keys[i]@ == key@
    }

    pub(crate) closed spec fn two_distinct_evidence_keys(keys: Seq<&str>) -> bool {
        keys.len() >= 2 && keys[0]@ != keys[1]@
    }

    pub(crate) closed spec fn evidence_query_matches(keys: Seq<&str>, query: Option<&str>) -> bool {
        match query {
            None => true,
            Some(key) => keys.len() <= MAX_EVIDENCE_KEYS && key_present(keys, key),
        }
    }
}

#[cfg(not(inventory_verus))]
macro_rules! evidence_search_loop {
    (($($binding:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        while let $($binding)* { $($body)* }
    };
}

#[cfg(inventory_verus)]
macro_rules! evidence_search_loop {
    (($($binding:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        verus_exec_expr! {
            while let $($binding)*
                invariant $($invariant)*
                decreases $($decreases)*
            { $($body)* }
        }
    };
}

#[cfg_attr(inventory_verus, verus_spec(found => ensures
    found == (keys@.len() <= MAX_EVIDENCE_KEYS && key_present(keys@, key)),
))]
fn evidence_key_present(keys: &[&str], key: &str, hint: Option<usize>) -> bool {
    let len = keys.len();
    if len > MAX_EVIDENCE_KEYS {
        return false;
    }
    if matches!(hint, Some(i) if key_at_matches(keys, i, key)) {
        return true;
    }
    let mut i = 0usize;
    evidence_search_loop!(
        (Some(current) = keys.get(i)),
        [
            len == keys@.len(),
            i <= len <= MAX_EVIDENCE_KEYS,
            forall|j: int| 0 <= j < i ==> #[trigger] keys@[j]@ != key@,
        ],
        [len - i],
        {
            if matches_term(key, Some(*current)) {
                return true;
            }
            let Some(next) = i.checked_add(1) else {
                return false;
            };
            i = next;
        }
    );
    false
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (verified is Some && evidence_query_matches(keys@, query)),
    result is Some ==> result->Some_0.0 == ((verified->Some_0).source, (verified->Some_0).key)
        && result->Some_0.1@ == keys@,
))]
pub(crate) fn project_evidence<'a, 'k>(
    verified: Option<&VerifiedEndpoint<'a>>,
    keys: &'k [&'a str],
    query: Option<&str>,
    hint: Option<usize>,
) -> Option<((EndpointKey<'a>, EndpointKey<'a>), &'k [&'a str])> {
    let endpoint = verified?;
    match query {
        Some(key) if !evidence_key_present(keys, key, hint) => None,
        _ => Some(((endpoint.source, endpoint.key), keys)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct EvidenceProjection<'a, P> {
    pub(crate) from: EndpointKey<'a>,
    pub(crate) to: EndpointKey<'a>,
    pub(crate) relation: &'a str,
    pub(crate) provenance: P,
    pub(crate) evidence_keys: &'a [&'a str],
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (verified is Some && evidence_query_matches(keys@, query)),
    result is Some ==> result->Some_0.from == verified->Some_0.source
        && result->Some_0.to == verified->Some_0.key
        && same_endpoint_key(result->Some_0.from, (verified->Some_0).source)
        && same_endpoint_key(result->Some_0.to, (verified->Some_0).key)
        && result->Some_0.relation@ == relation@
        && result->Some_0.provenance == provenance
        && result->Some_0.evidence_keys@ == keys@
        && evidence_query_matches(result->Some_0.evidence_keys@, query),
    result is Some && keys@.len() >= 2 ==>
        result->Some_0.evidence_keys@.len() >= 2
        && result->Some_0.evidence_keys@[0]@ == keys@[0]@
        && result->Some_0.evidence_keys@[1]@ == keys@[1]@
        && (two_distinct_evidence_keys(keys@) ==>
            two_distinct_evidence_keys(result->Some_0.evidence_keys@)),
))]
pub(crate) fn project_edge<'a, P>(
    verified: Option<&VerifiedEndpoint<'a>>,
    relation: &'a str,
    provenance: P,
    keys: &'a [&'a str],
    query: Option<&str>,
) -> Option<EvidenceProjection<'a, P>> {
    let ((from, to), evidence_keys) = project_evidence(verified, keys, query, None)?;
    Some(EvidenceProjection {
        from,
        to,
        relation,
        provenance,
        evidence_keys,
    })
}
