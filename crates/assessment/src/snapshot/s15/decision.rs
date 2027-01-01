#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! kernel_types {
    ($($item:tt)*) => { $($item)* };
}

#[cfg(inventory_verus)]
macro_rules! kernel_types {
    ($($item:tt)*) => { verus! { $($item)* } };
}

kernel_types! {
    pub const MAX_CURSOR_BYTES: usize = 65_536;
    pub const MAX_RETRIES: u8 = 3;
    pub const MAX_PAGES: usize = 64;
    pub const MAX_CHILDREN: usize = 4_096;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(terminal: bool, blocked: bool))]
    pub(crate) struct Progress {
        pub accepted_pages: usize,
        pub retries_remaining: u8,
        #[cfg_attr(flux, flux::field(bool[terminal]))]
        pub terminal: bool,
        #[cfg_attr(flux, flux::field(bool[blocked]))]
        pub blocked: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct CursorInput<'a> {
        pub cursor_matches: bool,
        pub done: bool,
        pub next_cursor_bytes: Option<usize>,
        pub next_digest: Option<[u8; 32]>,
        pub seen_digests: &'a [[u8; 32]],
    }

    pub(crate) struct ContinuationAdmission {
        digest: [u8; 32],
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct CursorDecision {
        pub cursor_matches: bool,
        pub done: bool,
        pub next_present: bool,
        pub digest_present: bool,
        pub valid: bool,
        pub next_seen: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(source_matches: bool, child_index: int, children_len: int))]
    pub(crate) struct ChildAdmission {
        #[cfg_attr(flux, flux::field(bool[source_matches]))]
        pub source_matches: bool,
        #[cfg_attr(flux, flux::field(usize[child_index]))]
        pub child_index: usize,
        #[cfg_attr(flux, flux::field(usize[children_len]))]
        pub children_len: usize,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum PageAction {
        SourceMismatch,
        CursorMismatch,
        InvalidShape,
        PageLimit,
        InvalidCursor,
        Retry,
        RetryExhausted,
        Continue,
        Complete,
        AlreadyFinished,
        Blocked,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(code: int))]
    pub enum ChildEvidence {
        #[cfg_attr(flux, flux::variant(ChildEvidence[0]))]
        Unknown,
        #[cfg_attr(flux, flux::variant(ChildEvidence[1]))]
        Partial,
        #[cfg_attr(flux, flux::variant(ChildEvidence[2]))]
        Verified,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(code: int))]
    pub enum ChildReadiness {
        #[cfg_attr(flux, flux::variant(ChildReadiness[0]))]
        Pending,
        #[cfg_attr(flux, flux::variant(ChildReadiness[1]))]
        Unknown,
        #[cfg_attr(flux, flux::variant(ChildReadiness[2]))]
        Partial,
        #[cfg_attr(flux, flux::variant(ChildReadiness[3]))]
        Ready,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(code: int))]
    pub(crate) enum ChildAction {
        #[cfg_attr(flux, flux::variant(ChildAction[0]))]
        Reject,
        #[cfg_attr(flux, flux::variant(ChildAction[1]))]
        Keep,
        #[cfg_attr(flux, flux::variant(ChildAction[2]))]
        MarkUnknown,
        #[cfg_attr(flux, flux::variant(ChildAction[3]))]
        MarkPartial,
        #[cfg_attr(flux, flux::variant(ChildAction[4]))]
        MarkReady,
        #[cfg_attr(flux, flux::variant(ChildAction[5]))]
        Duplicate,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn continuation_shape_valid_spec(
        done: bool,
        next_present: bool,
        digest_present: bool,
    ) -> bool {
        done != next_present && next_present == digest_present
    }

    pub(crate) closed spec fn next_cursor_valid_spec(present: bool, bytes: usize, seen: bool) -> bool {
        !present || (bytes > 0 && bytes <= MAX_CURSOR_BYTES && !seen)
    }

    pub(crate) closed spec fn continuation_digest_seen_spec(
        seen: Seq<[u8; 32]>,
        digest: [u8; 32],
    ) -> bool {
        exists|index: int| 0 <= index && index < seen.len() && (#[trigger] seen[index])@ =~= digest@
    }

    pub(crate) closed spec fn optional_digest_seen_spec(
        seen: Seq<[u8; 32]>,
        digest: Option<[u8; 32]>,
    ) -> bool {
        match digest {
            Some(value) => continuation_digest_seen_spec(seen, value),
            None => false,
        }
    }

    pub(crate) closed spec fn cursor_decision_spec(input: CursorInput<'_>) -> CursorDecision {
        let next_seen = optional_digest_seen_spec(input.seen_digests@, input.next_digest);
        CursorDecision {
            cursor_matches: input.cursor_matches,
            done: input.done,
            next_present: match input.next_cursor_bytes {
                Some(_) => true,
                None => false,
            },
            digest_present: match input.next_digest {
                Some(_) => true,
                None => false,
            },
            valid: match (input.next_cursor_bytes, input.next_digest) {
                (None, None) => true,
                (Some(bytes), Some(_)) => next_cursor_valid_spec(true, bytes, next_seen),
                _ => false,
            },
            next_seen,
        }
    }

    pub(crate) closed spec fn completion_valid_spec(progress: Progress) -> bool {
        progress.terminal && !progress.blocked
    }

    pub(crate) closed spec fn completion_is_ready_spec(
        progress: Progress,
        ready_children: usize,
        expected_children: usize,
        emitted: bool,
    ) -> bool {
        progress.terminal
            && !progress.blocked
            && ready_children == expected_children
            && !emitted
    }

    pub(crate) closed spec fn page_action_spec(
        progress: Progress,
        source_matches: bool,
        cursor: CursorDecision,
        verified: bool,
    ) -> PageAction {
        if progress.blocked {
            PageAction::Blocked
        } else if progress.terminal {
            PageAction::AlreadyFinished
        } else if !source_matches {
            PageAction::SourceMismatch
        } else if !cursor.cursor_matches {
            PageAction::CursorMismatch
        } else if !continuation_shape_valid_spec(cursor.done, cursor.next_present, cursor.digest_present) {
            PageAction::InvalidShape
        } else if progress.accepted_pages >= MAX_PAGES {
            PageAction::PageLimit
        } else if !cursor.valid {
            PageAction::InvalidCursor
        } else if !verified && progress.retries_remaining == 0 {
            PageAction::RetryExhausted
        } else if !verified {
            PageAction::Retry
        } else if cursor.done {
            PageAction::Complete
        } else if progress.accepted_pages >= MAX_PAGES - 1 {
            PageAction::PageLimit
        } else {
            PageAction::Continue
        }
    }

    pub(crate) closed spec fn page_decision_spec(
        progress: Progress,
        source_matches: bool,
        cursor: CursorInput<'_>,
        verified: bool,
    ) -> (PageAction, bool) {
        let decision = cursor_decision_spec(cursor);
        (page_action_spec(progress, source_matches, decision, verified), decision.next_seen)
    }

    pub(crate) closed spec fn page_transition_spec(
        progress: Progress,
        source_matches: bool,
        cursor: CursorInput<'_>,
        verified: bool,
    ) -> (PageAction, bool, Progress) {
        let (action, next_seen) = page_decision_spec(progress, source_matches, cursor, verified);
        (action, next_seen, transition_page_spec(progress, action))
    }

    pub(crate) closed spec fn admitted_digest_spec(admission: ContinuationAdmission) -> [u8; 32] {
        admission.digest
    }

    pub(crate) closed spec fn committed_history_spec(
        seen: Seq<[u8; 32]>,
        admission: Option<ContinuationAdmission>,
    ) -> Seq<[u8; 32]> {
        match admission {
            Some(entry) => seen.push(admitted_digest_spec(entry)),
            None => seen,
        }
    }

    pub(crate) closed spec fn invalidate_progress_spec(progress: Progress) -> Progress {
        Progress {
            terminal: false,
            blocked: true,
            ..progress
        }
    }

    pub(crate) closed spec fn transition_page_spec(progress: Progress, action: PageAction) -> Progress {
        if progress.blocked
            || action == PageAction::Blocked
            || (action == PageAction::AlreadyFinished && progress.terminal)
        {
            progress
        } else if action == PageAction::Retry
            && !progress.terminal
            && progress.retries_remaining > 0
        {
            Progress {
                retries_remaining: (progress.retries_remaining - 1) as u8,
                ..progress
            }
        } else if action == PageAction::Continue
            && !progress.terminal
            && progress.accepted_pages < MAX_PAGES - 1
        {
            Progress {
                accepted_pages: (progress.accepted_pages + 1) as usize,
                retries_remaining: MAX_RETRIES,
                ..progress
            }
        } else if action == PageAction::Complete
            && !progress.terminal
            && progress.accepted_pages < MAX_PAGES
        {
            Progress {
                accepted_pages: (progress.accepted_pages + 1) as usize,
                retries_remaining: MAX_RETRIES,
                terminal: true,
                ..progress
            }
        } else {
            invalidate_progress_spec(progress)
        }
    }

    pub(crate) closed spec fn child_update_admitted_spec(admission: ChildAdmission) -> bool {
        admission.source_matches && admission.child_index < admission.children_len
    }

    pub(crate) closed spec fn update_readiness_spec(
        prior: ChildReadiness,
        evidence: ChildEvidence,
    ) -> ChildReadiness {
        match evidence {
            ChildEvidence::Verified => ChildReadiness::Ready,
            ChildEvidence::Partial => {
                if prior == ChildReadiness::Ready {
                    ChildReadiness::Ready
                } else {
                    ChildReadiness::Partial
                }
            },
            ChildEvidence::Unknown => {
                if prior == ChildReadiness::Pending {
                    ChildReadiness::Unknown
                } else {
                    prior
                }
            },
        }
    }

    pub(crate) closed spec fn child_action_spec(
        admission: ChildAdmission,
        already_ready: bool,
        evidence: ChildEvidence,
    ) -> ChildAction {
        if !child_update_admitted_spec(admission) {
            ChildAction::Reject
        } else if already_ready {
            match evidence {
                ChildEvidence::Verified => ChildAction::Duplicate,
                ChildEvidence::Unknown | ChildEvidence::Partial => ChildAction::Keep,
            }
        } else {
            match evidence {
                ChildEvidence::Unknown => ChildAction::MarkUnknown,
                ChildEvidence::Partial => ChildAction::MarkPartial,
                ChildEvidence::Verified => ChildAction::MarkReady,
            }
        }
    }

    pub(crate) closed spec fn child_update_transition_spec(
        admission: ChildAdmission,
        prior: ChildReadiness,
        evidence: ChildEvidence,
    ) -> (ChildAction, ChildReadiness) {
        let action = child_action_spec(admission, prior == ChildReadiness::Ready, evidence);
        (
            action,
            if action == ChildAction::Reject {
                prior
            } else {
                update_readiness_spec(prior, evidence)
            },
        )
    }

    pub(crate) closed spec fn transition_readiness_spec(
        prior: ChildReadiness,
        action: ChildAction,
    ) -> ChildReadiness {
        match (prior, action) {
            (ChildReadiness::Ready, _) | (_, ChildAction::MarkReady) => ChildReadiness::Ready,
            (_, ChildAction::MarkPartial) => ChildReadiness::Partial,
            (ChildReadiness::Pending, ChildAction::MarkUnknown) => ChildReadiness::Unknown,
            _ => prior,
        }
    }
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            accepted_pages: 0,
            retries_remaining: MAX_RETRIES,
            terminal: false,
            blocked: false,
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(done: bool, next_present: bool, digest_present: bool) -> bool[done != next_present && next_present == digest_present]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == continuation_shape_valid_spec(done, next_present, digest_present),
))]
pub(crate) fn continuation_shape_valid(
    done: bool,
    next_present: bool,
    digest_present: bool,
) -> bool {
    done != next_present && next_present == digest_present
}

