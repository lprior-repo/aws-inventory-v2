---- MODULE AssessmentIntake ----
EXTENDS FiniteSets, Naturals

CONSTANTS Producers, Pages, Writes, Capacity

Stages == {"held", "committed"}

VARIABLES reservations, committed, acked, failed, accepted, pending, persisted, drained, cancel, cancelledPending, report, writers
state == <<reservations, committed, acked, failed, accepted, pending, persisted, drained, cancel, cancelledPending, report>>
vars == <<state, writers>>

Init ==
  /\ writers = {}
  /\ reservations = {}
  /\ committed = {}
  /\ acked = {}
  /\ failed = {}
  /\ accepted = {}
  /\ pending = {}
  /\ persisted = {}
  /\ drained = {}
  /\ cancel = FALSE
  /\ cancelledPending = FALSE
  /\ report = "none"

Reserve(p, k) ==
  /\ p \in Producers
  /\ k \in Pages
  /\ \A r \in reservations : r[1] # p
  /\ failed = {}
  /\ report = "none"
  /\ ~cancel
  /\ k \notin committed \cup acked \cup failed
  /\ \A r \in reservations : r[2] # k
  /\ Cardinality(reservations) < Capacity
  /\ reservations' = reservations \cup {<<p, k, "held">>}
  /\ UNCHANGED <<committed, acked, failed, accepted, pending, persisted, drained, cancel, cancelledPending, report>>

AcceptWrite(w) ==
  /\ w \in Writes
  /\ \E r \in reservations : r[3] = "held" /\ r[2] = w
  /\ report = "none"
  /\ ~cancel
  /\ w \notin accepted
  /\ accepted' = accepted \cup {w}
  /\ pending' = pending \cup {w}
  /\ UNCHANGED <<reservations, committed, acked, failed, persisted, drained, cancel, cancelledPending, report>>

CommitSuccess(p, k) ==
  /\ p \in Producers
  /\ k \in Pages
  /\ <<p, k, "held">> \in reservations
  /\ k \in pending
  /\ report = "none"
  /\ ~cancel
  /\ k \notin committed \cup acked \cup failed
  /\ reservations' = (reservations \ {<<p, k, "held">>}) \cup {<<p, k, "committed">>}
  /\ committed' = committed \cup {k}
  /\ writers' = writers \cup {p}
  /\ pending' = pending \ {k}
  /\ persisted' = persisted \cup {k}
  /\ UNCHANGED <<acked, failed, accepted, drained, cancel, cancelledPending, report>>

CommitFailure(p, k) ==
  /\ p \in Producers
  /\ k \in Pages
  /\ <<p, k, "held">> \in reservations
  /\ k \in pending
  /\ report = "none"
  /\ ~cancel
  /\ k \notin committed \cup acked \cup failed
  /\ reservations' = reservations \ {<<p, k, "held">>}
  /\ failed' = failed \cup {k}
  /\ UNCHANGED <<committed, acked, accepted, pending, persisted, drained, cancel, cancelledPending, report>>

Acknowledge(p, k) ==
  /\ p \in Producers
  /\ k \in Pages
  /\ <<p, k, "committed">> \in reservations
  /\ report = "none"
  /\ ~cancel
  /\ k \in committed
  /\ k \notin acked
  /\ k \notin failed
  /\ reservations' = reservations \ {<<p, k, "committed">>}
  /\ acked' = acked \cup {k}
  /\ UNCHANGED <<committed, failed, accepted, pending, persisted, drained, cancel, cancelledPending, report>>

DrainWrite(w) ==
  /\ w \in pending
  /\ report = "none"
  /\ (cancel \/ w \in failed)
  /\ pending' = pending \ {w}
  /\ drained' = drained \cup {w}
  /\ UNCHANGED <<reservations, committed, acked, failed, accepted, persisted, cancel, cancelledPending, report>>

Cancel ==
  /\ report = "none"
  /\ ~cancel
  /\ cancel' = TRUE
  /\ cancelledPending' = (reservations # {} /\ pending # {})
  /\ reservations' = {}
  /\ UNCHANGED <<committed, acked, failed, accepted, pending, persisted, drained, report>>

