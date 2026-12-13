---------------- MODULE WorkQueue ----------------
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS Workers, Items, Parent, Child,
          NoOwner, NoLease, NoToken, Token1, Token2,
          Postgres, Memory, Backend, FenceEnabled,
          MaxGeneration, MaxClock, LeaseDuration, InitialMissing,
          ResourceObserved

ASSUME /\ Parent \in Items
       /\ Child \in Items
       /\ Parent # Child
       /\ Backend \in {Postgres, Memory}
       /\ FenceEnabled \in BOOLEAN
       /\ MaxGeneration \in Nat
       /\ MaxClock \in Nat
       /\ LeaseDuration \in Nat \ {0}
       /\ InitialMissing \in 0..2
       /\ ResourceObserved \in BOOLEAN
       /\ NoOwner \notin Workers
       /\ NoLease \notin Workers
       /\ NoToken # Token1
       /\ NoToken # Token2
       /\ Token1 # Token2

Tokens == {NoToken, Token1, Token2}
Digests == {Token1, Token2}
MaxDeadline == MaxClock + LeaseDuration + Cardinality(Digests)
Statuses == {"absent", "ready", "leased", "terminal"}
Outcomes == {"none", "complete", "partial", "inaccessible",
             "unsupported", "failed", "unobserved"}
StageStates == {"not-applicable", "open", "discarded", "frozen"}

HandleRecords ==
    {NoLease} \cup
    { [item |-> i, generation |-> g, token |-> t, deadline |-> d] :
        i \in Items,
        g \in 0..MaxGeneration,
        t \in Tokens,
        d \in 0..MaxDeadline }

VARIABLES clock, queueExists, accepted, status, generation,
          authorityGeneration, prefixComplete, generationHistory,
          deadline, cursor, history, owner, alive, handles, outcome,
          terminalized, completed, missingComplete, retired,
          stageState, staged, stageLost,
          workLost, cancelled, traceAvailable, staleEffect

vars == <<clock, queueExists, accepted, status, generation,
          authorityGeneration, prefixComplete, generationHistory,
          deadline, cursor, history, owner, alive, handles, outcome,
          terminalized, completed, missingComplete, retired,
          stageState, staged, stageLost,
          workLost, cancelled, traceAvailable, staleEffect>>

Init ==
    /\ clock = 0
    /\ queueExists = FALSE
    /\ accepted = {}
    /\ status = [i \in Items |-> "absent"]
    /\ generation = [i \in Items |-> 0]
    /\ authorityGeneration = [i \in Items |-> 0]
    /\ prefixComplete = [i \in Items |-> FALSE]
    /\ generationHistory = [i \in Items |-> {0}]
    /\ deadline = [i \in Items |-> 0]
    /\ cursor = [i \in Items |-> NoToken]
    /\ history = [i \in Items |-> {}]
    /\ owner = [i \in Items |-> NoOwner]
    /\ alive = Workers
    /\ handles = [w \in Workers |-> NoLease]
    /\ outcome = [i \in Items |-> "none"]
    /\ terminalized = {}
    /\ completed = FALSE
    /\ missingComplete = InitialMissing
    /\ retired = (InitialMissing = 2)
    /\ stageState = "not-applicable"
    /\ staged = {}
    /\ stageLost = {}
    /\ workLost = {}
    /\ cancelled = FALSE
    /\ traceAvailable = FALSE
    /\ staleEffect = FALSE

CreateSweep ==
    /\ ~queueExists
    /\ workLost = {}
    /\ stageState = "not-applicable"
    /\ queueExists' = TRUE
    /\ stageState' = IF Backend = Memory THEN "open" ELSE "not-applicable"
    /\ UNCHANGED <<clock, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, alive, handles, outcome,
                    terminalized, completed, missingComplete, retired,
                    staged, stageLost, workLost,
                    cancelled, traceAvailable, staleEffect>>

SeedParent ==
    /\ queueExists
    /\ ~completed
    /\ Parent \notin accepted
    /\ status[Parent] = "absent"
    /\ accepted' = accepted \cup {Parent}
    /\ status' = [status EXCEPT ![Parent] = "ready"]
    /\ UNCHANGED <<clock, queueExists, generation, authorityGeneration,
                    prefixComplete, generationHistory, deadline, cursor,
                    history, owner, alive, handles, outcome, terminalized,
                    completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

