------------------------------ MODULE Adaptive ------------------------------
(**** AIMD concurrency controller, admission queue, server-paced cooldowns,
      and the epoch fence.

 Refinement map (crates/engine/src/limiter/):
   ReadEpoch / AdmitCas / Park / TakeNotify
       adaptive.rs try_acquire (epoch.load BEFORE the active CAS),
       admission.rs acquire_local loop (try_acquire -> notified enable ->
       recheck -> select{cancel, rejected, notified}).
   ThrottleFence / ThrottleStale / ThrottleCutRead / ThrottleCutStore
       adaptive.rs throttle(): CAS epoch fence, in_flight read, AIMD cut
       compute, target store, notify_waiters.
   FlySuccessCross / FlySuccessInc / FlySuccessNoop
       adaptive.rs success(): noop while unlearned; one AIMD growth per
       crossing; plain increment below the crossing point.
   EndAttempt
       ConcurrencyPermit Drop: active - 1, then notify_one.
   BeginAttempt / PaceTick
       admission.rs admit: wait_until(due_at) (pacing.rs cooldown), then
       the acquire loop. Cooldowns are modelled as countdowns (equivalent
       to max(cooldown, now + d) hints).
   FlyRetryAfterHint / HintReject
       bucket.rs feedback Retry-After path + pacing.rs apply_hint.
   AttemptThrottleEnd / AttemptOkEnd / AttemptTransientEnd /
   AttemptTimeoutEnd / BackoffEnd
       execute_inner retry loop + retry.rs budgets and backoff
       (jitter abstracted away).

 Race A (stale-tag admission): the permit epoch is sampled BEFORE the
   admission CAS, so a request admitted after a cut can carry the pre-cut
   epoch; its throttle fails the fence and the cut it witnessed is lost.
   CONSTANT SampleEpoch = "BeforeCas" models the current code, "Atomic"
   the fix (epoch sampled inside the same critical section as admission).
 Race B (lost cut): throttle() fences, reads in_flight, computes the cut,
   then STOREs the target. Two generations racing interleave read/store
   and the later store wins. CONSTANT CutStoreMode = "Store" models the
   current code, "Update" the fix (recompute from the current target at
   store time).
*)

EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    NumWorkers,         (* concurrent callers, >= 2 *)
    MaxActive,          (* modelled capacity of the active counter *)
    ConfiguredTarget,   (* 0 = unset bucket (unlearned), else learned *)
    MaxTarget,
    MaxSuccesses,
    MaxEpoch,
    MaxHintDelay,       (* Retry-After delay bound, in ticks *)
    MaxThrottleRetries, (* MAX_THROTTLE_RETRIES analogue (code: 8) *)
    MaxBackoff,         (* backoff sleep bound, ticks *)
    MaxAttempts,        (* max_attempts analogue *)
    MaxTimeouts,        (* timeouts budget before exhaustion.  The shipped
                          cfg sets 1, so the model exhausts on the FIRST
                          timeout; the code exhausts on the SECOND, at
                          timeouts >= 2 (execution.rs:120). *)
    FenceOn,            (* FALSE: throttle skips the epoch fence *)
    SampleEpoch,        (* "BeforeCas" | "Atomic" *)
    CutStoreMode,       (* "Store" | "Update" *)
    StoreNotifyPermit,  (* FALSE: notify_one stores no permit when idle *)
    MaxGrowths,        (* success-driven growth bound *)
    MaxCutsPerGen      (* fence cuts per generation bound *)

VARIABLES
    epoch, active, target, learned, successes,
    cooldown_left,    (* pacing cooldown remaining, 0 = none *)
    rejected, notify1, peak,
    bumps,            (* epoch values consumed by a successful fence CAS *)
    growths,          (* success-driven target increments *)
    gen_cut_count,    (* cuts attributed to each epoch *)
    target_cut,       (* a cut happened since the last success crossing *)
    cut_monotone_violated, (* history: a learned cut RAISED the target *)
    phase,            (* per-worker lifecycle *)
    wtag,             (* epoch sampled at ReadEpoch *)
    admit_gen,        (* epoch at admission *)
    outcome,          (* per-worker outcome decision *)
    pending_throttle, (* throttle feedback in flight *)
    fenced,           (* worker past the fence, computing/storing a cut *)
    cut_candidate, cut_inflight,
    throttles_left, attempts_left, timeouts_left,
    backoff_left, pace_left,
    dropped