#[cfg_attr(flux, flux::sig(fn(present: bool, bytes: usize, seen: bool) -> bool[!present || (0 < bytes && bytes <= 65536 && !seen)]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == next_cursor_valid_spec(present, bytes, seen),
))]
pub(crate) fn next_cursor_valid(present: bool, bytes: usize, seen: bool) -> bool {
    !present || (bytes > 0 && bytes <= MAX_CURSOR_BYTES && !seen)
}

macro_rules! digest_equality {
    ($($byte:literal),+ $(,)?) => {
        #[cfg_attr(inventory_verus, verus_spec(equal => ensures
            equal == ($((left[$byte] == right[$byte]))&&+),
        ))]
        fn digest_equal(left: &[u8; 32], right: &[u8; 32]) -> bool {
            $((left[$byte] == right[$byte]))&+
        }
    };
}

digest_equality!(
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31,
);

macro_rules! history_scan {
    (
        [$($signature:tt)*] [$returned:ident => $($post:tt)*]
        [$($init:tt)*]
        while [$($condition:tt)*]
        invariant [$($invariants:tt)*]
        decreases [$($decrease:tt)*]
        {
            [$($read:tt)*]
            if [$($matches:tt)*] {
                proof { $($hit:tt)* }
                [$($on_hit:tt)*]
            }
            proof { $($advance:tt)* }
            [$($step:tt)*]
        }
        proof { $($miss:tt)* }
        [$($result:tt)*]
    ) => {
        #[cfg(inventory_verus)]
        verus! {
            $($signature)* -> ($returned: bool)
                ensures $($post)*,
            {
                $($init)*
                while $($condition)*
                    invariant $($invariants)*
                    decreases $($decrease)*,
                {
                    $($read)*
                    if $($matches)* {
                        proof { $($hit)* }
                        $($on_hit)*
                    }
                    proof { $($advance)* }
                    $($step)*
                }
                proof { $($miss)* }
                $($result)*
            }
        }

        #[cfg(not(inventory_verus))]
        $($signature)* -> bool {
            $($init)*
            while $($condition)* {
                $($read)*
                if $($matches)* {
                    $($on_hit)*
                }
                $($step)*
            }
            $($result)*
        }
    };
}