SeedChild ==
    /\ queueExists
    /\ ~completed
    /\ Child \notin accepted
    /\ status[Child] = "absent"
    /\ accepted' = accepted \cup {Child}
    /\ status' = [status EXCEPT ![Child] = "ready"]
    /\ UNCHANGED <<clock, queueExists, generation, authorityGeneration,
                    prefixComplete, generationHistory, deadline, cursor,
                    history, owner, alive, handles, outcome, terminalized,
                    completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

SameClaim(w, i) ==
    /\ queueExists
    /\ w \in alive
    /\ handles[w] # NoLease
    /\ handles[w].item = i
    /\ status[i] = "leased"
    /\ owner[i] = w
    /\ handles[w].generation = generation[i]
    /\ handles[w].token = cursor[i]

CurrentFence(w, i) ==
    /\ SameClaim(w, i)
    /\ clock < deadline[i]
    /\ (Backend = Memory \/ authorityGeneration[i] = generation[i])

ClaimFor(w, i) ==
    /\ queueExists
    /\ ~completed
    /\ w \in alive
    /\ handles[w] = NoLease
    /\ i \in accepted
    /\ generation[i] < MaxGeneration
    /\ (status[i] = "ready" \/
       (status[i] = "leased" /\ clock >= deadline[i]))
    /\ status' = [status EXCEPT ![i] = "leased"]
    /\ generation' = [generation EXCEPT ![i] = @ + 1]
    /\ authorityGeneration' =
          [authorityGeneration EXCEPT ![i] = generation[i] + 1]
    /\ prefixComplete' =
          [prefixComplete EXCEPT ![i] = @ \/ (cursor[i] = NoToken)]
    /\ generationHistory' =
          [x \in Items |->
              IF x = i THEN generationHistory[x] \cup {generation[i] + 1}
              ELSE generationHistory[x]]
    /\ deadline' = [deadline EXCEPT ![i] = clock + LeaseDuration]
    /\ owner' = [owner EXCEPT ![i] = w]
    /\ handles' =
          [worker \in Workers |->
              IF worker = w
              THEN [item |-> i,
                    generation |-> generation[i] + 1,
                    token |-> cursor[i],
                    deadline |-> clock + LeaseDuration]
              ELSE handles[worker]]
    /\ UNCHANGED <<clock, queueExists, accepted, cursor, history, alive,
                    outcome, terminalized, completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

ClaimItem(i) == \E w \in Workers : ClaimFor(w, i)

Tick ==
    /\ clock < MaxClock
    /\ clock' = clock + 1
    /\ UNCHANGED <<queueExists, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, alive, handles, outcome,
                    terminalized, completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

Max2(a, b) == IF a >= b THEN a ELSE b

RenewFor(w, i) ==
    /\ SameClaim(w, i)
    /\ clock < deadline[i]
    /\ deadline' = [deadline EXCEPT ![i] = Max2(@, clock + LeaseDuration)]
    /\ UNCHANGED <<clock, queueExists, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    cursor, history, owner, alive, handles, outcome,
                    terminalized, completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

Renew == \E w \in Workers, i \in Items : RenewFor(w, i)

ReleaseFor(w, i) ==
    /\ SameClaim(w, i)
    /\ generation[i] < MaxGeneration
    /\ status' = [status EXCEPT ![i] = "ready"]
    /\ generation' = [generation EXCEPT ![i] = @ + 1]
    /\ generationHistory' =
          [x \in Items |->
              IF x = i THEN generationHistory[x] \cup {generation[i] + 1}
              ELSE generationHistory[x]]
    /\ deadline' = [deadline EXCEPT ![i] = 0]
    /\ owner' = [owner EXCEPT ![i] = NoOwner]
    /\ handles' = [handles EXCEPT ![w] = NoLease]
    /\ UNCHANGED <<clock, queueExists, accepted, authorityGeneration,
                    prefixComplete, cursor, history, alive, outcome,
                    terminalized, completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

Release == \E w \in Workers, i \in Items : ReleaseFor(w, i)


PageStatus(i, digest, keep) ==
    IF digest = NoToken \/ digest \in history[i]
    THEN "terminal"
    ELSE IF keep THEN "leased" ELSE "ready"

