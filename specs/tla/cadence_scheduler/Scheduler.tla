---------------------------- MODULE Scheduler ----------------------------
(***************************************************************************)
(* Model of crates/engine/src/cadence/scheduler.rs (Scheduler) together    *)
(* with the serve loop in crates/engine/src/cadence/serve.rs that drives   *)
(* it. Each Rust step is one TLA+ action; the environment clock            *)
(* (serve.rs:12 Environment::now, serve.rs:15 sleep_until) is modelled by  *)
(* Tick and SleepUntilDue. Profile run outcomes are nondeterministic.      *)
(***************************************************************************)
EXTENDS Naturals, Integers, Sequences, FiniteSets, TLC

CONSTANTS
  Profiles,   \* set of profile indices (MAX_PROFILES in Rust, scheduler.rs:5)
  Interval,   \* sweep interval in ms (interval_ms, scheduler.rs:91)
  MaxNow,     \* bound on environment ticks (model-checking only)
  MaxPasses   \* bound on passes started (model-checking only; CONSTRAINT)

ASSUME Interval \in Nat \ {0}                  \* interval_millis rejects 0 (scheduler.rs:206)
\* Model-only restriction: KeyOf encodes the profile as one digit. Rust profiles
\* are 0-based indices 0..n-1 with 1 <= n <= 64 (check_profiles, scheduler.rs:212-217).
ASSUME Profiles # {} /\ Profiles \subseteq 1..9

VARIABLES
  now,         \* environment clock (Millis)
  phase,       \* "Idle" | "Pass" | "Retry" | "Stopped"  (enum Phase, scheduler.rs:82-87)
  idleDue,     \* Phase::Idle { due }                  (scheduler.rs:84)
  nextDue,     \* Pass.next_due                         (scheduler.rs:61)
  passes,      \* Scheduler.passes                      (scheduler.rs:93)
  order,       \* Pass.order (sequence of profiles)     (scheduler.rs:59)
  cursor,      \* Pass.cursor, 1-based index into order (scheduler.rs:60)
  deferred,    \* Scheduler.deferred (top-level)        (scheduler.rs:96)
  progressed,  \* Pass.progressed                       (scheduler.rs:63)
  retryProfile,\* Phase::Retry { profile }              (scheduler.rs:85)
  last         \* Scheduler.last_completed; -1 = None   (scheduler.rs:92)

vars == <<now, phase, idleDue, nextDue, passes, order, cursor, deferred,
          progressed, retryProfile, last>>

Phases == {"Idle", "Pass", "Retry", "Stopped"}

TimeBound == MaxNow + (MaxPasses + 1) * Interval

\* Stalest-first sort key: (last_completed, profile) with None < Some
\* (scheduler.rs:196-200). Encoded as an integer; profiles are < 10.
KeyOf(l, p) == (l[p] + 1) * 10 + p

RECURSIVE SortRec(_, _)
SortRec(S, l) ==
  IF S = {} THEN <<>>
  ELSE LET p == CHOOSE q \in S : \A r \in S : KeyOf(l, q) <= KeyOf(l, r)
       IN <<p>> \o SortRec(S \ {p}, l)

Stalest(l) == SortRec(Profiles, l)

\* scheduler.rs:193-196 wake_owner removes the FIRST occurrence of `profile`
\* from deferred (Vec::remove at position). Requires p \in deferred (guarded).
RemoveFirst(s, p) ==
  LET idx == CHOOSE i \in 1..Len(s) : s[i] = p IN
  SubSeq(s, 1, idx - 1) \o SubSeq(s, idx + 1, Len(s))

TypeOK ==
  /\ now \in 0..TimeBound
  /\ phase \in Phases
  /\ idleDue \in 0..TimeBound
  /\ nextDue \in 0..TimeBound
  /\ passes \in 0..(MaxPasses + 1)
  /\ order \in Seq(Profiles)
  /\ cursor \in 1..(Len(order) + 2)
  /\ deferred \in Seq(Profiles)
  /\ progressed \in BOOLEAN
  /\ retryProfile \in Profiles
  /\ last \in [Profiles -> -1..TimeBound]

Init ==
  /\ now = 0
  /\ phase = "Idle"                     \* Scheduler::seeded (scheduler.rs:110-115)
  /\ idleDue = 0                        \* Idle { due: now }
  /\ nextDue = 0
  /\ passes = 0
  /\ order = <<>>
  /\ cursor = 1
  /\ deferred = <<>>
  /\ progressed = FALSE
  /\ retryProfile = CHOOSE p \in Profiles : TRUE
  /\ last = [p \in Profiles |-> -1]     \* seeded freshness simplified to "never"

(* ---- clock (environment) ------------------------------------------------ *)

Tick ==                                  \* Environment::now advancing (serve.rs:12; read at serve.rs:51,57,70)
  /\ now < MaxNow
  /\ now' = now + 1
  /\ UNCHANGED <<phase, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