vars == <<epoch, active, target, learned, successes, cooldown_left,
         rejected, notify1, peak, bumps, growths, gen_cut_count,
         target_cut, cut_monotone_violated, phase, wtag, admit_gen,
         outcome, pending_throttle, fenced, dropped, cut_candidate,
         cut_inflight, throttles_left, attempts_left, timeouts_left,
         backoff_left, pace_left>>

ASSUME NumWorkers >= 2
ASSUME MaxActive >= 1
ASSUME ConfiguredTarget <= MaxTarget
ASSUME MaxEpoch >= 1
ASSUME MaxHintDelay >= 1
ASSUME MaxThrottleRetries >= 1
ASSUME MaxBackoff >= 1
ASSUME MaxAttempts >= 1
ASSUME MaxTimeouts >= 1
ASSUME MaxGrowths >= 1
ASSUME MaxCutsPerGen >= 1
ASSUME FenceOn => MaxEpoch >= NumWorkers * (MaxThrottleRetries + 1)

WORKERS  == 1 .. NumWorkers
EPOCHS   == 0 .. MaxEpoch
PHASES   == {"None", "Pace", "Tag", "Wait", "Fly", "Backoff", "Done"}
OUTCOMES == {"None", "Throttle", "Success", "Transient", "Timeout", "RetryAfter"}

ThrottleTarget(t) ==
    LET whole == (t \div 10) * 7
        fraction == ((t % 10) * 7) \div 10
    IN  IF whole + fraction >= 1 THEN whole + fraction ELSE 1

Waiters == { w \in WORKERS : phase[w] = "Wait" }

Init ==
    /\ epoch = 0
    /\ active = 0
    /\ target = ConfiguredTarget
    /\ learned = (ConfiguredTarget > 0)
    /\ successes = 0
    /\ cooldown_left = 0
    /\ rejected = FALSE
    /\ notify1 = FALSE
    /\ peak = 0
    /\ bumps = {}
    /\ growths = 0
    /\ gen_cut_count = [ g \in EPOCHS |-> 0 ]
    /\ target_cut = FALSE
    /\ cut_monotone_violated = FALSE
    /\ phase = [ w \in WORKERS |-> "None" ]
    /\ wtag = [ w \in WORKERS |-> 0 ]
    /\ admit_gen = [ w \in WORKERS |-> 0 ]
    /\ outcome = [ w \in WORKERS |-> "None" ]
    /\ pending_throttle = [ w \in WORKERS |-> FALSE ]
    /\ fenced = [ w \in WORKERS |-> FALSE ]
    /\ cut_candidate = [ w \in WORKERS |-> 0 ]
    /\ cut_inflight = [ w \in WORKERS |-> 0 ]
    /\ throttles_left = [ w \in WORKERS |-> MaxThrottleRetries ]
    /\ attempts_left = [ w \in WORKERS |-> MaxAttempts ]
    /\ timeouts_left = [ w \in WORKERS |-> MaxTimeouts ]
    /\ backoff_left = [ w \in WORKERS |-> 0 ]
    /\ dropped = [ w \in WORKERS |-> FALSE ]
    /\ pace_left = [ w \in WORKERS |-> 0 ]

(**** Actions: request lifecycle. ****)
(** execute_inner -> attempt(): pacing wait_until(due_at), then admit.
    Rejection cancels every select (HintReject broadcast); cancellation
    is modelled by the Retry module. Each new attempt resets the
    per-attempt outcome markers; budgets persist. **)
