----------------------------- MODULE AssessmentWbackup01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "stale", "source", "protection"}

EbsScaledQuantity == 10
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbackup01"
CheckOldManual == "backup.old_manual_db_snapshot"
CheckEbs == "backup.unreferenced_ebs_snapshot"

Threshold == 91
AgeMax == 200

CreatedMissing == -1
EndMissing == -2
FlagMissing == "missing"
ProtMissing == "missing"
ProtPartial == "partial"
ScopeMissing == "missing"

OldManualIds == {CheckOldManual}
EbsIds == {CheckEbs}
Checks == OldManualIds \union EbsIds

ProtectStates == {"unprotected", "legal-hold", "vault-lock", "retained-policy", ProtMissing, ProtPartial}
BadRdsSource == "ec2:DescribeSnapshots"
BadEbsSource == "rds:DescribeDBSnapshots"
Classifications == {"waste", "below-threshold", "exclusion-protected", "no-finding-automated",
                     "source-mismatch", "observation-interval-mismatch",
                     "no-finding-referenced", "not-assessed", "not-assessed-scope",
                     "not-assessed-deps", "invalid-observation"}
Effects == {"hygiene-only", "no-verified-opportunity"}
UnpricedReasons == {"no-verified-price-binding"}
Remedies == {"owner-review-expiry-retention", "owner-review-reference-closure", "none"}

OldManualInput(created, end, manual, protection, snapshot_id) ==
    [check |-> CheckOldManual, kind |-> "rds", source |-> "rds:DescribeDBSnapshots",
     snapshot_id |-> snapshot_id,
     created |-> created, end |-> end, observed_at |-> 120, period |-> 30, manual |-> manual,
     protection |-> protection, scope |-> "not-applicable",
     ami_ref |-> "not-applicable", vol_ref |-> "not-applicable", size |-> CreatedMissing]

EbsInput(created, end, scope, ami_ref, vol_ref, protection, size, snapshot_id) ==
    [check |-> CheckEbs, kind |-> "ebs", source |-> "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages",
     snapshot_id |-> snapshot_id,
     created |-> created, end |-> end, observed_at |-> 120, period |-> 30, manual |-> FlagMissing,
     protection |-> protection, scope |-> scope,
     ami_ref |-> ami_ref, vol_ref |-> vol_ref, size |-> size]

OldManualP == OldManualInput(0, Threshold, "true", "unprotected", "rds-T1")
OldManualAt90 == OldManualInput(1, Threshold, "true", "unprotected", "rds-T2")
OldManualProtected == OldManualInput(0, 120, "true", "legal-hold", "rds-T3")
OldManualAuto == OldManualInput(0, 120, "false", "unprotected", "rds-T4")
OldManualNoCreated == OldManualInput(CreatedMissing, 120, "true", "unprotected", "rds-T5")
OldManualInvalidChronology == OldManualInput(100, 90, "true", "unprotected", "rds-T10")
OldManualStaleInterval == [OldManualP EXCEPT !.observed_at = 180]
OldManualNoEnd == OldManualInput(0, EndMissing, "true", "unprotected", "rds-T6")
OldManualNoProt == OldManualInput(0, 120, "true", ProtMissing, "rds-T7")
OldManualNegative == OldManualInput(100, 90, "true", "unprotected", "rds-T8")
OldManualWrongSource == [OldManualP EXCEPT !.source = "ec2:DescribeSnapshots"]

