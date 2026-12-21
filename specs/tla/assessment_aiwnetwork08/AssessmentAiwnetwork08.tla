---- MODULE AssessmentAiwnetwork08 ----
EXTENDS Naturals, FiniteSets

CONSTANT Scenario

StableId == "unnecessary_cross_zone_nat_bytes"
AssessmentAt == 10000000
Lookback == 3600000
Scenarios == {"happy", "failure", "recovery", "protection", "immediate",
              "threshold-below", "threshold-exact", "threshold-above",
              "kind-missing", "kind-mismatch", "resource-kind-mismatch", "interval-missing",
              "interval-mismatch", "interval-reversed", "interval-stale", "interval-future",
              "source-missing", "source-mismatch",
              "scope-missing", "scope-mismatch", "bytes-missing"}
Kinds == {"nat", "other", "missing"}
ResourceKinds == {"nat", "other"}
Intervals == {"valid", "too-long", "reversed", "stale", "future", "missing"}
Sources == {"flow-logs", "other", "missing"}
Scopes == {"cross-zone-nat", "other", "missing"}
ByteValues == {0, 999999, 1000000, 1000001, 2000000000}
Threshold == 1000000
Decisions == {"unobserved", "unpriced", "unknown", "no-match", "below-threshold"}
Phases == {"ready", "accepted", "unknown", "no-match", "recovered", "protected", "below-threshold"}
None == "none"
Amounts == {None}

VARIABLES kind, resourceKind, interval, source, scope, bytesPresent, bytes, active, protected,
          phase, decision, amount, published, cleanupGuidance, acceptedSeen,
          missingSeen, counterexampleSeen, recoveredSeen, rejectedAfterAcceptedSeen

vars == <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, active, protected,
          phase, decision, amount, published, cleanupGuidance, acceptedSeen,
          missingSeen, counterexampleSeen, recoveredSeen, rejectedAfterAcceptedSeen>>

ScenarioKind == IF Scenario = "kind-missing" THEN "missing"
                ELSE IF Scenario = "kind-mismatch" THEN "other" ELSE "nat"
ScenarioResourceKind == IF Scenario = "resource-kind-mismatch" THEN "other" ELSE "nat"
ScenarioInterval == IF Scenario = "interval-missing" THEN "missing"
                    ELSE IF Scenario = "interval-mismatch" THEN "too-long"
                    ELSE IF Scenario = "interval-reversed" THEN "reversed"
                    ELSE IF Scenario = "interval-stale" THEN "stale"
                    ELSE IF Scenario = "interval-future" THEN "future" ELSE "valid"
ScenarioSource == IF Scenario = "source-missing" THEN "missing"
                  ELSE IF Scenario = "source-mismatch" THEN "other" ELSE "flow-logs"
ScenarioScope == IF Scenario = "scope-missing" THEN "missing"
                 ELSE IF Scenario = "scope-mismatch" THEN "other" ELSE "cross-zone-nat"
ScenarioBytes == CASE Scenario = "threshold-below" -> Threshold - 1
                     [] Scenario = "threshold-exact" -> Threshold
                     [] Scenario = "threshold-above" -> Threshold + 1
                     [] OTHER -> 2000000000
ScenarioHasBytes == Scenario # "bytes-missing"
ScenarioWindowStart == IF Scenario = "interval-stale" THEN AssessmentAt - Lookback - 60001
                     ELSE IF Scenario = "interval-future" THEN AssessmentAt - 60000
                     ELSE IF Scenario = "interval-reversed" THEN AssessmentAt
                     ELSE IF Scenario = "interval-mismatch" THEN AssessmentAt - Lookback - 1
                     ELSE AssessmentAt - 60000
ScenarioWindowEnd == IF Scenario = "interval-stale" THEN AssessmentAt - Lookback - 1
                    ELSE IF Scenario = "interval-future" THEN AssessmentAt + 1
                    ELSE IF Scenario = "interval-reversed" THEN AssessmentAt - 1
                    ELSE AssessmentAt

CompleteEvidence ==
  /\ kind = resourceKind
  /\ kind = "nat"
  /\ interval = "valid"
  /\ ScenarioWindowStart >= AssessmentAt - Lookback
  /\ ScenarioWindowEnd <= AssessmentAt
  /\ source = "flow-logs"
  /\ scope = "cross-zone-nat"
  /\ bytesPresent

RequiredFieldsPresent ==
  /\ kind # "missing"
  /\ resourceKind \in ResourceKinds
  /\ interval # "missing"
  /\ source # "missing"
  /\ scope # "missing"
  /\ bytesPresent