PageOutcome(i, digest) ==
    IF digest = NoToken \/ digest \notin history[i]
    THEN "complete"
    ELSE "partial"

NewChild(i, spawn) == spawn /\ i = Parent /\ Child \notin accepted

AcceptedAfterPage(i, spawn) ==
    accepted \cup (IF NewChild(i, spawn) THEN {Child} ELSE {})

TerminalAfterPage(i, digest, keep, spawn) ==
    \A x \in AcceptedAfterPage(i, spawn):
        IF x = i THEN PageStatus(i, digest, keep) = "terminal"
        ELSE IF NewChild(i, spawn) /\ x = Child THEN FALSE
        ELSE status[x] = "terminal"

AuthorityCompleteAfterPage(i, digest, keep, spawn) ==
    TerminalAfterPage(i, digest, keep, spawn)
    /\ \A x \in AcceptedAfterPage(i, spawn):
        IF x = i
        THEN (generation[x] = 0 \/ authorityGeneration[x] # generation[x]
              \/ PageOutcome(i, digest) = "complete")
        ELSE IF NewChild(i, spawn) /\ x = Child
             THEN TRUE
             ELSE (generation[x] = 0 \/ authorityGeneration[x] # generation[x]
                   \/ outcome[x] = "complete")

RetireEligibleAfterPage(i, digest, keep, spawn) ==
    AuthorityCompleteAfterPage(i, digest, keep, spawn)
    /\ prefixComplete[i]
    /\ ~ResourceObserved

HasLease(w, i) ==
    /\ w \in alive
    /\ handles[w] # NoLease
    /\ handles[w].item = i

PageAdvanceFor(w, i, digest, keep, spawn) ==
    LET repeated == digest \in history[i]
        terminal == digest = NoToken \/ repeated
        nextToken == IF terminal THEN NoToken ELSE digest
        nextOutcome == IF terminal
                       THEN IF repeated THEN "partial" ELSE "complete"
                       ELSE "none"
        nextStatus == IF terminal
                      THEN "terminal"
                      ELSE IF keep THEN "leased" ELSE "ready"
        keepBase == IF Backend = Memory
                    THEN deadline[i]
                    ELSE handles[w].deadline
        nextDeadline ==
            IF terminal THEN 0
            ELSE IF keep
                 THEN Max2(clock + LeaseDuration, keepBase + 1)
                 ELSE 0
        spawnAllowed == ~spawn \/ i = Parent
        afterComplete == AuthorityCompleteAfterPage(i, digest, keep, spawn)
        retireNow == RetireEligibleAfterPage(i, digest, keep, spawn)
        nextMissing ==
            IF retireNow /\ missingComplete < 2
            THEN missingComplete + 1
            ELSE missingComplete
    IN
        /\ queueExists
        /\ ~completed
        /\ (Backend = Postgres \/ stageState = "open")
        /\ i \in accepted
        /\ status[i] = "leased"
        /\ HasLease(w, i)
        /\ (FenceEnabled => CurrentFence(w, i))
        /\ spawn \in BOOLEAN
        /\ spawnAllowed
        /\ status' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child THEN "ready"
                  ELSE IF x = i THEN nextStatus
                  ELSE status[x]]
        /\ accepted' = AcceptedAfterPage(i, spawn)
        /\ generation' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child THEN 0 ELSE generation[x]]
        /\ authorityGeneration' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child
                  THEN 0 ELSE authorityGeneration[x]]
        /\ prefixComplete' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child
                  THEN FALSE ELSE prefixComplete[x]]
        /\ generationHistory' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child
                  THEN {0} ELSE generationHistory[x]]
        /\ deadline' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child THEN 0
                  ELSE IF x = i THEN nextDeadline
                  ELSE deadline[x]]
        /\ cursor' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child THEN NoToken
                  ELSE IF x = i THEN nextToken ELSE cursor[x]]
        /\ history' =
              [x \in Items |->
                  IF x = i /\ digest # NoToken /\ ~repeated
                  THEN history[x] \cup {digest}
                  ELSE history[x]]
        /\ owner' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child THEN NoOwner
                  ELSE IF x = i
                       THEN IF nextStatus = "leased" THEN w ELSE NoOwner
                       ELSE owner[x]]
        /\ handles' =
              [worker \in Workers |->
                  IF worker = w /\ nextStatus = "leased"
                  THEN [item |-> i,
                        generation |-> generation[i],
                        token |-> nextToken,
                        deadline |-> nextDeadline]
                  ELSE IF worker = w THEN NoLease ELSE handles[worker]]
        /\ outcome' =
              [x \in Items |->
                  IF NewChild(i, spawn) /\ x = Child THEN "none"
                  ELSE IF x = i THEN nextOutcome ELSE outcome[x]]
        /\ terminalized' =
              terminalized \cup (IF terminal THEN {i} ELSE {})
        /\ completed' = IF Backend = Postgres /\ afterComplete
                          THEN TRUE ELSE completed
        /\ missingComplete' = nextMissing
        /\ retired' = IF retireNow /\ nextMissing = 2 THEN TRUE ELSE retired
        /\ staged' = IF Backend = Memory THEN staged \cup {i} ELSE staged
        /\ staleEffect' = IF CurrentFence(w, i) THEN staleEffect ELSE TRUE
        /\ UNCHANGED <<clock, queueExists, alive, stageState, stageLost,
                        workLost, cancelled, traceAvailable>>


