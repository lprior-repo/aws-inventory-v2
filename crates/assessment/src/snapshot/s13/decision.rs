#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! kernel_types {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

kernel_types! {
    pub const MAX_TOKEN_BYTES: usize = 65_536;
    const MAX_PAGE_CHILDREN: usize = 10_000;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Refusal {
        Shape,
        TokenBytes,
        Clock,
        Stale,
        Interval,
        Deadline,
        HistoryLimit,
        Generation,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Claim {
        pub generation: i64,
        pub until_ms: i64,
    }

    #[derive(Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(repeated: bool))]
    pub struct Committed {
        #[cfg_attr(flux, flux::field(bool[repeated]))]
        pub repeated: bool,
        pub held_until_ms: Option<i64>,
    }

    #[cfg_attr(flux, flux::refined_by(repeated: bool, continuing: bool))]
    pub struct Effects<T> {
        #[cfg_attr(flux, flux::field(Committed[repeated]))]
        pub receipt: Committed,
        #[cfg_attr(flux, flux::field(Option<Outcome[repeated]>[!continuing]))]
        pub outcome: Option<Outcome>,
        #[cfg_attr(flux, flux::field(Option<T>[continuing]))]
        pub next: Option<T>,
        pub claimed_at_ms: Option<i64>,
    }

    #[cfg_attr(flux, flux::refined_by(repeated: bool, continuing: bool, records: bool))]
    pub(crate) struct PageUpdate {
        #[cfg_attr(flux, flux::field(Effects<Vec<u8>>[repeated, continuing]))]
        pub effects: Effects<Vec<u8>>,
        #[cfg_attr(flux, flux::field(Option<(usize, [u8; 32])>[records]))]
        pub record: Option<(usize, [u8; 32])>,
    }

    #[cfg_attr(flux, flux::refined_by(count: int))]
    #[cfg_attr(flux, flux::invariant(count <= 10_000))]
    pub(crate) struct ChildBatch<T> {
        #[cfg_attr(flux, flux::field(Vec<T>[count]))]
        children: Vec<T>,
    }

    #[cfg_attr(flux, flux::refined_by(tokens: int, bytes: int))]
    pub struct Admission<T> {
        pub children: T,
        #[cfg_attr(flux, flux::field(usize[tokens]))]
        pub tokens: usize,
        #[cfg_attr(flux, flux::field(usize[bytes]))]
        pub bytes: usize,
    }

    #[cfg_attr(flux, flux::refined_by(ready: bool, repeated: bool, continuing: bool, tokens: int, bytes: int))]
    pub enum Publication<T, E> {
        #[cfg_attr(flux, flux::variant((Effects<Vec<u8>>[@r, @c], Admission<T>[@t, @b]) -> Publication<T, E>[true, r, c, t, b]))]
        Admitted(Effects<Vec<u8>>, Admission<T>),
        #[cfg_attr(flux, flux::variant((E) -> Publication<T, E>[false, false, false, 0, 0]))]
        Rejected(E),
    }

    #[derive(Clone, Copy)]
    #[cfg_attr(flux, flux::refined_by(fenced: bool))]
    pub enum CursorMarker {
        #[cfg_attr(flux, flux::variant(CursorMarker[false]))]
        Unmarked,
        #[cfg_attr(flux, flux::variant((bool[@partial]) -> CursorMarker[partial]))]
        Flag(bool),
        #[cfg_attr(flux, flux::variant(CursorMarker[true]))]
        Malformed,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(partial: bool))]
    pub enum Outcome {
        #[cfg_attr(flux, flux::variant(Outcome[false]))]
        Complete,
        #[cfg_attr(flux, flux::variant(Outcome[true]))]
        Partial,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(repeated: bool, continuing: bool))]
    pub enum Action {
        #[cfg_attr(flux, flux::variant((Outcome[@repeated]) -> Action[repeated, false]))]
        Finish(Outcome),
        #[cfg_attr(flux, flux::variant((i64) -> Action[false, true]))]
        Hold(i64),
        #[cfg_attr(flux, flux::variant(Action[false, true]))]
        Ready,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(done: bool, repeated: bool, token_present: bool))]
    pub struct Input {
        #[cfg_attr(flux, flux::field(bool[done]))]
        pub done: bool,
        #[cfg_attr(flux, flux::field(Option<usize>[token_present]))]
        pub token_len: Option<usize>,
        pub digest_present: bool,
        pub observed_at_ms: i64,
        pub claimed_at_ms: Option<i64>,
        pub lease_until_ms: Option<i64>,
        pub identity_matches: bool,
        pub keep_ms: Option<i64>,
        #[cfg_attr(flux, flux::field(bool[repeated]))]
        pub repeated: bool,
        pub history_len: usize,
        pub max_tokens: usize,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(repeated: bool, continuing: bool))]
    pub struct Decision {
        #[cfg_attr(flux, flux::field(Action[repeated, continuing]))]
        pub action: Action,
        #[cfg_attr(flux, flux::field(bool[repeated]))]
        pub repeated: bool,
        #[cfg_attr(flux, flux::field(bool[continuing]))]
        pub record_digest: bool,
    }
}