(* ---- scheduler transitions ---------------------------------------------- *)

\* scheduler.rs:169-172 (Idle, now >= due) + start_pass scheduler.rs:185-194.
\* Rust calls start_pass and then loops in next_action (scheduler.rs:118-124).
StartPass ==
  /\ phase = "Idle"
  /\ now >= idleDue
  /\ phase' = "Pass"
  /\ passes' = passes + 1                       \* saturating_add, scheduler.rs:186
  /\ order' = Stalest(last)                     \* scheduler.rs:188
  /\ cursor' = 1
  /\ nextDue' = now + Interval                  \* scheduler.rs:190 (pass START + interval)
  /\ deferred' = <<>>
  /\ progressed' = FALSE
  /\ UNCHANGED <<now, idleDue, retryProfile, last>>

\* scheduler.rs:168 (Idle, now < due) -> Action::Sleep{until}; serve.rs:62-66
\* sleeps and, on Wake::Elapsed, the clock reaches `until`.
SleepUntilDue ==
  /\ phase = "Idle"
  /\ now < idleDue
  /\ now' = idleDue
  /\ UNCHANGED <<phase, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

\* scheduler.rs:174 (Pass, cursor has a profile) -> Action::Run{profile};
\* serve.rs:67-70 runs it and calls record. The four record() arms follow.
RunGuard == phase = "Pass" /\ cursor <= Len(order)

\* scheduler.rs:140-145: Completed sets progressed and last_completed[p] = now.
CompleteRun ==
  /\ RunGuard
  /\ LET p == order[cursor] IN
     /\ cursor' = cursor + 1                    \* scheduler.rs:138
     /\ progressed' = TRUE
     /\ last' = [last EXCEPT ![p] = now]
     /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, order, deferred,
                     retryProfile>>

\* scheduler.rs:146: Failed sets progressed only.
FailRun ==
  /\ RunGuard
  /\ cursor' = cursor + 1
  /\ progressed' = TRUE
  /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, order, deferred,
                 retryProfile, last>>

\* scheduler.rs:147: NotOwner appends the profile to deferred.
NotOwnerRun ==
  /\ RunGuard
  /\ LET p == order[cursor] IN
     /\ cursor' = cursor + 1
     /\ deferred' = Append(deferred, p)
     /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, order, progressed,
                     retryProfile, last>>

\* scheduler.rs:148: Interrupted moves the phase to Stopped.
InterruptRun ==
  /\ RunGuard
  /\ cursor' = cursor + 1
  /\ phase' = "Stopped"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, deferred, progressed,
                 retryProfile, last>>

\* scheduler.rs:71-79 (requeue_deferred returns true) via scheduler.rs:176.
\* Taken only when cursor is exhausted, some profile progressed, and deferred
\* is non-empty. deferred is moved into order (mem::take) and progressed resets.
RequeueDeferred ==
  /\ phase = "Pass"
  /\ cursor > Len(order)
  /\ progressed
  /\ deferred # <<>>
  /\ order' = deferred
  /\ cursor' = 1
  /\ progressed' = FALSE
  /\ deferred' = <<>>
  /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, last, retryProfile>>