EbsP == EbsInput(0, Threshold, "true", "false", "false", "unprotected", EbsScaledQuantity, "ebs-T1")
EbsAt90 == EbsInput(1, Threshold, "true", "false", "false", "unprotected", EbsScaledQuantity, "ebs-T2")
EbsAmiRef == EbsInput(0, 120, "true", "true", "false", "unprotected", EbsScaledQuantity, "ebs-T3")
EbsVolRef == EbsInput(0, 120, "true", "false", "true", "unprotected", EbsScaledQuantity, "ebs-T4")
EbsIncompleteScope == EbsInput(0, 120, "false", "false", "false", "unprotected", EbsScaledQuantity, "ebs-T5")
EbsPartialScope == EbsInput(0, 120, "missing", "false", "false", "unprotected", EbsScaledQuantity, "ebs-T6")
EbsNoAmiInv == EbsInput(0, 120, "true", "missing", "false", "unprotected", EbsScaledQuantity, "ebs-T7")
EbsNoVolRefs == EbsInput(0, 120, "true", "false", "missing", "unprotected", EbsScaledQuantity, "ebs-T8")
EbsNoCreated == EbsInput(CreatedMissing, 120, "true", "false", "false", "unprotected", EbsScaledQuantity, "ebs-T9")
EbsNoEnd == EbsInput(0, EndMissing, "true", "false", "false", "unprotected", EbsScaledQuantity, "ebs-T14")
EbsNoProtection == [EbsP EXCEPT !.protection = ProtMissing]
EbsLegalHold == EbsInput(0, 120, "true", "false", "false", "legal-hold", EbsScaledQuantity, "ebs-T12")
EbsVaultLock == [EbsP EXCEPT !.protection = "vault-lock"]
EbsRetained == EbsInput(0, 120, "true", "false", "false", "retained-policy", EbsScaledQuantity, "ebs-T13")
EbsNoScope == EbsInput(0, 120, ScopeMissing, "false", "false", "unprotected", EbsScaledQuantity, "ebs-T15")
EbsPartialProtection == [EbsP EXCEPT !.protection = ProtPartial]
EbsWrongSource == [EbsP EXCEPT !.source = "rds:DescribeDBSnapshots"]
EbsSnapshotOnlySource == [EbsP EXCEPT !.source = "ec2:DescribeSnapshots"]

AllInputs == {OldManualP, OldManualAt90, OldManualProtected, OldManualAuto,
              OldManualWrongSource,
              OldManualNoCreated, OldManualNoEnd, OldManualNoProt, OldManualNegative,
              OldManualInvalidChronology, OldManualStaleInterval,
              EbsP, EbsAt90, EbsAmiRef, EbsVolRef, EbsIncompleteScope, EbsPartialScope,
              EbsNoAmiInv, EbsNoVolRefs, EbsNoCreated, EbsNoEnd, EbsNoProtection, EbsLegalHold,
              EbsRetained, EbsVaultLock, EbsNoScope, EbsPartialProtection, EbsWrongSource, EbsSnapshotOnlySource}

Age(input) == IF (input.created = CreatedMissing) \/ (input.end = EndMissing)
              THEN CreatedMissing
              ELSE input.end - input.created

MissingAge(input) == (input.created = CreatedMissing) \/ (input.end = EndMissing)

AgeValid(input) == IF MissingAge(input)
                  THEN FALSE
                  ELSE Age(input) >= 0 /\ Age(input) <= AgeMax

ChronologyValid(input) == input.created # CreatedMissing
                      /\ input.end # EndMissing
                      /\ AgeValid(input)
IntervalValid(input) == IF (input.end = EndMissing)
                  THEN FALSE
                  ELSE IF (input.observed_at >= input.end)
                       THEN input.observed_at - input.end <= input.period
                       ELSE FALSE
IntervalInvalid(input) == ChronologyValid(input)
                     /\ ~IntervalValid(input)

ExpectedSource(input) ==
    IF input.check = CheckOldManual
    THEN "rds:DescribeDBSnapshots"
    ELSE "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages"

SourceValid(input) == input.source = ExpectedSource(input)

OldManualEligible(input) ==
    input.check = CheckOldManual
    /\ SourceValid(input)
    /\ input.created # CreatedMissing
    /\ input.end # EndMissing
    /\ input.manual # FlagMissing
    /\ input.protection \notin {ProtMissing, ProtPartial}
    /\ IntervalValid(input)

EbsEligible(input) ==
    input.check = CheckEbs
    /\ SourceValid(input)
    /\ input.created # CreatedMissing
    /\ input.end # EndMissing
    /\ input.protection \notin {ProtMissing, ProtPartial}
    /\ input.scope # ScopeMissing
    /\ input.ami_ref # "missing"
    /\ input.vol_ref # "missing"
    /\ IntervalValid(input)

OldManualThresholdEligible(input) ==
    OldManualEligible(input)
    /\ input.manual = "true"
    /\ input.protection = "unprotected"
    /\ AgeValid(input)
    /\ IntervalValid(input)

EbsThresholdEligible(input) ==
    EbsEligible(input)
    /\ input.scope = "true"
    /\ input.ami_ref = "false"
    /\ input.vol_ref = "false"
    /\ input.protection = "unprotected"
    /\ AgeValid(input)
    /\ IntervalValid(input)