#[cfg_attr(flux, flux::sig(fn(done: bool, token_present: bool, digest_present: bool) -> bool[done != digest_present && done != token_present]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (done != digest_present && done != token_present),
))]
pub(crate) fn continuation_shape(done: bool, token_present: bool, digest_present: bool) -> bool {
    done != digest_present && done != token_present
}

#[cfg_attr(flux, flux::sig(fn(done: bool[@d], repeated: bool[@r]) -> bool[d || r]))]
#[cfg_attr(inventory_verus, verus_spec(terminal => ensures
    terminal == (done || repeated),
))]
pub(crate) fn terminal_of(done: bool, repeated: bool) -> bool {
    done || repeated
}

#[cfg_attr(flux, flux::sig(fn(terminal: bool[@t]) -> bool[!t]))]
#[cfg_attr(inventory_verus, verus_spec(record => ensures
    record == !terminal,
))]
pub(crate) fn records_continuation(terminal: bool) -> bool {
    !terminal
}

#[cfg_attr(flux, flux::sig(fn(repeated: bool) -> Outcome[repeated]))]
#[cfg_attr(inventory_verus, verus_spec(settlement => ensures
    (settlement is Partial) == repeated,
))]
pub(crate) fn settlement_of(repeated: bool) -> Outcome {
    if repeated {
        Outcome::Partial
    } else {
        Outcome::Complete
    }
}

#[cfg_attr(flux, flux::sig(fn(len: usize[@n], max: usize[@m]) -> bool[n <= m]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (len <= max),
))]
pub(crate) fn token_within_bound(len: usize, max: usize) -> bool {
    len <= max
}

#[cfg_attr(flux, flux::sig(fn(children: Vec<T>[@n]) -> Option<ChildBatch<T>[n]>[n <= 10_000]))]
#[cfg_attr(inventory_verus, verus_spec(batch => ensures
    (batch is Some) == (children.len() <= MAX_PAGE_CHILDREN),
    (batch is Some) ==> batch->Some_0.children == children,
))]
pub(crate) fn bounded_children<T>(children: Vec<T>) -> Option<ChildBatch<T>> {
    if children.len() <= MAX_PAGE_CHILDREN {
        Some(ChildBatch { children })
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(len: usize[@n], max: usize[@m]) -> bool[n < m]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (len < max),
))]
pub(crate) fn history_has_room(len: usize, max: usize) -> bool {
    len < max
}

#[cfg_attr(flux, flux::sig(fn(observed: i64[@o]) -> bool[o >= 0]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (observed >= 0),
))]
pub(crate) fn clock_admissible(observed: i64) -> bool {
    observed >= 0
}

#[cfg_attr(flux, flux::sig(fn(lease: i64[@l]) -> bool[l >= 1]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (lease >= 1),
))]
pub(crate) fn lease_admissible(lease: i64) -> bool {
    lease >= 1
}

#[cfg_attr(flux, flux::sig(fn(settled: bool[@s], until_present: bool[@p], until: i64[@u], now: i64[@n]) -> bool[n >= 0 && !s && (!p || n >= u)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (now >= 0 && !settled && (!until_present || now >= until)),
))]
pub(crate) fn claim_admissible(settled: bool, until_present: bool, until: i64, now: i64) -> bool {
    now >= 0 && !settled && (!until_present || now >= until)
}

#[cfg_attr(flux, flux::sig(fn(matches: bool, observed: i64, until: i64) -> bool[matches && observed < until]))]
#[cfg_attr(inventory_verus, verus_spec(live => ensures live == (matches && observed < until),))]
fn matches_live_deadline(matches: bool, observed: i64, until: i64) -> bool {
    matches && observed < until
}

