---- MODULE AssessmentWlambda02 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwlambda02"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"hygiene", "version"}
Kinds == {"function", "version"}
Classifications == {"flagged", "not-assessed", "not-eligible", "below-threshold", "priced"}
Missing == -2
EvidenceFields == {"kind", "invocations", "lookback", "references", "invocation_targets", "size", "rate", "protected"}
InputFields == {"check", "e", "min_lookback", "threshold", "subject", "deployed_subject",
                "deployed_digest", "finding_subject", "finding_digest", "finding_check",
                "finding_kind", "finding_unique", "evidence_source", "finding_source",
                "evidence_reference", "finding_reference", "coverage", "eligible",
                "known_scope", "reason", "period", "finding_period"}
InvocationDomain == {Missing, -1, 0, 1, 5}
LookbackDomain == {Missing, -1, 29, 30, 60}
SizeDomain == {Missing, -1, 0, 262144, 20971520}
RefDomain == {Missing, -1, 0, 1}
InvocationTargetDomain == {Missing, -1, 0, 1}

MinLookbackDays == 30
Threshold == 100

KindOf(check) == IF check = "hygiene" THEN "function" ELSE "version"
SubjectOf(check) == IF check = "hygiene" THEN "function-resource" ELSE "version-resource"
DigestOf(check) == IF check = "hygiene" THEN "function-digest" ELSE "version-digest"
EvidenceSourceOf(check) == IF check = "hygiene" THEN "function-metrics+configuration" ELSE "version-alias+invocation-target-inventory"
ThresholdOf(check) == IF check = "hygiene" THEN MinLookbackDays ELSE 0


Evidence(kind, invocations, lookback, references, invocation_targets, size, rate, protected) ==
    [kind |-> kind, invocations |-> invocations, lookback |-> lookback,
     references |-> references, invocation_targets |-> invocation_targets, size |-> size, rate |-> rate, protected |-> protected]

Input(check, e) ==
    [check |-> check, e |-> e, min_lookback |-> MinLookbackDays, threshold |-> Threshold,
     subject |-> SubjectOf(check), deployed_subject |-> SubjectOf(check),
     deployed_digest |-> DigestOf(check), finding_subject |-> SubjectOf(check),
     finding_digest |-> DigestOf(check), finding_check |-> check,
     finding_kind |-> KindOf(check), finding_unique |-> TRUE,
     evidence_source |-> EvidenceSourceOf(check), finding_source |-> EvidenceSourceOf(check),
     evidence_reference |-> "evidence-reference", finding_reference |-> "evidence-reference",
     coverage |-> "fresh", eligible |-> TRUE, known_scope |-> TRUE, reason |-> "none",
     period |-> 17, finding_period |-> 17]

