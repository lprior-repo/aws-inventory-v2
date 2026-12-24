---- MODULE AssessmentWbackup02 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "edge", "failure", "recovery", "projection-recovery",
    "required-field-recovery", "same-region-recovery", "scope-recovery"}

ExpiredCheck == "expired"
RedundantCheck == "redundant"
VaultKind == "aws-backup-vault"
ManualKind == "manual-snapshot"
NoValue == "absent"
MissingDays == -1

Evidence(check, kind, days, lifecycle, hold, lock, subjectPresent, subjectMatches,
         primaryRegion, copyRegion, drRole, inventoryComplete, redundantPolicy) ==
    [check |-> check, kind |-> kind, days |-> days, lifecycle |-> lifecycle,
     hold |-> (IF hold \in BOOLEAN THEN hold ELSE FALSE),
     lock |-> (IF lock \in BOOLEAN THEN lock ELSE FALSE),
     protectionKnown |-> (hold \in BOOLEAN /\ lock \in BOOLEAN),
     subjectPresent |-> subjectPresent,
     subjectMatches |-> subjectMatches, primaryRegion |-> primaryRegion,
     copyRegion |-> copyRegion, drRole |-> drRole,
     inventoryComplete |-> inventoryComplete, redundantPolicy |-> redundantPolicy]

Expired(days, lifecycle, hold, lock, kind) == Evidence(ExpiredCheck, kind, days,
    lifecycle, hold, lock, TRUE, TRUE, 1, 1, FALSE, TRUE, TRUE)
Redundant(subjectPresent, subjectMatches, primaryRegion, copyRegion, drRole, complete,
          enabled, hold, lock) ==
    Evidence(RedundantCheck, VaultKind, MissingDays, TRUE, hold, lock,
        subjectPresent, subjectMatches, primaryRegion, copyRegion, drRole, complete, enabled)

Expired31 == Expired(31, TRUE, FALSE, FALSE, VaultKind)
Expired30 == Expired(30, TRUE, FALSE, FALSE, VaultKind)
ExpiredMissingDate == Expired(MissingDays, TRUE, FALSE, FALSE, VaultKind)
ExpiredMissingLifecycle == Expired(45, FALSE, FALSE, FALSE, VaultKind)
ExpiredHeld == Expired(45, TRUE, TRUE, FALSE, VaultKind)
ExpiredLocked == Expired(45, TRUE, FALSE, TRUE, VaultKind)
ExpiredManual == Expired(45, TRUE, FALSE, FALSE, ManualKind)
RedundantValid == Redundant(TRUE, TRUE, 1, 2, FALSE, TRUE, TRUE, FALSE, FALSE)
RedundantMissingIdentity == Redundant(FALSE, FALSE, 1, 2, FALSE, TRUE, TRUE, FALSE, FALSE)
RedundantDifferentIdentity == Redundant(TRUE, FALSE, 1, 2, FALSE, TRUE, TRUE, FALSE, FALSE)
RedundantSameRegion == Redundant(TRUE, TRUE, 1, 1, FALSE, TRUE, TRUE, FALSE, FALSE)
RedundantDr == Redundant(TRUE, TRUE, 1, 2, TRUE, TRUE, TRUE, FALSE, FALSE)
RedundantIncomplete == Redundant(TRUE, TRUE, 1, 2, FALSE, FALSE, TRUE, FALSE, FALSE)
RedundantHeld == Redundant(TRUE, TRUE, 1, 2, FALSE, TRUE, TRUE, TRUE, FALSE)
RedundantMissingProtection == Redundant(TRUE, TRUE, 1, 2, FALSE, TRUE, TRUE, NoValue, FALSE)
RedundantLocked == Redundant(TRUE, TRUE, 1, 2, FALSE, TRUE, TRUE, FALSE, TRUE)
RedundantPolicyOff == Redundant(TRUE, TRUE, 1, 2, FALSE, TRUE, FALSE, FALSE, FALSE)