Classify(input) ==
    IF ~SourceValid(input)
    THEN "source-mismatch"
    ELSE IF input.check = CheckOldManual
              THEN IF ((input.created = CreatedMissing) \/ (input.end = EndMissing))
              THEN "not-assessed"
              ELSE IF ~ChronologyValid(input)
                   THEN "invalid-observation"
                   ELSE IF ~IntervalValid(input)
                        THEN "observation-interval-mismatch"
                        ELSE IF input.manual = FlagMissing
                             THEN "not-assessed"
                        ELSE IF input.manual = "false"
                             THEN "no-finding-automated"
                             ELSE IF Age(input) < Threshold
                                  THEN "below-threshold"
                                  ELSE IF input.protection \in {ProtMissing, ProtPartial}
                                       THEN "not-assessed"
                                       ELSE IF input.protection # "unprotected"
                                            THEN "exclusion-protected"
                                            ELSE "waste"
    ELSE IF ((input.created = CreatedMissing) \/ (input.end = EndMissing))
         THEN "not-assessed"
         ELSE IF ~ChronologyValid(input)
              THEN "invalid-observation"
              ELSE IF ~IntervalValid(input)
                   THEN "observation-interval-mismatch"
                   ELSE IF Age(input) < Threshold
                        THEN "below-threshold"
                    ELSE IF input.scope = ScopeMissing
                         THEN "not-assessed-deps"
                        ELSE IF input.scope = "false"
                             THEN "not-assessed-scope"
                             ELSE IF input.ami_ref = "missing"
                                  THEN "not-assessed-deps"
                                  ELSE IF input.ami_ref = "true"
                                       THEN "no-finding-referenced"
                                       ELSE IF input.vol_ref = "missing"
                                            THEN "not-assessed-deps"
                                            ELSE IF input.vol_ref = "true"
                                                 THEN "no-finding-referenced"
                                                 ELSE IF input.protection \in {ProtMissing, ProtPartial}
                                                      THEN "not-assessed"
                                                      ELSE IF input.protection # "unprotected"
                                                           THEN "exclusion-protected"
                                                           ELSE "waste"

PublishedAge(input) ==
    IF MissingAge(input) \/ Classify(input) \in {"source-mismatch", "observation-interval-mismatch",
                                                  "invalid-observation"}
    THEN CreatedMissing
    ELSE Age(input)

Effect(input) == IF Classify(input) = "waste" THEN "hygiene-only" ELSE "no-verified-opportunity"
Savings(input) == 0
Cost(input) == [status |-> "unpriced", reason |-> "no-verified-price-binding"]
Remedy(input) ==
    CASE Classify(input) = "waste" /\ input.check = CheckOldManual -> "owner-review-expiry-retention"
    [] Classify(input) = "waste" -> "owner-review-reference-closure"
    [] OTHER -> "none"

Evidence(input) ==
    [source |-> input.source,
     reference |-> input.snapshot_id,
     period |-> input.period,
     observed_at |-> input.observed_at]

StaleEvidence(input) == [Evidence(input) EXCEPT !.reference = "old-reference"]

ResultWithEvidence(input, evidence) ==
    [classification |-> Classify(input),
     effect |-> Effect(input),
     savings |-> Savings(input),
     cost |-> Cost(input),
     remedy |-> Remedy(input),
     age |-> PublishedAge(input),
     input |-> input,
     evidence |-> evidence]

Result(input) == ResultWithEvidence(input, Evidence(input))
EvidenceBindingMatches(result) == result.evidence = Evidence(result.input)
PublicationIntervalValid(result) == IntervalValid(result.input)

NoResult == Result(OldManualNoCreated)
StaleSameSubjectResult == ResultWithEvidence(OldManualP, StaleEvidence(OldManualP))
StaleAdverseSameSubjectResult == ResultWithEvidence(
    OldManualStaleInterval,
    StaleEvidence(OldManualStaleInterval))
InvalidChronologyResult == Result(OldManualInvalidChronology)
StaleIntervalResult == Result(OldManualStaleInterval)

Calls ==
    CASE Scenario = "happy" -> <<OldManualP, OldManualP, EbsP>>
      [] Scenario = "failure" -> <<OldManualP, OldManualStaleInterval, OldManualP, EbsAmiRef>>
      [] Scenario = "edge" -> <<OldManualAt90, EbsAt90, OldManualP>>
      [] Scenario = "stale" -> <<OldManualP, OldManualP, OldManualP>>
      [] Scenario = "source" -> <<OldManualP, OldManualWrongSource, OldManualP, EbsWrongSource, EbsP>>
      [] Scenario = "protection" -> <<EbsP, EbsNoProtection, EbsP>>
