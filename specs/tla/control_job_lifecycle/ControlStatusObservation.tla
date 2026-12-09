---------------------- MODULE ControlStatusObservation ----------------------
EXTENDS ControlJobLifecycle

CONSTANT HideUnownedRunning
VARIABLES observed, lastRelease, releasedRunningAt
allVars == <<vars, observed, lastRelease, releasedRunningAt>>

StatusInit ==
    /\ Init
    /\ lastRelease = 0
    /\ releasedRunningAt = 0
    /\ observed = [epoch |-> 0, owned |-> FALSE, liveAtRead |-> FALSE, positive |-> FALSE,
                   accepting |-> FALSE, queued |-> 0,
                   running |-> 0, persistedRunning |-> 0]

(* Service owner -> NULL happens only in the inherited Release action.
   Expire leaves the persisted owner set; distinguish that case. *)
CommitLifecycle ==
    /\ Next
    /\ lastRelease' = IF held /\ ~held' THEN epoch ELSE lastRelease
    /\ UNCHANGED <<observed, releasedRunningAt>>

(* A committed status query projects count(state=1), independent of lease.
   Collapse lease milliseconds to positive vs. not positive; a live lease
   can round to zero near expiry. No modeled timestamp crosses the read. *)
ReadStatus(positive) ==
    /\ positive \in (IF live THEN BOOLEAN ELSE {FALSE})
    /\ observed' = [epoch |-> epoch, owned |-> held, liveAtRead |-> live,
                    positive |-> positive, accepting |-> accepting /\ positive,
                    queued |-> Cardinality(Queued),
                    running |-> IF HideUnownedRunning /\ ~held THEN 0
                                ELSE Cardinality(RunSet),
                    persistedRunning |-> Cardinality(RunSet)]
    /\ releasedRunningAt' =
         IF ~held /\ lastRelease = epoch /\ RunSet # {}
         THEN epoch ELSE releasedRunningAt
    /\ UNCHANGED <<vars, lastRelease>>

StatusNext == CommitLifecycle \/ \E p \in BOOLEAN : ReadStatus(p)
StatusSpec == StatusInit /\ [][StatusNext]_allVars

StatusMatchesPersistedRunning == observed.running = observed.persistedRunning
UnownedDoesNotAdvertiseAcceptance ==
    ~observed.owned => ~observed.positive /\ ~observed.accepting
AtMostOneReportedRunning == observed.running \in 0..1

(* The next three are deliberately false witness controls. *)
NoReleasedRunningObservation == releasedRunningAt = 0
NoExpiredRunningObservation ==
    ~(observed.owned /\ ~observed.liveAtRead /\ ~observed.positive /\ observed.running > 0 /\
      ~observed.accepting)
NoRecoveredQueuedObservation ==
    ~(releasedRunningAt > 0 /\ observed.epoch > releasedRunningAt /\
      observed.owned /\ observed.positive /\ observed.accepting /\
      observed.running = 0 /\ observed.queued = 1)

=============================================================================
