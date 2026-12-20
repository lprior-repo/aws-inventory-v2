---- MODULE AssessmentAiwnetwork08 ----
EXTENDS Naturals, FiniteSets

CONSTANT Scenario

StableId == "unnecessary_cross_zone_nat_bytes"
Subjects == {7}
Decisions == {"unobserved", "priced", "unknown", "no-match"}
Phases == {"ready", "accepted", "unknown", "no-match", "recovered"}
None == 0
Amounts == {None, 75}

VARIABLES subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
          bytesPresent, bytes, active, protected, phase, decision, amount,
          published, acceptedSeen, missingSeen, counterexampleSeen, recoveredSeen

vars == <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
          bytesPresent, bytes, active, protected, phase, decision, amount,
          published, acceptedSeen, missingSeen, counterexampleSeen, recoveredSeen>>

ValidEvidence ==
  /\ subject = 7
  /\ kindPresent /\ intervalPresent /\ sourcePresent /\ scopePresent /\ bytesPresent
  /\ bytes = 2000000000
  /\ ~active /\ ~protected

Init ==
  /\ Scenario \in {"happy", "failure", "recovery"}
  /\ subject = 7
  /\ kindPresent = TRUE
  /\ intervalPresent = TRUE
  /\ sourcePresent = TRUE
  /\ scopePresent = TRUE
  /\ bytesPresent = TRUE
  /\ bytes = 2000000000
  /\ active = FALSE
  /\ protected = FALSE
  /\ phase = "ready"
  /\ decision = "unobserved"
  /\ amount = None
  /\ published = FALSE
  /\ acceptedSeen = FALSE
  /\ missingSeen = FALSE
  /\ counterexampleSeen = FALSE
  /\ recoveredSeen = FALSE

Accept ==
  /\ phase = "ready"
  /\ ValidEvidence
  /\ phase' = "accepted"
  /\ decision' = "priced"
  /\ amount' = 75
  /\ published' = TRUE
  /\ acceptedSeen' = TRUE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytesPresent, bytes, active, protected, missingSeen, counterexampleSeen, recoveredSeen>>

RemoveRequiredEvidence ==
  /\ Scenario \in {"failure", "recovery"}
  /\ phase = "accepted"
  /\ bytesPresent' = FALSE
  /\ phase' = "unknown"
  /\ decision' = "unknown"
  /\ amount' = None
  /\ published' = FALSE
  /\ missingSeen' = TRUE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytes, active, protected, acceptedSeen, counterexampleSeen, recoveredSeen>>

RestoreRequiredEvidence ==
  /\ Scenario \in {"failure", "recovery"}
  /\ phase = "unknown"
  /\ bytesPresent' = TRUE
  /\ active' = FALSE
  /\ phase' = "ready"
  /\ decision' = "unobserved"
  /\ amount' = None
  /\ published' = FALSE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytes, protected, acceptedSeen, missingSeen, counterexampleSeen, recoveredSeen>>

ActivateCounterexample ==
  /\ Scenario \in {"failure", "recovery"}
  /\ phase = "ready"
  /\ ValidEvidence
  /\ active' = TRUE
  /\ phase' = "no-match"
  /\ decision' = "no-match"
  /\ amount' = None
  /\ published' = FALSE
  /\ counterexampleSeen' = TRUE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytesPresent, bytes, protected, acceptedSeen, missingSeen, recoveredSeen>>

Recover ==
  /\ Scenario = "recovery"
  /\ phase = "no-match"
  /\ missingSeen
  /\ bytesPresent' = TRUE
  /\ active' = FALSE
  /\ phase' = "recovered"
  /\ decision' = "priced"
  /\ amount' = 75
  /\ published' = TRUE
  /\ recoveredSeen' = TRUE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytes, protected, acceptedSeen, missingSeen, counterexampleSeen>>

Next == Accept \/ RemoveRequiredEvidence \/ RestoreRequiredEvidence
    \/ ActivateCounterexample
    \/ Recover
  \/ (phase \in {"accepted", "unknown", "no-match", "recovered"} /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ subject \in Subjects
  /\ kindPresent \in BOOLEAN
  /\ intervalPresent \in BOOLEAN
  /\ sourcePresent \in BOOLEAN
  /\ scopePresent \in BOOLEAN
  /\ bytesPresent \in BOOLEAN
  /\ bytes \in Nat
  /\ active \in BOOLEAN
  /\ protected \in BOOLEAN
  /\ phase \in Phases
  /\ decision \in Decisions
  /\ amount \in Amounts
  /\ published \in BOOLEAN
  /\ acceptedSeen \in BOOLEAN
  /\ missingSeen \in BOOLEAN
  /\ counterexampleSeen \in BOOLEAN
  /\ recoveredSeen \in BOOLEAN

ActiveRequiresCompleteEvidence ==
  active =>
    /\ kindPresent
    /\ intervalPresent
    /\ sourcePresent
    /\ scopePresent
    /\ bytesPresent

PricedMeansCompleteEvidence ==
  decision = "priced" =>
    /\ ValidEvidence
    /\ phase \in {"accepted", "recovered"}
    /\ amount = 75
    /\ published
    /\ StableId = "unnecessary_cross_zone_nat_bytes"

UnknownOrNoMatchHasNoSavings ==
  phase \in {"unknown", "no-match"} =>
    /\ decision = phase
    /\ amount = None
    /\ ~published

NoStaleSuccessAfterEvidenceRemoval ==
  missingSeen /\ phase = "unknown" =>
    /\ ~bytesPresent
    /\ decision = "unknown"
    /\ amount = None
    /\ ~published

RecoveryReplacesRejectedResult ==
  phase = "recovered" =>
    /\ acceptedSeen /\ missingSeen /\ counterexampleSeen /\ recoveredSeen
    /\ decision = "priced"
    /\ amount = 75
    /\ published
    /\ ValidEvidence

Safety == TypeOK /\ PricedMeansCompleteEvidence /\ UnknownOrNoMatchHasNoSavings
  /\ NoStaleSuccessAfterEvidenceRemoval /\ ActiveRequiresCompleteEvidence
  /\ RecoveryReplacesRejectedResult

HappyWitness ==
  /\ Scenario = "happy"
  /\ phase = "accepted"
  /\ acceptedSeen
  /\ decision = "priced"
  /\ amount = 75
  /\ published
  /\ ValidEvidence

FailureWitness ==
  /\ Scenario = "failure"
  /\ phase = "no-match"
  /\ acceptedSeen /\ missingSeen /\ counterexampleSeen
  /\ bytesPresent /\ active
  /\ decision = "no-match"
  /\ amount = None
  /\ ~published

RecoveryWitness ==
  /\ Scenario = "recovery"
  /\ phase = "recovered"
  /\ acceptedSeen /\ missingSeen /\ counterexampleSeen /\ recoveredSeen
  /\ decision = "priced"
  /\ amount = 75
  /\ published
  /\ ValidEvidence

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
====