CallLimit == Len(Calls)
CallResult(index) ==
    IF Scenario = "stale" /\ index = 2
        THEN StaleAdverseSameSubjectResult
        ELSE IF Scenario = "protection" /\ index = 2
             THEN Result(EbsNoProtection)
             ELSE Result(Calls[index])
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs} \cup {StaleAdverseSameSubjectResult}

VARIABLES phase, call, public_result, consumer_result, history, consumer_history,
          publication, publication_history
vars == <<phase, call, public_result, consumer_result, history, consumer_history,
          publication, publication_history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == CallResult(call)
       IN           /\ public_result' = result
          /\ consumer_result' = (IF result.evidence = Evidence(result.input)
                                 THEN result
                                 ELSE NoResult)
          /\ history' = Append(history, result)
          /\ publication' = (IF result.classification = "waste"
                                /\ result.evidence = Evidence(result.input)
                                /\ PublicationIntervalValid(result)
                            THEN <<result.remedy>>
                            ELSE <<>>)
          /\ consumer_history' = Append(consumer_history,
                               (IF result.evidence = Evidence(result.input)
                                THEN result ELSE NoResult))
          /\ publication_history' = Append(publication_history,
                                   (IF result.classification = "waste"
                                      /\ result.evidence = Evidence(result.input)
                                      /\ PublicationIntervalValid(result)
                                   THEN <<result.remedy>> ELSE <<>>))
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ consumer_history \in Seq(ResultDomain)
    /\ Len(consumer_history) = Len(history)
    /\ publication \in {<<r>> : r \in Remedies} \cup {<<>>}
    /\ publication_history \in Seq({<<r>> : r \in Remedies} \cup {<<>>})
    /\ Len(publication_history) = Len(history)
    /\ \A i \in 1..Len(history) :
          consumer_history[i] =
              IF history[i].evidence = Evidence(history[i].input)
              THEN history[i] ELSE NoResult
    /\ \A i \in 1..Len(history) :
          publication_history[i] =
              IF history[i].classification = "waste"
                 /\ EvidenceBindingMatches(history[i])
                 /\ PublicationIntervalValid(history[i])
              THEN <<history[i].remedy>> ELSE <<>>

EvidenceTypes ==
    \A input \in AllInputs :
        /\ input.created \in {CreatedMissing} \union 0..AgeMax
        /\ input.end \in {EndMissing} \union 0..AgeMax
        /\ input.check \in Checks
        /\ input.source \in {"rds:DescribeDBSnapshots",
                          "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages",
                          "ec2:DescribeSnapshots", "ec2:DescribeVolumes", "ec2:DescribeImages"}
        /\ input.snapshot_id \in {"rds-T1", "rds-T2", "rds-T3", "rds-T4", "rds-T5", "rds-T6",
                                   "rds-T7", "rds-T8", "rds-T10", "ebs-T1", "ebs-T2", "ebs-T3", "ebs-T4",
                                   "ebs-T5", "ebs-T6", "ebs-T7", "ebs-T8", "ebs-T9", "ebs-T11", "ebs-T12",
                                   "ebs-T13", "ebs-T14", "ebs-T15", "ebs-T16"}
        /\ input.manual \in {"true", "false", FlagMissing}
        /\ input.scope \in {"true", "false", ScopeMissing, "not-applicable"}
        /\ input.ami_ref \in {"true", "false", "missing", "not-applicable"}
        /\ input.vol_ref \in {"true", "false", "missing", "not-applicable"}
        /\         input.protection \in ProtectStates
        /\ input.size \in {CreatedMissing, EbsScaledQuantity}

StableIdsAndPriceBinding ==
    /\ Checks = {"backup.old_manual_db_snapshot", "backup.unreferenced_ebs_snapshot"}
    /\ CheckOldManual # CheckEbs
    /\ OldManualP.check = CheckOldManual
    /\ OldManualP.kind = "rds"
    /\ EbsP.check = CheckEbs
    /\ EbsP.kind = "ebs"
    /\ EbsP.size = EbsScaledQuantity
    /\ Cost(EbsP).status = "unpriced"
    /\ Cost(EbsP).reason = "no-verified-price-binding"
    /\ Savings(EbsP) = 0
    /\ \A input \in AllInputs :
          ((Classify(input) = "waste") =>
              ((input.check = CheckOldManual => input.kind = "rds")
              /\ (input.check = CheckEbs => input.kind = "ebs")
              /\ Cost(input).status = "unpriced"
              /\ Savings(input) = 0))
    /\ OldManualP.size = CreatedMissing
    /\ Cost(OldManualP).reason = "no-verified-price-binding"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (OldManualThresholdEligible(input) \/ EbsThresholdEligible(input)) =>
            (Classify(input) = "waste" <=> Age(input) >= Threshold)
            /\ (Classify(input) = "below-threshold" <=> Age(input) < Threshold)
    /\ Age(OldManualP) = Threshold
    /\ Age(OldManualAt90) = Threshold - 1
    /\ Age(EbsP) = Threshold
    /\ Age(EbsAt90) = Threshold - 1
    /\ Classify(OldManualP) = "waste"
    /\ Classify(OldManualAt90) = "below-threshold"
    /\ Classify(EbsP) = "waste"
    /\ Classify(EbsAt90) = "below-threshold"

