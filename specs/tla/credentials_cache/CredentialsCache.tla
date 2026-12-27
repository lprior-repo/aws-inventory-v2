------------------------- MODULE CredentialsCache -------------------------
EXTENDS Integers, FiniteSets

CONSTANTS
  Callers,
  MaxT,
  ResolveTO,
  Backoff,
  RB,
  NonExpTTL,
  CapT,
  MaxWaiters,
  MaxOps,
  Skews,
  SkewBase,
  MaxJumps,
  Exps,
  NOEXP

VARIABLES
  m,
  skew,
  jumps,
  cache,
  pc,
  dl,
  ops,
  res,
  holder,
  servedExpired

vars == <<m, skew, jumps, cache, pc, dl, ops, res, holder, servedExpired>>

Wall == m + skew - SkewBase

NoEntry == [st |-> "Empty", exp |-> 0, pubM |-> 0, refM |-> 0, wallRef |-> 0,
            retryAt |-> 0, fkind |-> "none"]

Fresh(w) == cache.st = "Ready" /\ m < cache.refM
              /\ (cache.wallRef = NOEXP \/ w < cache.wallRef)

Lookup ==
  IF Fresh(Wall) THEN "Hit"
  ELSE IF cache.st = "Failed" /\ m < cache.retryAt THEN "Err"
  ELSE "Miss"

Adm == {c \in Callers : pc[c] \in {"Waiting", "Fetching"}}

FailCache(k) == [st |-> "Failed", exp |-> 0, pubM |-> m, refM |-> 0,
                 wallRef |-> 0, retryAt |-> m + Backoff, fkind |-> k]

ValidExp(e) == e = NOEXP \/ e - RB > Wall

ReadyCache(e) ==
  IF e = NOEXP
  THEN [st |-> "Ready", exp |-> NOEXP, pubM |-> m,
        refM |-> m + (IF NonExpTTL < CapT THEN NonExpTTL ELSE CapT),
        wallRef |-> NOEXP, retryAt |-> 0, fkind |-> "none"]
  ELSE [st |-> "Ready", exp |-> e, pubM |-> m,
        refM |-> m + (IF e - RB - Wall < CapT THEN e - RB - Wall ELSE CapT),
        wallRef |-> e - RB, retryAt |-> 0, fkind |-> "none"]

ServeGhost == servedExpired \/ (cache.exp /= NOEXP /\ m >= cache.exp)

-----------------------------------------------------------------------------
Init ==
  /\ m = 0
  /\ skew \in Skews
  /\ jumps = 0
  /\ cache = NoEntry
  /\ pc = [c \in Callers |-> "Idle"]
  /\ dl = [c \in Callers |-> 0]
  /\ ops = [c \in Callers |-> 0]
  /\ res = [c \in Callers |-> "none"]
  /\ holder = 0
  /\ servedExpired = FALSE

Start(c) ==
  /\ pc[c] = "Idle"
  /\ ops[c] < MaxOps
  /\ ops' = [ops EXCEPT ![c] = @ + 1]
  /\ UNCHANGED <<m, skew, jumps, cache, holder>>
  /\ \/ /\ Lookup = "Hit"
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "Served"]
        /\ servedExpired' = ServeGhost
        /\ UNCHANGED dl
     \/ /\ Lookup = "Err"
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = cache.fkind]
        /\ UNCHANGED <<dl, servedExpired>>
     \/ /\ Lookup = "Miss"
        /\ \/ /\ Cardinality(Adm) < MaxWaiters
              /\ pc' = [pc EXCEPT ![c] = "Waiting"]
              /\ dl' = [dl EXCEPT ![c] = m + ResolveTO]
              /\ UNCHANGED <<res, servedExpired>>
           \/ /\ Cardinality(Adm) >= MaxWaiters
              /\ pc' = [pc EXCEPT ![c] = "Idle"]
              /\ res' = [res EXCEPT ![c] = "Busy"]
              /\ UNCHANGED <<dl, servedExpired>>

Acquire(c) ==
  /\ pc[c] = "Waiting" /\ holder = 0 /\ m < dl[c]
  /\ UNCHANGED <<m, skew, jumps, dl, ops, servedExpired>>
  /\ \/ /\ Lookup = "Hit"
        /\ pc' = [pc EXCEPT ![c] = "Finishing"]
        /\ holder' = 0
        /\ UNCHANGED <<cache, res>>
     \/ /\ Lookup = "Err"
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = cache.fkind]
        /\ holder' = 0
        /\ UNCHANGED cache
     \/ /\ Lookup = "Miss"
        /\ pc' = [pc EXCEPT ![c] = "Fetching"]
        /\ holder' = c
        /\ UNCHANGED <<cache, res>>

LockTimeout(c) ==
  /\ pc[c] = "Waiting" /\ m >= dl[c]
  /\ pc' = [pc EXCEPT ![c] = "Idle"]
  /\ res' = [res EXCEPT ![c] = "Timeout"]
  /\ UNCHANGED <<m, skew, jumps, cache, dl, ops, holder, servedExpired>>