#[cfg(inventory_verus)]
verus! {
    spec fn lease_refusal(
        matches: bool,
        observed: i64,
        claim_present: bool,
        until: Option<i64>,
    ) -> Option<Refusal> {
        if observed < 0 {
            Some(Refusal::Clock)
        } else if !matches || !claim_present || until is None || observed >= until->Some_0 {
            Some(Refusal::Stale)
        } else {
            None
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(
    identity_matches: bool, observed_at_ms: i64, claimed_at_ms: Option<i64>, lease_until_ms: Option<i64>
) -> Result<i64{until: identity_matches && 0 <= observed_at_ms && observed_at_ms < until}, Refusal>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match lease_refusal(identity_matches, observed_at_ms, claimed_at_ms is Some, lease_until_ms) {
        Some(refusal) => result == Err(refusal),
        None => result is Ok && lease_until_ms == Some(result->Ok_0),
    },
))]
fn live_until(
    identity_matches: bool,
    observed_at_ms: i64,
    claimed_at_ms: Option<i64>,
    lease_until_ms: Option<i64>,
) -> Result<i64, Refusal> {
    if !clock_admissible(observed_at_ms) {
        return Err(Refusal::Clock);
    }
    let (Some(_), Some(until)) = (claimed_at_ms, lease_until_ms) else {
        return Err(Refusal::Stale);
    };
    if !matches_live_deadline(identity_matches, observed_at_ms, until) {
        return Err(Refusal::Stale);
    }
    Ok(until)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match lease_refusal(identity_matches, observed_at_ms, *old(claimed_at) is Some, *old(until)) {
        Some(refusal) => result == Err(refusal),
        None => result is Ok,
    },
    result is Ok ==> (
        *final(claimed_at) is None && *final(until) is None
        && *final(outcome) == Some(requested)
    ),
    result is Err ==> (
        *final(claimed_at) == *old(claimed_at) && *final(until) == *old(until)
        && *final(outcome) == *old(outcome)
    ),
))]
pub(crate) fn apply_settlement(
    requested: Outcome,
    identity_matches: bool,
    observed_at_ms: i64,
    claimed_at: &mut Option<i64>,
    until: &mut Option<i64>,
    outcome: &mut Option<Outcome>,
) -> Result<(), Refusal> {
    live_until(identity_matches, observed_at_ms, *claimed_at, *until)?;
    *claimed_at = None;
    *until = None;
    *outcome = Some(requested);
    Ok(())
}

#[cfg(inventory_verus)]
verus! {
    spec fn cursor_fenced(marker: CursorMarker) -> bool {
        match marker {
            CursorMarker::Unmarked => false,
            CursorMarker::Flag(partial) => partial,
            CursorMarker::Malformed => true,
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(marker: CursorMarker[@blocked]) -> bool[blocked]))]
#[cfg_attr(inventory_verus, verus_spec(blocked => ensures blocked == cursor_fenced(marker),))]
fn cursor_blocks_progress(marker: CursorMarker) -> bool {
    match marker {
        CursorMarker::Unmarked => false,
        CursorMarker::Flag(partial) => partial,
        CursorMarker::Malformed => true,
    }
}

#[cfg_attr(flux, flux::sig(fn(requested: Outcome[@partial], marker: CursorMarker[@blocked]) -> bool[!partial && blocked]))]
#[cfg_attr(inventory_verus, verus_spec(blocked => ensures
    blocked == (cursor_fenced(marker) && requested is Complete),
))]
fn settlement_blocked(requested: Outcome, marker: CursorMarker) -> bool {
    match requested {
        Outcome::Complete => cursor_blocks_progress(marker),
        Outcome::Partial => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(
    requested: Outcome[@partial], marker: CursorMarker[@blocked], identity_matches: bool,
    observed_at_ms: i64, claimed_at: &mut Option<i64>, until: &mut Option<i64>,
    outcome: &mut Option<Outcome>
) -> Result<{() | partial || !blocked}, Refusal>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match lease_refusal(identity_matches, observed_at_ms, *old(claimed_at) is Some, *old(until)) {
        Some(refusal) => result == Err(refusal),
        None => if cursor_fenced(marker) && requested is Complete {
            result == Err(Refusal::Stale)
        } else {
            result is Ok
        },
    },
    result is Ok ==> (
        *final(claimed_at) is None && *final(until) is None
        && *final(outcome) == Some(requested)
    ),
    result is Err ==> (
        *final(claimed_at) == *old(claimed_at) && *final(until) == *old(until)
        && *final(outcome) == *old(outcome)
    ),
))]
pub(crate) fn apply_settlement_from_cursor(
    requested: Outcome,
    marker: CursorMarker,
    identity_matches: bool,
    observed_at_ms: i64,
    claimed_at: &mut Option<i64>,
    until: &mut Option<i64>,
    outcome: &mut Option<Outcome>,
) -> Result<(), Refusal> {
    if settlement_blocked(requested, marker) {
        return match live_until(identity_matches, observed_at_ms, *claimed_at, *until) {
            Ok(_) => Err(Refusal::Stale),
            Err(reason) => Err(reason),
        };
    }
    apply_settlement(
        requested,
        identity_matches,
        observed_at_ms,
        claimed_at,
        until,
        outcome,
    )
}

#[cfg_attr(inventory_verus, verus_spec(next => ensures
    (next is Some) == (generation as int + 1 <= i64::MAX as int),
    (next is Some) ==> next->Some_0 as int == generation as int + 1,
))]
pub(crate) fn next_generation(generation: i64) -> Option<i64> {
    generation.checked_add(1)
}

#[cfg_attr(inventory_verus, verus_spec(later => ensures
    later == (if fresh > past { fresh } else { past }),
))]
pub(crate) fn later_of(fresh: i64, past: i64) -> i64 {
    if fresh > past { fresh } else { past }
}