history_scan! {
    [pub(crate) fn continuation_digest_seen(seen: &[[u8; 32]], digest: [u8; 32])]
    [found => found == continuation_digest_seen_spec(seen@, digest)]
    [let mut index = 0_usize;]
    while [index < seen.len()]
    invariant [
        index <= seen@.len(),
        forall|position: int| 0 <= position && position < index as int
            ==> !((#[trigger] seen@[position])@ =~= digest@),
    ]
    decreases [seen@.len() - index]
    {
        [let Some(entry) = seen.get(index) else { return false; };]
        if [digest_equal(entry, &digest)] {
            proof {
                assert(seen@[index as int] == *entry);
                assert(continuation_digest_seen_spec(seen@, digest));
            }
            [return true;]
        }
        proof {
            assert(seen@[index as int] == *entry);
            assert forall|position: int| 0 <= position && position < index as int + 1
                implies !((#[trigger] seen@[position])@ =~= digest@) by {
                if position < index as int {
                    assert(!(seen@[position]@ =~= digest@));
                } else {
                    assert(position == index as int);
                    assert(!(seen@[position]@ =~= digest@));
                }
            }
        }
        [index = index.saturating_add(1);]
    }
    proof {
        assert(index == seen@.len());
        assert(!continuation_digest_seen_spec(seen@, digest));
    }
    [false]
}

#[cfg_attr(inventory_verus, verus_spec(found => ensures
    found == optional_digest_seen_spec(seen@, *digest),
))]
pub(crate) fn optional_digest_seen(seen: &[[u8; 32]], digest: &Option<[u8; 32]>) -> bool {
    match *digest {
        Some(value) => continuation_digest_seen(seen, value),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == cursor_decision_spec(*input),
))]
pub(crate) fn cursor_decision(input: &CursorInput<'_>) -> CursorDecision {
    let next_seen = optional_digest_seen(input.seen_digests, &input.next_digest);
    let valid = match (input.next_cursor_bytes, input.next_digest) {
        (None, None) => true,
        (Some(bytes), Some(_)) => next_cursor_valid(true, bytes, next_seen),
        _ => false,
    };
    CursorDecision {
        cursor_matches: input.cursor_matches,
        done: input.done,
        next_present: input.next_cursor_bytes.is_some(),
        digest_present: input.next_digest.is_some(),
        valid,
        next_seen,
    }
}

