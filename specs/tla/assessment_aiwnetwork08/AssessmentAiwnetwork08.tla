---- MODULE AssessmentAiwnetwork08 ----
EXTENDS Naturals, FiniteSets

CONSTANT Scenario

StableId == "unnecessary_cross_zone_nat_bytes"
Subjects == {7}
Decisions == {"unobserved", "unpriced", "unknown", "no-match"}
Phases == {"ready", "accepted", "unknown", "no-match", "recovered", "protected"}
None == 0
Amounts == {None}

VARIABLES subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
          bytesPresent, bytes, active, protected, phase, decision, amount,
          published, cleanupGuidance, acceptedSeen, missingSeen, counterexampleSeen,
          recoveredSeen

vars == <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
          bytesPresent, bytes, active, protected, phase, decision, amount,
          published, cleanupGuidance, acceptedSeen, missingSeen, counterexampleSeen, recoveredSeen>>

CompleteEvidence ==
  /\ subject = 7
  /\ kindPresent /\ intervalPresent /\ sourcePresent /\ scopePresent /\ bytesPresent
  /\ bytes = 2000000000

ValidEvidence == CompleteEvidence /\ ~active /\ ~protected

Init ==
  /\ Scenario \in {"happy", "failure", "recovery", "protection"}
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
  /\ cleanupGuidance = FALSE
  /\ acceptedSeen = FALSE
  /\ missingSeen = FALSE
  /\ counterexampleSeen = FALSE
  /\ recoveredSeen = FALSE

ProtectCleanup ==
  /\ Scenario = "protection"
  /\ phase = "ready"
  /\ ValidEvidence
  /\ protected' = TRUE
  /\ phase' = "protected"
  /\ decision' = "unpriced"
  /\ amount' = None
  /\ published' = FALSE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytesPresent, bytes, active, acceptedSeen, missingSeen, counterexampleSeen,
      recoveredSeen>>

EnableCleanupGuidance ==
  /\ Scenario \in {"happy", "failure", "recovery"}
  /\ phase = "accepted"
  /\ ValidEvidence
  /\ ~cleanupGuidance
  /\ cleanupGuidance' = TRUE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytesPresent, bytes, active, protected, phase, decision, amount, published,
      acceptedSeen, missingSeen, counterexampleSeen, recoveredSeen>>

Accept ==
  /\ Scenario \in {"happy", "failure", "recovery"}
  /\ phase = "ready"
  /\ ValidEvidence
  /\ phase' = "accepted"
  /\ decision' = "unpriced"
  /\ amount' = None
  /\ published' = FALSE
  /\ acceptedSeen' = TRUE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytesPresent, bytes, active, protected, missingSeen, counterexampleSeen, recoveredSeen>>

RemoveRequiredEvidence ==
  /\ Scenario \in {"failure", "recovery"}
  /\ phase = "accepted"
  /\ \/ /\ kindPresent
       /\ kindPresent' = FALSE
       /\ UNCHANGED <<intervalPresent, sourcePresent, scopePresent, bytesPresent>>
     \/ /\ intervalPresent
        /\ intervalPresent' = FALSE
        /\ UNCHANGED <<kindPresent, sourcePresent, scopePresent, bytesPresent>>
     \/ /\ sourcePresent
        /\ sourcePresent' = FALSE
        /\ UNCHANGED <<kindPresent, intervalPresent, scopePresent, bytesPresent>>
     \/ /\ scopePresent
        /\ scopePresent' = FALSE
        /\ UNCHANGED <<kindPresent, intervalPresent, sourcePresent, bytesPresent>>
     \/ /\ bytesPresent
        /\ bytesPresent' = FALSE
        /\ UNCHANGED <<kindPresent, intervalPresent, sourcePresent, scopePresent>>
  /\ phase' = "unknown"
  /\ decision' = "unknown"
  /\ amount' = None
  /\ published' = FALSE
  /\ missingSeen' = TRUE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<subject, bytes, active, protected, acceptedSeen, counterexampleSeen,
      recoveredSeen>>

RestoreRequiredEvidence ==
  /\ Scenario \in {"failure", "recovery"}
  /\ phase = "unknown"
  /\ kindPresent' = TRUE
  /\ intervalPresent' = TRUE
  /\ sourcePresent' = TRUE
  /\ scopePresent' = TRUE
  /\ bytesPresent' = TRUE
  /\ active' = FALSE
  /\ phase' = "ready"
  /\ decision' = "unobserved"
  /\ amount' = None
  /\ published' = FALSE
  /\ UNCHANGED <<subject, bytes, protected, cleanupGuidance, acceptedSeen, missingSeen,
      counterexampleSeen, recoveredSeen>>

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
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytesPresent, bytes, protected, acceptedSeen, missingSeen, recoveredSeen>>