#[cfg_attr(inventory_verus, verus_spec(sum => ensures
    (sum is Some) == (a as int + b as int >= i64::MIN as int && a as int + b as int <= i64::MAX as int),
    (sum is Some) ==> sum->Some_0 as int == a as int + b as int,
))]
pub(crate) fn checked_sum(a: i64, b: i64) -> Option<i64> {
    a.checked_add(b)
}

#[cfg_attr(inventory_verus, verus_spec(ready => ensures
    ready == (now >= 0 && outcome is None && (until is None || now >= until->Some_0)),
))]
pub(crate) fn ready_for_claim(outcome: Option<Outcome>, until: Option<i64>, now: i64) -> bool {
    claim_admissible(outcome.is_some(), until.is_some(), until.unwrap_or(0), now)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok && result->Ok_0 is Some) == (
        now >= 0 && lease >= 1 && outcome is None && (*old(until) is None || now >= (*old(until))->Some_0)
        && now as int + lease as int <= i64::MAX as int && *old(generation) < i64::MAX
    ),
    (result is Ok && result->Ok_0 is Some) ==> (
        *final(generation) as int == *old(generation) as int + 1
        && *final(generation) == result->Ok_0->Some_0.generation
        && *final(claimed_at) == Some(now)
        && *final(until) == Some(result->Ok_0->Some_0.until_ms)
        && result->Ok_0->Some_0.until_ms as int == now as int + lease as int
        && now < result->Ok_0->Some_0.until_ms
    ),
    !(result is Ok && result->Ok_0 is Some) ==> (
        *final(generation) == *old(generation) && *final(until) == *old(until)
        && *final(claimed_at) == *old(claimed_at)
    ),
    (result == Err(Refusal::Deadline)) == (now >= 0 && lease >= 1 && now as int + lease as int > i64::MAX as int),
))]
pub(crate) fn apply_claim(
    outcome: Option<Outcome>,
    claimed_at: &mut Option<i64>,
    until: &mut Option<i64>,
    generation: &mut i64,
    now: i64,
    lease: i64,
) -> Result<Option<Claim>, Refusal> {
    let grant = plan_claim(outcome.is_some(), *until, *generation, now, lease)?;
    if let Some(claim) = grant {
        *generation = claim.generation;
        *claimed_at = Some(now);
        *until = Some(claim.until_ms);
    }
    Ok(grant)
}

#[cfg(inventory_verus)]
verus! {
    spec fn page_lease_refusal(input: Input) -> Option<Refusal> {
        lease_refusal(
            input.identity_matches,
            input.observed_at_ms,
            input.claimed_at_ms is Some,
            input.lease_until_ms,
        )
    }

    spec fn page_admission_refusal(input: Input, marker: CursorMarker) -> Option<Refusal> {
        if input.done == input.digest_present || input.done != (input.token_len is None) {
            Some(Refusal::Shape)
        } else if input.token_len is Some && input.token_len->Some_0 > MAX_TOKEN_BYTES {
            Some(Refusal::TokenBytes)
        } else {
            match page_lease_refusal(input) {
                Some(refusal) => Some(refusal),
                None => if cursor_fenced(marker) { Some(Refusal::Stale) } else { None },
            }
        }
    }

    spec fn live_page(input: Input, marker: CursorMarker) -> bool {
        page_admission_refusal(input, marker) is None
        && (input.done || input.repeated || input.history_len < input.max_tokens)
        && (input.keep_ms is Some ==> input.keep_ms->Some_0 >= 1)
        && (input.done || input.repeated || input.keep_ms is None
            || (input.observed_at_ms as int + input.keep_ms->Some_0 as int <= i64::MAX as int
                && input.lease_until_ms->Some_0 < i64::MAX))
    }

    spec fn token_matches(input: Input, next: Option<Vec<u8>>) -> bool {
        match next {
            Some(bytes) => input.token_len == Some(bytes.len()),
            None => input.token_len is None,
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(
    prepared: Publication<A, E>[@ready, @r, @c, @t, @b],
    token: &strg Option<Vec<u8>>[@has_token],
    claimed_at: &mut Option<i64>,
    until: &mut Option<i64>,
    outcome: &strg Option<Outcome>[@settled],
    tokens: &strg usize[@old_tokens],
    bytes: &strg usize[@old_bytes]
) -> Result<{(Committed[r], A) | ready}, {E | !ready}>
    ensures token: Option<Vec<u8>>[if ready { c } else { has_token }],
            outcome: Option<Outcome>[if ready { !c } else { settled }],
            tokens: usize[if ready { t } else { old_tokens }],
            bytes: usize[if ready { b } else { old_bytes }]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match prepared {
        Publication::Rejected(error) => result == Err(error)
            && *final(token) == *old(token)
            && *final(claimed_at) == *old(claimed_at)
            && *final(until) == *old(until)
            && *final(outcome) == *old(outcome)
            && *final(tokens) == *old(tokens)
            && *final(bytes) == *old(bytes),
        Publication::Admitted(effects, admission) => result == Ok((effects.receipt, admission.children))
            && *final(token) == effects.next
            && *final(claimed_at) == effects.claimed_at_ms
            && *final(until) == effects.receipt.held_until_ms
            && *final(outcome) == effects.outcome
            && *final(tokens) == admission.tokens
            && *final(bytes) == admission.bytes,
    },
))]
pub(crate) fn publish_commit<A, E>(
    prepared: Publication<A, E>,
    token: &mut Option<Vec<u8>>,
    claimed_at: &mut Option<i64>,
    until: &mut Option<i64>,
    outcome: &mut Option<Outcome>,
    tokens: &mut usize,
    bytes: &mut usize,
) -> Result<(Committed, A), E> {
    let (effects, admission) = match prepared {
        Publication::Admitted(effects, admission) => (effects, admission),
        Publication::Rejected(error) => return Err(error),
    };
    *token = effects.next;
    *claimed_at = effects.claimed_at_ms;
    *until = effects.receipt.held_until_ms;
    *outcome = effects.outcome;
    *tokens = admission.tokens;
    *bytes = admission.bytes;
    Ok((effects.receipt, admission.children))
}

