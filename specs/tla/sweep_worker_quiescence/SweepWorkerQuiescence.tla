----------------------- MODULE SweepWorkerQuiescence -----------------------
(*
Model of the account-worker quiescence / termination protocol in
crates/sweep/src/execution/draining/parallel/activity.rs (Activity) as driven by
crates/sweep/src/execution/draining.rs (run_worker) and
crates/sweep/src/execution/draining/parallel.rs (run_active).

Per worker, one pass of Activity::settle (activity.rs:32-53) is:
  Start      enable the Notified future, then run the work   (activity.rs:37-39)
  Lookup     scheduler claim against the shared page queue   (scheduler.rs:44-93)
  Process    a claimed page is in flight                     (scheduler.rs:86-88)
  Commit     page commit; children become queue items        (page.rs:486-520)
  Notify     page_committed -> notify_waiters               (draining.rs:129-133)
  Leave      Activity::leave: active--, done = (active==0)  (activity.rs:43, 62-73)
  Sleep      biased select: executor cancelled, or changed  (activity.rs:47-51)
  Reenter    Activity::reenter: no-op if done, else active++ (activity.rs:52, 75-89)

A worker loops Lookup/Process/Commit/Notify until a Lookup finds nothing
(scheduler breaks when in_flight is empty and the last claim was empty), then
leaves. Leaving the last worker sets done and (activity.rs:44) notifies.

Simplifications (see README.md): one page in flight per worker; a commit either
spawns 0 or 1 child page or none (continuation pages are modelled as children);
no lease expiry, no slice budget, no errors/panics; cancellation is an
environment action that is only enabled when CancelEnabled is TRUE.

Notify semantics modelled on tokio 1.54 Notify::notify_waiters: it wakes exactly
the waiters that are registered at the moment of the call (a Notified that was
enable()d, or polled, and not yet completed) and stores no permit. A waiter
registered after the call is not woken. Registration is consumed when a Notified
completes.

Two switches exist only so that the mutants in README.md can be produced in a
scratch copy: RegisterEarly (TRUE = code order) and NotifyOnDone (TRUE = code).
*)
EXTENDS Naturals, FiniteSets

CONSTANTS
    Workers,        \* worker ordinals, e.g. {1, 2}
    Q0,             \* pages in the queue at start
    S0,             \* total child pages that may ever be spawned
    CancelEnabled,  \* may the executor be cancelled
    RegisterEarly,  \* TRUE: Notified enabled before the work (code, activity.rs:37-39)
    NotifyOnDone    \* TRUE: last leaver calls notify_waiters (code, activity.rs:43-44)

VARIABLES
    pc,         \* per-worker program counter
    active,     \* Activity.state.active
    done,       \* Activity.state.done
    q,          \* pages available in the shared queue
    kids,       \* per-worker children produced by the page in flight
    spawns,     \* child pages still allowed to be spawned
    reg,        \* per-worker: Notified registered with Notify and not yet completed
    notif,      \* per-worker: Notified has been woken and not yet consumed
    cancelled   \* executor cancellation flag (engine limiter execution.rs:16, 26)

vars == <<pc, active, done, q, kids, spawns, reg, notif, cancelled>>

Capacity == Cardinality(Workers)

Pcs == {"Start", "PreReg", "Lookup", "Process", "Commit", "Notify",
        "Leave", "Sleep", "Reenter", "Exit"}

\* Workers that are counted in Activity.state.active: they have not yet left.
Counted == {"Start", "PreReg", "Lookup", "Process", "Commit", "Notify", "Leave"}

Terminated == \A w \in Workers : pc[w] = "Exit"

Init ==
    /\ pc = [w \in Workers |-> "Start"]
    /\ active = Capacity                      \* activity.rs:20, 24 (Activity::new)
    /\ done = FALSE                           \* activity.rs:21
    /\ q = Q0
    /\ kids = [w \in Workers |-> 0]
    /\ spawns = S0
    /\ reg = [w \in Workers |-> FALSE]
    /\ notif = [w \in Workers |-> FALSE]
    /\ cancelled = FALSE

\* ---- Work pass of one settle() ------------------------------------------

