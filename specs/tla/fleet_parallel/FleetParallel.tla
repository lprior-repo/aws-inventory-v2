----------------------------- MODULE FleetParallel -----------------------------
EXTENDS Integers, FiniteSets

CONSTANTS N, Budget, RequestedWorkers, Overbook
ASSUME /\ N \in Nat /\ Budget \in Nat \ {0}
       /\ RequestedWorkers \in Nat \ {0} /\ Overbook \in BOOLEAN

Min(a,b) == IF a < b THEN a ELSE b
Accounts == 1..N
Bound == Min(Budget, N)
W == Min(RequestedWorkers, Bound)
Workers == 1..W
Window(w) == (IF W = 0 THEN 0 ELSE (Bound \div W) +
                 (IF Overbook \/ w <= Bound % W THEN 1 ELSE 0))

VARIABLES cursor, spawn, joined, worker, owner, job, cancelled, error, returned
vars == <<cursor, spawn, joined, worker, owner, job, cancelled, error, returned>>

Occupied(t) == job[t] \in {"Slot", "Running"}
Held(w) == {t \in Accounts : owner[t] = w /\ Occupied(t)}
Reported == {t \in Accounts : job[t] = "Reported"}

Init ==
    /\ cursor = 1 /\ spawn = 1 /\ joined = 0
    /\ worker = [w \in Workers |-> "New"]
    /\ owner = [t \in Accounts |-> 0]
    /\ job = [t \in Accounts |-> "Waiting"]
    /\ cancelled = FALSE /\ error = FALSE /\ returned = "Pending"

StartWorker ==
    /\ spawn <= W
    /\ spawn' = spawn + 1
    /\ worker' = [worker EXCEPT ![spawn] = "Open"]
    /\ UNCHANGED <<cursor, joined, owner, job, cancelled, error, returned>>

SpawnError ==
    /\ spawn <= W
    /\ worker' = [w \in Workers |-> IF w >= spawn THEN "Skipped" ELSE worker[w]]
    /\ spawn' = W + 1 /\ cancelled' = TRUE /\ error' = TRUE
    /\ UNCHANGED <<cursor, joined, owner, job, returned>>

Cancel ==
    /\ ~cancelled /\ cancelled' = TRUE
    /\ UNCHANGED <<cursor, spawn, joined, worker, owner, job, error, returned>>

Pull(w) ==
    /\ worker[w] \in {"Open", "Draining"} /\ cursor <= N
    /\ Cardinality(Held(w)) < Window(w)
    /\ cursor' = cursor + 1
    /\ owner' = [owner EXCEPT ![cursor] = w]
    /\ job' = [job EXCEPT ![cursor] = "Slot"]
    /\ UNCHANGED <<spawn, joined, worker, cancelled, error, returned>>

Authorize(t) ==
    /\ job[t] = "Slot" /\ ~cancelled
    /\ job' = [job EXCEPT ![t] = "Running"]
    /\ UNCHANGED <<cursor, spawn, joined, worker, owner, cancelled, error, returned>>

Settle(t, allocFailed) ==
    LET w == owner[t] IN
    /\ (job[t] = "Running" \/ (job[t] = "Slot" /\ cancelled))
    /\ (~allocFailed \/ worker[w] = "Open")
    /\ job' = [job EXCEPT ![t] =
        IF allocFailed \/ worker[w] = "Draining" THEN "Discarded" ELSE "Reported"]
    /\ worker' = IF allocFailed THEN [worker EXCEPT ![w] = "Draining"] ELSE worker
    /\ cancelled' = (cancelled \/ allocFailed) /\ error' = (error \/ allocFailed)
    /\ UNCHANGED <<cursor, spawn, joined, owner, returned>>

Panic(w) ==
    /\ worker[w] \in {"Open", "Draining"}
    /\ worker' = [worker EXCEPT ![w] = "Exited"]
    /\ job' = [t \in Accounts |-> IF t \in Held(w) THEN "Discarded" ELSE job[t]]
    /\ cancelled' = TRUE /\ error' = TRUE
    /\ UNCHANGED <<cursor, spawn, joined, owner, returned>>

Exit(w) ==
    /\ worker[w] \in {"Open", "Draining"}
    /\ cursor = N + 1 /\ Held(w) = {}
    /\ worker' = [worker EXCEPT ![w] = "Exited"]
    /\ UNCHANGED <<cursor, spawn, joined, owner, job, cancelled, error, returned>>

Join ==
    /\ spawn = W + 1 /\ joined < W
    /\ worker[joined+1] \in {"Exited", "Skipped"}
    /\ joined' = joined + 1
    /\ UNCHANGED <<cursor, spawn, worker, owner, job, cancelled, error, returned>>

Return ==
    /\ spawn = W + 1 /\ joined = W
    /\ returned' = IF error THEN "Err" ELSE "Ok"
    /\ UNCHANGED <<cursor, spawn, joined, worker, owner, job, cancelled, error>>

Step ==
    /\ returned = "Pending"
    /\ \/ StartWorker \/ SpawnError \/ Cancel \/ Join \/ Return
       \/ \E w \in Workers : Pull(w) \/ Exit(w) \/ Panic(w)
       \/ \E t \in Accounts : Authorize(t) \/ Settle(t, TRUE) \/ Settle(t, FALSE)

Next == Step \/ (returned # "Pending" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

TypeOK == /\ cursor \in 1..(N+1) /\ spawn \in 1..(W+1) /\ joined \in 0..W
          /\ worker \in [Workers -> {"New", "Open", "Draining", "Exited", "Skipped"}]
          /\ owner \in [Accounts -> (Workers \cup {0})]
          /\ job \in [Accounts -> {"Waiting", "Slot", "Running", "Reported", "Discarded"}]
          /\ cancelled \in BOOLEAN /\ error \in BOOLEAN
          /\ returned \in {"Pending", "Err", "Ok"}
WindowBounds == /\ Cardinality({t \in Accounts : Occupied(t)}) <= Bound
                /\ \A w \in Workers : Cardinality(Held(w)) <= Window(w)
PrefixOwned == \A t \in Accounts :
    /\ (t < cursor) <=> (owner[t] \in Workers)
    /\ (t >= cursor) <=> (job[t] = "Waiting")
OwnerNeverChanges == [][\A t \in Accounts : owner[t] /= 0 => owner'[t] = owner[t]]_vars
NoAuthorizedAfterCancel == [][cancelled => \A t \in Accounts :
    job[t] /= "Running" => job'[t] /= "Running"]_vars
JoinedBeforeReturn == returned # "Pending" =>
    /\ joined = W /\ \A w \in Workers : worker[w] \in {"Exited", "Skipped"}
    /\ \A t \in Accounts : ~Occupied(t)
ExactSuccess == (returned = "Ok" => Reported = Accounts /\ ~error)
                /\ (returned = "Err" => error)
=============================================================================