#[cfg(inventory_verus)]
verus! {
    fn live_cursor_fence_controls_page_and_settlement(
        marker: CursorMarker, done: bool, history_full: bool,
    ) {
        let mut claimed_at = Some(1);
        let mut until = Some(11);
        let mut outcome = None;
        let input = Input {
            done,
            token_len: if done { None } else { Some(0) },
            digest_present: !done,
            observed_at_ms: 2,
            claimed_at_ms: claimed_at,
            lease_until_ms: until,
            identity_matches: true,
            keep_ms: None,
            repeated: false,
            history_len: if history_full { 1 } else { 0 },
            max_tokens: 1,
        };
        let mut children = Vec::new();
        children.push(1_u8);
        let batch = bounded_children(children);
        assert(batch is Some);
        let Some(batch) = batch else { return; };
        let next = if done { None } else { Some(Vec::<u8>::new()) };
        let fenced = cursor_blocks_progress(marker);
        let digest = [0_u8; 32];
        let record = if done { None } else { Some((0_usize, digest)) };
        let page = plan_commit_with_children(&input, next, batch, marker, &record);
        assert((page is Ok) == (!fenced && (done || !history_full)));
        assert(fenced ==> page == Err(Refusal::Stale));
        assert(page is Ok ==> page->Ok_0.0.record == record);
        assert(page is Ok ==> page->Ok_0.1@.len() == 1 && page->Ok_0.1@[0] == 1);
        if fenced {
            assert_fenced_page_leaves_publication_unchanged(page);
        }
        let complete = apply_settlement_from_cursor(
            Outcome::Complete, marker, true, 2, &mut claimed_at, &mut until, &mut outcome,
        );
        if fenced {
            assert(complete == Err(Refusal::Stale));
            assert(claimed_at == Some(1) && until == Some(11) && outcome is None);
            let partial = apply_settlement_from_cursor(
                Outcome::Partial, marker, true, 2, &mut claimed_at, &mut until, &mut outcome,
            );
            assert(partial is Ok);
            assert(claimed_at is None && until is None && outcome == Some(Outcome::Partial));
        } else {
            assert(complete is Ok);
            assert(claimed_at is None && until is None && outcome == Some(Outcome::Complete));
        }
    }

    fn assert_fenced_page_leaves_publication_unchanged(
        page: Result<(PageUpdate, Vec<u8>), Refusal>,
    )
        requires page == Err(Refusal::Stale),
    {
        let Err(error) = page else { return; };
        let mut token = Some(Vec::<u8>::new());
        let mut claimed_at = Some(1);
        let mut until = Some(11);
        let mut outcome = None;
        let mut tokens = 0;
        let mut bytes = 1;
        let result = publish_commit(
            Publication::<Vec<u8>, Refusal>::Rejected(error),
            &mut token,
            &mut claimed_at,
            &mut until,
            &mut outcome,
            &mut tokens,
            &mut bytes,
        );
        assert(result == Err(Refusal::Stale));
        assert(token is Some && token->Some_0@.len() == 0);
        assert(claimed_at == Some(1) && until == Some(11) && outcome is None);
        assert(tokens == 0 && bytes == 1);
    }

    fn partial_commit_fence_rejects_completion(digest: [u8; 32]) {
        let mut history = Vec::new();
        let mut token = None;
        let mut claimed_at = Some(0);
        let mut until = Some(10);
        let mut outcome = None;
        let mut tokens = 0;
        let mut bytes = 2;
        let first = Input {
            done: false,
            token_len: Some(1),
            digest_present: true,
            observed_at_ms: 1,
            claimed_at_ms: claimed_at,
            lease_until_ms: until,
            identity_matches: true,
            keep_ms: Some(1),
            repeated: false,
            history_len: tokens,
            max_tokens: 1,
        };
        assert(history@.len() == first.history_len && !history@.contains(digest));
        let mut next = Vec::new();
        next.push(7_u8);
        let planned = plan_commit(first, Some(next), CursorMarker::Unmarked);
        assert(planned is Ok);
        let Ok(effects) = planned else { return; };
        assert(effects.outcome is None && effects.next is Some);
        history.push(digest);
        let prepared: Publication<(), Refusal> =
            Publication::Admitted(effects, Admission { children: (), tokens: 1, bytes: 35 });
        let published = publish_commit(
            prepared,
            &mut token,
            &mut claimed_at,
            &mut until,
            &mut outcome,
            &mut tokens,
            &mut bytes,
        );
        assert(published is Ok);
        let Ok((receipt, ())) = published else { return; };
        assert(!receipt.repeated && receipt.held_until_ms == until);
        assert(token is Some && token->Some_0@.len() == 1 && token->Some_0@[0] == 7);
        assert(claimed_at == Some(1) && until is Some && until->Some_0 > 10);
        assert(outcome is None && tokens == 1 && bytes == 35);

        let partial_input = Input {
            done: false,
            token_len: Some(0),
            digest_present: true,
            observed_at_ms: 2,
            claimed_at_ms: claimed_at,
            lease_until_ms: until,
            identity_matches: true,
            keep_ms: None,
            repeated: true,
            history_len: tokens,
            max_tokens: first.max_tokens,
        };
        assert(history@.len() == partial_input.history_len && history@[0] == digest);
        assert(partial_input.repeated == history@.contains(digest));
        let partial_result = plan_commit(partial_input, Some(vec![]), CursorMarker::Unmarked);
        assert(partial_result is Ok);
        let Ok(effects) = partial_result else { return; };
        assert(effects.outcome == Some(Outcome::Partial));
        assert(effects.next is None);

        let prepared: Publication<(), Refusal> =
            Publication::Admitted(effects, Admission { children: (), tokens, bytes: 34 });
        let published = publish_commit(
            prepared,
            &mut token,
            &mut claimed_at,
            &mut until,
            &mut outcome,
            &mut tokens,
            &mut bytes,
        );
        assert(published is Ok);
        let Ok((receipt, ())) = published else { return; };
        assert(receipt.repeated && receipt.held_until_ms is None);
        assert(token is None && claimed_at is None && until is None);
        assert(outcome == Some(Outcome::Partial));
        assert(tokens == 1 && bytes == 34);

        let completion = Input {
            done: true,
            token_len: None,
            digest_present: false,
            observed_at_ms: 3,
            claimed_at_ms: claimed_at,
            lease_until_ms: until,
            identity_matches: true,
            keep_ms: None,
            repeated: false,
            history_len: tokens,
            max_tokens: first.max_tokens,
        };
        let completion_result = plan_commit(completion, None, CursorMarker::Unmarked);
        assert(completion_result == Err(Refusal::Stale));
        let Err(error) = completion_result else { return; };

        let rejected = publish_commit(
            Publication::<(), Refusal>::Rejected(error),
            &mut token,
            &mut claimed_at,
            &mut until,
            &mut outcome,
            &mut tokens,
            &mut bytes,
        );
        assert(rejected == Err(Refusal::Stale));
        assert(token is None && claimed_at is None && until is None);
        assert(outcome == Some(Outcome::Partial));
        assert(tokens == 1 && bytes == 34);
        assert(history@.len() == tokens && history@[0] == digest);
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok && result->Ok_0 is Some) == (
        now >= 0 && lease >= 1 && !settled && (until is None || now >= until->Some_0)
        && now as int + lease as int <= i64::MAX as int && generation < i64::MAX
    ),
    (result is Ok && result->Ok_0 is Some) ==> (
        result->Ok_0->Some_0.generation as int == generation as int + 1
        && result->Ok_0->Some_0.until_ms as int == now as int + lease as int
    ),
    (result == Ok(None)) == (now >= 0 && lease >= 1 && now as int + lease as int <= i64::MAX as int
        && (settled || (until is Some && now < until->Some_0))),
    (result == Err(Refusal::Deadline)) == (now >= 0 && lease >= 1 && now as int + lease as int > i64::MAX as int),
))]
pub(crate) fn plan_claim(
    settled: bool,
    until: Option<i64>,
    generation: i64,
    now: i64,
    lease: i64,
) -> Result<Option<Claim>, Refusal> {
    if !clock_admissible(now) {
        return Err(Refusal::Clock);
    }
    if !lease_admissible(lease) {
        return Err(Refusal::Interval);
    }
    let Some(until_ms) = checked_sum(now, lease) else {
        return Err(Refusal::Deadline);
    };
    if !claim_admissible(settled, until.is_some(), until.unwrap_or(0), now) {
        return Ok(None);
    }
    let Some(present_generation) = next_generation(generation) else {
        return Err(Refusal::Generation);
    };
    Ok(Some(Claim {
        generation: present_generation,
        until_ms,
    }))
}

