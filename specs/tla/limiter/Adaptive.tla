------------------------------ MODULE Adaptive ------------------------------

EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    NumWorkers,
    MaxActive,
    ConfiguredTarget,
    MaxTarget,
    MaxSuccesses,
    MaxEpoch,
    MaxHintDelay,
    MaxThrottleRetries,
    MaxBackoff,
    MaxAttempts,
    MaxTimeouts,
    FenceOn,
    SampleEpoch,
    CutStoreMode,
    StoreNotifyPermit,
    MaxGrowths,
    MaxCutsPerGen

VARIABLES
    epoch, active, target, learned, successes,
    cooldown_left,
    rejected, notify1, peak,
    bumps,
    growths,
    gen_cut_count,
    target_cut,
    cut_monotone_violated,
    phase,
    wtag,
    admit_gen,
    outcome,
    pending_throttle,
    fenced,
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

Park(w) ==
    /\ phase[w] = "Tag"
    /\ phase' = [phase EXCEPT ![w] = "Wait"]
    /\ UNCHANGED <<epoch, active, target, learned, successes, cooldown_left,
                   rejected, notify1, peak, bumps, growths, gen_cut_count,
                   target_cut, cut_monotone_violated, wtag, admit_gen,
                   outcome, pending_throttle, fenced, cut_candidate,
                   cut_inflight, throttles_left, attempts_left,
                   timeouts_left, backoff_left, pace_left, dropped>>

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

ActiveBound == active <= NumWorkers

PeakBounded == peak <= NumWorkers

TargetPositive == target >= 1

SuccessesBelowTarget == learned => successes < target

CooldownBounded == cooldown_left <= MaxHintDelay

CutsFenced == epoch = Cardinality(bumps)

OneCutPerGeneration == FenceOn => \A g \in EPOCHS : gen_cut_count[g] <= 1

CutMonotone == ~cut_monotone_violated

AdmissionTagAligned ==
    SampleEpoch = "Atomic" =>
        \A w \in WORKERS : phase[w] = "Fly" => wtag[w] = admit_gen[w]

StaleTagFenced ==
    SampleEpoch = "BeforeCas" =>
        \A w \in WORKERS : (wtag[w] # admit_gen[w]) => fenced[w]

AllRequestsDone == \A w \in WORKERS : <>(phase[w] = "Done")

WaitersAdmitted == <>[] ~(\E w \in WORKERS : phase[w] = "Wait")

ThrottleChainProgress ==
    \A w \in WORKERS :
        []( (pending_throttle[w] /\ ~fenced[w]) =>
              <>( fenced[w] \/ ~pending_throttle[w] ) )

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
