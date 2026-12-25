------------------------- MODULE CredentialsCache -------------------------
(***************************************************************************
Model of the AWS model-credentials cache:
  crates/aws/src/model_credentials/cache.rs        (Cache, Cached, read/publish)
  crates/aws/src/model_credentials.rs               (resolve/refresh/fetch, semaphores)

Time: m is true monotonic time in ticks, 0..MaxT, and is also the AWS clock:
AWS validity is modelled as "true time m < expiry", and provider expiries
(Exps) are on that same tick scale. The local wall clock is
Wall == m + skew - SkewBase, where skew is changed by bounded Jump actions
(wall-clock jumps). Local clock lag relative to AWS is -(skew - SkewBase).

Concurrency: Callers resolve concurrently. Refresh admission is a counting
semaphore (MaxWaiters, try_acquire -> Busy). Refresh is a 1-permit lock
(holder). Provider calls are asynchronous and may stall until the deadline.
Callers can be cancelled while waiting or while fetching.

Modelling notes: Rust runs try_acquire and the first poll of refresh.acquire()
without an await in between; the model splits them into Start and Acquire, so
it also allows Tick interleavings there (a superset). With MaxWaiters = 1 a
Waiting caller excludes any Fetching caller (both are admitted), so the refresh
lock is never contended in CredentialsCache.cfg; CredentialsCache_Waiters2.cfg
exercises contention.
***************************************************************************)
EXTENDS Integers, FiniteSets

CONSTANTS
  Callers,       \* caller ids, e.g. 1..3
  MaxT,          \* bound on monotonic clock
  ResolveTO,     \* resolve_timeout (ticks)
  Backoff,       \* failure_backoff (ticks)
  RB,            \* refresh_before_expiry (ticks)
  NonExpTTL,     \* non_expiring_ttl (ticks)
  CapT,          \* refresh TTL cap (ticks); cache.rs:52 caps ttl at 86_400s
  MaxWaiters,    \* max_refresh_waiters
  MaxOps,        \* resolve calls per caller
  Skews,         \* allowed values of skew; actual (wall - monotonic) = skew - SkewBase
  SkewBase,      \* offset so that cfg files need no negative literals
  MaxJumps,      \* wall-clock jump budget
  Exps,          \* provider expiry choices (AWS-clock ticks, same scale as m); may contain NOEXP
  NOEXP          \* sentinel integer meaning "credentials never expire"

VARIABLES
  m,              \* true monotonic time
  skew,           \* wall - monotonic offset
  jumps,          \* wall jumps taken so far
  cache,          \* the Cache state (record, see below)
  pc,             \* per-caller phase
  dl,             \* per-caller deadline (monotonic)
  ops,            \* per-caller resolve calls started
  res,            \* per-caller result of last resolve
  holder,         \* refresh permit holder (0 = free)
  servedExpired   \* ghost: credentials handed out at/after true expiry

vars == <<m, skew, jumps, cache, pc, dl, ops, res, holder, servedExpired>>

Wall == m + skew - SkewBase

\* Cache record. st in {"Empty","Ready","Failed"}.
\* Ready:  exp (provider expiry or NOEXP), pubM (monotonic time published),
\*         refM (monotonic refresh_at), wallRef (expiry -
\*         refresh_before_expiry, or NOEXP)
\* Failed: fkind (error kind replayed to readers), retryAt (monotonic)
NoEntry == [st |-> "Empty", exp |-> 0, pubM |-> 0, refM |-> 0, wallRef |-> 0,
            retryAt |-> 0, fkind |-> "none"]

\* cache.rs:64-66  Cached::fresh
Fresh(w) == cache.st = "Ready" /\ m < cache.refM
              /\ (cache.wallRef = NOEXP \/ w < cache.wallRef)

\* cache.rs:100-116  Cache::read.  Hit = Ok(Some), Err = Err(failure),
\* Miss = Ok(None).
Lookup ==
  IF Fresh(Wall) THEN "Hit"
  ELSE IF cache.st = "Failed" /\ m < cache.retryAt THEN "Err"
  ELSE "Miss"

\* model_credentials.rs:142-146  admission semaphore holders
Adm == {c \in Callers : pc[c] \in {"Waiting", "Fetching"}}