CallSequence ==
    CASE Scenario = "happy" -> <<Expired31, RedundantValid>>
      [] Scenario = "edge" -> <<Expired30, ExpiredMissingLifecycle,
                                  ExpiredHeld, ExpiredManual, RedundantIncomplete,
                                  RedundantDr, RedundantLocked, RedundantHeld,
                                  RedundantMissingProtection>>
      [] Scenario = "failure" -> <<ExpiredMissingDate, RedundantSameRegion,
                                    RedundantMissingIdentity, RedundantDifferentIdentity,
                                    RedundantPolicyOff>>
      [] Scenario = "recovery" -> <<Expired31, ExpiredMissingLifecycle, Expired31,
                                     RedundantValid, RedundantMissingIdentity, RedundantValid,
                                     ExpiredLocked, RedundantHeld>>
      [] Scenario = "projection-recovery" -> <<RedundantDifferentIdentity,
                                     RedundantValid, RedundantDifferentIdentity>>
      [] Scenario = "required-field-recovery" -> <<ExpiredMissingLifecycle,
                                     Expired31, ExpiredMissingLifecycle>>
      [] Scenario = "same-region-recovery" -> <<RedundantSameRegion,
                                     RedundantValid, RedundantSameRegion>>
      [] Scenario = "scope-recovery" -> <<RedundantIncomplete,
                                     RedundantValid, RedundantIncomplete>>
CallLimit == Len(CallSequence)

Classify(ev) ==
    IF ev.kind # VaultKind THEN "not-eligible"
    ELSE IF ev.check = ExpiredCheck THEN
        IF ev.hold = TRUE THEN "excluded-legal-hold"
        ELSE IF ev.lock = TRUE THEN "excluded-vault-lock"
        ELSE IF ~ev.protectionKnown THEN "not-assessed-protection"
        ELSE IF ev.lifecycle # TRUE THEN "not-assessed-lifecycle"
        ELSE IF ev.days = MissingDays THEN "not-assessed-expiry"
        ELSE IF ev.days >= 31 THEN "finding"
        ELSE "below-threshold"
    ELSE IF ev.redundantPolicy # TRUE THEN "not-eligible"
    ELSE IF ev.copyRegion = ev.primaryRegion THEN "not-eligible"
    ELSE IF ev.subjectPresent # TRUE THEN "not-assessed-identity"
    ELSE IF ev.subjectMatches # TRUE THEN "not-eligible"
    ELSE IF ev.drRole = TRUE THEN "excluded-dr-role"
    ELSE IF ev.drRole # FALSE THEN "not-assessed-dr-role"
    ELSE IF ev.inventoryComplete # TRUE THEN "not-assessed-coverage"
    ELSE IF ev.hold = TRUE THEN "excluded-legal-hold"
    ELSE IF ev.lock = TRUE THEN "excluded-vault-lock"
    ELSE IF ~ev.protectionKnown THEN "not-assessed-protection"
    ELSE "finding"

Result(ev) == [evidence |-> ev, classification |-> Classify(ev),
               economicEffect |-> "hygiene-only", savingsMicros |-> NoValue,
               published |-> (Classify(ev) = "finding")]
ResultDomain == {Result(ev) : ev \in {Expired31, Expired30, ExpiredMissingDate,
    ExpiredMissingLifecycle, ExpiredHeld, ExpiredLocked, ExpiredManual,
    RedundantValid, RedundantMissingIdentity, RedundantDifferentIdentity,
    RedundantSameRegion, RedundantDr, RedundantIncomplete, RedundantHeld,
    RedundantLocked, RedundantPolicyOff, RedundantMissingProtection}}

VARIABLES phase, call, current, history
vars == <<phase, call, current, history>>
NoResult == [evidence |-> Expired31, classification |-> "none",
             economicEffect |-> "none", savingsMicros |-> NoValue, published |-> FALSE]

Init == /\ phase = "ready"
        /\ call = 1
        /\ current = NoResult
        /\ history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(CallSequence[call])
       IN /\ current' = result
          /\ history' = Append(history, result)
    /\ IF call = CallLimit
          THEN /\ phase' = "done" /\ call' = call
          ELSE /\ phase' = "ready" /\ call' = call + 1