ValidEvidence ==
  /\ CompleteEvidence
  /\ bytes >= Threshold
  /\ ~active
  /\ ~protected

Init ==
  /\ Scenario \in Scenarios
  /\ kind = ScenarioKind
  /\ resourceKind = ScenarioResourceKind
  /\ interval = ScenarioInterval
  /\ source = ScenarioSource
  /\ scope = ScenarioScope
  /\ bytesPresent = ScenarioHasBytes
  /\ bytes = ScenarioBytes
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
  /\ rejectedAfterAcceptedSeen = FALSE

Accept ==
  /\ Scenario \in {"happy", "failure", "recovery", "immediate", "threshold-exact", "threshold-above"}
  /\ phase = "ready"
  /\ ValidEvidence
  /\ phase' = "accepted"
  /\ decision' = "unpriced"
  /\ amount' = None
  /\ published' = FALSE
  /\ acceptedSeen' = TRUE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, active,
      protected, missingSeen, counterexampleSeen, recoveredSeen, rejectedAfterAcceptedSeen>>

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
  /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, active,
      acceptedSeen, missingSeen, counterexampleSeen, recoveredSeen, rejectedAfterAcceptedSeen>>

ObserveBelowThreshold ==
  /\ Scenario = "threshold-below"
  /\ phase = "ready"
  /\ CompleteEvidence
  /\ bytes = Threshold - 1
  /\ ~active
  /\ ~protected
  /\ phase' = "below-threshold"
  /\ decision' = "below-threshold"
  /\ amount' = None
  /\ published' = FALSE
  /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, active,
      protected, cleanupGuidance, acceptedSeen, missingSeen, counterexampleSeen,
      recoveredSeen, rejectedAfterAcceptedSeen>>

AssessMismatch ==
  /\ Scenario \in {"kind-missing", "kind-mismatch", "resource-kind-mismatch", "interval-missing",
                    "interval-mismatch", "interval-reversed", "interval-stale", "interval-future",
                    "source-missing", "source-mismatch",
                    "scope-missing", "scope-mismatch", "bytes-missing"}
  /\ phase = "ready"
  /\ phase' = IF Scenario = "kind-mismatch" \/ (Scenario = "resource-kind-mismatch" /\ kind # resourceKind) THEN "no-match" ELSE "unknown"
  /\ decision' = IF Scenario = "kind-mismatch" \/ (Scenario = "resource-kind-mismatch" /\ kind # resourceKind) THEN "no-match" ELSE "unknown"
  /\ amount' = None
  /\ published' = FALSE
  /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, active,
      protected, cleanupGuidance, acceptedSeen, missingSeen, counterexampleSeen,
      recoveredSeen, rejectedAfterAcceptedSeen>>

EnableCleanupGuidance ==
  /\ Scenario \in {"happy", "failure", "recovery"}
  /\ phase = "accepted"
  /\ ValidEvidence
  /\ ~cleanupGuidance
  /\ cleanupGuidance' = TRUE
  /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, active,
      protected, phase, decision, amount, published, acceptedSeen, missingSeen,
      counterexampleSeen, recoveredSeen, rejectedAfterAcceptedSeen>>

RemoveRequiredEvidence ==
  /\ Scenario = "recovery"
  /\ phase = "accepted"
  /\ \/ /\ kind # "missing"
       /\ kind' = "missing"
       /\ UNCHANGED <<resourceKind, interval, source, scope, bytesPresent, bytes>>
     \/ /\ interval # "missing"
        /\ interval' = "missing"
        /\ UNCHANGED <<kind, resourceKind, source, scope, bytesPresent, bytes>>
     \/ /\ source # "missing"
        /\ source' = "missing"
        /\ UNCHANGED <<kind, resourceKind, interval, scope, bytesPresent, bytes>>
     \/ /\ scope # "missing"
        /\ scope' = "missing"
        /\ UNCHANGED <<kind, resourceKind, interval, source, bytesPresent, bytes>>
     \/ /\ bytesPresent
        /\ bytesPresent' = FALSE
        /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytes>>
  /\ phase' = "unknown"
  /\ decision' = "unknown"
  /\ amount' = None
  /\ published' = FALSE
  /\ missingSeen' = TRUE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<active, protected, acceptedSeen, counterexampleSeen, recoveredSeen,
      rejectedAfterAcceptedSeen>>