BeginAttempt(w) ==
    /\ phase[w] = "None"
    /\ outcome' = [outcome EXCEPT ![w] = "None"]
    /\ pending_throttle' = [pending_throttle EXCEPT ![w] = FALSE]
    /\ fenced' = [fenced EXCEPT ![w] = FALSE]
    /\ \/ rejected /\ phase' = [phase EXCEPT ![w] = "Done"]
          /\ pace_left' = [pace_left EXCEPT ![w] = 0]
       \/ ~rejected /\ cooldown_left = 0 /\ phase' = [phase EXCEPT ![w] = "Tag"]
          /\ pace_left' = [pace_left EXCEPT ![w] = 0]
       \/ ~rejected /\ cooldown_left > 0
            /\ phase' = [phase EXCEPT ![w] = "Pace"]
            /\ pace_left' = [pace_left EXCEPT ![w] = cooldown_left]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   cut_candidate, cut_inflight, throttles_left,
                   attempts_left, timeouts_left, backoff_left, dropped>>

PaceTick(w) ==
    /\ phase[w] = "Pace"
    /\ \/ cooldown_left > 0
            /\ cooldown_left' = cooldown_left - 1
            /\ pace_left' = [pace_left EXCEPT ![w] = cooldown_left - 1]
            /\ phase' = phase
       \/ cooldown_left = 0
            /\ pace_left[w] >= 1
            /\ cooldown_left' = cooldown_left
            /\ pace_left' = [pace_left EXCEPT ![w] = pace_left[w] - 1]
            /\ \/ pace_left[w] - 1 >= 1
                   /\ phase' = phase
               \/ pace_left[w] = 1
                   /\ phase' = [phase EXCEPT ![w] = "Tag"]
    /\ UNCHANGED <<epoch, active, target, learned, successes,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, dropped>>

(** Admission (admission.rs acquire_local + adaptive.rs try_acquire).
    ReadEpoch samples the epoch BEFORE the admission CAS (race A); with
    SampleEpoch = "Atomic" the fix samples it inside the critical
    section instead, modelled by AdmitCas re-sampling wtag. **)
ReadEpoch(w) ==
    /\ phase[w] = "Tag"
    /\ wtag' = [wtag EXCEPT ![w] = epoch]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, phase, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, pace_left, dropped>>

AdmitCas(w) ==
    /\ phase[w] = "Tag"
    /\ (~learned \/ active < target)
    /\ active < MaxActive
    /\ active' = active + 1
    /\ phase' = [phase EXCEPT ![w] = "Fly"]
    /\ admit_gen' = [admit_gen EXCEPT ![w] = epoch]
    /\ wtag' = [wtag EXCEPT ![w] = IF SampleEpoch = "Atomic" THEN epoch ELSE wtag[w]]
    /\ dropped' = [dropped EXCEPT ![w] = FALSE]
    /\ peak' = IF active + 1 > peak THEN active + 1 ELSE peak
    /\ UNCHANGED <<epoch, target, learned, successes, cooldown_left,
                   rejected, notify1, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, outcome,
                   pending_throttle, fenced, cut_candidate, cut_inflight,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left>>

(** Park: notified enable + recheck fails + the select parks. **)
Park(w) ==
    /\ phase[w] = "Tag"
    /\ phase' = [phase EXCEPT ![w] = "Wait"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, pace_left, dropped>>

(** The select resolves on notified: consume the permit, recheck. **)
TakeNotify(w) ==
    /\ phase[w] = "Wait"
    /\ notify1
    /\ notify1' = FALSE
    /\ phase' = [phase EXCEPT ![w] = "Tag"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, pace_left, dropped>>

(** HintReject: an invalid or excessive Retry-After hint. The rejected
    token cancels every select (admit, attempt, backoff, pacing); flying
    permits are dropped as those selects resolve. **)