#[cfg_attr(flux, flux::sig(fn(action: Action[@r, @c]) -> (Option<Outcome[r]>[!c], Option<i64>)))]
#[cfg_attr(inventory_verus, verus_spec(projected => ensures
    projected == match action {
        Action::Finish(outcome) => (Some(outcome), None),
        Action::Hold(until) => (None, Some(until)),
        Action::Ready => (None, None),
    },
))]
fn project_action(action: Action) -> (Option<Outcome>, Option<i64>) {
    match action {
        Action::Finish(outcome) => (Some(outcome), None),
        Action::Hold(until) => (None, Some(until)),
        Action::Ready => (None, None),
    }
}

#[cfg_attr(flux, flux::sig(fn(input: Input[@d, @r, @p], next: Option<Vec<u8>>[@n], marker: CursorMarker[@blocked])
    -> Result<{Effects<Vec<u8>>[r, !d && !r] | !blocked}, Refusal>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> result->Ok_0.receipt.repeated == input.repeated,
    (result is Ok) ==> page_lease_refusal(input) is None,
    !token_matches(input, next) ==> result == Err(Refusal::Shape),
    (token_matches(input, next) && page_admission_refusal(input, marker) is Some) ==>
        result == Err(page_admission_refusal(input, marker)->Some_0),
    (result is Ok) ==> ((result->Ok_0.outcome is Some) == (input.done || input.repeated)),
    (result is Ok && input.repeated) ==> result->Ok_0.outcome == Some(Outcome::Partial),
    (result is Ok && input.done && !input.repeated) ==> result->Ok_0.outcome == Some(Outcome::Complete),
    (result is Ok && !input.done && !input.repeated) ==> result->Ok_0.next == next,
    (result is Ok && (input.done || input.repeated)) ==> (
        result->Ok_0.next is None && result->Ok_0.receipt.held_until_ms is None
    ),
    (result is Ok) ==> ((result->Ok_0.receipt.held_until_ms is Some) ==
        (!input.done && !input.repeated && input.keep_ms is Some)),
    (result is Ok && result->Ok_0.receipt.held_until_ms is Some) ==> (
        input.observed_at_ms < result->Ok_0.receipt.held_until_ms->Some_0
        && input.lease_until_ms->Some_0 < result->Ok_0.receipt.held_until_ms->Some_0
    ),
    (result is Ok) == (live_page(input, marker) && token_matches(input, next)),
    (result is Ok && !input.done && !input.repeated) ==> result->Ok_0.next is Some,
    (result is Ok) ==> result->Ok_0.claimed_at_ms == (
        if result->Ok_0.receipt.held_until_ms is Some { Some(input.observed_at_ms) } else { None }
    ),
))]
pub(crate) fn plan_commit(
    input: Input,
    next: Option<Vec<u8>>,
    marker: CursorMarker,
) -> Result<Effects<Vec<u8>>, Refusal> {
    if input.token_len.is_some() != next.is_some() {
        return Err(Refusal::Shape);
    }
    match (input.token_len, &next) {
        (Some(expected), Some(bytes)) if expected != bytes.len() => return Err(Refusal::Shape),
        _ => {}
    }
    let decision = decide(input, marker)?;
    let (outcome, held_until_ms) = project_action(decision.action);
    Ok(Effects {
        receipt: Committed {
            repeated: decision.repeated,
            held_until_ms,
        },
        outcome,
        next: if decision.record_digest { next } else { None },
        claimed_at_ms: if held_until_ms.is_some() {
            Some(input.observed_at_ms)
        } else {
            None
        },
    })
}