\* activity.rs:37-39 Notified created and enabled before the work future runs.
Start(w) ==
    /\ pc[w] = "Start"
    /\ pc' = [pc EXCEPT ![w] = "Lookup"]
    /\ reg' = (IF RegisterEarly THEN [reg EXCEPT ![w] = TRUE] ELSE reg)
    /\ UNCHANGED <<active, done, q, kids, spawns, notif, cancelled>>

\* Mutant-only path (RegisterEarly = FALSE): registration after the last lookup.
PreReg(w) ==
    /\ pc[w] = "PreReg"
    /\ pc' = [pc EXCEPT ![w] = "Leave"]
    /\ reg' = [reg EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<active, done, q, kids, spawns, notif, cancelled>>

\* scheduler.rs:56-60 / draining.rs:163-176 may_claim is false once cancelled;
\* otherwise a non-empty queue yields one page to this worker.
Claim(w) ==
    /\ pc[w] = "Lookup"
    /\ ~cancelled
    /\ q > 0
    /\ q' = q - 1
    /\ pc' = [pc EXCEPT ![w] = "Process"]
    /\ UNCHANGED <<active, done, kids, spawns, reg, notif, cancelled>>

\* scheduler.rs:86 queue_empty set by an empty claim; scheduler.rs:121-123 break.
EmptyLookup(w) ==
    /\ pc[w] = "Lookup"
    /\ (cancelled \/ q = 0)
    /\ pc' = [pc EXCEPT ![w] = IF RegisterEarly THEN "Leave" ELSE "PreReg"]
    /\ UNCHANGED <<active, done, q, kids, spawns, reg, notif, cancelled>>

\* page.rs:486-520 page processing; the child count is chosen nondeterministically.
Process(w) ==
    /\ pc[w] = "Process"
    /\ \E k \in {0, 1} :
          /\ k <= spawns
          /\ kids' = [kids EXCEPT ![w] = k]
          /\ spawns' = spawns - k
    /\ pc' = [pc EXCEPT ![w] = "Commit"]
    /\ UNCHANGED <<active, done, q, reg, notif, cancelled>>

\* page.rs:486-520 commit: children become visible in the queue atomically.
\* page.rs:38 work_available = children || (!done && next none).
Commit(w) ==
    /\ pc[w] = "Commit"
    /\ q' = q + kids[w]
    /\ kids' = [kids EXCEPT ![w] = 0]
    /\ pc' = [pc EXCEPT ![w] = IF kids[w] > 0 THEN "Notify" ELSE "Lookup"]
    /\ UNCHANGED <<active, done, spawns, reg, notif, cancelled>>

\* draining.rs:129-133 -> activity.rs:28-30 page_committed -> notify_waiters.
\* Wakes every currently registered waiter, stores no permit.
Notify(w) ==
    /\ pc[w] = "Notify"
    /\ notif' = [v \in Workers |-> notif[v] \/ reg[v]]
    /\ reg' = [v \in Workers |-> FALSE]
    /\ pc' = [pc EXCEPT ![w] = "Lookup"]
    /\ UNCHANGED <<active, done, q, kids, spawns, cancelled>>

\* activity.rs:43 leave(); 62-73: active--, done = (active == 0).
\* activity.rs:44 notify_waiters on the done path (only when NotifyOnDone).
Leave(w) ==
    /\ pc[w] = "Leave"
    /\ active' = active - 1
    /\ done' = (active = 1)
    /\ pc' = [pc EXCEPT ![w] = IF active = 1 THEN "Exit" ELSE "Sleep"]
    /\ reg' = (IF (active = 1 /\ NotifyOnDone) THEN [v \in Workers |-> FALSE] ELSE reg)
    /\ notif' = (IF (active = 1 /\ NotifyOnDone)
                    THEN [v \in Workers |-> notif[v] \/ reg[v]]
                    ELSE notif)
    /\ UNCHANGED <<q, kids, spawns, cancelled>>

\* activity.rs:47-51 biased select: cancellation is checked first and returns Err
\* (the worker has already left, so no decrement happens on this path).
CancelWake(w) ==
    /\ pc[w] = "Sleep"
    /\ cancelled
    /\ pc' = [pc EXCEPT ![w] = "Exit"]
    /\ reg' = [reg EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<active, done, q, kids, spawns, notif, cancelled>>