#[cfg_attr(flux, flux::sig(fn(progress: Progress) -> bool[progress.terminal && !progress.blocked]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == completion_valid_spec(progress),
))]
pub(crate) fn completion_valid(progress: Progress) -> bool {
    progress.terminal && !progress.blocked
}

#[cfg_attr(flux, flux::sig(fn(progress: Progress, ready_children: usize, expected_children: usize, emitted: bool) -> bool[progress.terminal && !progress.blocked && ready_children == expected_children && !emitted]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == completion_is_ready_spec(progress, ready_children, expected_children, emitted),
))]
pub(crate) fn completion_is_ready(
    progress: Progress,
    ready_children: usize,
    expected_children: usize,
    emitted: bool,
) -> bool {
    progress.terminal && !progress.blocked && ready_children == expected_children && !emitted
}

#[cfg_attr(flux, flux::sig(
    fn(progress: Progress, ready: usize, expected: usize, emitted: &strg bool[@previous]) ->
        bool[progress.terminal && !progress.blocked && ready == expected && !previous]
    ensures emitted: bool[previous || (progress.terminal && !progress.blocked && ready == expected)]
))]
#[cfg_attr(inventory_verus, verus_spec(taken => ensures
    taken == completion_is_ready_spec(progress, ready_children, expected_children, *old(emitted)),
    *final(emitted) == (*old(emitted) || taken),
))]
#[inline]
pub(crate) fn take_completion(
    progress: Progress,
    ready_children: usize,
    expected_children: usize,
    emitted: &mut bool,
) -> bool {
    if completion_is_ready(progress, ready_children, expected_children, *emitted) {
        *emitted = true;
        true
    } else {
        false
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.0 == page_action_spec(
            progress,
            source_matches,
            cursor_decision_spec(*cursor),
            verified,
        ),
        result.1 == cursor_decision_spec(*cursor).next_seen,
    ))]