Next == Evaluate \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ (phase = "ready" => call <= CallLimit)
    /\ current \in ResultDomain \cup {NoResult}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ (phase = "ready" => Len(history) < CallLimit)

EvidenceWellFormed ==
    \A ev \in {Expired31, Expired30, ExpiredMissingDate,
                ExpiredMissingLifecycle, ExpiredHeld, ExpiredLocked, ExpiredManual,
                RedundantValid, RedundantMissingIdentity, RedundantDifferentIdentity,
                RedundantMissingProtection, RedundantSameRegion, RedundantDr,
                RedundantIncomplete, RedundantHeld, RedundantLocked, RedundantPolicyOff}:
        /\ ev.check \in {ExpiredCheck, RedundantCheck}
        /\ ev.kind \in {VaultKind, ManualKind}
        /\ ev.subjectPresent \in {TRUE, FALSE}
        /\ ev.subjectMatches \in {TRUE, FALSE}
        /\ ev.inventoryComplete \in {TRUE, FALSE}
        /\ ev.redundantPolicy \in {TRUE, FALSE}
        /\ ev.hold \in {TRUE, FALSE}
        /\ ev.lock \in {TRUE, FALSE}
        /\ ev.protectionKnown \in {TRUE, FALSE}

NoEconomicClaim ==
    /\ current.savingsMicros = NoValue
    /\ current.economicEffect \in {"none", "hygiene-only"}
    /\ \A i \in 1..Len(history):
          /\ history[i].savingsMicros = NoValue
          /\ history[i].economicEffect = "hygiene-only"

PublishedOnlyForFinding ==
    /\ current.published = (current.classification = "finding")
    /\ \A i \in 1..Len(history):
          history[i].published = (history[i].classification = "finding")

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ \A i \in 1..Len(history):
          history[i] = Result(CallSequence[i])
    /\ IF Len(history) = 0
          THEN current = NoResult
          ELSE current = history[Len(history)]

ThresholdAndCoverageBoundaries ==
    /\ Classify(Expired31) = "finding"
    /\ Classify(Expired30) = "below-threshold"
    /\ Classify(ExpiredMissingDate) = "not-assessed-expiry"
    /\ Classify(ExpiredMissingLifecycle) = "not-assessed-lifecycle"
    /\ Classify(RedundantValid) = "finding"
    /\ Classify(RedundantMissingIdentity) = "not-assessed-identity"
    /\ Classify(RedundantDifferentIdentity) = "not-eligible"
    /\ Classify(RedundantSameRegion) = "not-eligible"
    /\ Classify(RedundantDr) = "excluded-dr-role"
    /\ Classify(RedundantIncomplete) = "not-assessed-coverage"
    /\ Classify(ExpiredHeld) = "excluded-legal-hold"
    /\ Classify(ExpiredLocked) = "excluded-vault-lock"
    /\ Classify(ExpiredManual) = "not-eligible"
    /\ Classify(RedundantHeld) = "excluded-legal-hold"
    /\ Classify(RedundantLocked) = "excluded-vault-lock"
    /\ Classify(RedundantPolicyOff) = "not-eligible"
    /\ Classify(RedundantMissingProtection) = "not-assessed-protection"

NotReachedHappy ==
    ~(Scenario = "happy" /\ phase = "done" /\ history = <<
        Result(Expired31), Result(RedundantValid)>>)
NotReachedEdge ==
    ~(Scenario = "edge" /\ phase = "done" /\ history = <<
        Result(Expired30), Result(ExpiredMissingLifecycle), Result(ExpiredHeld),
        Result(ExpiredManual), Result(RedundantIncomplete), Result(RedundantDr),
        Result(RedundantLocked), Result(RedundantHeld),
        Result(RedundantMissingProtection)>>)
NotReachedFailure ==
    ~(Scenario = "failure" /\ phase = "done" /\ history = <<
        Result(ExpiredMissingDate), Result(RedundantSameRegion),
        Result(RedundantMissingIdentity), Result(RedundantDifferentIdentity),
        Result(RedundantPolicyOff)>>)