ProtectionExcludesGuidance ==
    Classify(OldManualProtected) = "exclusion-protected"
    /\ Remedy(OldManualProtected) = "none"
    /\ Effect(OldManualProtected) = "no-verified-opportunity"
    /\ Classify(EbsNoProtection) = "not-assessed"
    /\ Classify(EbsPartialProtection) = "not-assessed"
    /\ PublishedAge(EbsNoProtection) = Threshold
    /\ PublishedAge(EbsPartialProtection) = Threshold
    /\ PublishedAge(EbsNoEnd) = CreatedMissing
    /\ PublishedAge(EbsNoCreated) = CreatedMissing
    /\ Classify(EbsNoEnd) = "not-assessed"
    /\ Effect(EbsNoEnd) = "no-verified-opportunity"
    /\ Savings(EbsNoEnd) = 0
    /\ Remedy(EbsNoEnd) = "none"
    /\ Effect(EbsNoProtection) = "no-verified-opportunity"
    /\ Savings(EbsNoProtection) = 0
    /\ Remedy(EbsNoProtection) = "none"
    /\ Remedy(EbsPartialProtection) = "none"
    /\ Effect(EbsPartialProtection) = "no-verified-opportunity"
    /\ Savings(EbsPartialProtection) = 0
    /\ Classify(EbsLegalHold) = "exclusion-protected"
    /\ Effect(EbsLegalHold) = "no-verified-opportunity"
    /\ Savings(EbsLegalHold) = 0
    /\ Remedy(EbsLegalHold) = "none"
    /\ Classify(EbsRetained) = "exclusion-protected"
    /\ Effect(EbsRetained) = "no-verified-opportunity"
    /\ Savings(EbsRetained) = 0
    /\ Remedy(EbsRetained) = "none"
    /\ Classify(EbsVaultLock) = "exclusion-protected"
    /\ Effect(EbsVaultLock) = "no-verified-opportunity"
    /\ Savings(EbsVaultLock) = 0
    /\ Remedy(EbsVaultLock) = "none"
    /\ Classify(EbsNoScope) = "not-assessed-deps"
    /\ Classify(EbsNoScope) # "waste"
    /\ Classify(EbsP) = "waste"
    /\ Remedy(EbsP) = "owner-review-reference-closure"
    /\ \A protectionInput \in AllInputs :
          protectionInput.check = CheckEbs
              /\ protectionInput.protection \in {ProtMissing, ProtPartial}
              => (Classify(protectionInput) \in {"not-assessed", "not-assessed-scope", "not-assessed-deps"}
                  /\ Effect(protectionInput) = "no-verified-opportunity"
                  /\ Savings(protectionInput) = 0
                  /\ Remedy(protectionInput) = "none")
    /\ \A protectedInput \in AllInputs :
         protectedInput.protection \in {"legal-hold", "vault-lock", "retained-policy"}
             /\ protectedInput.check = CheckOldManual
             /\ OldManualEligible(protectedInput)
                 => Classify(protectedInput) = "exclusion-protected"