PageItem(i) ==
    \E w \in Workers, digest \in Tokens, keep \in BOOLEAN,
       spawn \in BOOLEAN : PageAdvanceFor(w, i, digest, keep, spawn)

TerminalAfterFinish(i) ==
    \A x \in accepted: IF x = i THEN TRUE ELSE status[x] = "terminal"

AuthorityCompleteAfterFinish(i, result) ==
    TerminalAfterFinish(i)
    /\ \A x \in accepted:
        IF x = i
        THEN (generation[x] = 0 \/ authorityGeneration[x] # generation[x]
              \/ result = "complete")
        ELSE (generation[x] = 0 \/ authorityGeneration[x] # generation[x]
              \/ outcome[x] = "complete")

RetireEligibleAfterFinish(i, result) ==
    AuthorityCompleteAfterFinish(i, result)
    /\ prefixComplete[i]
    /\ ~ResourceObserved

FinishFor(w, i, result) ==
    LET afterComplete == AuthorityCompleteAfterFinish(i, result)
        retireNow == RetireEligibleAfterFinish(i, result)
        nextMissing ==
            IF retireNow /\ missingComplete < 2
            THEN missingComplete + 1
            ELSE missingComplete
    IN
        /\ queueExists
        /\ ~completed
        /\ (Backend = Postgres \/ stageState = "open")
        /\ i \in accepted
        /\ status[i] = "leased"
        /\ result \in Outcomes \ {"none"}
        /\ HasLease(w, i)
        /\ (FenceEnabled => CurrentFence(w, i))
        /\ status' = [status EXCEPT ![i] = "terminal"]
        /\ deadline' = [deadline EXCEPT ![i] = 0]
        /\ owner' = [owner EXCEPT ![i] = NoOwner]
        /\ handles' = [handles EXCEPT ![w] = NoLease]
        /\ outcome' = [outcome EXCEPT ![i] = result]
        /\ terminalized' = terminalized \cup {i}
        /\ completed' = IF Backend = Postgres /\ afterComplete
                          THEN TRUE ELSE completed
        /\ missingComplete' = nextMissing
        /\ retired' = IF retireNow /\ nextMissing = 2 THEN TRUE ELSE retired
        /\ staged' = IF Backend = Memory THEN staged \cup {i} ELSE staged
        /\ staleEffect' = IF CurrentFence(w, i) THEN staleEffect ELSE TRUE
        /\ UNCHANGED <<clock, queueExists, accepted, generation,
                        authorityGeneration, prefixComplete, generationHistory,
                        cursor, history, alive, stageState, stageLost,
                        workLost, cancelled, traceAvailable>>

FinishItem(i) ==
    \E w \in Workers, result \in Outcomes \ {"none"} : FinishFor(w, i, result)

CrashWorker(w) ==
    /\ Backend = Postgres
    /\ w \in alive
    /\ alive' = alive \ {w}
    /\ handles' = [handles EXCEPT ![w] = NoLease]
    /\ UNCHANGED <<clock, queueExists, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, outcome, terminalized,
                    completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