\* scheduler.rs:175-178: pass exhausted and requeue_deferred() returned false
\* -> phase = Idle{ due: pass.next_due }. Deferred work is dropped if no
\* progress was made in the round.
EndPass ==
  /\ phase = "Pass"
  /\ cursor > Len(order)
  /\ ~(progressed /\ deferred # <<>>)
  /\ phase' = "Idle"
  /\ idleDue' = nextDue
  /\ UNCHANGED <<now, nextDue, passes, order, cursor, deferred, progressed,
                 retryProfile, last>>

\* scheduler.rs:153-155 request_stop, called from serve.rs:54-56 (stop flag)
\* and serve.rs:63-65 (sleep woke with Wake::Stop). Any non-Stopped phase.
RequestStop ==
  /\ phase # "Stopped"
  /\ phase' = "Stopped"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

\* scheduler.rs:186-198 wake_owner: an ownership hint for a deferred profile
\* arrives before the due time. The environment supplies a specific profile
\* (serve.rs:73 wait_for_owner); modeled non-deterministically over deferred.
\* Removes that profile from deferred (first occurrence) and enters
\* Phase::Retry { profile, due: idleDue }.
WakeOwnerWith(p) ==
  /\ phase = "Idle"
  /\ now < idleDue
  /\ Len(deferred) > 0
  /\ p \in {deferred[i] : i \in 1..Len(deferred)}
  /\ phase' = "Retry"
  /\ retryProfile' = p
  /\ deferred' = RemoveFirst(deferred, p)
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, progressed, last>>

WakeOwner == \E p \in Profiles : WakeOwnerWith(p)

\* scheduler.rs:216 step in Retry emits Action::Run{profile}; serve.rs:71 runs
\* retry_profile and calls record. The three record() arms follow (135-149).
RetryGuard == phase = "Retry"

\* scheduler.rs:143-147: Completed sets last[profile]=now and phase=Idle{due}.
RetryComplete ==
  /\ RetryGuard
  /\ phase' = "Idle"
  /\ idleDue' = idleDue
  /\ last' = [last EXCEPT ![retryProfile] = now]
  /\ UNCHANGED <<now, nextDue, passes, order, cursor, deferred, progressed,
                 retryProfile>>

\* scheduler.rs:144-145 + 153-155: Interrupted moves to Stopped (record sets
\* phase=Idle{due} first, then request_stop overwrites with Stopped).
RetryInterrupt ==
  /\ RetryGuard
  /\ phase' = "Stopped"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

\* scheduler.rs:143: Failed leaves phase=Idle{due}, no other change.
RetryFail ==
  /\ RetryGuard
  /\ phase' = "Idle"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

\* scheduler.rs:167 (Stopped => Action::Stop) and serve.rs:58-61 return.
Done ==
  /\ phase = "Stopped"
  /\ UNCHANGED vars

Next ==
  \/ Tick
  \/ StartPass
  \/ SleepUntilDue
  \/ CompleteRun
  \/ FailRun
  \/ NotOwnerRun
  \/ InterruptRun
  \/ RequeueDeferred
  \/ EndPass
  \/ WakeOwner
  \/ RetryComplete
  \/ RetryInterrupt
  \/ RetryFail
  \/ RequestStop
  \/ Done

Spec == Init /\ [][Next]_vars
  /\ WF_vars(StartPass)
  /\ WF_vars(SleepUntilDue)

(* ---- invariants and properties ------------------------------------------ *)

\* No two passes overlap: a fresh pass only starts from Idle (structural in
\* the enum, scheduler.rs:82-87, checked here as an action property).
NoOverlap == [][(passes' > passes) => phase = "Idle"]_vars

\* Pass counter is monotonic (scheduler.rs:186 saturating_add).
PassesMonotonic == [][passes' >= passes]_vars

\* Stopped is absorbing (scheduler.rs:153-155; no transition leaves it).
StoppedAbsorbing == [][phase = "Stopped" => phase' = "Stopped"]_vars

\* Stalest-first is established when a pass starts (scheduler.rs:196-200).
StalestFirstAtStart ==
  [][(passes' = passes + 1) =>
       \A i \in 1..(Len(order') - 1) :
         KeyOf(last', order'[i]) < KeyOf(last', order'[i + 1])]_vars

\* A fresh pass visits each configured profile; deferred rounds may be shorter.
FreshPassContainsAllProfiles ==
  [][(passes' = passes + 1) =>
       /\ Len(order') = Cardinality(Profiles)
       /\ {order'[i] : i \in 1..Len(order')} = Profiles]_vars

\* A pass's order is a duplicate-free sequence of profiles (cursor walks it once).
PassOrderDistinct ==
  phase = "Pass" =>
    \A i, j \in 1..Len(order) : i # j => order[i] # order[j]

CursorInRange ==
  phase = "Pass" => cursor \in 1..(Len(order) + 1)

\* Everything deferred in this round was already visited in this round.
DeferredFromProcessed ==
  phase = "Pass" =>
    \A k \in 1..Len(deferred) :
      \E i \in 1..(cursor - 1) : order[i] = deferred[k]

\* Liveness (bounded): while Idle and below the pass bound, the scheduler
\* eventually leaves Idle (a pass starts, or it is stopped).
LivenessPassStarts ==
  [](((phase = "Idle") /\ (passes < MaxPasses)) => <>(phase # "Idle"))

PassBound == passes <= MaxPasses

\* ---- Candidate property (not part of the main cfg) -----------------------
\* Intended-spacing reading: after the scheduler goes Idle, every profile
\* completed in this run should be at least Interval after its completion.
\* The code instead measures Interval from pass START (scheduler.rs:190), and
\* cadence.rs:153-240 pins that pass-start cadence (starts at 0,100,200; overrun
\* starts at once; missed intervals not replayed). So this is a stricter contract
\* than the code's, not a defect the tests contradict.
NextDueNotBeforeCompletion ==
  (phase = "Idle") =>
    \A p \in Profiles : (last[p] >= 0) => (idleDue >= last[p] + Interval)

\* ---- Reachability probes (cfg expects these VIOLATED; proves non-vacuity) -
ProbeStopped == phase # "Stopped"
\* A round that was requeued has fewer than |Profiles| entries (deferred is a
\* strict subset of the processed round, since at least one entry progressed).
\* A fresh pass always has all of them. (The earlier probe matched a fresh pass
\* start and so did not prove the requeue path reachable.)
ProbeRequeued == ~(phase = "Pass" /\ Len(order) < Cardinality(Profiles))
ProbeDeferredPending == ~(phase = "Pass" /\ progressed /\ deferred # <<>>)

=============================================================================