UnusedFn == Input("hygiene", Evidence("function", 0, 30, Missing, Missing, Missing, Missing, FALSE))
InvokedFn == Input("hygiene", Evidence("function", 1, 30, Missing, Missing, Missing, Missing, FALSE))
ShortLookbackFn == Input("hygiene", Evidence("function", 0, 29, Missing, Missing, Missing, Missing, FALSE))
NoInvocationsFn == Input("hygiene", Evidence("function", Missing, 30, Missing, Missing, Missing, Missing, FALSE))
NegativeInvocationsFn == [UnusedFn EXCEPT !.e.invocations = -1]
NoLookbackFn == Input("hygiene", Evidence("function", 0, Missing, Missing, Missing, Missing, Missing, FALSE))
NegativeLookbackFn == [UnusedFn EXCEPT !.e.lookback = -1]
ProtectedFn == Input("hygiene", Evidence("function", 0, 30, Missing, Missing, Missing, Missing, TRUE))
UnrefVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, 262144, 400, FALSE))
JustBelowUnpricedVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, 262144, Missing, FALSE))
RefVersion == Input("version", Evidence("version", Missing, Missing, 1, 0, 262144, 400, FALSE))
NoRefsVersion == Input("version", Evidence("version", Missing, Missing, Missing, 0, 262144, 400, FALSE))
NegativeReferencesVersion == [UnrefVersion EXCEPT !.e.references = -1]
MissingInvocationTargetsVersion == [UnrefVersion EXCEPT !.e.invocation_targets = Missing]
NegativeInvocationTargetsVersion == [UnrefVersion EXCEPT !.e.invocation_targets = -1]
InvokedTargetVersion == [UnrefVersion EXCEPT !.e.invocation_targets = 1]
NoRateVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, 262144, Missing, FALSE))
NoRateMissingTargetsVersion == [NoRateVersion EXCEPT !.e.invocation_targets = Missing]
MissingSizeVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, Missing, Missing, FALSE))
NegativeSizeVersion == [UnrefVersion EXCEPT !.e.size = -1]
ZeroSizeVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, 0, 400, FALSE))
ProtectedVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, 262144, 400, TRUE))
NoInput == Input("hygiene", Evidence("function", Missing, Missing, Missing, Missing, Missing, Missing, FALSE))
RejectedFnAfterFlag == Input("hygiene", Evidence("function", Missing, 30, Missing, Missing, Missing, Missing, FALSE))
WrongDeployedIdentity == [UnrefVersion EXCEPT !.deployed_digest = "other-digest"]
WrongFindingIdentity == [UnrefVersion EXCEPT !.finding_digest = "other-digest"]
WrongFindingSource == [UnrefVersion EXCEPT !.finding_source = "unrelated-source"]
WrongFindingReference == [UnrefVersion EXCEPT !.finding_reference = "other-reference"]
WrongFindingPeriod == [UnrefVersion EXCEPT !.finding_period = 18]
WrongFindingSubject == [UnrefVersion EXCEPT !.finding_subject = "other-resource"]
WrongFindingCheck == [UnrefVersion EXCEPT !.finding_check = "hygiene"]
WrongFindingKind == [UnrefVersion EXCEPT !.finding_kind = "function"]
WrongEvidenceSource == [UnrefVersion EXCEPT !.evidence_source = "unrelated-source"]
AmbiguousFinding == [UnrefVersion EXCEPT !.finding_unique = FALSE]
MissingCoverageFinding == [UnrefVersion EXCEPT !.coverage = "none"]
MissingMeasurementFinding == [UnusedFn EXCEPT !.coverage = "none", !.reason = "missing"]
AllInputs == {UnusedFn, InvokedFn, ShortLookbackFn, NoInvocationsFn, NoLookbackFn,
              ProtectedFn, NegativeInvocationsFn, NegativeLookbackFn, UnrefVersion, JustBelowUnpricedVersion,
              RefVersion, NoRefsVersion, NegativeReferencesVersion, MissingInvocationTargetsVersion,
              NegativeInvocationTargetsVersion, InvokedTargetVersion,
              NoRateVersion, NoRateMissingTargetsVersion, MissingSizeVersion, NegativeSizeVersion, ZeroSizeVersion, ProtectedVersion, NoInput,
              WrongDeployedIdentity, WrongFindingIdentity, WrongFindingSource,
              WrongFindingReference, WrongFindingPeriod, WrongFindingSubject,
              WrongFindingCheck, WrongFindingKind, WrongEvidenceSource, AmbiguousFinding,
              MissingCoverageFinding, MissingMeasurementFinding}

OptVal(name, value) == IF value = Missing THEN "absent" ELSE "present"

Eligible(input) == input.e.kind = KindOf(input.check) /\ ~input.e.protected
MeasurementsPresent(input) ==
    IF input.check = "hygiene"
    THEN input.e.invocations # Missing /\ input.e.lookback # Missing
    ELSE input.e.references # Missing /\ input.e.invocation_targets # Missing /\ input.e.size # Missing