\* cache.rs:118-145  Cache::publish, Err branch
FailCache(k) == [st |-> "Failed", exp |-> 0, pubM |-> m, refM |-> 0,
                 wallRef |-> 0, retryAt |-> m + Backoff, fkind |-> k]

\* cache.rs:36-56  Cached::new expiry and TTL computation.
\* Ok iff no expiry, or expiry - RB is strictly after local wall time
\* (checked_sub / duration_since / non-zero ttl filters).
ValidExp(e) == e = NOEXP \/ e - RB > Wall

\* cache.rs:44-56, 118-130  Cached::new Ok branch then publish Ok branch.
\* refM = m + ttl where ttl = wallRef - Wall (wall-derived), so the monotonic
\* bound is computed from the wall reading taken at fetch time; cache.rs:52
\* caps ttl at CapT (86_400s) before adding it to the monotonic clock.
ReadyCache(e) ==
  IF e = NOEXP
  THEN [st |-> "Ready", exp |-> NOEXP, pubM |-> m,
        refM |-> m + (IF NonExpTTL < CapT THEN NonExpTTL ELSE CapT),
        wallRef |-> NOEXP, retryAt |-> 0, fkind |-> "none"]
  ELSE [st |-> "Ready", exp |-> e, pubM |-> m,
        refM |-> m + (IF e - RB - Wall < CapT THEN e - RB - Wall ELSE CapT),
        wallRef |-> e - RB, retryAt |-> 0, fkind |-> "none"]

\* Ghost check on serving: credentials handed out with true time >= expiry.
ServeGhost == servedExpired \/ (cache.exp /= NOEXP /\ m >= cache.exp)

\* Provider outcomes: ProvErr (provider failure), BadCreds (identity validation),
\* or a success carrying one of Exps.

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

\* Start of resolve(): try_cached (model_credentials.rs:117-123), then
\* refresh() admission (model_credentials.rs:141-146) if no cached value.
\* Deadline = now + resolve_timeout (model_credentials.rs:147-149).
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
        /\ \/ /\ Cardinality(Adm) < MaxWaiters       \* try_acquire succeeds
              /\ pc' = [pc EXCEPT ![c] = "Waiting"]
              /\ dl' = [dl EXCEPT ![c] = m + ResolveTO]
              /\ UNCHANGED <<res, servedExpired>>
           \/ /\ Cardinality(Adm) >= MaxWaiters      \* refresh.rs:146 -> Busy
              /\ pc' = [pc EXCEPT ![c] = "Idle"]
              /\ res' = [res EXCEPT ![c] = "Busy"]
              /\ UNCHANGED <<dl, servedExpired>>

\* refresh(): timeout_at(deadline, refresh.acquire()) followed by the
\* re-check read (model_credentials.rs:150-161). The lock is free and the
\* deadline has not passed.
Acquire(c) ==
  /\ pc[c] = "Waiting" /\ holder = 0 /\ m < dl[c]
  /\ UNCHANGED <<m, skew, jumps, dl, ops, servedExpired>>
  /\ \/ /\ Lookup = "Hit"                           \* another refresher just published
        /\ pc' = [pc EXCEPT ![c] = "Finishing"]    \* refresh returns Ok
        /\ holder' = 0
        /\ UNCHANGED <<cache, res>>
     \/ /\ Lookup = "Err"                           \* replay Failed within backoff
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = cache.fkind]
        /\ holder' = 0
        /\ UNCHANGED cache
     \/ /\ Lookup = "Miss"                          \* must fetch
        /\ pc' = [pc EXCEPT ![c] = "Fetching"]
        /\ holder' = c
        /\ UNCHANGED <<cache, res>>

\* model_credentials.rs:150-152: deadline fires while waiting for the lock.
\* No publish happens on this path.
LockTimeout(c) ==
  /\ pc[c] = "Waiting" /\ m >= dl[c]
  /\ pc' = [pc EXCEPT ![c] = "Idle"]
  /\ res' = [res EXCEPT ![c] = "Timeout"]
  /\ UNCHANGED <<m, skew, jumps, cache, dl, ops, holder, servedExpired>>