MissingCreationIsNotAssessed ==
    \A input \in AllInputs :
        MissingAge(input) => PublishedAge(input) = CreatedMissing
    /\ \A missingInput \in AllInputs :
        missingInput.created = CreatedMissing =>
            (Classify(missingInput) \in {"not-assessed", "not-assessed-scope", "not-assessed-deps"})
            /\ Effect(missingInput) = "no-verified-opportunity"
            /\ Savings(missingInput) = 0
            /\ Remedy(missingInput) = "none"
    /\ Classify(OldManualNoCreated) = "not-assessed"
    /\ Classify(OldManualInvalidChronology) = "invalid-observation"
    /\ Classify(OldManualNoEnd) = "not-assessed"
    /\ Classify(OldManualStaleInterval) = "observation-interval-mismatch"
    /\ Effect(OldManualStaleInterval) = "no-verified-opportunity"
    /\ Savings(OldManualStaleInterval) = 0
    /\ Remedy(OldManualStaleInterval) = "none"
    /\ Classify(EbsNoCreated) = "not-assessed"
    /\ Classify(EbsNoEnd) = "not-assessed"
    /\ Classify(OldManualNoProt) = "not-assessed"
    /\ Classify(EbsPartialScope) = "not-assessed-deps"
    /\ Classify(EbsNoAmiInv) = "not-assessed-deps"
    /\ Classify(EbsNoVolRefs) = "not-assessed-deps"
    /\ Classify(EbsIncompleteScope) = "not-assessed-scope"

HygieneHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "waste" => Effect(input) = "hygiene-only" /\ Savings(input) = 0
    /\ \A inp \in AllInputs : Effect(inp) \in Effects

IsolatesCheck ==
    \A input \in AllInputs :
        (Classify(input) = "waste" <=>
            (SourceValid(input) /\ ((input.check = CheckOldManual
              /\ input.manual = "true"               /\ input.protection = "unprotected"
              /\ AgeValid(input) /\ IntervalValid(input) /\ Age(input) >= Threshold)
             \/ (input.check = CheckEbs
                 /\ input.scope = "true" /\ input.ami_ref = "false" /\ input.vol_ref = "false"
                 /\ input.protection = "unprotected"
                 /\ AgeValid(input) /\ IntervalValid(input) /\ Age(input) >= Threshold))))
    /\ Classify(OldManualAuto) = "no-finding-automated"
    /\ Classify(EbsAmiRef) = "no-finding-referenced"
    /\ Classify(EbsVolRef) = "no-finding-referenced"
    /\ Classify(OldManualNegative) = "invalid-observation"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = CallResult(i)
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (consumer_result.classification = "waste" =>
          EvidenceBindingMatches(consumer_result)
          /\ PublicationIntervalValid(consumer_result))
    /\ (consumer_result.classification = "observation-interval-mismatch"
          => consumer_result.evidence = Evidence(consumer_result.input)
             /\ publication = <<>>)
    /\ (Scenario = "failure" /\ Len(history) >= 3
          => consumer_history[3] = history[3]
             /\ publication_history[3] = <<Remedy(OldManualP)>>)
    /\ (Len(history) > 0 =>
            (history[Len(history)].evidence = Evidence(history[Len(history)].input)
              => consumer_result = history[Len(history)])
          /\ (history[Len(history)].evidence # Evidence(history[Len(history)].input)
               => consumer_result = NoResult))

SourceMismatchSafety ==
    /\ \A input \in AllInputs :
          ~SourceValid(input) => Classify(input) = "source-mismatch"
    /\ Classify(OldManualWrongSource) = "source-mismatch"
    /\ ~SourceValid(OldManualWrongSource)
    /\ Classify(EbsWrongSource) = "source-mismatch"
    /\ ~SourceValid(EbsWrongSource)
    /\ Classify(EbsSnapshotOnlySource) = "source-mismatch"
    /\ ~SourceValid(EbsSnapshotOnlySource)
    /\ Effect(EbsSnapshotOnlySource) = "no-verified-opportunity"
    /\ Remedy(EbsSnapshotOnlySource) = "none"
    /\ Effect(OldManualWrongSource) = "no-verified-opportunity"
    /\ Effect(EbsWrongSource) = "no-verified-opportunity"
    /\ Remedy(OldManualWrongSource) = "none"
    /\ Remedy(EbsWrongSource) = "none"