pub(crate) fn page_decision(
    progress: Progress,
    source_matches: bool,
    cursor: &CursorInput<'_>,
    verified: bool,
) -> (PageAction, bool) {
    let inner_cursor = cursor_decision(cursor);
    (
        page_action(progress, source_matches, inner_cursor, verified),
        inner_cursor.next_seen,
    )
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == page_transition_spec(progress, source_matches, cursor, verified),
    result.0 == PageAction::Continue ==> cursor.next_digest.is_some() && !result.1
        && !continuation_digest_seen_spec(cursor.seen_digests@, cursor.next_digest.unwrap())
        && result.2.accepted_pages == progress.accepted_pages + 1
        && result.2.accepted_pages < MAX_PAGES,
))]
pub(crate) fn page_transition(
    progress: Progress,
    source_matches: bool,
    cursor: CursorInput<'_>,
    verified: bool,
) -> (PageAction, bool, Progress) {
    let (action, next_seen) = page_decision(progress, source_matches, &cursor, verified);
    (action, next_seen, transition_page(progress, action))
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result.0, result.1, result.2) == page_transition_spec(progress, source_matches, cursor, verified),
    result.3.is_some() == (result.0 == PageAction::Continue),
    result.3.is_some() ==> cursor.next_digest == Some(admitted_digest_spec(result.3.unwrap()))
        && !continuation_digest_seen_spec(cursor.seen_digests@, admitted_digest_spec(result.3.unwrap()))
        && result.2.accepted_pages == progress.accepted_pages + 1
        && result.2.accepted_pages < MAX_PAGES,
    result.3.is_some() && cursor.seen_digests@.len() == progress.accepted_pages
        ==> committed_history_spec(cursor.seen_digests@, result.3).len() == result.2.accepted_pages,
))]
pub(crate) fn prepare_page_transition(
    progress: Progress,
    source_matches: bool,
    cursor: CursorInput<'_>,
    verified: bool,
) -> (PageAction, bool, Progress, Option<ContinuationAdmission>) {
    let (action, next_seen, next) = page_transition(progress, source_matches, cursor, verified);
    let admission = match (action, cursor.next_digest) {
        (PageAction::Continue, Some(digest)) => Some(ContinuationAdmission { digest }),
        _ => None,
    };
    (action, next_seen, next, admission)
}

#[cfg_attr(inventory_verus, verus_spec(_result => ensures
    final(history)@ == committed_history_spec(old(history)@, admission),
    admission.is_some() ==> final(history)@.len() == old(history)@.len() + 1,
))]
#[inline]
pub(crate) fn commit_page_history(
    history: &mut Vec<[u8; 32]>,
    admission: Option<ContinuationAdmission>,
) {
    if let Some(entry) = admission {
        history.push(entry.digest);
    }
}