RestartWorker(w) ==
    /\ Backend = Postgres
    /\ w \notin alive
    /\ alive' = alive \cup {w}
    /\ UNCHANGED <<clock, queueExists, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, handles, outcome,
                    terminalized, completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, cancelled, traceAvailable, staleEffect>>

CancelStage ==
    /\ Backend = Memory
    /\ queueExists
    /\ stageState = "open"
    /\ ~cancelled
    /\ cancelled' = TRUE
    /\ UNCHANGED <<clock, queueExists, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, alive, handles, outcome,
                    terminalized, completed, missingComplete, retired,
                    stageState, staged, stageLost,
                    workLost, traceAvailable, staleEffect>>

RejectStage ==
    /\ Backend = Memory
    /\ queueExists
    /\ stageState = "open"
    /\ stageState' = "discarded"
    /\ stageLost' = stageLost \cup staged
    /\ staged' = {}
    /\ UNCHANGED <<clock, queueExists, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, alive, handles, outcome,
                    terminalized, completed, missingComplete, retired,
                    workLost, cancelled,
                    traceAvailable, staleEffect>>

FreezeMemory ==
    /\ Backend = Memory
    /\ queueExists
    /\ stageState = "open"
    /\ ~cancelled
    /\ \A i \in accepted: status[i] = "terminal"
    /\ queueExists' = FALSE
    /\ stageState' = "frozen"
    /\ traceAvailable' = TRUE
    /\ UNCHANGED <<clock, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, alive, handles, outcome,
                    terminalized, completed, missingComplete, retired,
                    staged, stageLost, workLost,
                    cancelled, staleEffect>>

CrashMemory ==
    /\ Backend = Memory
    /\ (queueExists \/ traceAvailable)
    /\ queueExists' = FALSE
    /\ alive' = {}
    /\ handles' = [w \in Workers |-> NoLease]
    /\ stageState' = "discarded"
    /\ staged' = {}
    /\ stageLost' = stageLost \cup staged
    /\ workLost' = accepted
    /\ traceAvailable' = FALSE
    /\ UNCHANGED <<clock, accepted, status, generation,
                    authorityGeneration, prefixComplete, generationHistory,
                    deadline, cursor, history, owner, outcome, terminalized,
                    completed, missingComplete, retired,
                    cancelled, staleEffect>>

TerminalStutter ==
    /\ ((Backend = Postgres /\ completed)
        \/ (Backend = Postgres /\ accepted # {}
            /\ \A i \in accepted: status[i] = "terminal")
        \/ (\* LeaseGenerationOverflow: a claim/release at the cap returns an
            \* error with queue state unchanged, so the model stutters here.
            \E i \in Items: generation[i] = MaxGeneration)
        \/ (Backend = Memory /\ stageState = "frozen"
            /\ ~queueExists /\ traceAvailable)
        \/ (Backend = Memory /\ stageState = "discarded"
            /\ ~queueExists /\ ~traceAvailable))
    /\ UNCHANGED vars

Next ==
    \/ CreateSweep
    \/ SeedParent
    \/ SeedChild
    \/ Tick
    \/ Renew
    \/ Release
    \/ (\E w \in Workers, i \in Items : ClaimFor(w, i))
    \/ (\E w \in Workers : CrashWorker(w))
    \/ (\E w \in Workers : RestartWorker(w))
    \/ (\E w \in Workers, i \in Items, digest \in Tokens,
        keep \in BOOLEAN, spawn \in BOOLEAN :
          PageAdvanceFor(w, i, digest, keep, spawn))
    \/ (\E w \in Workers, i \in Items, result \in Outcomes \ {"none"} :
          FinishFor(w, i, result))
    \/ CancelStage
    \/ RejectStage
    \/ FreezeMemory
    \/ CrashMemory
    \/ TerminalStutter

NoCrashNext ==
    \/ CreateSweep
    \/ SeedParent
    \/ SeedChild
    \/ Tick
    \/ Renew
    \/ Release
    \/ (\E w \in Workers, i \in Items : ClaimFor(w, i))
    \/ (\E w \in Workers, i \in Items, digest \in Tokens,
        keep \in BOOLEAN, spawn \in BOOLEAN :
          PageAdvanceFor(w, i, digest, keep, spawn))
    \/ (\E w \in Workers, i \in Items, result \in Outcomes \ {"none"} :
          FinishFor(w, i, result))
    \/ TerminalStutter

