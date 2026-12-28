---- MODULE FleetService ----
EXTENDS Naturals, FiniteSets

CONSTANTS LeaseTicks, MaxAttempts, Fault

ASSUME /\ LeaseTicks \in 1..2
       /\ MaxAttempts \in 1..2
       /\ Fault \in {"none", "stale", "expired", "duplicate", "cancel", "exhausted"}

Owners == {"a", "b"}
Generations == 1..4
Terminal == {"complete", "partial", "failed", "cancelled"}
Tickets == [worker : Owners, generation : Generations, attempt : 1..MaxAttempts]
NoTicket == [worker |-> "none", generation |-> 0, attempt |-> 0]

VARIABLES owner, generation, ttl, accepting, job, attempts, cancelled,
          issued, claim, writtenBy, writes

lease == <<owner, generation, ttl, accepting>>
work == <<attempts, issued, claim>>
vars == <<lease, job, work, cancelled, writtenBy, writes>>

Init ==
    /\ owner = "none"
    /\ generation = 0
    /\ ttl = 0
    /\ accepting = FALSE
    /\ job = "absent"
    /\ attempts = 0
    /\ cancelled = FALSE
    /\ issued = {}
    /\ claim = NoTicket
    /\ writtenBy = NoTicket
    /\ writes = 0

Live == ttl > 0
Open == job \notin Terminal
Fresh == Generations \ ({generation} \cup {t.generation : t \in issued})

Recovered ==
    IF job # "running" THEN job
    ELSE IF cancelled THEN "cancelled"
    ELSE IF attempts >= MaxAttempts /\ Fault # "exhausted" THEN "failed"
    ELSE "queued"

Acquire ==
    /\ Open /\ ~Live
    /\ owner' \in Owners
    /\ generation' = CHOOSE g \in Fresh : TRUE
    /\ ttl' = LeaseTicks
    /\ accepting' = TRUE
    /\ job' = Recovered
    /\ claim' = NoTicket
    /\ writes' = IF job' \in Terminal THEN writes + 1 ELSE writes
    /\ UNCHANGED <<attempts, issued, cancelled, writtenBy>>

Tick ==
    /\ Open /\ Live
    /\ ttl' = ttl - 1
    /\ UNCHANGED <<owner, generation, accepting, job, work, cancelled, writtenBy, writes>>

Renew ==
    /\ Open /\ Live /\ ttl < LeaseTicks
    /\ ttl' = LeaseTicks
    /\ UNCHANGED <<owner, generation, accepting, job, work, cancelled, writtenBy, writes>>

Drain ==
    /\ Open /\ Live /\ accepting
    /\ accepting' = FALSE
    /\ UNCHANGED <<owner, generation, ttl, job, work, cancelled, writtenBy, writes>>

Release ==
    /\ Open /\ owner \in Owners
    /\ owner' = "none"
    /\ ttl' = 0
    /\ accepting' = FALSE
    /\ UNCHANGED <<generation, job, work, cancelled, writtenBy, writes>>

Submit ==
    /\ Live /\ accepting /\ job = "absent"
    /\ job' = "queued"
    /\ UNCHANGED <<lease, work, cancelled, writtenBy, writes>>

Claim ==
    /\ Live /\ accepting /\ job = "queued" /\ attempts < MaxAttempts
    /\ job' = "running"
    /\ attempts' = attempts + 1
    /\ claim' = [worker |-> owner, generation |-> generation, attempt |-> attempts']
    /\ issued' = issued \cup {claim'}
    /\ UNCHANGED <<lease, cancelled, writtenBy, writes>>

Cancel ==
    /\ Live /\ job \in {"queued", "running"} /\ ~cancelled
    /\ cancelled' = TRUE
    /\ job' = IF job = "queued" THEN "cancelled" ELSE job
    /\ writes' = IF job = "queued" THEN writes + 1 ELSE writes
    /\ UNCHANGED <<lease, work, writtenBy>>

Finish(t) ==
    /\ job = "running" \/ (Fault = "duplicate" /\ writtenBy = t)
    /\ Live \/ (Fault = "expired" /\ owner = t.worker)
    /\ Fault = "stale" \/ (t.worker = owner /\ t.generation = generation
                            /\ t = claim /\ t.attempt = attempts)
    /\ job' \in (IF cancelled /\ Fault # "cancel" THEN {"cancelled"} ELSE Terminal)
    /\ writtenBy' = t
    /\ writes' = writes + 1
    /\ UNCHANGED <<lease, work, cancelled>>

Return == \E t \in issued : Finish(t)

Next ==
    \/ Acquire \/ Tick \/ Renew \/ Drain \/ Release
    \/ Submit \/ Claim \/ Cancel \/ Return
    \/ (~Open /\ UNCHANGED vars)

FairSpec ==
    /\ Init /\ [][Next]_vars
    /\ WF_vars(Acquire) /\ WF_vars(Claim) /\ WF_vars(Return)

TypeOK ==
    /\ owner \in Owners \cup {"none"}
    /\ generation \in 0..4
    /\ ttl \in 0..LeaseTicks
    /\ accepting \in BOOLEAN /\ cancelled \in BOOLEAN
    /\ job \in Terminal \cup {"absent", "queued", "running"}
    /\ attempts \in 0..MaxAttempts
    /\ issued \subseteq Tickets /\ Cardinality(issued) = attempts
    /\ claim \in issued \cup {NoTicket} /\ writtenBy \in issued \cup {NoTicket}
    /\ writes \in 0..2
    /\ (job = "running" => claim \in issued /\ claim.attempt = attempts)

NoOwnerDoesNotAccept == owner = "none" => (~accepting /\ ~Live)

NoStaleJobFinish ==
    writtenBy # NoTicket =>
        /\ Live /\ writtenBy = claim /\ writtenBy.attempt = attempts
        /\ writtenBy.worker = owner /\ writtenBy.generation = generation

OneTerminalWrite == writes = (IF job \in Terminal THEN 1 ELSE 0)
CancellationWins == cancelled => job \in {"running", "cancelled"}
AttemptBound == job = "queued" => attempts < MaxAttempts
AdmissionFenced ==
    [][((job = "absent" /\ job' = "queued") \/ (job = "queued" /\ job' = "running"))
       => (Live /\ accepting)]_vars
RunningSettlesOrRecovers == (job = "running") ~> (job \in Terminal \cup {"queued"})
StableAdmissionSettles == (<>[](Live /\ accepting)) => ((job = "queued") ~> (job \in Terminal))
====