HintReject(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ rejected' = TRUE
    /\ active' = 0
    /\ phase' = [ v \in WORKERS |-> "Done" ]
    /\ UNCHANGED <<epoch, target, learned, successes, cooldown_left,
                   notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, pace_left, dropped>>

(**** Actions: request outcomes and the throttle fence chain. ****)

(** AttemptThrottled: bucket.feedback Throttled -> pacing + throttle. **)
FlyThrottle(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ outcome' = [outcome EXCEPT ![w] = "Throttle"]
    /\ pending_throttle' = [pending_throttle EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, phase, wtag, admit_gen,
                   fenced, cut_candidate, cut_inflight, throttles_left,
                   attempts_left, timeouts_left, backoff_left, pace_left, dropped>>

(** throttle() epoch fence: CAS(epoch, epoch+1) succeeds only for the
    generation the request was admitted in (wtag). With FenceOn = FALSE
    the fence is skipped and the cut is attributed to the current epoch. **)
ThrottleFence(w) ==
    /\ pending_throttle[w]
    /\ ~fenced[w]
    /\ (~FenceOn \/ wtag[w] = epoch)
    /\ \/ FenceOn
           /\ epoch' = epoch + 1
           /\ bumps' = bumps \cup {wtag[w]}
           /\ gen_cut_count' = [gen_cut_count EXCEPT ![wtag[w]] = gen_cut_count[wtag[w]] + 1]
       \/ ~FenceOn
            /\ UNCHANGED <<epoch, bumps>>
            /\ gen_cut_count' = [gen_cut_count EXCEPT ![epoch] = gen_cut_count[epoch] + 1]
    /\ fenced' = [fenced EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, growths, target_cut,
                   cut_monotone_violated, phase, wtag, admit_gen,
                   pending_throttle, cut_candidate, cut_inflight, outcome,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left, dropped>>

(** Fence CAS failed: a newer generation already fenced; this throttle's
    cut is skipped entirely (the stale-holder write is suppressed) and
    the hint is consumed: pending_throttle[w] is cleared. **)
ThrottleStale(w) ==
    /\ pending_throttle[w]
    /\ ~fenced[w]
    /\ FenceOn
    /\ wtag[w] # epoch
    /\ pending_throttle' = [pending_throttle EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, phase, wtag, admit_gen,
                   fenced, cut_candidate, cut_inflight, outcome,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left, dropped>>

(** Fence passed: read in_flight and compute the AIMD cut target. **)
ThrottleCutRead(w) ==
    /\ fenced[w]
    /\ cut_inflight' = [cut_inflight EXCEPT ![w] = active]
    /\ cut_candidate' = [cut_candidate EXCEPT ![w] =
            ThrottleTarget(IF learned THEN IF target < active THEN target ELSE active
                          ELSE active)]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, phase, wtag, admit_gen,
                   fenced, outcome, pending_throttle, throttles_left,
                   attempts_left, timeouts_left, backoff_left, pace_left, dropped>>

(** Store the cut: learned := true, successes reset, wake every waiter.
    Race B: with CutStoreMode = "Store" the stored value was computed
    from the target/in_flight read above (a concurrent cut's store can be
    overwritten); "Update" recomputes from the CURRENT target at store
    time. cut_monotone_violated records a learned cut that RAISED the
    target. **)
ThrottleCutStore(w) ==
    /\ fenced[w]
    /\ \/ CutStoreMode = "Store"
         /\ target' = cut_candidate[w]
       \/ CutStoreMode = "Update"
         /\ target' = ThrottleTarget(IF target < cut_inflight[w] THEN target ELSE cut_inflight[w])
    /\ learned' = TRUE
    /\ successes' = 0
    /\ fenced' = [fenced EXCEPT ![w] = FALSE]
    /\ pending_throttle' = [pending_throttle EXCEPT ![w] = FALSE]
    /\ phase' = [ v \in WORKERS |-> IF phase[v] = "Wait" THEN "Tag" ELSE phase[v] ]
    /\ target_cut' = TRUE
    /\ cut_monotone_violated' =
         (cut_monotone_violated \/ (learned /\ target' > target))
    /\ UNCHANGED <<epoch, active, cooldown_left, rejected, notify1, peak,
                   bumps, growths, gen_cut_count, wtag, admit_gen,
                   cut_candidate, cut_inflight, outcome, throttles_left,
                   attempts_left, timeouts_left, backoff_left, pace_left, dropped>>

(**** Actions: success and transient/timeout outcomes. ****)

(** success(): one AIMD growth per crossing (test_success_grows_one_per_crossing). **)
FlySuccessCross(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ learned
    /\ successes + 1 >= target
    /\ successes' = 0
    /\ target' = IF target < MaxTarget THEN target + 1 ELSE target
    /\ growths' = growths + 1
    /\ outcome' = [outcome EXCEPT ![w] = "Success"]
    /\ phase' = [ v \in WORKERS |-> IF phase[v] = "Wait" THEN "Tag" ELSE phase[v] ]
    /\ target_cut' = FALSE
    /\ UNCHANGED <<epoch, active, cooldown_left, rejected, notify1, peak,
                   bumps, gen_cut_count, wtag, admit_gen, pending_throttle,
                   fenced, cut_candidate, cut_inflight, throttles_left,
                   attempts_left, timeouts_left, backoff_left, pace_left,
                   cut_monotone_violated, learned, dropped>>

(** success(): below the crossing point, just count. **)
FlySuccessInc(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ learned
    /\ successes + 1 < target
    /\ successes' = successes + 1
    /\ outcome' = [outcome EXCEPT ![w] = "Success"]
    /\ UNCHANGED <<epoch, active, target, cooldown_left, rejected, notify1,
                   peak, bumps, growths, gen_cut_count, target_cut,
                   cut_monotone_violated, phase, wtag, admit_gen,
                   pending_throttle, fenced, cut_candidate, cut_inflight,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left, learned, dropped>>

(** success() before any throttle: no-op (test_success_before_any_throttle). **)
FlySuccessNoop(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ ~learned
    /\ outcome' = [outcome EXCEPT ![w] = "Success"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, phase, wtag, admit_gen,
                   pending_throttle, fenced, cut_candidate, cut_inflight,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left, dropped>>

(** Transient / Timeout outcomes. **)
FlyTransient(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ outcome' = [outcome EXCEPT ![w] = "Transient"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, phase, wtag, admit_gen,
                   pending_throttle, fenced, cut_candidate, cut_inflight,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left, dropped>>

FlyTimeout(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ outcome' = [outcome EXCEPT ![w] = "Timeout"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, phase, wtag, admit_gen,
                   pending_throttle, fenced, cut_candidate, cut_inflight,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left, dropped>>

(** RetryAfter valid delay: pacing cooldown = max(cooldown, now + d). **)
FlyRetryAfterHint(w, d) ==
    /\ d \in 1 .. MaxHintDelay
    /\ phase[w] = "Fly"
    /\ outcome[w] = "None"
    /\ cooldown_left' = IF cooldown_left < d THEN d ELSE cooldown_left
    /\ outcome' = [outcome EXCEPT ![w] = "RetryAfter"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, rejected,
                   notify1, peak, bumps, growths, gen_cut_count, target_cut,
                   cut_monotone_violated, phase, wtag, admit_gen,
                   pending_throttle, fenced, cut_candidate, cut_inflight,
                   throttles_left, attempts_left, timeouts_left,
                   backoff_left, pace_left, dropped>>

(**** Actions: attempt end (permit drop + retry decision). ****)

(** Attempt permit Drop: active - 1, then notify_one wakes one waiter
    (StoreNotifyPermit = FALSE models notify_one storing no permit when
    idle: the next parker sleeps forever). The worker keeps phase "Fly"
    until its retry-decision action fires. The dropped flag makes the
    permit drop happen exactly once per admission. **)
EndAttempt(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] # "None"
    /\ ~dropped[w]
    /\ dropped' = [dropped EXCEPT ![w] = TRUE]
    /\ active' = active - 1
    /\ notify1' = IF Waiters = {} THEN (IF StoreNotifyPermit THEN TRUE ELSE FALSE)
                  ELSE notify1
    /\ phase' = IF Waiters = {} THEN phase
                ELSE [phase EXCEPT ![CHOOSE x \in Waiters : TRUE] = "Tag"]
    /\ UNCHANGED <<epoch, target, learned, successes, cooldown_left,
                   rejected, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, pace_left>>

(** execute_inner retry decision after a throttle: throttles < MAX ->
    backoff and retry; otherwise Exhausted. **)
AttemptThrottleEnd(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "Throttle"
    /\ \/ throttles_left[w] >= 1
         /\ throttles_left' = [throttles_left EXCEPT ![w] = throttles_left[w] - 1]
         /\ phase' = [phase EXCEPT ![w] = "Backoff"]
         /\ \E b \in 1 .. MaxBackoff : backoff_left' = [backoff_left EXCEPT ![w] = b]
       \/ throttles_left[w] = 0
         /\ phase' = [phase EXCEPT ![w] = "Done"]
         /\ throttles_left' = throttles_left
         /\ backoff_left' = backoff_left
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, attempts_left, timeouts_left, pace_left, dropped>>

(** Ok -> return. **)
AttemptOkEnd(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "Success"
    /\ phase' = [phase EXCEPT ![w] = "Done"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, pace_left, dropped>>

(** Transient / RetryAfter: attempts budget (max_attempts). **)
AttemptTransientEnd(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] \in {"Transient", "RetryAfter"}
    /\ \/ attempts_left[w] >= 1
         /\ attempts_left' = [attempts_left EXCEPT ![w] = attempts_left[w] - 1]
         /\ phase' = [phase EXCEPT ![w] = "Backoff"]
         /\ \E b \in 1 .. MaxBackoff : backoff_left' = [backoff_left EXCEPT ![w] = b]
       \/ attempts_left[w] = 0
         /\ phase' = [phase EXCEPT ![w] = "Done"]
         /\ attempts_left' = attempts_left
         /\ backoff_left' = backoff_left
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate, cut_inflight, throttles_left,
                   timeouts_left, pace_left, dropped>>

(** Timeout: attempts and timeouts budgets.  The code exhausts after 2
    timeouts even when attempts remain (test_timeout_retries_are_bounded,
    execution.rs:120); the shipped cfg's MaxTimeouts = 1 exhausts one
    timeout earlier. **)
AttemptTimeoutEnd(w) ==
    /\ phase[w] = "Fly"
    /\ outcome[w] = "Timeout"
    /\ \/ attempts_left[w] >= 1 /\ timeouts_left[w] >= 1
           /\ attempts_left' = [attempts_left EXCEPT ![w] = attempts_left[w] - 1]
           /\ timeouts_left' = [timeouts_left EXCEPT ![w] = timeouts_left[w] - 1]
           /\ \/ (attempts_left[w] - 1 >= 1 /\ timeouts_left[w] - 1 >= 1)
                  /\ phase' = [phase EXCEPT ![w] = "Backoff"]
                  /\ \E b \in 1 .. MaxBackoff : backoff_left' = [backoff_left EXCEPT ![w] = b]
              \/ (attempts_left[w] - 1 = 0 \/ timeouts_left[w] - 1 = 0)
                  /\ phase' = [phase EXCEPT ![w] = "Done"]
                  /\ backoff_left' = backoff_left
       \/ attempts_left[w] = 0
         /\ phase' = [phase EXCEPT ![w] = "Done"]
         /\ attempts_left' = attempts_left
         /\ timeouts_left' = timeouts_left
         /\ backoff_left' = backoff_left
       \/ timeouts_left[w] = 0
         /\ phase' = [phase EXCEPT ![w] = "Done"]
         /\ attempts_left' = attempts_left
         /\ timeouts_left' = timeouts_left
         /\ backoff_left' = backoff_left
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, pace_left, dropped>>

(** Backoff sleep completes; execute_inner loops. **)
BackoffEnd(w) ==
    /\ phase[w] = "Backoff"
    /\ backoff_left[w] >= 1
    /\ backoff_left' = [backoff_left EXCEPT ![w] = backoff_left[w] - 1]
    /\ phase' = [phase EXCEPT ![w] = IF backoff_left[w] = 1 THEN "None" ELSE "Backoff"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, pace_left, dropped>>

Next ==
    \/ \E w \in WORKERS : BeginAttempt(w)
    \/ \E w \in WORKERS : PaceTick(w)
    \/ \E w \in WORKERS : ReadEpoch(w)
    \/ \E w \in WORKERS : AdmitCas(w)
    \/ \E w \in WORKERS : Park(w)
    \/ \E w \in WORKERS : TakeNotify(w)
    \/ \E w \in WORKERS : HintReject(w)
    \/ \E w \in WORKERS : FlyThrottle(w)
    \/ \E w \in WORKERS : ThrottleFence(w)
    \/ \E w \in WORKERS : ThrottleStale(w)
    \/ \E w \in WORKERS : ThrottleCutRead(w)
    \/ \E w \in WORKERS : ThrottleCutStore(w)
    \/ \E w \in WORKERS : FlySuccessCross(w)
    \/ \E w \in WORKERS : FlySuccessInc(w)
    \/ \E w \in WORKERS : FlySuccessNoop(w)
    \/ \E w \in WORKERS : FlyTransient(w)
    \/ \E w \in WORKERS : FlyTimeout(w)
    \/ \E w \in WORKERS, d \in 1 .. MaxHintDelay : FlyRetryAfterHint(w, d)
    \/ \E w \in WORKERS : EndAttempt(w)
    \/ \E w \in WORKERS : AttemptThrottleEnd(w)
    \/ \E w \in WORKERS : AttemptOkEnd(w)
    \/ \E w \in WORKERS : AttemptTransientEnd(w)
    \/ \E w \in WORKERS : AttemptTimeoutEnd(w)
    \/ \E w \in WORKERS : BackoffEnd(w)

(**** TypeOK. ****)
TypeOK ==
    /\ epoch \in 0 .. MaxEpoch
    /\ active \in 0 .. NumWorkers
    /\ target \in 1 .. MaxTarget
    /\ learned \in BOOLEAN
    /\ successes \in 0 .. MaxTarget
    /\ cooldown_left \in 0 .. MaxHintDelay
    /\ rejected \in BOOLEAN
    /\ notify1 \in BOOLEAN
    /\ peak \in 0 .. NumWorkers
    /\ bumps \subseteq EPOCHS
    /\ growths \in 0 .. MaxGrowths
    /\ gen_cut_count \in [EPOCHS -> 0 .. MaxCutsPerGen]
    /\ target_cut \in BOOLEAN
    /\ cut_monotone_violated \in BOOLEAN
    /\ phase \in [WORKERS -> PHASES]
    /\ wtag \in [WORKERS -> EPOCHS]
    /\ admit_gen \in [WORKERS -> EPOCHS]
    /\ outcome \in [WORKERS -> OUTCOMES]
    /\ pending_throttle \in [WORKERS -> BOOLEAN]
    /\ fenced \in [WORKERS -> BOOLEAN]
    /\ dropped \in [WORKERS -> BOOLEAN]
    /\ cut_candidate \in [WORKERS -> 0 .. MaxActive]
    /\ cut_inflight \in [WORKERS -> 0 .. MaxActive]
    /\ throttles_left \in [WORKERS -> 0 .. MaxThrottleRetries]
    /\ attempts_left \in [WORKERS -> 0 .. MaxAttempts]
    /\ timeouts_left \in [WORKERS -> 0 .. MaxTimeouts]
    /\ backoff_left \in [WORKERS -> 0 .. MaxBackoff]
    /\ pace_left \in [WORKERS -> 0 .. MaxHintDelay]

(**** Safety invariants. ****)

(** Each admission holds exactly one permit; the permit drop happens
    exactly once (dropped flag); permits never exceed live workers. **)
ActiveBound == active <= NumWorkers

PeakBounded == peak <= NumWorkers

TargetPositive == target >= 1

SuccessesBelowTarget == learned => successes < target

CooldownBounded == cooldown_left <= MaxHintDelay

(** Every epoch bump is recorded in bumps; with the fence on, each
    generation is cut at most once. **)
CutsFenced == epoch = Cardinality(bumps)

OneCutPerGeneration == FenceOn => \A g \in EPOCHS : gen_cut_count[g] <= 1

(** A learned AIMD cut never RAISES the target (race B: violated by
    CutStoreMode = "Store"). **)
CutMonotone == ~cut_monotone_violated

(** With SampleEpoch = "Atomic" a flying request's sampled epoch always
    equals its admission generation (race A: violated by "BeforeCas"). **)
AdmissionTagAligned ==
    SampleEpoch = "Atomic" =>
        \A w \in WORKERS : phase[w] = "Fly" => wtag[w] = admit_gen[w]

(** Under "BeforeCas" a request can sample the epoch before a cut and still
    be admitted after it, carrying a stale tag.  Its throttle then fails the
    fence CAS (ThrottleStale) and the cut it witnessed is lost: the stale
    permit is never fenced.  Falsifiable only under "BeforeCas"; vacuous
    under "Atomic", where AdmitCas re-samples wtag to the admission epoch. **)
StaleTagFenced ==
    SampleEpoch = "BeforeCas" =>
        \A w \in WORKERS : (wtag[w] # admit_gen[w]) => fenced[w]

(**** Liveness. ****)

AllRequestsDone == \A w \in WORKERS : <>(phase[w] = "Done")

WaitersAdmitted == <>[] ~(\E w \in WORKERS : phase[w] = "Wait")

ThrottleChainProgress ==
    \A w \in WORKERS :
        []( (pending_throttle[w] /\ ~fenced[w]) =>
              <>( fenced[w] \/ ~pending_throttle[w] ) )

(**** Fairness: every action is fairly scheduled. ****)
Fairness ==
    /\ \A w \in WORKERS : WF_vars(BeginAttempt(w))
    /\ \A w \in WORKERS : WF_vars(PaceTick(w))
    /\ \A w \in WORKERS : WF_vars(ReadEpoch(w))
    /\ \A w \in WORKERS : WF_vars(AdmitCas(w))
    /\ \A w \in WORKERS : WF_vars(Park(w))
    /\ \A w \in WORKERS : WF_vars(TakeNotify(w))
    /\ \A w \in WORKERS : WF_vars(HintReject(w))
    /\ \A w \in WORKERS : WF_vars(FlyThrottle(w))
    /\ \A w \in WORKERS : WF_vars(ThrottleFence(w))
    /\ \A w \in WORKERS : WF_vars(ThrottleStale(w))
    /\ \A w \in WORKERS : WF_vars(ThrottleCutRead(w))
    /\ \A w \in WORKERS : WF_vars(ThrottleCutStore(w))
    /\ \A w \in WORKERS : WF_vars(FlySuccessCross(w))
    /\ \A w \in WORKERS : WF_vars(FlySuccessInc(w))
    /\ \A w \in WORKERS : WF_vars(FlySuccessNoop(w))
    /\ \A w \in WORKERS : WF_vars(FlyTransient(w))
    /\ \A w \in WORKERS : WF_vars(FlyTimeout(w))
    /\ \A w \in WORKERS, d \in 1 .. MaxHintDelay : WF_vars(FlyRetryAfterHint(w, d))
    /\ \A w \in WORKERS : WF_vars(EndAttempt(w))
    /\ \A w \in WORKERS : WF_vars(AttemptThrottleEnd(w))
    /\ \A w \in WORKERS : WF_vars(AttemptOkEnd(w))
    /\ \A w \in WORKERS : WF_vars(AttemptTransientEnd(w))
    /\ \A w \in WORKERS : WF_vars(AttemptTimeoutEnd(w))
    /\ \A w \in WORKERS : WF_vars(BackoffEnd(w))

SPECIFICATION == Init /\ [][Next]_vars /\ Fairness

THEOREM spec_type_ok == SPECIFICATION => []TypeOK

THEOREM spec_invariants ==
    SPECIFICATION =>
        []( ActiveBound /\ PeakBounded /\ TargetPositive
            /\ SuccessesBelowTarget /\ CooldownBounded )

THEOREM spec_fencing ==
    SPECIFICATION =>
        []( CutsFenced /\ OneCutPerGeneration /\ CutMonotone
            /\ AdmissionTagAligned /\ StaleTagFenced )

THEOREM spec_liveness == SPECIFICATION =>
    (AllRequestsDone /\ WaitersAdmitted /\ ThrottleChainProgress)

=============================================================================