QuantitiesValid(input) ==
     /\ (IF input.e.invocations = Missing THEN TRUE ELSE input.e.invocations \in {0, 1, 5})
     /\ (IF input.e.lookback = Missing THEN TRUE ELSE input.e.lookback \in {29, 30, 60})
     /\ (IF input.e.references = Missing THEN TRUE ELSE input.e.references \in {0, 1})
     /\ (IF input.e.invocation_targets = Missing THEN TRUE ELSE input.e.invocation_targets \in {0, 1})
     /\ (IF input.e.size = Missing THEN TRUE ELSE input.e.size \in {0, 262144, 20971520})
     /\ (IF input.e.rate = Missing THEN TRUE ELSE input.e.rate \in {396, 400})

Classify(input) ==
    IF ~QuantitiesValid(input)
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF input.check = "hygiene"
              THEN IF input.e.invocations \in {Missing}
                   THEN "not-assessed"
                   ELSE IF input.e.lookback \in {Missing}
                        THEN "not-assessed"
                        ELSE IF input.e.lookback < input.min_lookback
                             THEN "not-eligible"
                             ELSE IF input.e.invocations = 0
                                  THEN "flagged"
                                  ELSE "not-eligible"
              ELSE IF input.e.size \in {Missing}
                   THEN "not-assessed"
              ELSE IF input.e.invocation_targets # Missing /\ input.e.invocation_targets > 0
                   THEN "not-eligible"
                   ELSE IF input.e.references # Missing /\ input.e.references > 0
                        THEN "not-eligible"
                        ELSE IF input.e.rate = Missing
                             THEN "not-assessed"
                             ELSE IF input.e.invocation_targets = Missing
                                  THEN "not-assessed"
                                  ELSE IF input.e.references = Missing
                                       THEN "not-assessed"
                                       ELSE "not-assessed"

Savings(input) == 0
Flagged(input) == Classify(input) = "flagged"

AssessmentClass(input) ==
    IF input.deployed_subject = input.subject /\ input.deployed_digest = DigestOf(input.check)
    THEN Classify(input)
    ELSE "not-assessed"

IdentityMatches(input) ==
    /\ MeasurementsPresent(input)
    /\ input.finding_unique
    /\ input.coverage = "fresh"
    /\ input.eligible
    /\ input.known_scope
    /\ input.reason = "none"
    /\ input.deployed_subject = input.subject
    /\ input.deployed_digest = DigestOf(input.check)
    /\ input.finding_subject = input.subject
    /\ input.finding_digest = input.deployed_digest
    /\ input.finding_check = input.check
    /\ input.finding_kind = KindOf(input.check)
    /\ input.finding_source = input.evidence_source
    /\ input.finding_reference = input.evidence_reference
    /\ input.finding_period = input.period
    /\ input.evidence_source = EvidenceSourceOf(input.check)

Result(input) ==
    [classification |-> AssessmentClass(input),
     savings |-> IF AssessmentClass(input) = "priced" THEN Savings(input) ELSE 0,
     subject |-> input.subject,
     check |-> input.check,
     input |-> input]

ConsumerResult(input) ==
    IF ~IdentityMatches(input)
    THEN [classification |-> "not-assessed", savings |-> 0,
          subject |-> input.subject, check |-> input.check, input |-> input, bound |-> FALSE]
    ELSE IF AssessmentClass(input) = "not-eligible"
         THEN [classification |-> "not-eligible", savings |-> 0,
               subject |-> input.subject, check |-> input.check, input |-> input, bound |-> FALSE]
         ELSE [classification |-> AssessmentClass(input), savings |-> Savings(input),
               subject |-> input.subject, check |-> input.check, input |-> input, bound |-> TRUE]

NoResult ==
    [classification |-> "not-eligible", savings |-> 0,
     subject |-> NoInput.subject, check |-> NoInput.check, input |-> NoInput]