RestoreRequiredEvidence ==
  /\ Scenario = "recovery"
  /\ phase = "unknown"
  /\ kind' = "nat"
  /\ resourceKind' = "nat"
  /\ interval' = "valid"
  /\ source' = "flow-logs"
  /\ scope' = "cross-zone-nat"
  /\ bytesPresent' = TRUE
  /\ active' = FALSE
  /\ phase' = "ready"
  /\ decision' = "unobserved"
  /\ amount' = None
  /\ published' = FALSE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<bytes, protected, acceptedSeen, missingSeen, counterexampleSeen,
      recoveredSeen, rejectedAfterAcceptedSeen>>

ActivateCounterexample ==
  /\ Scenario \in {"failure", "recovery", "immediate"}
  /\ phase = "accepted"
  /\ RequiredFieldsPresent
  /\ CompleteEvidence
  /\ bytes >= Threshold
  /\ active' = TRUE
  /\ phase' = "no-match"
  /\ decision' = "no-match"
  /\ amount' = None
  /\ published' = FALSE
  /\ counterexampleSeen' = TRUE
  /\ rejectedAfterAcceptedSeen' = IF Scenario = "immediate" THEN TRUE ELSE rejectedAfterAcceptedSeen
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, protected,
      acceptedSeen, missingSeen, recoveredSeen>>

Recover ==
  /\ Scenario = "recovery"
  /\ phase = "no-match"
  /\ missingSeen
  /\ counterexampleSeen
  /\ bytesPresent
  /\ active' = FALSE
  /\ phase' = "recovered"
  /\ decision' = "unpriced"
  /\ amount' = None
  /\ published' = FALSE
  /\ recoveredSeen' = TRUE
  /\ cleanupGuidance' = FALSE
  /\ UNCHANGED <<kind, resourceKind, interval, source, scope, bytesPresent, bytes, protected,
      acceptedSeen, missingSeen, counterexampleSeen, rejectedAfterAcceptedSeen>>