#[cfg_attr(flux, flux::sig(fn(
    input: &Input[@d, @r, @p], next: Option<Vec<u8>>, batch: ChildBatch<T>[@n], marker: CursorMarker[@blocked],
    candidate: &Option<(usize, [u8; 32])>[@recorded]
) -> Result<{(PageUpdate[r, !d && !r, !d && !r && recorded], Vec<T>[n]) | !blocked}, Refusal>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) == (live_page(*input, marker) && token_matches(*input, next)),
    !token_matches(*input, next) ==> result == Err(Refusal::Shape),
    (token_matches(*input, next) && page_admission_refusal(*input, marker) is Some) ==>
        result == Err(page_admission_refusal(*input, marker)->Some_0),
    (result is Ok) ==> (
        result->Ok_0.1 == batch.children
        && result->Ok_0.0.effects.receipt.repeated == input.repeated
        && result->Ok_0.0.effects.outcome == (if input.repeated { Some(Outcome::Partial) }
            else if input.done { Some(Outcome::Complete) } else { None })
        && result->Ok_0.0.effects.next == (if input.done || input.repeated { None } else { next })
        && result->Ok_0.0.record == (if input.done || input.repeated { None } else { *candidate })
        && result->Ok_0.0.effects.claimed_at_ms == (
            if result->Ok_0.0.effects.receipt.held_until_ms is Some { Some(input.observed_at_ms) } else { None }
        )
        && (result->Ok_0.0.effects.receipt.held_until_ms is Some) == (
            !input.done && !input.repeated && input.keep_ms is Some
        )
        && (result->Ok_0.0.effects.receipt.held_until_ms is Some ==> (
            input.observed_at_ms < result->Ok_0.0.effects.receipt.held_until_ms->Some_0
            && input.lease_until_ms->Some_0 < result->Ok_0.0.effects.receipt.held_until_ms->Some_0
        ))
    ),
))]
pub(crate) fn plan_commit_with_children<T>(
    input: &Input,
    next: Option<Vec<u8>>,
    batch: ChildBatch<T>,
    marker: CursorMarker,
    candidate: &Option<(usize, [u8; 32])>,
) -> Result<(PageUpdate, Vec<T>), Refusal> {
    let effects = plan_commit(*input, next, marker)?;
    let record = if effects.outcome.is_none() {
        *candidate
    } else {
        None
    };
    Ok((PageUpdate { effects, record }, batch.children))
}