Calls ==
    CASE Scenario = "happy" -> <<UnusedFn, RejectedFnAfterFlag, UnrefVersion>>
              [] Scenario = "failure" -> <<NoRateVersion, UnrefVersion, NoRefsVersion, NegativeReferencesVersion, MissingInvocationTargetsVersion, NegativeInvocationTargetsVersion, InvokedTargetVersion, NoRateVersion, MissingSizeVersion, NegativeSizeVersion,
                                    WrongDeployedIdentity, WrongFindingIdentity,
                                    WrongFindingSource, WrongFindingReference,
                                    WrongFindingPeriod, WrongFindingSubject,
                                    WrongFindingCheck, WrongFindingKind, WrongEvidenceSource,
                                    AmbiguousFinding, MissingCoverageFinding, MissingMeasurementFinding,
                                    NoRateMissingTargetsVersion, UnusedFn>>
      [] Scenario = "edge" -> <<InvokedFn, UnusedFn, JustBelowUnpricedVersion, UnrefVersion>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerResultDomain == {ConsumerResult(i) : i \in AllInputs} \cup {ConsumerResult(NoInput)}

VARIABLES phase, call, public_result, consumer_result, history, consumer_history, publication
vars == <<phase, call, public_result, consumer_result, history, consumer_history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = ConsumerResult(NoInput)
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = ConsumerResult(Calls[call])
          /\ history' = Append(history, result)
          /\ consumer_history' = Append(consumer_history, ConsumerResult(Calls[call]))
          /\ publication' = IF ConsumerResult(Calls[call]).bound
                               /\ ConsumerResult(Calls[call]).classification = "priced"
                            THEN <<ConsumerResult(Calls[call]).savings>>
                            ELSE <<>>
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
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ consumer_history \in Seq(ConsumerResultDomain)
    /\ Len(consumer_history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..1000} \cup {<<>>}

