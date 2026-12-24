---- MODULE AssessmentWlambda02 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwlambda02"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

\* Completeness of closures and invocation targets is fixed complete in this
\* model; their gates are pinned by the Rust unit tests and the Verus witnesses
\* in specs/verus/proofAiwlambda02.rs, not by the Flux specs.
Checks == {"hygiene", "version"}
Kinds == {"function", "version", "latest"}
Classifications == {"flagged", "not-assessed", "not-eligible"}
Missing == -1
EvidenceFields == {"kind", "invocations", "lookback", "references", "size", "protected"}
InvocationDomain == {Missing, 0, 1, 5}
LookbackDomain == {Missing, 89, 90, 120}
SizeDomain == {Missing, 0, 262144, 20971520}
RefDomain == {Missing, 0, 1}

\* Hygiene requires a complete 90-day lookback.
MinLookbackDays == 90

KindOf(check) == IF check = "hygiene" THEN "function" ELSE "version"
SubjectOf(check) == IF check = "hygiene" THEN "function-resource" ELSE "version-resource"
DigestOf(check) == IF check = "hygiene" THEN "function-digest" ELSE "version-digest"
EvidenceSourceOf(check) == IF check = "hygiene" THEN "function-metrics+configuration" ELSE "version-alias-inventory"

Evidence(kind, invocations, lookback, references, size, protected) ==
    [kind |-> kind, invocations |-> invocations, lookback |-> lookback,
     references |-> references, size |-> size, protected |-> protected]

Input(check, e) ==
    [check |-> check, e |-> e, min_lookback |-> MinLookbackDays,
     subject |-> SubjectOf(check), deployed_subject |-> SubjectOf(check),
     deployed_digest |-> DigestOf(check), finding_subject |-> SubjectOf(check),
     finding_digest |-> DigestOf(check), finding_check |-> check,
     finding_kind |-> KindOf(check), finding_unique |-> TRUE,
     evidence_source |-> EvidenceSourceOf(check), finding_source |-> EvidenceSourceOf(check),
     evidence_reference |-> "evidence-reference", finding_reference |-> "evidence-reference",
     period |-> 17, finding_period |-> 17]

UnusedFn == Input("hygiene", Evidence("function", 0, 90, 0, Missing, FALSE))
InvokedFn == Input("hygiene", Evidence("function", 1, 90, 0, Missing, FALSE))
ShortLookbackFn == Input("hygiene", Evidence("function", 0, 89, 0, Missing, FALSE))
NoInvocationsFn == Input("hygiene", Evidence("function", Missing, 90, 0, Missing, FALSE))
NoLookbackFn == Input("hygiene", Evidence("function", 0, Missing, 0, Missing, FALSE))
NoRefsFn == Input("hygiene", Evidence("function", 0, 90, Missing, Missing, FALSE))
ProtectedFn == Input("hygiene", Evidence("function", 0, 90, 0, Missing, TRUE))
UnrefVersion == Input("version", Evidence("version", Missing, Missing, 0, 262144, FALSE))
LatestVersion == Input("version", Evidence("latest", Missing, Missing, 0, 262144, FALSE))
RefVersion == Input("version", Evidence("version", Missing, Missing, 1, 262144, FALSE))
NoRefsVersion == Input("version", Evidence("version", Missing, Missing, Missing, 262144, FALSE))
ZeroSizeVersion == Input("version", Evidence("version", Missing, Missing, 0, 0, FALSE))
ProtectedVersion == Input("version", Evidence("version", Missing, Missing, 0, 262144, TRUE))
NoInput == Input("hygiene", Evidence("function", Missing, Missing, Missing, Missing, FALSE))
WrongDeployedIdentity == [UnrefVersion EXCEPT !.deployed_digest = "other-digest"]
WrongFindingIdentity == [UnrefVersion EXCEPT !.finding_digest = "other-digest"]
WrongFindingSource == [UnrefVersion EXCEPT !.finding_source = "unrelated-source"]
WrongFindingReference == [UnrefVersion EXCEPT !.finding_reference = "other-reference"]
WrongFindingPeriod == [UnrefVersion EXCEPT !.finding_period = 18]
AmbiguousFinding == [UnrefVersion EXCEPT !.finding_unique = FALSE]
AllInputs == {UnusedFn, InvokedFn, ShortLookbackFn, NoInvocationsFn, NoLookbackFn,
              NoRefsFn, ProtectedFn, UnrefVersion, RefVersion, NoRefsVersion,
              ZeroSizeVersion, ProtectedVersion, LatestVersion, NoInput,
              WrongDeployedIdentity, WrongFindingIdentity, WrongFindingSource,
              WrongFindingReference, WrongFindingPeriod, AmbiguousFinding}