\* model_credentials.rs:170-177 fetch() returns in time; then
\* cache.rs:118-145 publish(). Outcome is nondeterministic.
ProviderReturn(c) ==
  /\ pc[c] = "Fetching" /\ m < dl[c]
  /\ UNCHANGED <<m, skew, jumps, dl, ops, servedExpired>>
  /\ holder' = 0
  /\ \/ /\ cache' = FailCache("Provider")          \* provider error
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "Provider"]
     \/ /\ cache' = FailCache("InvalidCreds")       \* identity validation
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "InvalidCreds"]
     \/ \E e \in Exps :
          IF ValidExp(e)
          THEN /\ cache' = ReadyCache(e)
               /\ pc' = [pc EXCEPT ![c] = "Finishing"]  \* refresh Ok -> resolve re-reads
               /\ UNCHANGED res
          ELSE /\ cache' = FailCache("Expired")       \* cache.rs:36-49 Expired
               /\ pc' = [pc EXCEPT ![c] = "Idle"]
               /\ res' = [res EXCEPT ![c] = "Expired"]

\* model_credentials.rs:171-174: deadline fires during provider call. The
\* timeout error IS published (fetch result is stored, cache.rs:118-145).
FetchTimeout(c) ==
  /\ pc[c] = "Fetching" /\ m >= dl[c]
  /\ cache' = FailCache("Timeout")
  /\ pc' = [pc EXCEPT ![c] = "Idle"]
  /\ res' = [res EXCEPT ![c] = "Timeout"]
  /\ holder' = 0
  /\ UNCHANGED <<m, skew, jumps, dl, ops, servedExpired>>

\* model_credentials.rs:117-122 second try_cached() after refresh() returned Ok.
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
     \/ /\ Lookup = "Miss"                          \* ok_or(Expired)
        /\ pc' = [pc EXCEPT ![c] = "Idle"]
        /\ res' = [res EXCEPT ![c] = "Expired"]
        /\ UNCHANGED servedExpired

\* Future dropped while waiting for the refresh lock: no state change.
\* No direct test in tests.rs (tests.rs:80-100 cancels during the provider call).
CancelWaiting(c) ==
  /\ pc[c] = "Waiting"
  /\ pc' = [pc EXCEPT ![c] = "Idle"]
  /\ res' = [res EXCEPT ![c] = "Cancelled"]
  /\ UNCHANGED <<m, skew, jumps, cache, dl, ops, holder, servedExpired>>

\* Future dropped during provider call: permits released, nothing published.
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

\* Safety 1: no credentials are ever handed out at or after their true expiry.
NoExpiredServe == ~servedExpired

\* Safety 1b: the monotonic freshness window of a Ready entry never exceeds
\* the cache.rs:52 TTL cap (ttl is min()'d with 86_400s before being added
\* to the monotonic clock).
FreshWindowBound == cache.st = "Ready" => cache.refM - cache.pubM <= CapT

\* Safety 2: at most one provider call in flight (refresh permit = 1).
SingleRefresh == Cardinality({c \in Callers : pc[c] = "Fetching"}) <= 1

\* Safety 3: the refresh permit is held exactly by the caller that is fetching.
LockConsistency == \A c \in Callers : (pc[c] = "Fetching" <=> holder = c)

\* Safety 4: admission semaphore never over-subscribed.
AdmissionBound == Cardinality(Adm) <= MaxWaiters

\* Safety 5: no provider call is started (or continues) while a Failed entry
\* is still within its backoff window (retry_at not reached).
NoFetchInBackoff ==
  \A c \in Callers : pc[c] = "Fetching" =>
      ~(cache.st = "Failed" /\ m < cache.retryAt)

\* Liveness: every admitted or waiting resolve terminates (under weak fairness).
Progress == \A c \in Callers :
  (pc[c] \in {"Waiting", "Fetching", "Finishing"}) ~> (pc[c] = "Idle")

\* Diagnostic only (expected to FAIL): a caller in Finishing still finds the
\* cache fresh. Shows the window between refresh() Ok and the second read.
FinishWindow == \A c \in Callers : pc[c] = "Finishing" => Lookup = "Hit"
=============================================================================