Recover ==
  /\ Scenario = "recovery"
  /\ phase = "no-match"
  /\ missingSeen
  /\ bytesPresent' = TRUE
  /\ active' = FALSE
  /\ phase' = "recovered"
  /\ decision' = "unpriced"
  /\ amount' = None
  /\ published' = FALSE
  /\ recoveredSeen' = TRUE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<subject, kindPresent, intervalPresent, sourcePresent, scopePresent,
      bytes, protected, acceptedSeen, missingSeen, counterexampleSeen>>

Next == Accept \/ ProtectCleanup \/ EnableCleanupGuidance \/ RemoveRequiredEvidence
    \/ RestoreRequiredEvidence \/ ActivateCounterexample \/ Recover
    \/ (phase \in {"accepted", "unknown", "no-match", "recovered", "protected"} /\ UNCHANGED vars)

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
  /\ cleanupGuidance \in BOOLEAN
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

UnpricedMeansCompleteEvidence ==
  decision = "unpriced" =>
    /\ CASE phase = "protected" -> CompleteEvidence /\ ~active
       [] OTHER -> ValidEvidence
    /\ phase \in {"accepted", "recovered", "protected"}
    /\ amount = None
    /\ ~published
    /\ StableId = "unnecessary_cross_zone_nat_bytes"

CleanupGuidanceRequiresUnprotectedEvidence ==
  cleanupGuidance =>
    /\ phase = "accepted"
    /\ ValidEvidence
    /\ ~protected

ProtectionBlocksPublication ==
  protected =>
    /\ phase = "protected"
    /\ decision = "unpriced"
    /\ amount = None
    /\ ~published
    /\ ~cleanupGuidance

UnknownOrNoMatchHasNoSavings ==
  phase \in {"unknown", "no-match"} =>
    /\ decision = phase
    /\ amount = None
    /\ ~published
    /\ ~cleanupGuidance

NoStaleSuccessAfterEvidenceRemoval ==
  missingSeen /\ phase = "unknown" =>
    /\ ~ValidEvidence
    /\ decision = "unknown"
    /\ amount = None
    /\ ~published

RecoveryReplacesRejectedResult ==
  phase = "recovered" =>
    /\ acceptedSeen /\ missingSeen /\ counterexampleSeen /\ recoveredSeen
    /\ decision = "unpriced"
    /\ amount = None
    /\ ~published
    /\ ValidEvidence

Safety == TypeOK /\ UnpricedMeansCompleteEvidence /\ UnknownOrNoMatchHasNoSavings
  /\ NoStaleSuccessAfterEvidenceRemoval /\ ActiveRequiresCompleteEvidence
  /\ ProtectionBlocksPublication
  /\ CleanupGuidanceRequiresUnprotectedEvidence
  /\ RecoveryReplacesRejectedResult

ProtectionWitness ==
  /\ Scenario = "protection"
  /\ phase = "protected"
  /\ CompleteEvidence
  /\ ~active
  /\ protected
  /\ decision = "unpriced"
  /\ amount = None
  /\ ~published
  /\ ~cleanupGuidance

HappyWitness ==
  /\ Scenario = "happy"
  /\ ~cleanupGuidance
  /\ phase = "accepted"
  /\ acceptedSeen
  /\ decision = "unpriced"
  /\ amount = None
  /\ ~published
  /\ ValidEvidence

FailureWitness ==
  /\ Scenario = "failure"
  /\ ~cleanupGuidance
  /\ phase = "no-match"
  /\ acceptedSeen /\ missingSeen /\ counterexampleSeen
  /\ bytesPresent /\ active
  /\ decision = "no-match"
  /\ amount = None
  /\ ~published

RecoveryWitness ==
  /\ Scenario = "recovery"
  /\ ~cleanupGuidance
  /\ phase = "recovered"
  /\ acceptedSeen /\ missingSeen /\ counterexampleSeen /\ recoveredSeen
  /\ decision = "unpriced"
  /\ amount = None
  /\ ~published
  /\ ValidEvidence

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedProtection == ~ProtectionWitness
====
