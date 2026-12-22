---- MODULE CommandBounds ----
\* Source mapping: src/command_bounds.rs is the shared admission predicate;
\* src/iac_command.rs checks bounded bytes, and src/map_command.rs checks
\* total relationship capacity during collection and renderer admission.
EXTENDS Naturals

CONSTANT Limit
ASSUME Limit \in 1..4

VARIABLES phase, size, current, attemptedAdditional, accepted, recovered
vars == <<phase, size, current, attemptedAdditional, accepted, recovered>>

Init ==
    /\ phase = "ready"
    /\ size = 0
    /\ current = 0
    /\ attemptedAdditional = 0
    /\ accepted = FALSE
    /\ recovered = FALSE

Submit(validSize) ==
    /\ phase \in {"ready", "rejected"}
    /\ validSize \in 0..Limit+1
    /\ size' = validSize
    /\ current' = 0
    /\ attemptedAdditional' = 0
    /\ accepted' = (validSize <= Limit)
    /\ phase' = IF validSize <= Limit THEN "accepted" ELSE "rejected"
    /\ UNCHANGED recovered

Append(additional) ==
    /\ phase \in {"ready", "collecting"}
    /\ additional \in 0..Limit+1
    /\ size' = IF additional <= Limit - current THEN current + additional ELSE Limit + 1
    /\ attemptedAdditional' = additional
    /\ IF additional <= Limit - current
          THEN /\ current' = current + additional
               /\ phase' = "collecting"
               /\ accepted' = TRUE
          ELSE /\ current' = current
               /\ phase' = "rejected"
               /\ accepted' = FALSE
    /\ UNCHANGED recovered

FinishCollection ==
    /\ phase = "collecting"
    /\ size' = current
    /\ phase' = "accepted"
    /\ accepted' = TRUE
    /\ UNCHANGED <<current, attemptedAdditional, recovered>>

Recover ==
    /\ phase = "rejected"
    /\ size' = 0
    /\ current' = 0
    /\ attemptedAdditional' = 0
    /\ accepted' = FALSE
    /\ recovered' = TRUE
    /\ phase' = "ready"

Terminal ==
    /\ phase = "accepted"
    /\ UNCHANGED vars

Next ==
    \/ \E n \in 0..Limit+1 : Submit(n)
    \/ \E n \in 0..Limit+1 : Append(n)
    \/ Recover
    \/ FinishCollection
    \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "collecting", "accepted", "rejected"}
    /\ size \in 0..Limit+1
    /\ current \in 0..Limit
    /\ attemptedAdditional \in 0..Limit+1
    /\ accepted \in BOOLEAN
    /\ recovered \in BOOLEAN

PositiveAcceptanceIsBounded == (phase = "accepted") => (accepted /\ size <= Limit)
OversizeParseIsRejected == (phase = "rejected" /\ attemptedAdditional = 0 /\ size > Limit) => ~accepted
OverBudgetAppendIsRejected == (phase = "rejected" /\ attemptedAdditional > 0) => ~accepted
BudgetNeverExceedsLimit == current <= Limit
ReadyHasNoStaleAcceptance == (phase = "ready") => ~accepted
AcceptedCollectionFits == (phase = "collecting") => accepted
RecoveryClearsPartialState == (phase = "ready" /\ recovered) => (current = 0 /\ ~accepted)
PositiveWitness == (phase = "accepted" /\ size = Limit /\ accepted)
NearMissWitness == (phase = "rejected" /\ attemptedAdditional = 0 /\ size = Limit + 1 /\ ~accepted)
AdverseWitness == (phase = "rejected" /\ current = Limit /\ attemptedAdditional = 1 /\ size = Limit + 1 /\ ~accepted)
RecoveryWitness == (phase = "ready" /\ current = 0 /\ recovered)
NotReachedPositive == ~PositiveWitness
NotReachedNearMiss == ~NearMissWitness
NotReachedAdverse == ~AdverseWitness
NotReachedRecovery == ~RecoveryWitness
====