#[cfg_attr(inventory_verus, verus_spec(action => ensures
    action == page_action_spec(progress, source_matches, cursor, verified),
))]
pub(crate) fn page_action(
    progress: Progress,
    source_matches: bool,
    cursor: CursorDecision,
    verified: bool,
) -> PageAction {
    if progress.blocked {
        PageAction::Blocked
    } else if progress.terminal {
        PageAction::AlreadyFinished
    } else if !source_matches {
        PageAction::SourceMismatch
    } else if !cursor.cursor_matches {
        PageAction::CursorMismatch
    } else if !continuation_shape_valid(cursor.done, cursor.next_present, cursor.digest_present) {
        PageAction::InvalidShape
    } else if progress.accepted_pages >= MAX_PAGES {
        PageAction::PageLimit
    } else if !cursor.valid {
        PageAction::InvalidCursor
    } else if !verified {
        if progress.retries_remaining == 0 {
            PageAction::RetryExhausted
        } else {
            PageAction::Retry
        }
    } else if cursor.done {
        PageAction::Complete
    } else if progress.accepted_pages >= MAX_PAGES - 1 {
        PageAction::PageLimit
    } else {
        PageAction::Continue
    }
}

#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next == transition_page_spec(progress, action),
))]
pub(crate) fn transition_page(progress: Progress, action: PageAction) -> Progress {
    if progress.blocked
        || matches!(action, PageAction::Blocked)
        || (matches!(action, PageAction::AlreadyFinished) && progress.terminal)
    {
        progress
    } else if matches!(action, PageAction::Retry)
        && !progress.terminal
        && progress.retries_remaining > 0
    {
        Progress {
            retries_remaining: progress.retries_remaining.saturating_sub(1),
            ..progress
        }
    } else if matches!(action, PageAction::Continue)
        && !progress.terminal
        && progress.accepted_pages < MAX_PAGES - 1
    {
        Progress {
            accepted_pages: progress.accepted_pages.saturating_add(1),
            retries_remaining: MAX_RETRIES,
            ..progress
        }
    } else if matches!(action, PageAction::Complete)
        && !progress.terminal
        && progress.accepted_pages < MAX_PAGES
    {
        Progress {
            accepted_pages: progress.accepted_pages.saturating_add(1),
            retries_remaining: MAX_RETRIES,
            terminal: true,
            ..progress
        }
    } else {
        invalidate_progress(progress)
    }
}

#[cfg_attr(flux, flux::sig(fn(admission: &ChildAdmission) -> bool[admission.source_matches && admission.child_index < admission.children_len]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == child_update_admitted_spec(*admission),
))]
pub(crate) fn child_update_admitted(admission: &ChildAdmission) -> bool {
    admission.source_matches && admission.child_index < admission.children_len
}

#[cfg_attr(flux, flux::sig(
    fn(ChildReadiness[@prior], ChildEvidence[@evidence]) ->
        ChildReadiness[if prior == 3 || evidence == 2 { 3 }
            else { if evidence == 1 { 2 } else { if prior == 0 { 1 } else { prior } } }]
))]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next == update_readiness_spec(prior, evidence),
))]
pub(crate) fn update_readiness(prior: ChildReadiness, evidence: ChildEvidence) -> ChildReadiness {
    let action = match evidence {
        ChildEvidence::Unknown => ChildAction::MarkUnknown,
        ChildEvidence::Partial => ChildAction::MarkPartial,
        ChildEvidence::Verified => ChildAction::MarkReady,
    };
    transition_readiness(prior, action)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == child_update_transition_spec(admission, prior, evidence),
))]
pub(crate) fn child_update_transition(
    admission: ChildAdmission,
    prior: ChildReadiness,
    evidence: ChildEvidence,
) -> (ChildAction, ChildReadiness) {
    let action = child_action(&admission, matches!(prior, ChildReadiness::Ready), evidence);
    let next = if matches!(action, ChildAction::Reject) {
        prior
    } else {
        update_readiness(prior, evidence)
    };
    (action, next)
}