\* activity.rs:50 the changed branch completes; activity.rs:52 then reenter.
NotifyWake(w) ==
    /\ pc[w] = "Sleep"
    /\ ~cancelled
    /\ notif[w]
    /\ pc' = [pc EXCEPT ![w] = "Reenter"]
    /\ notif' = [notif EXCEPT ![w] = FALSE]
    /\ reg' = [reg EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<active, done, q, kids, spawns, cancelled>>

\* activity.rs:80-82 reenter when done: returns Ok(false), worker exits.
ReenterDone(w) ==
    /\ pc[w] = "Reenter"
    /\ done
    /\ pc' = [pc EXCEPT ![w] = "Exit"]
    /\ UNCHANGED <<active, done, q, kids, spawns, reg, notif, cancelled>>

\* activity.rs:83-88 reenter when not done: active++ (checked against capacity),
\* then run_active loops (parallel.rs:228-237) and settles again.
ReenterLive(w) ==
    /\ pc[w] = "Reenter"
    /\ ~done
    /\ active' = active + 1
    /\ pc' = [pc EXCEPT ![w] = "Start"]
    /\ UNCHANGED <<done, q, kids, spawns, reg, notif, cancelled>>

\* engine/src/limiter/execution.rs:16 cancel(). Environment action.
CancelAction ==
    /\ CancelEnabled
    /\ ~cancelled
    /\ cancelled' = TRUE
    /\ UNCHANGED <<pc, active, done, q, kids, spawns, reg, notif>>

WorkerStep(w) ==
    \/ Start(w) \/ PreReg(w) \/ Claim(w) \/ EmptyLookup(w)
    \/ Process(w) \/ Commit(w) \/ Notify(w) \/ Leave(w)
    \/ CancelWake(w) \/ NotifyWake(w) \/ ReenterDone(w) \/ ReenterLive(w)

Next ==
    \/ \E w \in Workers : WorkerStep(w)
    \/ CancelAction
    \/ (Terminated /\ UNCHANGED vars)

\* Weak fairness on every worker's own steps. Cancellation is not fair (environment).
Fairness == \A w \in Workers : WF_vars(WorkerStep(w))

Spec == Init /\ [][Next]_vars /\ Fairness

\* ---- Safety ---------------------------------------------------------------

TypeOK ==
    /\ pc \in [Workers -> Pcs]
    /\ active \in 0..(Capacity + 1)
    /\ done \in BOOLEAN
    /\ q \in 0..(Q0 + S0)
    /\ kids \in [Workers -> 0..1]
    /\ spawns \in 0..S0
    /\ reg \in [Workers -> BOOLEAN]
    /\ notif \in [Workers -> BOOLEAN]
    /\ cancelled \in BOOLEAN

\* 0 <= active <= capacity (activity.rs:85-87 filter, activity.rs:70 checked_sub).
Bounds == active \in 0..Capacity

\* active equals the number of workers that have not left the pass.
CountConsistent == active = Cardinality({w \in Workers : pc[w] \in Counted})

\* done is absorbing: once set, it stays set.
DoneAbsorbing == [][done => done']_vars

\* done implies every worker is parked, exited, or about to reenter-and-exit.
DoneImpliesQuiet ==
    done => \A w \in Workers : pc[w] \in {"Sleep", "Exit", "Reenter"}

\* No work is stranded when done is set (unless cancellation intervened).
DoneNoStranded == done => (cancelled \/ q = 0)

\* Lost-wakeup detector. If pages are queued, no producer is between its commit
\* and its notify, and the run was not cancelled, then every parked worker must
\* already carry a pending wake (notif). A parked worker without one has missed a
\* notification for work that exists.
NoMissedWakeup ==
    (~cancelled /\ q > 0 /\ ~(\E p \in Workers : pc[p] = "Notify"))
        => \A w \in Workers : (pc[w] = "Sleep" => notif[w])

\* ---- Liveness (under Fairness) --------------------------------------------

Termination == <>Terminated

\* A parked worker never stays parked while work is queued.
WorkNotStranded ==
    \A w \in Workers :
        [](pc[w] = "Sleep" /\ q > 0 => <>(pc[w] /= "Sleep"))

\* Queued work is eventually claimed.
QueueDrains == [](q > 0 => <>(q = 0))

\* Queue empty and nobody active implies every worker eventually exits.
QuiescentExit == [](q = 0 /\ active = 0 => <>Terminated)

=============================================================================