#[cfg_attr(flux, flux::sig(fn(input: Input[@d, @r, @p], marker: CursorMarker[@blocked])
    -> Result<{Decision[r, !d && !r] | !blocked && d != p}, Refusal>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> result->Ok_0.repeated == input.repeated,
    (result is Ok) ==> page_lease_refusal(input) is None,
    (page_admission_refusal(input, marker) is Some) ==> result == Err(page_admission_refusal(input, marker)->Some_0),
    (result is Ok) ==> result->Ok_0.record_digest == !(input.done || input.repeated),
    (result is Ok && input.repeated) ==> (result->Ok_0.action is Finish && result->Ok_0.action->Finish_0 is Partial),
    (result is Ok && result->Ok_0.action is Finish) ==> ((result->Ok_0.action->Finish_0 is Partial) == input.repeated),
    (result is Ok && input.done && !input.repeated) ==> (result->Ok_0.action is Finish && result->Ok_0.action->Finish_0 is Complete),
    (result is Ok && !(input.done || input.repeated)) ==> !(result->Ok_0.action is Finish),
    (result is Ok && result->Ok_0.action is Hold) ==> (
        input.keep_ms is Some && !(input.done || input.repeated)
        && input.observed_at_ms < result->Ok_0.action->Hold_0
        && input.lease_until_ms->Some_0 < result->Ok_0.action->Hold_0
    ),
    (result is Ok && result->Ok_0.action is Ready) ==> (input.keep_ms is None && !(input.done || input.repeated)),
    (result is Err && result->Err_0 is HistoryLimit) ==> !(input.done || input.repeated),
    (result is Ok) == live_page(input, marker),
    (result is Ok) ==> input.done == (input.token_len is None),
))]
pub(crate) fn decide(input: Input, marker: CursorMarker) -> Result<Decision, Refusal> {
    if !continuation_shape(input.done, input.token_len.is_some(), input.digest_present) {
        return Err(Refusal::Shape);
    }
    if matches!(input.token_len, Some(len) if !token_within_bound(len, MAX_TOKEN_BYTES)) {
        return Err(Refusal::TokenBytes);
    }
    let current_until = live_until(
        input.identity_matches,
        input.observed_at_ms,
        input.claimed_at_ms,
        input.lease_until_ms,
    )?;
    if cursor_blocks_progress(marker) {
        return Err(Refusal::Stale);
    }
    if matches!(input.keep_ms, Some(keep) if !lease_admissible(keep)) {
        return Err(Refusal::Interval);
    }
    let terminal = terminal_of(input.done, input.repeated);
    let record_digest = records_continuation(terminal);
    if terminal {
        return Ok(Decision {
            action: Action::Finish(settlement_of(input.repeated)),
            repeated: input.repeated,
            record_digest,
        });
    }
    let action = if let Some(keep) = input.keep_ms {
        let fresh = match checked_sum(input.observed_at_ms, keep) {
            Some(fresh) => fresh,
            None => return Err(Refusal::Deadline),
        };
        let past = match checked_sum(current_until, 1) {
            Some(past) => past,
            None => return Err(Refusal::Deadline),
        };
        Action::Hold(later_of(fresh, past))
    } else {
        Action::Ready
    };
    if !history_has_room(input.history_len, input.max_tokens) {
        return Err(Refusal::HistoryLimit);
    }
    Ok(Decision {
        action,
        repeated: input.repeated,
        record_digest,
    })
}