Spec == Init /\ [][Next]_vars

LiveSpec ==
    Init
    /\ [][NoCrashNext]_vars
    /\ WF_vars(CreateSweep)
    /\ WF_vars(SeedParent)
    /\ WF_vars(Tick)
    /\ WF_vars(Release)
    /\ \A claimItem \in Items: WF_vars(ClaimItem(claimItem))
    /\ \A pageItem \in Items: WF_vars(PageItem(pageItem))
    /\ \A finishItem \in Items: WF_vars(FinishItem(finishItem))

\* Bounded-model assumption: no generation counter reaches MaxGeneration.
\* Behaviors that reach the model cap are exempt (the antecedent is false) and
\* fail closed with unchanged state. This is NOT a proof about Rust's i64
\* generation overflow; that is a separate, unmodeled bound.
EventuallyDrained ==
    []((\A i \in Items: generation[i] < MaxGeneration))
        => <> (accepted # {} /\ \A i \in accepted: status[i] = "terminal")

TypeOK ==
    /\ clock \in 0..MaxClock
    /\ queueExists \in BOOLEAN
    /\ accepted \subseteq Items
    /\ status \in [Items -> Statuses]
    /\ generation \in [Items -> 0..MaxGeneration]
    /\ authorityGeneration \in [Items -> 0..MaxGeneration]
    /\ prefixComplete \in [Items -> BOOLEAN]
    /\ generationHistory \in [Items -> SUBSET (0..MaxGeneration)]
    /\ deadline \in [Items -> 0..MaxDeadline]
    /\ cursor \in [Items -> Tokens]
    /\ history \in [Items -> SUBSET Digests]
    /\ owner \in [Items -> (Workers \cup {NoOwner})]
    /\ alive \subseteq Workers
    /\ handles \in [Workers -> HandleRecords]
    /\ outcome \in [Items -> Outcomes]
    /\ terminalized \subseteq Items
    /\ completed \in BOOLEAN
    /\ missingComplete \in 0..2
    /\ retired \in BOOLEAN
    /\ stageState \in StageStates
    /\ staged \subseteq Items
    /\ stageLost \subseteq Items
    /\ workLost \subseteq Items
    /\ cancelled \in BOOLEAN
    /\ traceAvailable \in BOOLEAN
    /\ staleEffect \in BOOLEAN

QueueConservation ==
    queueExists => accepted = {i \in Items: status[i] # "absent"}

NoWorkLost == workLost = {}

NoTwoLiveHolders ==
    \A i \in Items:
        Cardinality({w \in Workers:
            /\ w \in alive
            /\ handles[w] # NoLease
            /\ handles[w].item = i
            /\ handles[w].generation = generation[i]
            /\ handles[w].token = cursor[i]
            /\ status[i] = "leased"
            /\ clock < deadline[i]
            /\ owner[i] = w
            /\ (Backend = Memory \/ authorityGeneration[i] = generation[i])
        }) <= 1

PostgresAuthorityFence ==
    Backend = Memory
    \/ \A i \in Items:
          status[i] = "leased" => authorityGeneration[i] = generation[i]

GenerationNeverRegresses ==
    \A i \in Items:
        /\ generation[i] \in generationHistory[i]
        /\ \A old \in generationHistory[i]: old <= generation[i]

CursorIsRecorded ==
    \A i \in Items: cursor[i] \in Digests => cursor[i] \in history[i]

TerminalAbsorbing ==
    terminalized \subseteq {i \in Items: status[i] = "terminal"}

SweepCompletionConsistent ==
    completed =>
        /\ queueExists
        /\ \A i \in accepted: status[i] = "terminal"
        /\ \A i \in accepted:
              (generation[i] > 0 /\ authorityGeneration[i] = generation[i])
              => outcome[i] = "complete"

StageTraceComplete ==
    Backend = Postgres
    \/ (queueExists /\ stageState = "open"
        => terminalized \subseteq staged)

RetirementSound ==
    /\ (retired => missingComplete = 2)

NoStaleEffect == ~staleEffect
====