#[cfg_attr(inventory_verus, verus_spec(action => ensures
    action == child_action_spec(*admission, already_ready, evidence),
    !admission.source_matches ==> action == ChildAction::Reject,
    admission.source_matches && admission.child_index >= admission.children_len ==> action == ChildAction::Reject,
    admission.source_matches && admission.child_index < admission.children_len && already_ready ==> action == ChildAction::Duplicate || action == ChildAction::Keep,
    admission.source_matches && admission.child_index < admission.children_len && !already_ready && evidence == ChildEvidence::Verified ==> action == ChildAction::MarkReady,
    admission.source_matches && admission.child_index < admission.children_len && !already_ready && evidence == ChildEvidence::Partial ==> action == ChildAction::MarkPartial,
    admission.source_matches && admission.child_index < admission.children_len && !already_ready && evidence == ChildEvidence::Unknown ==> action == ChildAction::MarkUnknown,
))]
pub(crate) fn child_action(
    admission: &ChildAdmission,
    already_ready: bool,
    evidence: ChildEvidence,
) -> ChildAction {
    if !child_update_admitted(admission) {
        ChildAction::Reject
    } else if already_ready {
        match evidence {
            ChildEvidence::Verified => ChildAction::Duplicate,
            ChildEvidence::Unknown | ChildEvidence::Partial => ChildAction::Keep,
        }
    } else {
        match evidence {
            ChildEvidence::Unknown => ChildAction::MarkUnknown,
            ChildEvidence::Partial => ChildAction::MarkPartial,
            ChildEvidence::Verified => ChildAction::MarkReady,
        }
    }
}

#[cfg_attr(flux, flux::sig(
    fn(ChildReadiness[@prior], ChildAction[@action]) ->
        ChildReadiness[if prior == 3 || action == 4 { 3 }
            else { if action == 3 { 2 } else { if prior == 0 && action == 2 { 1 } else { prior } } }]
))]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next == transition_readiness_spec(prior, action),
    prior == ChildReadiness::Ready ==> next == ChildReadiness::Ready,
    prior != ChildReadiness::Ready && action == ChildAction::MarkReady ==> next == ChildReadiness::Ready,
    prior != ChildReadiness::Ready && action == ChildAction::MarkPartial ==> next == ChildReadiness::Partial,
    prior == ChildReadiness::Pending && action == ChildAction::MarkUnknown ==> next == ChildReadiness::Unknown,
))]
pub(crate) fn transition_readiness(prior: ChildReadiness, action: ChildAction) -> ChildReadiness {
    match action {
        ChildAction::MarkReady => ChildReadiness::Ready,
        ChildAction::MarkPartial => match prior {
            ChildReadiness::Ready => ChildReadiness::Ready,
            ChildReadiness::Pending | ChildReadiness::Unknown | ChildReadiness::Partial => {
                ChildReadiness::Partial
            }
        },
        ChildAction::MarkUnknown => match prior {
            ChildReadiness::Pending => ChildReadiness::Unknown,
            ChildReadiness::Unknown | ChildReadiness::Partial | ChildReadiness::Ready => prior,
        },
        ChildAction::Reject | ChildAction::Keep | ChildAction::Duplicate => prior,
    }
}

#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next == invalidate_progress_spec(progress),
    next.blocked && !next.terminal,
    next.accepted_pages == progress.accepted_pages,
    next.retries_remaining == progress.retries_remaining,
))]
pub(crate) fn invalidate_progress(progress: Progress) -> Progress {
    Progress {
        terminal: false,
        blocked: true,
        ..progress
    }
}