EvidenceTypes ==
    \A input \in AllInputs :
         /\ input.check \in Checks
         /\ DOMAIN input = InputFields
         /\ DOMAIN input.e = EvidenceFields
         /\ input.e.kind \in Kinds
         /\ input.e.invocations \in InvocationDomain
         /\ input.e.lookback \in LookbackDomain
         /\ input.e.references \in RefDomain
         /\ input.e.invocation_targets \in InvocationTargetDomain
         /\ input.e.size \in SizeDomain
         /\ input.e.rate \in {Missing, -1, 396, 400, 6291456}
         /\ input.e.protected \in BOOLEAN
         /\ input.min_lookback = MinLookbackDays
         /\ input.threshold = Threshold
         /\ input.subject \in {"function-resource", "version-resource"}
         /\ input.deployed_subject \in {"function-resource", "version-resource", "other-resource"}
         /\ input.deployed_digest \in {"function-digest", "version-digest", "other-digest"}
         /\ input.finding_subject \in {"function-resource", "version-resource", "other-resource"}
         /\ input.finding_digest \in {"function-digest", "version-digest", "other-digest"}
         /\ input.evidence_source \in {"function-metrics+configuration", "version-alias+invocation-target-inventory", "unrelated-source"}
         /\ input.finding_kind \in {"function", "version", "other-kind"}
         /\ input.finding_check \in {"hygiene", "version"}
         /\ input.finding_source \in {"function-metrics+configuration", "version-alias+invocation-target-inventory", "unrelated-source"}
         /\ input.period \in {17, 18}
         /\ input.finding_period \in {17, 18}
         /\ input.coverage \in {"fresh", "stale", "partial", "none"}
         /\ input.eligible \in BOOLEAN
         /\ input.known_scope \in BOOLEAN
         /\ input.reason \in {"none", "missing", "stale"}
         /\ input.evidence_reference \in {"evidence-reference", "other-reference"}
         /\ input.finding_reference \in {"evidence-reference", "other-reference"}
         /\ input.finding_unique \in BOOLEAN

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (input.e.kind # KindOf(input.check) => Classify(input) = "not-eligible")
    /\ Classify(UnusedFn) = "flagged"
    /\ Classify(InvokedFn) = "not-eligible"
    /\ Classify(UnrefVersion) = "not-assessed"
    /\ Classify(JustBelowUnpricedVersion) = "not-assessed"
    /\ Classify(RefVersion) = "not-eligible"
    /\ Classify(ZeroSizeVersion) = "not-assessed"

HygieneNeverPrices ==
    \A input \in AllInputs :
        (input.check = "hygiene" =>
            Classify(input) \in {"flagged", "not-assessed", "not-eligible"})

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        (Classify(input) \in {"not-assessed", "not-eligible"} => Savings(input) = 0)
    /\ Classify(NoInvocationsFn) = "not-assessed"
    /\ Classify(NoLookbackFn) = "not-assessed"
    /\ Classify(NoRefsVersion) = "not-assessed"
    /\ Classify(NegativeInvocationsFn) = "not-assessed"
    /\ Classify(NegativeLookbackFn) = "not-assessed"
    /\ Classify(NegativeReferencesVersion) = "not-assessed"
    /\ Classify(NegativeInvocationTargetsVersion) = "not-assessed"
    /\ Classify(NegativeSizeVersion) = "not-assessed"
    /\ Classify(NoRateVersion) = "not-assessed"
    /\ Classify(InvokedFn) = "not-eligible"
    /\ Classify(RefVersion) = "not-eligible"
    /\ Classify(ProtectedFn) = "not-eligible"
    /\ Classify(ProtectedVersion) = "not-eligible"
    /\ Classify(ShortLookbackFn) = "not-eligible"

NoClaimWithoutAssessment ==
    \A input \in AllInputs :
        (Classify(input) \in {"not-assessed", "not-eligible", "below-threshold"} => Savings(input) = 0)
    /\ \A assessed_item \in AllInputs :
        (AssessmentClass(assessed_item) # "priced" => Result(assessed_item).savings = 0)

VersionPricingUnavailable ==
    /\ Savings(UnrefVersion) = 0
     /\ Classify(NoRateVersion) = "not-assessed"
     /\ Savings(NoRateVersion) = 0
     /\ Classify(NoRateMissingTargetsVersion) = "not-assessed"
     /\ Savings(NoRateMissingTargetsVersion) = 0
    /\ Classify(JustBelowUnpricedVersion) = "not-assessed"
    /\ Savings(JustBelowUnpricedVersion) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Len(history) = 1 /\ Classify(Calls[1]) # "priced" => publication = <<>>)

ConsumerBoundaryMatchesPublic ==
    /\ (phase = "ready" => Len(consumer_history) = call - 1)
    /\ (phase = "done" => Len(consumer_history) = call)
    /\ \A i \in 1..Len(consumer_history) : consumer_history[i] = ConsumerResult(Calls[i])
    /\ (Len(consumer_history) = 0 => consumer_result = ConsumerResult(NoInput))
    /\ (Len(consumer_history) > 0 => consumer_result = consumer_history[Len(consumer_history)])
    /\ (consumer_result.bound => IdentityMatches(consumer_result.input))
    /\ (~consumer_result.bound => publication = <<>>)
    /\ (Len(consumer_history) > 0 =>
        consumer_result = ConsumerResult(public_result.input))

ConsumerRejectsIdentityMismatch ==
    \A input \in AllInputs :
        ~IdentityMatches(input) =>
            /\ ~ConsumerResult(input).bound
            /\ ConsumerResult(input).classification = "not-assessed"
            /\ ConsumerResult(input).savings = 0

ConsumerRejectsIneligible ==
    \A input \in AllInputs :
        AssessmentClass(input) = "not-eligible" =>
            /\ ~ConsumerResult(input).bound
            /\ ConsumerResult(input).classification = "not-eligible"
            /\ ConsumerResult(input).savings = 0

NoUnverifiedPublication ==
    /\ (consumer_result.bound /\ consumer_result.classification = "priced" =>
        publication = <<consumer_result.savings>>)
    /\ (~consumer_result.bound \/ consumer_result.classification # "priced" => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

NoDoubleCounting ==
    \A i \in 1..Len(history) :
        history[i] = Result(Calls[i])
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ Len(publication) <= 1

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(UnusedFn)
    /\ history[1].classification = "flagged"
    /\ history[1].savings = 0
    /\ consumer_history[1].bound
    /\ consumer_history[1].classification = "flagged"
    /\ consumer_history[1].savings = 0
    /\ history[2] = Result(RejectedFnAfterFlag)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_history[2].input = RejectedFnAfterFlag
    /\ ~consumer_history[2].bound
    /\ consumer_history[2].classification = "not-assessed"
    /\ consumer_history[2].savings = 0
    /\ history[3] = Result(UnrefVersion)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = ConsumerResult(UnrefVersion)
    /\ consumer_result.bound
    /\ consumer_result.classification = "not-assessed"
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
     /\ Len(history) = 24
    /\ history[1] = Result(NoRateVersion)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ consumer_history[1].bound
    /\ consumer_history[1].classification = "not-assessed"
    /\ history[2] = Result(UnrefVersion)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_history[2].bound
    /\ history[3] = Result(NoRefsVersion)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ consumer_history[3].bound = FALSE
    /\ history[4] = Result(NegativeReferencesVersion)
    /\ history[4].classification = "not-assessed"
    /\ history[5] = Result(MissingInvocationTargetsVersion)
    /\ history[5].classification = "not-assessed"
    /\ history[5].savings = 0
    /\ consumer_history[5].input = MissingInvocationTargetsVersion
    /\ consumer_history[5].bound = FALSE
    /\ consumer_history[5].classification = "not-assessed"
    /\ consumer_history[5].savings = 0
    /\ history[6] = Result(NegativeInvocationTargetsVersion)
    /\ history[6].classification = "not-assessed"
    /\ history[6].savings = 0
    /\ ~QuantitiesValid(history[6].input)
    /\ IdentityMatches(history[6].input)
    /\ consumer_history[6].input = NegativeInvocationTargetsVersion
    /\ consumer_history[6].bound = TRUE
    /\ consumer_history[6].classification = "not-assessed"
    /\ consumer_history[6].savings = 0
    /\ history[7] = Result(InvokedTargetVersion)
    /\ history[7].classification = "not-eligible"
    /\ history[7].savings = 0
    /\ consumer_history[7].input = InvokedTargetVersion
    /\ consumer_history[7].bound = FALSE
    /\ history[8] = Result(NoRateVersion)
    /\ history[8].classification = "not-assessed"
    /\ history[9] = Result(MissingSizeVersion)
    /\ history[9].classification = "not-assessed"
    /\ history[9].savings = 0
    /\ consumer_history[9].bound = FALSE
    /\ history[10] = Result(NegativeSizeVersion)
    /\ history[10].classification = "not-assessed"
    /\ IdentityMatches(history[10].input)
    /\ history[11] = Result(WrongDeployedIdentity)
    /\ history[12] = Result(WrongFindingIdentity)
    /\ history[13] = Result(WrongFindingSource)
    /\ history[14] = Result(WrongFindingReference)
    /\ history[15] = Result(WrongFindingPeriod)
    /\ history[16] = Result(WrongFindingSubject)
    /\ history[17] = Result(WrongFindingCheck)
    /\ history[18] = Result(WrongFindingKind)
    /\ history[19] = Result(WrongEvidenceSource)
    /\ history[20] = Result(AmbiguousFinding)
    /\ history[21] = Result(MissingCoverageFinding)
    /\ history[22] = Result(MissingMeasurementFinding)
     /\ history[23] = Result(NoRateMissingTargetsVersion)
     /\ history[23].classification = "not-assessed"
     /\ history[23].savings = 0
    /\ consumer_history[23].input = NoRateMissingTargetsVersion
    /\ consumer_history[23].classification = "not-assessed"
    /\ consumer_history[23].savings = 0
    /\ consumer_history[23].bound = FALSE
    /\ history[24] = Result(UnusedFn)
     /\ public_result = history[24]
     /\ consumer_result = ConsumerResult(UnusedFn)
    /\ consumer_history[1].bound = TRUE
    /\ consumer_history[1].classification = "not-assessed"
    /\ consumer_history[1].savings = 0
    /\ consumer_history[2].bound = TRUE
    /\ consumer_history[3].bound = FALSE
    /\ consumer_history[4].bound = TRUE
    /\ consumer_history[5].bound = FALSE
    /\ consumer_history[6].bound = TRUE
    /\ consumer_history[7].bound = FALSE
    /\ consumer_history[8].bound = TRUE
    /\ consumer_history[9].bound = FALSE
    /\ consumer_history[10].bound = TRUE
    /\ consumer_history[11].bound = FALSE
    /\ consumer_history[12].bound = FALSE
    /\ consumer_history[13].bound = FALSE
    /\ consumer_history[14].bound = FALSE
    /\ consumer_history[15].bound = FALSE
    /\ consumer_history[16].bound = FALSE
    /\ consumer_history[17].bound = FALSE
    /\ consumer_history[18].bound = FALSE
    /\ consumer_history[19].bound = FALSE
    /\ consumer_history[20].bound = FALSE
    /\ consumer_history[21].bound = FALSE
     /\ consumer_history[22].bound = FALSE
     /\ consumer_history[23].bound = FALSE
    /\ consumer_history[1].bound = TRUE
    /\ consumer_history[1].classification = "not-assessed"
    /\ consumer_history[1].savings = 0
    /\ consumer_history[2].classification = "not-assessed"
    /\ consumer_history[2].savings = 0
    /\ consumer_history[3].classification = "not-assessed"
    /\ consumer_history[3].savings = 0
    /\ consumer_history[4].classification = "not-assessed"
    /\ consumer_history[5].classification = "not-assessed"
    /\ consumer_history[5].savings = 0
    /\ consumer_history[6].classification = "not-assessed"
    /\ consumer_history[6].savings = 0
    /\ consumer_history[7].classification = "not-eligible"
    /\ consumer_history[7].savings = 0
    /\ consumer_history[8].classification = "not-assessed"
    /\ consumer_history[8].savings = 0
    /\ consumer_history[9].classification = "not-assessed"
    /\ consumer_history[9].savings = 0
    /\ consumer_history[10].classification = "not-assessed"
    /\ consumer_history[11].classification = "not-assessed"
    /\ consumer_history[12].classification = "not-assessed"
    /\ consumer_history[13].classification = "not-assessed"
    /\ consumer_history[14].classification = "not-assessed"
    /\ consumer_history[15].classification = "not-assessed"
    /\ consumer_history[16].classification = "not-assessed"
    /\ consumer_history[17].classification = "not-assessed"
    /\ consumer_history[18].classification = "not-assessed"
    /\ consumer_history[19].classification = "not-assessed"
    /\ consumer_history[20].classification = "not-assessed"
    /\ consumer_history[21].classification = "not-assessed"
     /\ consumer_history[22].classification = "not-assessed"
     /\ consumer_history[23].classification = "not-assessed"
     /\ consumer_history[23].savings = 0
     /\ consumer_history[24].classification = "flagged"
     /\ consumer_history[24].subject = UnusedFn.subject
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(InvokedFn)
    /\ history[1].classification = "not-eligible"
    /\ consumer_history[1] = ConsumerResult(InvokedFn)
    /\ consumer_history[1].classification = "not-eligible"
    /\ ~consumer_history[1].bound
    /\ history[2] = Result(UnusedFn)
    /\ history[2].classification = "flagged"
    /\ history[3] = Result(JustBelowUnpricedVersion)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(UnrefVersion)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ public_result = history[4]
    /\ consumer_result = ConsumerResult(UnrefVersion)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