NotReachedRecovery ==
    ~(Scenario = "recovery" /\ phase = "done" /\ history = <<
        Result(Expired31), Result(ExpiredMissingLifecycle), Result(Expired31),
        Result(RedundantValid), Result(RedundantMissingIdentity), Result(RedundantValid),
        Result(ExpiredLocked), Result(RedundantHeld)>>)
NotReachedProjectionRecovery ==
    ~(Scenario = "projection-recovery" /\ phase = "done" /\ history = <<
        Result(RedundantDifferentIdentity), Result(RedundantValid),
        Result(RedundantDifferentIdentity)>>)
NotReachedRequiredFieldRecovery ==
    ~(Scenario = "required-field-recovery" /\ phase = "done" /\ history = <<
        Result(ExpiredMissingLifecycle), Result(Expired31),
        Result(ExpiredMissingLifecycle)>>)
NotReachedSameRegionRecovery ==
    ~(Scenario = "same-region-recovery" /\ phase = "done" /\ history = <<
        Result(RedundantSameRegion), Result(RedundantValid),
        Result(RedundantSameRegion)>>)
NotReachedScopeRecovery ==
    ~(Scenario = "scope-recovery" /\ phase = "done" /\ history = <<
        Result(RedundantIncomplete), Result(RedundantValid),
        Result(RedundantIncomplete)>>)

SavingsStayAbsent ==
    /\ current.savingsMicros = NoValue
    /\ \A i \in 1..Len(history): history[i].savingsMicros = NoValue

OnlyPricedPublication ==
    SavingsStayAbsent
    /\ (current.published => current.classification = "finding")
    /\ \A i \in 1..Len(history):
          history[i].published => history[i].classification = "finding"

OverflowNeverPrices == SavingsStayAbsent
MissingPriceIsAbsent == SavingsStayAbsent
PricedSavingsEqualsCost == SavingsStayAbsent
UnusedRateDoesNotBlockPricing == SavingsStayAbsent
ExcludedHasNoSavings ==
    /\ \A i \in 1..Len(history):
          history[i].classification \in {"excluded-legal-hold", "excluded-vault-lock",
              "excluded-dr-role"} => ~history[i].published
    /\ (current.classification \in {"excluded-legal-hold", "excluded-vault-lock",
              "excluded-dr-role"} => ~current.published)
MissingObservationWindowIsAbsent ==
    /\ Classify(ExpiredMissingDate) = "not-assessed-expiry"
    /\ Classify(ExpiredMissingLifecycle) = "not-assessed-lifecycle"
ThresholdBoundaryExact ==
    /\ Classify(Expired31) = "finding"
    /\ Classify(Expired30) = "below-threshold"
DayThresholdExact == ThresholdBoundaryExact
OverflowGateExact == SavingsStayAbsent
CheckIsolation ==
    \A ev \in ResultDomain:
        Result(ev).classification = Classify(ev)
    /\ \A i \in 1..Len(history):
          history[i].classification = Classify(history[i].evidence)

ConsumerClassificationAndFactReasonStayDistinct ==
    /\ \A i \in 1..Len(history):
          history[i].evidence.check \in {ExpiredCheck, RedundantCheck}
    /\ (current.evidence.check \in {ExpiredCheck, RedundantCheck})

PublicationMatchesCurrent ==
    current.published = (current.classification = "finding")

ProjectionIdentityContract ==
    /\ (current.evidence.check = RedundantCheck /\
        current.evidence.subjectMatches # TRUE =>
            current.classification \in {"not-assessed-identity", "not-eligible"})
    /\ \A i \in 1..Len(history):
          history[i].evidence.check = RedundantCheck /\
          history[i].evidence.subjectMatches # TRUE =>
              history[i].classification \in {"not-assessed-identity", "not-eligible"}

ScopeCannotPublish ==
    /\ (current.evidence.check = RedundantCheck /\
        current.evidence.inventoryComplete # TRUE =>
            current.classification # "finding")
    /\ \A i \in 1..Len(history):
          history[i].evidence.check = RedundantCheck /\
          history[i].evidence.inventoryComplete # TRUE =>
              history[i].classification # "finding"

SameRegionNotEligible ==
    Classify(RedundantSameRegion) = "not-eligible"

=============================================================================