ProviderReturn(c) ==
  /\ pc[c] = "Fetching" /\ m < dl[c]
  /\ UNCHANGED <<m, skew, jumps, dl, ops, servedExpired>>
  /\ holder' = 0
  /\ \/ /\ cache' = FailCache("Provider")
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "Provider"]
     \/ /\ cache' = FailCache("InvalidCreds")
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "InvalidCreds"]
     \/ \E e \in Exps :
          IF ValidExp(e)
          THEN /\ cache' = ReadyCache(e)
               /\ pc' = [pc EXCEPT ![c] = "Finishing"]
               /\ UNCHANGED res
          ELSE /\ cache' = FailCache("Expired")
               /\ pc' = [pc EXCEPT ![c] = "Idle"]
               /\ res' = [res EXCEPT ![c] = "Expired"]

FetchTimeout(c) ==
  /\ pc[c] = "Fetching" /\ m >= dl[c]
  /\ cache' = FailCache("Timeout")
  /\ pc' = [pc EXCEPT ![c] = "Idle"]
  /\ res' = [res EXCEPT ![c] = "Timeout"]
  /\ holder' = 0
  /\ UNCHANGED <<m, skew, jumps, dl, ops, servedExpired>>

Finish(c) ==
  /\ pc[c] = "Finishing"
  /\ UNCHANGED <<m, skew, jumps, cache, dl, ops, holder>>
  /\ \/ /\ Lookup = "Hit"
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "Served"]
        /\ servedExpired' = ServeGhost
     \/ /\ Lookup = "Err"
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = cache.fkind]
        /\ UNCHANGED servedExpired
     \/ /\ Lookup = "Miss"
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "Expired"]
        /\ UNCHANGED servedExpired

CancelWaiting(c) ==
  /\ pc[c] = "Waiting"
  /\ pc' = [pc EXCEPT ![c] = "Idle"]
  /\ res' = [res EXCEPT ![c] = "Cancelled"]
  /\ UNCHANGED <<m, skew, jumps, cache, dl, ops, holder, servedExpired>>

CancelFetching(c) ==
  /\ pc[c] = "Fetching"
  /\ pc' = [pc EXCEPT ![c] = "Idle"]
  /\ res' = [res EXCEPT ![c] = "Cancelled"]
  /\ holder' = 0
  /\ UNCHANGED <<m, skew, jumps, cache, dl, ops, servedExpired>>

Tick ==
  /\ m < MaxT
  /\ m' = m + 1
  /\ UNCHANGED <<skew, jumps, cache, pc, dl, ops, res, holder, servedExpired>>

Jump ==
  /\ jumps < MaxJumps
  /\ \E s \in Skews : (s /= skew /\ skew' = s /\ jumps' = jumps + 1)
  /\ UNCHANGED <<m, cache, pc, dl, ops, res, holder, servedExpired>>

Step(c) == Start(c) \/ Acquire(c) \/ LockTimeout(c) \/ ProviderReturn(c)
             \/ FetchTimeout(c) \/ Finish(c)

Next == Tick \/ Jump \/ \E c \in Callers : (Step(c) \/ CancelWaiting(c) \/ CancelFetching(c))

Spec == Init /\ [][Next]_vars /\ WF_vars(Tick) /\ \A c \in Callers : WF_vars(Step(c))

-----------------------------------------------------------------------------
TypeOK ==
  /\ m \in 0..MaxT
  /\ skew \in Skews
  /\ jumps \in 0..MaxJumps
  /\ cache.st \in {"Empty", "Ready", "Failed"}
  /\ cache.pubM \in 0..MaxT
  /\ pc \in [Callers -> {"Idle", "Waiting", "Fetching", "Finishing"}]
  /\ ops \in [Callers -> 0..MaxOps]
  /\ res \in [Callers -> {"none", "Served", "Busy", "Timeout", "Expired",
                          "Provider", "InvalidCreds", "Cancelled"}]
  /\ holder \in {0} \cup Callers
  /\ servedExpired \in BOOLEAN

NoExpiredServe == ~servedExpired

FreshWindowBound == cache.st = "Ready" => cache.refM - cache.pubM <= CapT

SingleRefresh == Cardinality({c \in Callers : pc[c] = "Fetching"}) <= 1

LockConsistency == \A c \in Callers : (pc[c] = "Fetching" <=> holder = c)

AdmissionBound == Cardinality(Adm) <= MaxWaiters

NoFetchInBackoff ==
  \A c \in Callers : pc[c] = "Fetching" =>
      ~(cache.st = "Failed" /\ m < cache.retryAt)

Progress == \A c \in Callers :
  (pc[c] \in {"Waiting", "Fetching", "Finishing"}) ~> (pc[c] = "Idle")

FinishWindow == \A c \in Callers : pc[c] = "Finishing" => Lookup = "Hit"
=============================================================================