OptVal(name, value) == IF value = Missing THEN "absent" ELSE "present"

Eligible(input) == input.e.kind = KindOf(input.check) /\ ~input.e.protected

QuantitiesValid(input) ==
     /\ (input.e.invocations = Missing \/ input.e.invocations >= 0)
     /\ (input.e.lookback = Missing \/ input.e.lookback >= 0)
     /\ (input.e.references = Missing \/ input.e.references >= 0)
     /\ (input.e.size = Missing \/ input.e.size >= 0)


Classify(input) ==
    IF ~QuantitiesValid(input)
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF input.check = "hygiene"
              THEN IF input.e.invocations = Missing
                   THEN "not-assessed"
                   ELSE IF input.e.lookback = Missing
                        THEN "not-assessed"
                        ELSE IF input.e.invocations # 0
                             THEN "not-eligible"
                             ELSE IF input.e.references = Missing
                                  THEN "not-assessed"
                                  ELSE IF input.e.references > 0
                                       THEN "not-eligible"
                                       ELSE IF input.e.lookback < input.min_lookback
                                            THEN "not-assessed"
                                            ELSE "flagged"
              ELSE IF input.e.references = Missing
                   THEN "not-assessed"
                   ELSE IF input.e.references > 0
                        THEN "not-eligible"
                        ELSE "flagged"

Savings(input) == 0
Flagged(input) == Classify(input) = "flagged"

AssessmentClass(input) ==
    IF input.deployed_subject = input.subject /\ input.deployed_digest = DigestOf(input.check)
    THEN Classify(input)
    ELSE "not-assessed"

IdentityMatches(input) ==
    /\ input.deployed_subject = input.subject
    /\ input.deployed_digest = DigestOf(input.check)
    /\ input.finding_subject = input.subject
    /\ input.finding_digest = input.deployed_digest
    /\ input.finding_check = input.check
    /\ input.finding_kind = KindOf(input.check)
    /\ input.finding_unique
    /\ input.evidence_source = EvidenceSourceOf(input.check)
    /\ input.finding_source = input.evidence_source
    /\ input.finding_reference = input.evidence_reference
    /\ input.finding_period = input.period