Next == Accept \/ ProtectCleanup \/ ObserveBelowThreshold \/ AssessMismatch
    \/ EnableCleanupGuidance \/ RemoveRequiredEvidence \/ RestoreRequiredEvidence
    \/ ActivateCounterexample \/ Recover
    \/ (phase \in {"accepted", "unknown", "no-match", "recovered", "protected",
                    "below-threshold"} /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ kind \in Kinds
  /\ resourceKind \in ResourceKinds
  /\ interval \in Intervals
  /\ source \in Sources
  /\ scope \in Scopes
  /\ bytesPresent \in BOOLEAN
  /\ bytes \in ByteValues
  /\ active \in BOOLEAN
  /\ protected \in BOOLEAN
  /\ phase \in Phases
  /\ decision \in Decisions
  /\ amount \in Amounts
  /\ published \in BOOLEAN
  /\ cleanupGuidance \in BOOLEAN
  /\ acceptedSeen \in BOOLEAN
  /\ missingSeen \in BOOLEAN
  /\ counterexampleSeen \in BOOLEAN
  /\ recoveredSeen \in BOOLEAN
  /\ rejectedAfterAcceptedSeen \in BOOLEAN

ActiveRequiresRequiredFields == active => RequiredFieldsPresent
ResultId == IF phase \in {"accepted", "protected", "recovered"} THEN StableId ELSE "none"
UnpricedReason ==
  IF decision = "unpriced" THEN
    IF phase = "protected" THEN "protection-blocks-cleanup" ELSE "price-unavailable"
  ELSE "none"

UnpricedMeansCompleteEvidence ==
  decision = "unpriced" =>
    /\ IF phase = "protected" THEN CompleteEvidence /\ ~active /\ protected
       ELSE ValidEvidence
    /\ phase \in {"accepted", "recovered", "protected"}
    /\ UnpricedReason = IF phase = "protected" THEN "protection-blocks-cleanup" ELSE "price-unavailable"
    /\ amount = None
    /\ ~published
    /\ ResultId = "unnecessary_cross_zone_nat_bytes"

RejectedEvidenceHasNoFinding ==
  /\ (phase \in {"unknown", "no-match", "below-threshold"} => ResultId = "none")
  /\ (phase \in {"accepted", "protected", "recovered"} => kind = resourceKind)
  /\ (phase = "no-match" /\ Scenario = "resource-kind-mismatch" => kind # resourceKind /\ decision = "no-match" /\ ResultId = "none" /\ amount = None /\ ~published)

UnknownOrNoMatchHasNoSavings ==
  phase \in {"unknown", "no-match", "below-threshold"} =>
    /\ decision = IF phase = "below-threshold" THEN "below-threshold" ELSE phase
    /\ amount = None
    /\ ~published
    /\ ~cleanupGuidance

NoStaleSuccessAfterEvidenceRemoval ==
  missingSeen /\ phase = "unknown" =>
    /\ ~CompleteEvidence
    /\ decision = "unknown"
    /\ amount = None
    /\ ~published

ProtectionBlocksPublication ==
  protected =>
    /\ phase = "protected"
    /\ decision = "unpriced"
    /\ UnpricedReason = "protection-blocks-cleanup"
    /\ amount = None
    /\ ~published
    /\ ~cleanupGuidance

CleanupGuidanceRequiresUnprotectedEvidence ==
  cleanupGuidance => phase = "accepted" /\ ValidEvidence /\ ~protected

ThresholdBoundarySemantics ==
  /\ (phase = "below-threshold" =>
        bytes = Threshold - 1 /\ decision = "below-threshold"
        /\ UnpricedReason = "none" /\ amount = None /\ ~published)
  /\ (Scenario = "threshold-exact" /\ phase = "accepted" =>
        bytes = Threshold /\ decision = "unpriced"
        /\ UnpricedReason = "price-unavailable" /\ amount = None /\ ~published)
  /\ (Scenario = "threshold-above" /\ phase = "accepted" =>
        bytes = Threshold + 1 /\ decision = "unpriced"
        /\ UnpricedReason = "price-unavailable" /\ amount = None /\ ~published)

RecoveryReplacesRejectedResult ==
  phase = "recovered" =>
    /\ acceptedSeen /\ missingSeen /\ counterexampleSeen /\ recoveredSeen
    /\ decision = "unpriced"
    /\ UnpricedReason = "price-unavailable"
    /\ ResultId = "unnecessary_cross_zone_nat_bytes"
    /\ amount = None
    /\ ~published
    /\ ValidEvidence

ImmediateRejectionAfterAcceptance ==
  rejectedAfterAcceptedSeen =>
    /\ Scenario = "immediate"
    /\ acceptedSeen
    /\ counterexampleSeen
    /\ phase = "no-match"
    /\ active
    /\ decision = "no-match"
    /\ ResultId = "none"
    /\ UnpricedReason = "none"
    /\ amount = None
    /\ ~published
    /\ ~cleanupGuidance

Safety == TypeOK /\ ActiveRequiresRequiredFields
  /\ UnpricedMeansCompleteEvidence /\ UnknownOrNoMatchHasNoSavings
  /\ RejectedEvidenceHasNoFinding
  /\ NoStaleSuccessAfterEvidenceRemoval /\ ProtectionBlocksPublication
  /\ CleanupGuidanceRequiresUnprotectedEvidence /\ ThresholdBoundarySemantics
  /\ RecoveryReplacesRejectedResult /\ ImmediateRejectionAfterAcceptance

ProtectionWitness ==
  /\ Scenario = "protection"
  /\ phase = "protected"
  /\ CompleteEvidence
  /\ protected
  /\ decision = "unpriced"
  /\ ResultId = "unnecessary_cross_zone_nat_bytes"
  /\ UnpricedReason = "protection-blocks-cleanup"
  /\ amount = None
  /\ ~published
  /\ ~cleanupGuidance

HappyWitness ==
  /\ Scenario = "happy"
  /\ phase = "accepted"
  /\ acceptedSeen
  /\ decision = "unpriced"
  /\ ResultId = "unnecessary_cross_zone_nat_bytes"
  /\ UnpricedReason = "price-unavailable"
  /\ amount = None
  /\ ~published
  /\ ValidEvidence

FailureWitness ==
  /\ Scenario = "failure"
  /\ phase = "no-match"
  /\ decision = "no-match"
  /\ acceptedSeen
  /\ counterexampleSeen
  /\ active
  /\ decision = "no-match"
  /\ ResultId = "none"
  /\ UnpricedReason = "none"
  /\ amount = None
  /\ ~published
  /\ ~cleanupGuidance

ImmediateWitness ==
  /\ Scenario = "immediate"
  /\ acceptedSeen
  /\ rejectedAfterAcceptedSeen
  /\ counterexampleSeen
  /\ phase = "no-match"
  /\ active
  /\ decision = "no-match"
  /\ ResultId = "none"
  /\ UnpricedReason = "none"
  /\ amount = None
  /\ ~published
  /\ ~cleanupGuidance

RecoveryWitness ==
  /\ Scenario = "recovery"
  /\ phase = "recovered"
  /\ acceptedSeen /\ missingSeen /\ counterexampleSeen /\ recoveredSeen
  /\ decision = "unpriced"
  /\ ResultId = "unnecessary_cross_zone_nat_bytes"
  /\ UnpricedReason = "price-unavailable"
  /\ amount = None
  /\ ~published
  /\ ValidEvidence

ThresholdWitness ==
  /\ CASE Scenario = "threshold-below" ->
       phase = "below-threshold" /\ bytes = Threshold - 1
       /\ decision = "below-threshold" /\ ResultId = "none"
       /\ UnpricedReason = "none" /\ amount = None /\ ~published
     [] Scenario = "threshold-exact" ->
       phase = "accepted" /\ bytes = Threshold
       /\ decision = "unpriced"
       /\ ResultId = "unnecessary_cross_zone_nat_bytes"
       /\ UnpricedReason = "price-unavailable"
       /\ amount = None /\ ~published
     [] Scenario = "threshold-above" ->
       phase = "accepted" /\ bytes = Threshold + 1
       /\ decision = "unpriced"
       /\ ResultId = "unnecessary_cross_zone_nat_bytes"
       /\ UnpricedReason = "price-unavailable"
       /\ amount = None /\ ~published

MismatchWitness ==
  /\ CASE Scenario = "kind-mismatch" -> phase = "no-match" /\ decision = "no-match" /\ kind = "other"
       [] Scenario = "resource-kind-mismatch" -> phase = "no-match" /\ decision = "no-match" /\ kind = "nat" /\ resourceKind = "other" /\ bytes = 2000000000 /\ interval = "valid" /\ source = "flow-logs" /\ scope = "cross-zone-nat" /\ ~active /\ ~protected
       [] Scenario = "kind-missing" -> phase = "unknown" /\ decision = "unknown" /\ kind = "missing"
       [] Scenario = "interval-missing" -> phase = "unknown" /\ decision = "unknown" /\ interval = "missing"
       [] Scenario = "interval-mismatch" -> phase = "unknown" /\ decision = "unknown" /\ interval = "too-long" /\ ScenarioWindowStart = AssessmentAt - Lookback - 1 /\ ScenarioWindowEnd = AssessmentAt /\ ScenarioWindowEnd - ScenarioWindowStart > Lookback
       [] Scenario = "interval-reversed" -> phase = "unknown" /\ decision = "unknown" /\ interval = "reversed" /\ ScenarioWindowStart = AssessmentAt /\ ScenarioWindowEnd = AssessmentAt - 1 /\ ScenarioWindowEnd <= ScenarioWindowStart
       [] Scenario = "interval-stale" -> phase = "unknown" /\ decision = "unknown" /\ interval = "stale" /\ ScenarioWindowStart = AssessmentAt - Lookback - 60001 /\ ScenarioWindowEnd = AssessmentAt - Lookback - 1 /\ ScenarioWindowEnd - ScenarioWindowStart = 60000 /\ ScenarioWindowEnd < AssessmentAt - Lookback
       [] Scenario = "interval-future" -> phase = "unknown" /\ decision = "unknown" /\ interval = "future" /\ ScenarioWindowStart = AssessmentAt - 60000 /\ ScenarioWindowEnd = AssessmentAt + 1 /\ ScenarioWindowEnd - ScenarioWindowStart = 60001 /\ ScenarioWindowEnd > AssessmentAt
       [] Scenario = "source-missing" -> phase = "unknown" /\ decision = "unknown" /\ source = "missing"
       [] Scenario = "source-mismatch" -> phase = "unknown" /\ decision = "unknown" /\ source = "other"
       [] Scenario = "scope-missing" -> phase = "unknown" /\ decision = "unknown" /\ scope = "missing"
       [] Scenario = "scope-mismatch" -> phase = "unknown" /\ decision = "unknown" /\ scope = "other"
       [] Scenario = "bytes-missing" -> phase = "unknown" /\ decision = "unknown" /\ ~bytesPresent
  /\ ResultId = "none"
  /\ UnpricedReason = "none"
  /\ amount = None
  /\ ~published
  /\ ~cleanupGuidance

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedProtection == ~ProtectionWitness
NotReachedImmediate == ~ImmediateWitness
NotReachedThreshold == ~ThresholdWitness
NotReachedMismatch == ~MismatchWitness
====