NoUnverifiedPublication ==
    /\ (public_result.input.check = CheckEbs
          /\ public_result.classification = "waste"
          => public_result.input.protection = "unprotected")
    /\ \A i \in 1..Len(history) :
          history[i].input.check = CheckEbs
              /\ history[i].classification = "waste"
              => history[i].input.protection = "unprotected"
    /\ (public_result.classification = "waste" /\ EvidenceBindingMatches(public_result)
          /\ PublicationIntervalValid(public_result)
          => publication = <<public_result.remedy>>)
    /\ (public_result.classification # "waste"
          \/ ~EvidenceBindingMatches(public_result)
          \/ ~PublicationIntervalValid(public_result)
          => publication = <<>>)
    /\ (public_result.classification = "invalid-observation"
          => publication = <<>>)
    /\ (public_result.classification = "observation-interval-mismatch"
          => publication = <<>>)
    /\ (public_result.classification = "source-mismatch"
          => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

SourceMismatchTerminalInvariant ==
    /\ (Scenario = "source" /\ Len(history) > 0
          /\ Classify(history[Len(history)].input) = "source-mismatch"
          => publication = <<>>)
    /\ (Scenario = "source" /\ phase = "done"
          => history[1] = Result(OldManualP)
             /\ history[2] = Result(OldManualWrongSource)
             /\ history[2].classification = "source-mismatch"
             /\ consumer_history[2] = history[2]
             /\ publication_history[2] = <<>>
             /\ history[3] = Result(OldManualP)
             /\ history[3].classification = "waste"
             /\ consumer_history[3] = history[3]
             /\ publication_history[3] = <<Remedy(OldManualP)>>
             /\ history[4] = Result(EbsWrongSource)
             /\ history[4].classification = "source-mismatch"
             /\ consumer_history[4] = history[4]
             /\ publication_history[4] = <<>>
             /\ history[5] = Result(EbsP)
             /\ history[5].classification = "waste"
             /\ consumer_history[5] = history[5]
             /\ publication_history[5] = <<Remedy(EbsP)>>
             /\ consumer_result = Result(EbsP)
             /\ publication = <<Remedy(EbsP)>>)

StaleEvidenceRejectedThenRecovered ==
    /\ (Scenario = "stale" /\ Len(history) > 0
          => EvidenceBindingMatches(history[1]))
    /\ (Scenario = "stale" /\ Len(history) > 1
          /\ ~EvidenceBindingMatches(history[2])
          => consumer_history[2] = NoResult
             /\ publication_history[2] = <<>>)
    /\ (Scenario = "stale" /\ phase = "done"
          => EvidenceBindingMatches(public_result)
             /\ consumer_result = public_result
             /\ publication = <<public_result.remedy>>)

StaleConsumerRejectsThenRecovers ==
    /\ StaleEvidenceRejectedThenRecovered
    /\ Scenario = "stale"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[2].input.snapshot_id = history[1].input.snapshot_id
    /\ history[2].input.check = history[1].input.check
    /\ history[2] = StaleAdverseSameSubjectResult
    /\ history[2].classification = "observation-interval-mismatch"
    /\ history[2].savings = 0
    /\ history[2].remedy = "none"
    /\ history[2].age = CreatedMissing
    /\ ~EvidenceBindingMatches(history[2])
    /\ consumer_history[2] = NoResult
    /\ publication_history[2] = <<>>
    /\ history[3] = Result(OldManualP)
    /\ consumer_history[3] = history[3]
    /\ publication_history[3] = <<Remedy(OldManualP)>>
    /\ consumer_result = history[3]
    /\ publication = <<Remedy(OldManualP)>>

StaleWitness ==
    /\ Scenario = "stale"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(OldManualP)
    /\ history[2] = StaleAdverseSameSubjectResult
    /\ history[3] = Result(OldManualP)
    /\ history[2].classification = "observation-interval-mismatch"
    /\ history[2].age = CreatedMissing
    /\ ~EvidenceBindingMatches(history[2])
    /\ history[1].input.snapshot_id = history[2].input.snapshot_id
    /\ history[1].input.check = history[2].input.check
    /\ history[2].classification = "observation-interval-mismatch"
    /\ history[2].effect = "no-verified-opportunity"
    /\ history[2].savings = 0
    /\ history[2].remedy = "none"
    /\ history[2].age = CreatedMissing
    /\ ~EvidenceBindingMatches(history[2])
    /\ consumer_history[2] = NoResult
    /\ publication_history[2] = <<>>
    /\ consumer_result = history[3]
    /\ publication = <<history[3].remedy>>

DuplicateIsolation ==
    Scenario = "happy" =>
        (\A i \in 1..Len(history) :
            (\A j \in 1..Len(history) :
                i # j /\ history[i].input.snapshot_id = history[j].input.snapshot_id
                    /\ history[i].input.check = history[j].input.check
                    => history[i].classification = history[j].classification
                       /\ history[i].remedy = history[j].remedy))

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(OldManualP)
    /\ history[2] = Result(OldManualP)
    /\ history[1] = history[2]
    /\ history[3] = Result(EbsP)
    /\ history[1].classification = "waste"
    /\ history[1].remedy = "owner-review-expiry-retention"
    /\ history[1].cost.status = "unpriced"
    /\ history[1].cost.reason = "no-verified-price-binding"
    /\ history[3].classification = "waste"
    /\ history[3].remedy = "owner-review-reference-closure"
    /\ history[3].input.size = EbsScaledQuantity
    /\ history[3].cost.status = "unpriced"
    /\ history[3].cost.reason = "no-verified-price-binding"
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<"owner-review-reference-closure">>

InvalidIntervalSafety ==
    /\ \A input \in AllInputs :
          IntervalInvalid(input) => Classify(input) = "observation-interval-mismatch"
    /\ Classify(OldManualP) = "waste"
    /\ Effect(OldManualP) = "hygiene-only"
    /\ Classify(OldManualInvalidChronology) = "invalid-observation"
    /\ Classify(OldManualStaleInterval) = "observation-interval-mismatch"
    /\ Effect(OldManualInvalidChronology) = "no-verified-opportunity"
    /\ Savings(OldManualInvalidChronology) = 0
    /\ Remedy(OldManualInvalidChronology) = "none"
    /\ Classify(OldManualStaleInterval) = "observation-interval-mismatch"
    /\ Effect(OldManualStaleInterval) = "no-verified-opportunity"
    /\ Savings(OldManualStaleInterval) = 0
    /\ Remedy(OldManualStaleInterval) = "none"

RejectedObservationIntervalsHideAge ==
    \A input \in AllInputs :
        Classify(input) = "observation-interval-mismatch" =>
            Result(input).age = CreatedMissing

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(OldManualP)
    /\ history[2].input.created = 0
    /\ history[2].input.end = Threshold
    /\ history[2].input.observed_at = 180
    /\ history[2].input.period = 30
    /\ ChronologyValid(history[2].input)
    /\ ~IntervalValid(history[2].input)
    /\ history[2] = StaleIntervalResult
    /\ history[2].classification = "observation-interval-mismatch"
    /\ history[2].age = CreatedMissing
    /\ consumer_history[2] = history[2]
    /\ publication_history[2] = <<>>
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(OldManualP)
    /\ history[1].classification = "waste"
    /\ history[2] = StaleIntervalResult
    /\ history[2].classification = "observation-interval-mismatch"
    /\ history[2].savings = 0
    /\ history[2].cost.status = "unpriced"
    /\ history[2].cost.reason = "no-verified-price-binding"
    /\ history[2].remedy = "none"
    /\ consumer_history[3] = Result(OldManualP)
    /\ publication_history[3] = <<Result(OldManualP).remedy>>
    /\ history[3] = Result(OldManualP)
    /\ history[3].classification = "waste"
    /\ publication_history[3] = <<Result(OldManualP).remedy>>
    /\ history[4] = Result(EbsAmiRef)
    /\ history[4].classification = "no-finding-referenced"
    /\ history[4].savings = 0
    /\ consumer_result = history[4]
    /\ publication_history[4] = <<>>
    /\ public_result = history[4]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(OldManualAt90)
    /\ history[1].classification = "below-threshold"
    /\ history[1].savings = 0
    /\ history[2] = Result(EbsAt90)
    /\ history[2].classification = "below-threshold"
    /\ history[3] = Result(OldManualP)
    /\ history[3].classification = "waste"
    /\ Age(OldManualAt90) = Threshold - 1
    /\ Age(OldManualP) = Threshold
    /\ public_result = history[3]
    /\ publication = <<"owner-review-expiry-retention">>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
ProtectionRecoveryWitness ==
    /\ Scenario = "protection"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(EbsP)
    /\ history[1].classification = "waste"
    /\ publication_history[1] = <<Remedy(EbsP)>>
    /\ history[2] = Result(EbsNoProtection)
    /\ history[2].classification = "not-assessed"
    /\ history[2].input.snapshot_id = history[1].input.snapshot_id
    /\ history[2].age = Threshold
    /\ history[2].effect = "no-verified-opportunity"
    /\ history[2].remedy = "none"
    /\ publication_history[2] = <<>>
    /\ history[3] = Result(EbsP)
    /\ history[3].classification = "waste"
    /\ history[3].input.snapshot_id = history[1].input.snapshot_id
    /\ publication_history[3] = <<Remedy(EbsP)>>
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<Remedy(EbsP)>>

ProtectionRecoverySafety ==
    (Scenario = "protection" /\ phase = "done") => ProtectionRecoveryWitness

NotReachedStale == ~StaleConsumerRejectsThenRecovers
NotReachedProtection == ~ProtectionRecoveryWitness

============================================================================