#[cfg(inventory_verus)]
verus! {
    fn accept_first_continuation(history: &mut Vec<[u8; 32]>, digest: [u8; 32]) -> (next: Progress)
        requires old(history)@.len() == 0,
        ensures
            final(history)@ =~= seq![digest],
            next.accepted_pages == 1 && !next.terminal && !next.blocked,
    {
        let (action, seen, next, admission) = prepare_page_transition(
            Progress { accepted_pages: 0, retries_remaining: MAX_RETRIES, terminal: false, blocked: false },
            true,
            CursorInput {
                cursor_matches: true,
                done: false,
                next_cursor_bytes: Some(6),
                next_digest: Some(digest),
                seen_digests: history.as_slice(),
            },
            true,
        );
        assert(action == PageAction::Continue && !seen);
        commit_page_history(history, admission);
        next
    }

    fn two_pages_lead_to_one_completion(digest: [u8; 32]) {
        let mut history = Vec::new();
        let first = accept_first_continuation(&mut history, digest);
        let mut emitted = false;
        let early = take_completion(first, 2, 2, &mut emitted);
        assert(!early && !emitted);
        let (action, seen, finished, admission) = prepare_page_transition(
            first,
            true,
            CursorInput {
                cursor_matches: true,
                done: true,
                next_cursor_bytes: None,
                next_digest: None,
                seen_digests: history.as_slice(),
            },
            true,
        );
        assert(action == PageAction::Complete && !seen);
        assert(finished.accepted_pages == 2 && finished.terminal && !finished.blocked);
        commit_page_history(&mut history, admission);
        assert(history@ =~= seq![digest]);

        let first_child = ChildAdmission { source_matches: true, child_index: 0, children_len: 2 };
        let second_child = ChildAdmission { child_index: 1, ..first_child };
        let (_, ready) = child_update_transition(first_child, ChildReadiness::Pending, ChildEvidence::Verified);
        let (action, unknown) = child_update_transition(second_child, ChildReadiness::Pending, ChildEvidence::Unknown);
        assert(action == ChildAction::MarkUnknown && unknown == ChildReadiness::Unknown);
        let ready_count = if matches!(ready, ChildReadiness::Ready) { 1 } else { 0 };
        let not_ready = take_completion(finished, ready_count, 2, &mut emitted);
        assert(!not_ready && !emitted);
        let (action, verified) = child_update_transition(second_child, unknown, ChildEvidence::Verified);
        assert(action == ChildAction::MarkReady);
        let ready_count = if matches!(verified, ChildReadiness::Ready) { ready_count + 1 } else { ready_count };
        let first_take = take_completion(finished, ready_count, 2, &mut emitted);
        assert(first_take && emitted);
        let second_take = take_completion(finished, ready_count, 2, &mut emitted);
        assert(!second_take && emitted);
        let replay = transition_page(finished, PageAction::AlreadyFinished);
        assert(replay == finished);
    }

    fn last_page_slot_is_reserved_for_completion(digest: [u8; 32]) {
        let progress = Progress {
            accepted_pages: MAX_PAGES - 1,
            retries_remaining: MAX_RETRIES,
            terminal: false,
            blocked: false,
        };
        let history = Vec::<[u8; 32]>::new();
        let (action, _, rejected, admission) = prepare_page_transition(
            progress,
            true,
            CursorInput {
                cursor_matches: true,
                done: false,
                next_cursor_bytes: Some(1),
                next_digest: Some(digest),
                seen_digests: history.as_slice(),
            },
            true,
        );
        assert(action == PageAction::PageLimit && admission.is_none());
        assert(rejected.blocked && !rejected.terminal);
        assert(rejected.accepted_pages == MAX_PAGES - 1);
        let (action, _, finished, admission) = prepare_page_transition(
            progress,
            true,
            CursorInput {
                cursor_matches: true,
                done: true,
                next_cursor_bytes: None,
                next_digest: None,
                seen_digests: history.as_slice(),
            },
            true,
        );
        assert(action == PageAction::Complete && admission.is_none());
        assert(finished.accepted_pages == MAX_PAGES && finished.terminal);
    }

    fn repeated_cursor_cannot_complete(digest: [u8; 32]) {
        let mut history = Vec::new();
        let first = accept_first_continuation(&mut history, digest);
        assert(history@[0] == digest);
        assert(continuation_digest_seen_spec(history@, digest));
        let (action, repeated, rejected, admission) = prepare_page_transition(
            first,
            true,
            CursorInput {
                cursor_matches: true,
                done: false,
                next_cursor_bytes: Some(6),
                next_digest: Some(digest),
                seen_digests: history.as_slice(),
            },
            true,
        );
        assert(repeated && action == PageAction::InvalidCursor);
        assert(rejected.blocked && !rejected.terminal && rejected.accepted_pages == 1);
        commit_page_history(&mut history, admission);
        assert(history@ =~= seq![digest]);
        let (action, _, blocked, _) = prepare_page_transition(
            rejected,
            true,
            CursorInput {
                cursor_matches: true,
                done: true,
                next_cursor_bytes: None,
                next_digest: None,
                seen_digests: history.as_slice(),
            },
            true,
        );
        assert(action == PageAction::Blocked);
        let mut emitted = false;
        let taken = take_completion(blocked, 0, 0, &mut emitted);
        assert(!taken && !emitted);
    }
}