Result(input) ==
    [classification |-> AssessmentClass(input),
     savings |-> Savings(input),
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
    CASE Scenario = "happy" -> <<UnusedFn, UnrefVersion>>
      [] Scenario = "failure" -> <<UnrefVersion, NoRefsVersion, RefVersion,
                                    WrongDeployedIdentity, WrongFindingIdentity,
                                    WrongFindingSource, WrongFindingReference,
                                    WrongFindingPeriod, AmbiguousFinding, UnrefVersion>>
      [] Scenario = "edge" -> <<InvokedFn, UnusedFn, ShortLookbackFn, UnrefVersion>>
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
         /\ DOMAIN input.e = EvidenceFields
         /\ input.e.kind \in Kinds
         /\ input.e.invocations \in InvocationDomain
         /\ input.e.lookback \in LookbackDomain
         /\ input.e.references \in RefDomain
         /\ input.e.size \in SizeDomain
         /\ input.e.protected \in BOOLEAN
         /\ input.min_lookback = MinLookbackDays
         /\ input.subject \in {"function-resource", "version-resource"}
         /\ input.deployed_subject \in {"function-resource", "version-resource", "other-resource"}
         /\ input.deployed_digest \in {"function-digest", "version-digest", "other-digest"}
         /\ input.finding_subject \in {"function-resource", "version-resource"}
         /\ input.finding_digest \in {"function-digest", "version-digest", "other-digest"}
         /\ input.evidence_source \in {"function-metrics+configuration", "version-alias-inventory"}
         /\ input.finding_source \in {"function-metrics+configuration", "version-alias-inventory", "unrelated-source"}
         /\ input.period \in {17, 18}
         /\ input.finding_period \in {17, 18}
         /\ input.evidence_reference \in {"evidence-reference", "other-reference"}
         /\ input.finding_reference \in {"evidence-reference", "other-reference"}
         /\ input.finding_check \in Checks
         /\ input.finding_kind \in Kinds
         /\ input.finding_unique \in BOOLEAN

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (input.e.kind # KindOf(input.check) => Classify(input) = "not-eligible")
    /\ Classify(UnusedFn) = "flagged"
    /\ Classify(InvokedFn) = "not-eligible"
    /\ Classify(UnrefVersion) = "flagged"
    /\ Classify(ShortLookbackFn) = "not-assessed"
    /\ Classify(RefVersion) = "not-eligible"
    /\ Classify(ZeroSizeVersion) = "flagged"

HygieneNeverPrices ==
    \A input \in AllInputs :
        (input.check = "hygiene" =>
            Classify(input) \in {"flagged", "not-assessed", "not-eligible"})

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        (Classify(input) \in {"not-assessed", "not-eligible"} => Savings(input) = 0)
    /\ Classify(NoInvocationsFn) = "not-assessed"
    /\ Classify(NoLookbackFn) = "not-assessed"
    /\ Classify(NoRefsFn) = "not-assessed"
    /\ Classify(NoRefsVersion) = "not-assessed"
    /\ Classify(InvokedFn) = "not-eligible"
    /\ Classify(RefVersion) = "not-eligible"
    /\ Classify(ProtectedFn) = "not-eligible"
    /\ Classify(ProtectedVersion) = "not-eligible"
    /\ Classify(LatestVersion) = "not-eligible"
    /\ Classify(ShortLookbackFn) = "not-assessed"

NoClaimWithoutAssessment ==
    \A input \in AllInputs : Savings(input) = 0

VersionFlagHasNoClaim ==
    \A input \in AllInputs :
        input.check = "version" /\ Classify(input) = "flagged" => Savings(input) = 0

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
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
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
    /\ Len(history) = 2
    /\ history[1] = Result(UnusedFn)
    /\ history[1].classification = "flagged"
    /\ history[1].savings = 0
    /\ history[2] = Result(UnrefVersion)
    /\ history[2].classification = "flagged"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = ConsumerResult(UnrefVersion)
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 10
    /\ history[1] = Result(UnrefVersion)
    /\ history[1].classification = "flagged"
    /\ history[1].savings = 0
    /\ history[2] = Result(NoRefsVersion)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(RefVersion)
    /\ history[3].classification = "not-eligible"
    /\ history[3].savings = 0
    /\ history[4] = Result(WrongDeployedIdentity)
    /\ history[5] = Result(WrongFindingIdentity)
    /\ history[6] = Result(WrongFindingSource)
    /\ history[7] = Result(WrongFindingReference)
    /\ history[8] = Result(WrongFindingPeriod)
    /\ history[9] = Result(AmbiguousFinding)
    /\ history[10] = Result(UnrefVersion)
    /\ public_result = history[10]
    /\ consumer_result = ConsumerResult(UnrefVersion)
    /\ consumer_history[4].bound = FALSE
    /\ consumer_history[5].bound = FALSE
    /\ consumer_history[6].bound = FALSE
    /\ consumer_history[7].bound = FALSE
    /\ consumer_history[8].bound = FALSE
    /\ consumer_history[9].bound = FALSE
    /\ consumer_history[10].bound = TRUE
    /\ consumer_history[4].classification = "not-assessed"
    /\ consumer_history[5].classification = "not-assessed"
    /\ consumer_history[6].classification = "not-assessed"
    /\ consumer_history[7].classification = "not-assessed"
    /\ consumer_history[8].classification = "not-assessed"
    /\ consumer_history[9].classification = "not-assessed"
    /\ consumer_history[10].classification = "flagged"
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
    /\ history[3] = Result(ShortLookbackFn)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(UnrefVersion)
    /\ history[4].classification = "flagged"
    /\ history[4].savings = 0
    /\ public_result = history[4]
    /\ consumer_result = ConsumerResult(UnrefVersion)
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
