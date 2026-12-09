use vstd::prelude::*;
verus! {

#[derive(PartialEq, Eq)]
enum Phase { Begin, Read, Finish, Delete, Ack, Done, Failed }

struct State {
    tombstone: bool,
    phase: Phase,
    opened: bool,
    finished: bool,
    applied: bool,
    confirmed: bool,
    ack_attempt: bool,
}

enum Receipt { Ok, Failed, AppliedUnconfirmed }

spec fn init(tombstone: bool) -> State {
    State {
        tombstone, phase: if tombstone { Phase::Delete } else { Phase::Begin },
        opened: false, finished: false, applied: false, confirmed: false, ack_attempt: false,
    }
}

spec fn next(s: State, outcome: Receipt) -> State {
    match s.phase {
        Phase::Begin => if outcome == Receipt::Ok { State { phase: Phase::Read, opened: true, ..s } }
                        else { State { phase: Phase::Failed, ..s } },
        Phase::Read => State { phase: if outcome == Receipt::Ok { Phase::Finish } else { Phase::Failed }, ..s },
        Phase::Finish => if outcome == Receipt::Ok { State { phase: Phase::Delete, finished: true, ..s } }
                         else { State { phase: Phase::Failed, ..s } },
        Phase::Delete => match outcome {
            Receipt::Ok => State { phase: Phase::Ack, applied: true, confirmed: true, ..s },
            Receipt::AppliedUnconfirmed => State { phase: Phase::Failed, applied: true, ..s },
            Receipt::Failed => State { phase: Phase::Failed, ..s },
        },
        Phase::Ack => State {
            phase: if outcome == Receipt::Ok { Phase::Done } else { Phase::Failed },
            ack_attempt: true, ..s
        },
        _ => s,
    }
}

spec fn inv(s: State) -> bool {
    (!s.ack_attempt || s.confirmed)
    && (s.phase != Phase::Ack || s.confirmed)
    && (!s.confirmed || s.applied)
    && (s.tombstone || (!(s.phase == Phase::Delete || s.applied) || s.finished))
    && (!s.tombstone || !s.opened)
    && (!s.finished || s.opened)
    && (!s.tombstone || !(s.phase == Phase::Begin || s.phase == Phase::Read || s.phase == Phase::Finish))
    && (!matches!(s.phase, Phase::Read | Phase::Finish) || s.opened)
    && (s.phase != Phase::Delete || !s.ack_attempt)
    && (s.phase != Phase::Delete || !s.confirmed)
    && (!matches!(s.phase, Phase::Begin | Phase::Read | Phase::Finish) || !s.confirmed)
}

proof fn establish(tombstone: bool)
    ensures inv(init(tombstone))
{}

proof fn preserve(s: State, receipt: Receipt)
    requires inv(s)
    ensures inv(next(s, receipt))
{}

proof fn unconfirmed_receipt_never_requests_ack(s: State)
    requires inv(s), s.phase == Phase::Delete
    ensures
        next(s, Receipt::AppliedUnconfirmed).applied,
        !next(s, Receipt::AppliedUnconfirmed).confirmed,
        !next(s, Receipt::AppliedUnconfirmed).ack_attempt
{}

}
fn main() {}