ReportSuccess ==
  /\ report = "none"
  /\ ~cancel
  /\ failed = {}
  /\ reservations = {}
  /\ pending = {}
  /\ acked = Pages
  /\ report' = "success"
  /\ UNCHANGED <<reservations, committed, acked, failed, accepted, pending, persisted, drained, cancel, cancelledPending>>

ReportFailure ==
  /\ report = "none"
  /\ ~cancel
  /\ failed # {}
  /\ reservations = {}
  /\ pending = {}
  /\ report' = "failed"
  /\ UNCHANGED <<reservations, committed, acked, failed, accepted, pending, persisted, drained, cancel, cancelledPending>>

ReportCancelled ==
  /\ report = "none"
  /\ cancel
  /\ reservations = {}
  /\ pending = {}
  /\ report' = "cancelled"
  /\ UNCHANGED <<reservations, committed, acked, failed, accepted, pending, persisted, drained, cancel, cancelledPending>>

TerminalStutter ==
  /\ report # "none"
  /\ UNCHANGED vars

Other ==
  \/ \E p \in Producers, k \in Pages : Reserve(p, k) \/ CommitFailure(p, k) \/ Acknowledge(p, k)
  \/ \E w \in Writes : AcceptWrite(w) \/ DrainWrite(w)
  \/ Cancel
  \/ ReportSuccess
  \/ ReportFailure
  \/ ReportCancelled
  \/ TerminalStutter
Next ==
  \/ \E p \in Producers, k \in Pages : CommitSuccess(p, k)
  \/ (Other /\ UNCHANGED writers)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ writers \subseteq Producers
  /\ reservations \subseteq Producers \times Pages \times Stages
  /\ committed \subseteq Pages
  /\ acked \subseteq Pages
  /\ failed \subseteq Pages
  /\ accepted \subseteq Writes
  /\ pending \subseteq Writes
  /\ persisted \subseteq Writes
  /\ drained \subseteq Writes
  /\ cancel \in BOOLEAN
  /\ cancelledPending \in BOOLEAN
  /\ report \in {"none", "success", "failed", "cancelled"}

ReservationsBounded ==
  /\ Cardinality(reservations) <= Capacity
  /\ Cardinality({r[2] : r \in reservations}) = Cardinality(reservations)
  /\ Cardinality({r[1] : r \in reservations}) = Cardinality(reservations)

HeldReservationFresh ==
  \A r \in reservations : r[3] = "held" => r[2] \notin committed \cup acked \cup failed

CommittedReservationHeld ==
  \A r \in reservations : r[3] = "committed" => r[2] \in committed /\ r[2] \notin acked /\ r[2] \notin failed

AckOnlyAfterCommit == acked \subseteq committed /\ committed = persisted

CommittedAndFailedExclusive == committed \cap failed = {}

AckedAndFailedExclusive == acked \cap failed = {}

WriteConservation ==
  /\ accepted = pending \cup persisted \cup drained
  /\ pending \cap persisted = {}
  /\ pending \cap drained = {}
  /\ persisted \cap drained = {}

PendingNeedsHeldOrCleanup ==
  \A w \in pending : cancel \/ w \in failed \/ (\E r \in reservations : r[3] = "held" /\ r[2] = w)

CancelReleasesReservations == cancel => reservations = {}

CancelAbsorbing == cancel => report = "none" \/ report = "cancelled"

CancelledPendingRecorded == cancelledPending => cancel

SuccessComplete ==
  report = "success" =>
    (acked = Pages /\ committed = Pages /\ failed = {} /\ pending = {} /\ reservations = {} /\ ~cancel /\ drained = {})

FailureGrounded ==
  report = "failed" => (failed # {} /\ reservations = {} /\ pending = {} /\ ~cancel)

CancelledDrained ==
  report = "cancelled" => (cancel /\ reservations = {} /\ pending = {})

TerminalQuiescent ==
  report # "none" => (reservations = {} /\ pending = {})

ReachedHappy == report = "success" /\ writers = Producers /\ acked = Pages /\ persisted = Writes

ReachedFailure == report = "failed" /\ failed # {}

ReachedEdge == report = "cancelled" /\ cancelledPending /\ pending = {} /\ drained # {}

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
