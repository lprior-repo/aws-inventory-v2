---- MODULE ClaimLatch ----
(*
Bounded scheduler decision model:
  crates/sweep/src/execution/scheduler.rs:
  try_claim snapshots generation at issue; record_claim remembers it on an
  empty receipt when no page completed or another page remains; productive
  completion changes work_version, preventing the empty latch. The next
  turn refreshes a latch carrying a stale generation.
  run requests a final probe after the last in-flight page settles; try_claim
  bypasses only the empty latch, not failure, capacity or may_claim.
One spare page may complete during the empty receipt, plus one last-page
drain and one sibling publication. A completion during the claim that
leaves no page in flight is not modeled. No clock, 250 ms recheck, queue ordering, or store effects are proved.
*)
EXTENDS Naturals

CONSTANTS CaptureAtIssue, ProbeWhenDrained, KeepOverlapLatch

VARIABLES pc, generation, issueGeneration, emptyAt, available,
          active, ready, finalUsed, terminalClaim, exitedWithoutProbe, overlap, workChanged

vars == <<pc, generation, issueGeneration, emptyAt, available, active,
          ready, finalUsed, terminalClaim, exitedWithoutProbe, overlap, workChanged>>

Init ==
    /\ pc = "Top"
    /\ generation = 0
    /\ issueGeneration = 0
    /\ emptyAt = 0
    /\ available = TRUE
    /\ active = TRUE
    /\ ready = FALSE
    /\ finalUsed = FALSE
    /\ terminalClaim = FALSE
    /\ exitedWithoutProbe = FALSE
    /\ overlap = FALSE
    /\ workChanged = FALSE

Issue ==
    /\ pc = "Decide"
    /\ (available \/ (~active /\ ~finalUsed /\ ProbeWhenDrained))
    /\ pc' = "Claiming"
    /\ issueGeneration' = generation
    /\ terminalClaim' = (~active /\ ~finalUsed)
    /\ overlap' = FALSE
    /\ workChanged' = FALSE
    /\ UNCHANGED <<generation, emptyAt, available, active, ready, finalUsed,
                    exitedWithoutProbe>>

ReadStore ==
    /\ pc = "Claiming"
    /\ pc' = IF ready THEN "Accepted" ELSE "EmptyReceipt"
    /\ finalUsed' = (finalUsed \/ terminalClaim)
    /\ UNCHANGED <<generation, issueGeneration, emptyAt, available, active,
                    ready, terminalClaim, exitedWithoutProbe, overlap, workChanged>>

PublishSibling ==
    /\ pc = "EmptyReceipt"
    /\ generation = 0
    /\ generation' = 1
    /\ ready' = TRUE
    /\ UNCHANGED <<pc, issueGeneration, emptyAt, available, active, finalUsed,
                    terminalClaim, exitedWithoutProbe, overlap, workChanged>>

OverlapReceipt(productive) ==
    /\ pc = "EmptyReceipt"
    /\ active
    /\ ~overlap
    /\ overlap' = TRUE
    /\ workChanged' = productive
    /\ ready' = (ready \/ productive)
    /\ UNCHANGED <<pc, generation, issueGeneration, emptyAt, available, active,
                    finalUsed, terminalClaim, exitedWithoutProbe>>

RecordEmpty ==
    /\ pc = "EmptyReceipt"
    /\ pc' = "Top"
    /\ available' = (workChanged \/ (overlap /\ ~KeepOverlapLatch))
    /\ emptyAt' = IF CaptureAtIssue THEN issueGeneration ELSE generation
    /\ UNCHANGED <<generation, issueGeneration, active, ready, finalUsed,
                    terminalClaim, exitedWithoutProbe, overlap, workChanged>>

Refresh ==
    /\ pc = "Top"
    /\ pc' = "Decide"
    /\ available' = (available \/ emptyAt # generation)
    /\ UNCHANGED <<generation, issueGeneration, emptyAt, active, ready,
                    finalUsed, terminalClaim, exitedWithoutProbe, overlap, workChanged>>

DrainLast(expires) ==
    /\ pc = "Decide"
    /\ active
    /\ ~available
    /\ pc' = "Top"
    /\ active' = FALSE
    /\ ready' = (ready \/ expires)
    /\ UNCHANGED <<generation, issueGeneration, emptyAt, available, finalUsed,
                    terminalClaim, exitedWithoutProbe, overlap, workChanged>>

Exit ==
    /\ pc = "Decide"
    /\ ~active
    /\ ~available
    /\ (finalUsed \/ ~ProbeWhenDrained)
    /\ pc' = "Done"
    /\ exitedWithoutProbe' = ~finalUsed
    /\ UNCHANGED <<generation, issueGeneration, emptyAt, available, active,
                    ready, finalUsed, terminalClaim, overlap, workChanged>>

Terminal ==
    /\ pc \in {"Accepted", "Done"}
    /\ UNCHANGED vars

Next ==
    \/ Issue \/ ReadStore \/ PublishSibling \/ RecordEmpty \/ Refresh
    \/ OverlapReceipt(FALSE) \/ OverlapReceipt(TRUE)
    \/ DrainLast(FALSE) \/ DrainLast(TRUE) \/ Exit \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ pc \in {"Top", "Decide", "Claiming", "EmptyReceipt", "Accepted", "Done"}
    /\ generation \in 0..1
    /\ issueGeneration \in 0..1
    /\ emptyAt \in 0..1
    /\ available \in BOOLEAN /\ active \in BOOLEAN /\ ready \in BOOLEAN
    /\ finalUsed \in BOOLEAN /\ terminalClaim \in BOOLEAN
    /\ exitedWithoutProbe \in BOOLEAN
    /\ overlap \in BOOLEAN /\ workChanged \in BOOLEAN

OverlapRespectsWorkVersion ==
    (pc = "Decide" /\ active /\ overlap /\ generation = issueGeneration)
    => available = workChanged

StaleReceiptReopens ==
    pc = "Decide" /\ generation # issueGeneration /\ ready => available

NoExitWithoutProbe == ~exitedWithoutProbe

NoExitWithReady == pc = "Done" => ~ready
====
