------------------------- MODULE AssessmentAii14 -------------------------
EXTENDS Naturals, Sequences

CONSTANTS Scenario, EvidenceVariant, Response1, Response2, Response3, Response4

VARIABLES cursor, operations, history, currentResult, publicResults,
          responseRejection, inputRejection, reportCounts
vars == <<cursor, operations, history, currentResult, publicResults,
          responseRejection, inputRejection, reportCounts>>

Scenarios == {"happy", "mismatch", "failure", "sensitive-unknown", "recovery", "boundary",
              "depth-boundary", "normal", "report-mismatch"}
EvidenceVariants == {"canonical", "equalize-first-mismatch", "leak-sensitive"}
MAX_COMPARISON_DEPTH == 8
Results == {"none", "Match", "Mismatch", "Unknown"}
NoPayload == "none"
SensitivePayload == "sensitive-payload"

PublicResult(status, payload) == [status |-> status, payload |-> payload]
PublicResultRecords ==
    {PublicResult(status, payload) :
        status \in {"Match", "Mismatch", "Unknown"},
        payload \in {NoPayload, SensitivePayload}}

Value(kind, representation, value, payload, nested) ==
    [kind |-> kind, representation |-> representation, value |-> value,
     payload |-> payload, nested |-> nested]
NoValue == Value("none", "none", "none", NoPayload, "none")
BoolTrue == Value("bool", "bool", TRUE, NoPayload, "none")
BoolFalse == Value("bool", "bool", FALSE, NoPayload, "none")
IntOne == Value("number", "int", 1, NoPayload, "none")
IntTwo == Value("number", "int", 2, NoPayload, "none")
FloatOne == Value("number", "float", 1, NoPayload, "none")
FloatTwo == Value("number", "float", 2, NoPayload, "none")
TextA == Value("text", "text", "a", NoPayload, "none")
TextB == Value("text", "text", "b", NoPayload, "none")
SensitiveValue == Value("sensitive", "redacted", "none", SensitivePayload, "none")
DeclaredValues == {BoolTrue, BoolFalse, IntOne, IntTwo, FloatOne, FloatTwo, TextA, TextB}
Values == DeclaredValues \cup {SensitiveValue}

RECURSIVE NestedObject(_), NestedOutcome(_, _, _), ValueContainsSensitive(_)
NestedObject(depth) ==
    IF depth = 0 THEN TextA
    ELSE Value("object", "object", "none", NoPayload, NestedObject(depth - 1))
NestedOutcome(expected, observed, depth) ==
    IF depth > MAX_COMPARISON_DEPTH THEN "Unknown"
    ELSE IF expected.kind = "object" /\ observed.kind = "object"
         THEN NestedOutcome(expected.nested, observed.nested, depth + 1)
         ELSE IF expected.kind = "text" /\ observed.kind = "text"
              THEN IF expected.value = observed.value THEN "Match" ELSE "Mismatch"
              ELSE "Unknown"

MissingFact == [present |-> FALSE, value |-> NoValue]
Fact(value) == [present |-> TRUE, value |-> value]
ScalarCase(expected, observed) ==
    [kind |-> "scalar", expected |-> expected, observed |-> observed, depth |-> 0]
SensitiveCase(observed) ==
    [kind |-> "sensitive", expected |-> NoValue, observed |-> observed, depth |-> 0]
ArrayCase(expected, observed) ==
    [kind |-> "array", expected |-> expected, observed |-> observed, depth |-> 0]
NestedCase(depth) ==
    [kind |-> "nested-object", expected |-> NestedObject(depth),
     observed |-> NestedObject(depth), depth |-> depth]
EmptyCase == [kind |-> "none", expected |-> NoValue,
              observed |-> MissingFact, depth |-> 0]

HappyCases == <<ScalarCase(BoolTrue, Fact(BoolTrue)),
                ScalarCase(IntOne, Fact(FloatOne))>>
MismatchCases == <<ScalarCase(BoolTrue, Fact(BoolFalse)),
                    ScalarCase(IntOne, Fact(FloatTwo))>>
NormalCases == <<ScalarCase(BoolTrue, Fact(BoolTrue)),
                  ScalarCase(BoolTrue, Fact(BoolFalse)),
                  ScalarCase(BoolTrue, MissingFact),
                  ScalarCase(BoolTrue, Fact(IntOne))>>
InvalidInputCase == ScalarCase(SensitiveValue, Fact(IntOne))
RecoveryInput == ScalarCase(BoolTrue, Fact(BoolTrue))
FailureCases == <<ScalarCase(BoolTrue, Fact(BoolTrue)), InvalidInputCase,
                  ScalarCase(BoolTrue, Fact(BoolTrue))>>
SensitiveCases == <<SensitiveCase(Fact(SensitiveValue)),
                    ScalarCase(BoolTrue, Fact(SensitiveValue)),
                    ArrayCase(<<IntOne>>, <<SensitiveValue>>) >>
RecoveryCases == <<ScalarCase(BoolTrue, Fact(BoolTrue)),
                    ScalarCase(BoolTrue, Fact(BoolFalse)),
                    InvalidInputCase, RecoveryInput>>
BoundaryCases == <<ArrayCase(<<IntOne, BoolTrue, TextA>>, <<IntOne, BoolTrue>>),
                    ArrayCase(<<IntOne, BoolTrue, TextA>>, <<IntOne, BoolFalse>>),
                    ArrayCase(<<IntOne, BoolTrue, TextA>>, <<IntOne, TextA>>),
                    ArrayCase(<<IntOne, BoolTrue>>, <<IntOne, BoolTrue, TextA>>)>>
DepthBoundaryCases == <<NestedCase(MAX_COMPARISON_DEPTH),
                        NestedCase(MAX_COMPARISON_DEPTH + 1)>>
ReportMismatchCases == <<ScalarCase(BoolTrue, Fact(BoolTrue)),
                           ScalarCase(BoolTrue, Fact(BoolFalse)),
                           ScalarCase(BoolTrue, MissingFact),
                           ScalarCase(IntOne, Fact(FloatTwo))>>

ScenarioOperations ==
    CASE Scenario = "happy" -> HappyCases
      [] Scenario = "normal" -> NormalCases
      [] Scenario = "mismatch" -> MismatchCases
      [] Scenario = "failure" -> FailureCases
      [] Scenario = "sensitive-unknown" -> SensitiveCases
      [] Scenario = "recovery" -> RecoveryCases
      [] Scenario = "boundary" -> BoundaryCases
      [] Scenario = "depth-boundary" -> DepthBoundaryCases
      [] Scenario = "report-mismatch" -> ReportMismatchCases

Operations ==
    IF EvidenceVariant = "equalize-first-mismatch"
    THEN <<ScalarCase(BoolTrue, Fact(BoolTrue)), MismatchCases[2]>>
    ELSE ScenarioOperations

CaseRecords ==
    {HappyCases[i] : i \in 1..Len(HappyCases)}
    \cup {MismatchCases[i] : i \in 1..Len(MismatchCases)}
    \cup {NormalCases[i] : i \in 1..Len(NormalCases)}
    \cup {FailureCases[i] : i \in 1..Len(FailureCases)}
    \cup {SensitiveCases[i] : i \in 1..Len(SensitiveCases)}
    \cup {RecoveryCases[i] : i \in 1..Len(RecoveryCases)}
    \cup {BoundaryCases[i] : i \in 1..Len(BoundaryCases)}
    \cup {DepthBoundaryCases[i] : i \in 1..Len(DepthBoundaryCases)}
    \cup {ReportMismatchCases[i] : i \in 1..Len(ReportMismatchCases)}
    \cup {InvalidInputCase, RecoveryInput, EmptyCase}

PrefixLength(expected, observed) ==
    IF Len(observed) < Len(expected) THEN Len(observed) ELSE Len(expected)

ValuesCompatible(left, right) ==
    left.kind = right.kind
    \/ (left.kind = "number" /\ right.kind = "number")
ValuesEqual(left, right) == ValuesCompatible(left, right) /\ left.value = right.value
ValuesMismatch(left, right) == ValuesCompatible(left, right) /\ left.value # right.value

ValueContainsSensitive(value) ==
    value.kind = "sensitive"
    \/ (value.kind = "object" /\ ValueContainsSensitive(value.nested))
ArrayContainsSensitive(values) ==
    \E i \in 1..Len(values) : ValueContainsSensitive(values[i])

ArrayHasMismatch(expected, observed) ==
    Len(observed) > Len(expected)
    \/ \E i \in 1..PrefixLength(expected, observed) :
           ValuesMismatch(expected[i], observed[i])
ArrayHasIncompatible(expected, observed) ==
    \E i \in 1..PrefixLength(expected, observed) :
        ~ValuesCompatible(expected[i], observed[i])

ScalarOutcome(c) ==
    IF ~c.observed.present THEN "Unknown"
    ELSE LET expected == c.expected
             actual == c.observed.value
         IN IF actual \notin DeclaredValues THEN "Unknown"
            ELSE IF ~ValuesCompatible(expected, actual) THEN "Unknown"
            ELSE IF ValuesEqual(expected, actual) THEN "Match" ELSE "Mismatch"
ArrayOutcome(c) ==
    IF ArrayContainsSensitive(c.expected) \/ ArrayContainsSensitive(c.observed)
    THEN "Unknown"
    ELSE IF ArrayHasMismatch(c.expected, c.observed) THEN "Mismatch"
    ELSE IF Len(c.observed) < Len(c.expected)
            \/ ArrayHasIncompatible(c.expected, c.observed)
         THEN "Unknown"
         ELSE "Match"
CaseOutcome(c) ==
    CASE c.kind = "scalar" -> ScalarOutcome(c)
      [] c.kind = "sensitive" -> "Unknown"
      [] c.kind = "array" -> ArrayOutcome(c)
      [] c.kind = "nested-object" -> NestedOutcome(c.expected, c.observed, 0)
      [] OTHER -> "Unknown"

CaseHasSensitiveEvidence(c) ==
    CASE c.kind = "scalar" ->
           ValueContainsSensitive(c.expected)
           \/ (c.observed.present /\ ValueContainsSensitive(c.observed.value))
      [] c.kind = "sensitive" -> c.observed.present /\ ValueContainsSensitive(c.observed.value)
      [] c.kind = "array" ->
           ArrayContainsSensitive(c.expected) \/ ArrayContainsSensitive(c.observed)
      [] c.kind = "nested-object" ->
           ValueContainsSensitive(c.expected) \/ ValueContainsSensitive(c.observed)
      [] OTHER -> FALSE

PublishedPayload(c) ==
    IF EvidenceVariant = "leak-sensitive" /\ CaseHasSensitiveEvidence(c)
    THEN SensitivePayload
    ELSE NoPayload

ResponseSequence == <<Response1, Response2, Response3, Response4>>
ConfiguredResponse(i) == ResponseSequence[i]
NoRejection == [status |-> "none", operation |-> 0, response |-> "none", expected |-> "none"]
RejectedResponse(i) ==
    [status |-> "Rejected", operation |-> i, response |-> ConfiguredResponse(i),
     expected |-> CaseOutcome(operations[i])]
RejectedResponseRecords ==
    {RejectedResponse(i) : i \in 1..Len(operations)}

InputRejectionRecord(status, operation, input, replacement, result, error) ==
    [status |-> status, operation |-> operation, input |-> input,
     replacement |-> replacement, result |-> result, error |-> error]
NoInputRejection ==
    InputRejectionRecord("none", 0, "none", EmptyCase, "none", "none")
RejectedInput ==
    InputRejectionRecord("Rejected", IF Scenario = "recovery" THEN 3 ELSE 2,
                         "invalid-input", EmptyCase, "Err", "Preview(MalformedSource)")
RecoveredInput ==
    InputRejectionRecord("Recovered", IF Scenario = "recovery" THEN 3 ELSE 2,
                         "repaired-input", RecoveryInput, "Ok(Match)", "none")
InputRejectionRecords == {RejectedInput, RecoveredInput}

ArrayExactlyEqual(expected, observed) ==
    /\ ~ArrayContainsSensitive(expected)
    /\ ~ArrayContainsSensitive(observed)
    /\ Len(expected) = Len(observed)
    /\ \A i \in 1..Len(expected) : ValuesEqual(expected[i], observed[i])
CaseHasKnownEqualEvidence(c) ==
    CASE c.kind = "scalar" ->
           c.observed.present
           /\ c.observed.value \in DeclaredValues
           /\ ValuesEqual(c.expected, c.observed.value)
      [] c.kind = "array" -> ArrayExactlyEqual(c.expected, c.observed)
      [] c.kind = "nested-object" -> NestedOutcome(c.expected, c.observed, 0) = "Match"
      [] OTHER -> FALSE
CaseHasKnownMismatchEvidence(c) ==
    CASE c.kind = "scalar" ->
           c.observed.present
           /\ c.observed.value \in DeclaredValues
           /\ ValuesMismatch(c.expected, c.observed.value)
      [] c.kind = "array" ->
           /\ ~ArrayContainsSensitive(c.expected)
           /\ ~ArrayContainsSensitive(c.observed)
           /\ ArrayHasMismatch(c.expected, c.observed)
      [] c.kind = "nested-object" -> NestedOutcome(c.expected, c.observed, 0) = "Mismatch"
      [] OTHER -> FALSE
CaseRequiresUnknown(c) ==
    CASE c.kind = "scalar" ->
           IF ~c.observed.present THEN TRUE
           ELSE IF c.observed.value \notin DeclaredValues THEN TRUE
           ELSE ~ValuesCompatible(c.expected, c.observed.value)
      [] c.kind = "sensitive" -> TRUE
      [] c.kind = "array" ->
           \/ ArrayContainsSensitive(c.expected)
           \/ ArrayContainsSensitive(c.observed)
           \/ (~ArrayHasMismatch(c.expected, c.observed)
               /\ (Len(c.observed) < Len(c.expected)
                   \/ ArrayHasIncompatible(c.expected, c.observed)))
      [] c.kind = "nested-object" -> NestedOutcome(c.expected, c.observed, 0) = "Unknown"
      [] OTHER -> TRUE

FactWellTyped(f) ==
    IF f = MissingFact THEN TRUE
    ELSE /\ f.present = TRUE /\ f.value \in Values
ValueSequenceWellTyped(values) ==
    /\ Len(values) <= 4
    /\ \A i \in 1..Len(values) : values[i] \in Values
CaseWellTyped(c) ==
    CASE c.kind = "scalar" -> c.expected \in Values /\ FactWellTyped(c.observed)
      [] c.kind = "sensitive" ->
           /\ c.expected = NoValue
           /\ FactWellTyped(c.observed)
           /\ c.observed.present
           /\ c.observed.value = SensitiveValue
      [] c.kind = "array" ->
           ValueSequenceWellTyped(c.expected) /\ ValueSequenceWellTyped(c.observed)
      [] c.kind = "nested-object" ->
           /\ c.depth \in MAX_COMPARISON_DEPTH..(MAX_COMPARISON_DEPTH + 1)
           /\ c.expected = NestedObject(c.depth)
           /\ c.observed = NestedObject(c.depth)
      [] c.kind = "none" -> c = EmptyCase
      [] OTHER -> FALSE
InputValid(c) ==
    CASE c.kind = "scalar" ->
           CaseWellTyped(c) /\ c.expected \in DeclaredValues
      [] c.kind = "sensitive" -> CaseWellTyped(c)
      [] c.kind = "array" -> CaseWellTyped(c)
      [] c.kind = "nested-object" -> CaseWellTyped(c)
      [] OTHER -> FALSE

InitialReportCounts == [matches |-> 0, mismatches |-> 0, unknowns |-> 0]
ReportCountsAfter(counts, result) ==
    [counts EXCEPT
       !.matches = @ + IF result = "Match" THEN 1 ELSE 0,
       !.mismatches = @ + IF result = "Mismatch" THEN 1 ELSE 0,
       !.unknowns = @ + IF result = "Unknown" THEN 1 ELSE 0]
ReportCountsFrom(results) ==
    [matches |-> Len(SelectSeq(results, LAMBDA result: result = "Match")),
     mismatches |-> Len(SelectSeq(results, LAMBDA result: result = "Mismatch")),
     unknowns |-> Len(SelectSeq(results, LAMBDA result: result = "Unknown"))]

Init ==
    /\ Scenario \in Scenarios
    /\ EvidenceVariant \in EvidenceVariants
    /\ (EvidenceVariant = "canonical"
        \/ (EvidenceVariant = "equalize-first-mismatch" /\ Scenario = "mismatch")
        \/ (EvidenceVariant = "leak-sensitive" /\ Scenario = "sensitive-unknown"))
    /\ cursor = 1
    /\ operations = Operations
    /\ history = <<>>
    /\ currentResult = "none"
    /\ publicResults = <<>>
    /\ responseRejection = NoRejection
    /\ inputRejection = NoInputRejection
    /\ reportCounts = InitialReportCounts

Advance ==
    /\ responseRejection = NoRejection
    /\ inputRejection.status # "Rejected"
    /\ cursor \in 1..Len(operations)
    /\ InputValid(operations[cursor])
    /\ ConfiguredResponse(cursor) = CaseOutcome(operations[cursor])
    /\ history' = Append(history, ConfiguredResponse(cursor))
    /\ currentResult' = ConfiguredResponse(cursor)
    /\ publicResults' = Append(publicResults,
           PublicResult(ConfiguredResponse(cursor), PublishedPayload(operations[cursor])))
    /\ cursor' = cursor + 1
    /\ operations' = operations
    /\ responseRejection' = responseRejection
    /\ inputRejection' = inputRejection
    /\ reportCounts' = ReportCountsAfter(reportCounts, ConfiguredResponse(cursor))

RejectResponse ==
    /\ responseRejection = NoRejection
    /\ inputRejection.status # "Rejected"
    /\ cursor \in 1..Len(operations)
    /\ InputValid(operations[cursor])
    /\ ConfiguredResponse(cursor) # CaseOutcome(operations[cursor])
    /\ responseRejection' = RejectedResponse(cursor)
    /\ currentResult' = "none"
    /\ UNCHANGED <<cursor, operations, history, publicResults, inputRejection, reportCounts>>

RejectInput ==
    /\ Scenario \in {"failure", "recovery"}
    /\ responseRejection = NoRejection
    /\ inputRejection = NoInputRejection
    /\ cursor \in 1..Len(operations)
    /\ ~InputValid(operations[cursor])
    /\ cursor = RejectedInput.operation
    /\ inputRejection' = RejectedInput
    /\ currentResult' = "none"
    /\ UNCHANGED <<cursor, operations, history, publicResults, responseRejection, reportCounts>>

RecoverInput ==
    /\ inputRejection = RejectedInput
    /\ inputRejection.operation = cursor
    /\ operations' = [operations EXCEPT ![cursor] = RecoveredInput.replacement]
    /\ inputRejection' = RecoveredInput
    /\ history' = Append(history, CaseOutcome(RecoveredInput.replacement))
    /\ currentResult' = CaseOutcome(RecoveredInput.replacement)
    /\ publicResults' = Append(publicResults,
           PublicResult(CaseOutcome(RecoveredInput.replacement), PublishedPayload(RecoveredInput.replacement)))
    /\ cursor' = cursor + 1
    /\ reportCounts' = ReportCountsAfter(reportCounts, CaseOutcome(RecoveredInput.replacement))
    /\ UNCHANGED responseRejection

Idle ==
    /\ cursor = Len(operations) + 1
       \/ responseRejection # NoRejection
       \/ inputRejection.status = "Rejected"
    /\ UNCHANGED vars
Next == Advance \/ RejectResponse \/ RejectInput \/ RecoverInput \/ Idle
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ EvidenceVariant \in EvidenceVariants
    /\ (EvidenceVariant = "canonical"
        \/ (EvidenceVariant = "equalize-first-mismatch" /\ Scenario = "mismatch")
        \/ (EvidenceVariant = "leak-sensitive" /\ Scenario = "sensitive-unknown"))
    /\ ResponseSequence \in Seq({"Match", "Mismatch", "Unknown"})
    /\ Len(ResponseSequence) = 4
    /\ operations \in Seq(CaseRecords)
    /\ Len(operations) \in 1..4
    /\ cursor \in 1..Len(operations) + 1
    /\ Len(history) = cursor - 1
    /\ Len(publicResults) = Len(history)
    /\ \A i \in 1..Len(history) : history[i] \in {"Match", "Mismatch", "Unknown"}
    /\ currentResult \in Results
    /\ publicResults \in Seq(PublicResultRecords)
    /\ responseRejection = NoRejection \/ responseRejection \in RejectedResponseRecords
    /\ inputRejection \in {NoInputRejection} \cup InputRejectionRecords
    /\ reportCounts \in [matches : 0..Len(history), mismatches : 0..Len(history), unknowns : 0..Len(history)]
    /\ \A i \in 1..Len(publicResults) : publicResults[i].status = history[i]
    /\ \A i \in 1..Len(operations) : CaseWellTyped(operations[i])

MatchRequiresTypedEquality ==
    \A i \in 1..Len(history) : history[i] = "Match" => CaseHasKnownEqualEvidence(operations[i])
KnownEqualEvidenceIsMatch ==
    \A i \in 1..Len(history) : CaseHasKnownEqualEvidence(operations[i]) => history[i] = "Match"
MismatchRequiresKnownDifference ==
    \A i \in 1..Len(history) : history[i] = "Mismatch" => CaseHasKnownMismatchEvidence(operations[i])
KnownMismatchEvidenceIsMismatch ==
    \A i \in 1..Len(history) : CaseHasKnownMismatchEvidence(operations[i]) => history[i] = "Mismatch"
UnavailableOrIncomparableNeverMatches ==
    \A i \in 1..Len(history) : CaseRequiresUnknown(operations[i]) => history[i] = "Unknown"
PartialArrayPrefixNeverMatches ==
    \A i \in 1..Len(history) :
        /\ operations[i].kind = "array"
        /\ Len(operations[i].observed) < Len(operations[i].expected)
        => history[i] # "Match"
SensitiveEvidenceIsOpaque ==
    /\ \A i \in 1..Len(operations) :
           CaseHasSensitiveEvidence(operations[i]) => CaseOutcome(operations[i]) = "Unknown"
    /\ \A i \in 1..Len(publicResults) : publicResults[i].payload = NoPayload

HistoryMatchesConfiguredResponses ==
    /\ Len(history) <= Len(operations)
    /\ \A i \in 1..Len(history) :
           IF inputRejection.status = "Recovered" /\ i = inputRejection.operation
           THEN history[i] = CaseOutcome(inputRejection.replacement)
           ELSE history[i] = ConfiguredResponse(i)
ScenarioOracle ==
    CASE Scenario = "happy" -> <<"Match", "Match">>
      [] Scenario = "normal" -> <<"Match", "Mismatch", "Unknown", "Unknown">>
      [] Scenario = "mismatch" /\ EvidenceVariant = "canonical" -> <<"Mismatch", "Mismatch">>
      [] Scenario = "mismatch" /\ EvidenceVariant = "equalize-first-mismatch" -> <<"Match", "Mismatch">>
      [] Scenario = "failure" -> <<"Match", "Match", "Match">>
      [] Scenario = "sensitive-unknown" -> <<"Unknown", "Unknown", "Unknown">>
      [] Scenario = "recovery" -> <<"Match", "Mismatch", "Match", "Match">>
      [] Scenario = "boundary" -> <<"Unknown", "Mismatch", "Unknown", "Mismatch">>
      [] Scenario = "depth-boundary" -> <<"Match", "Unknown">>
      [] Scenario = "report-mismatch" -> <<"Match", "Mismatch", "Unknown", "Mismatch">>
HistoryMatchesScenarioOracle ==
    /\ Len(history) <= Len(ScenarioOracle)
    /\ \A i \in 1..Len(history) : history[i] = ScenarioOracle[i]

ObservedMatchRequiresKnownEquality ==
    \A i \in 1..Len(publicResults) :
        publicResults[i].status = "Match" => CaseHasKnownEqualEvidence(operations[i])
ObservedMismatchRequiresKnownDifference ==
    \A i \in 1..Len(publicResults) :
        publicResults[i].status = "Mismatch" => CaseHasKnownMismatchEvidence(operations[i])
ObservedUnknownRequiresUnknownEvidence ==
    \A i \in 1..Len(publicResults) :
        publicResults[i].status = "Unknown" => CaseRequiresUnknown(operations[i])
ObservedResponseMatchesEvidence ==
    IF inputRejection.status = "Rejected" \/ responseRejection # NoRejection
    THEN /\ currentResult = "none"
         /\ Len(history) = cursor - 1
         /\ Len(publicResults) = cursor - 1
    ELSE IF Len(publicResults) = 0 THEN currentResult = "none"
    ELSE /\ currentResult = publicResults[Len(publicResults)].status
         /\ publicResults[Len(publicResults)].status = CaseOutcome(operations[Len(publicResults)])
HistoryMatchesDeterministicComparison ==
    /\ Len(history) <= Len(operations)
    /\ \A i \in 1..Len(history) : history[i] = CaseOutcome(operations[i])
PublicationsMatchComputedResults ==
    /\ Len(publicResults) = Len(history)
    /\ \A i \in 1..Len(publicResults) : publicResults[i].status = CaseOutcome(operations[i])
ReportCountsMatchPublicResults == reportCounts = ReportCountsFrom(history)
ReportMismatchWitnessInvariant ==
    (Scenario = "report-mismatch" /\ cursor = Len(operations) + 1) =>
        /\ Len(history) = 4
        /\ Len(publicResults) = 4
        /\ history = <<"Match", "Mismatch", "Unknown", "Mismatch">>
        /\ reportCounts.matches = 1
        /\ reportCounts.mismatches = 2
        /\ reportCounts.unknowns = 1

RejectedResponseIsNotPublished ==
    IF responseRejection = NoRejection THEN TRUE
    ELSE /\ responseRejection.status = "Rejected"
         /\ responseRejection.operation = cursor
         /\ responseRejection.response # responseRejection.expected
         /\ Len(history) = cursor - 1
         /\ Len(publicResults) = cursor - 1
         /\ currentResult = "none"
InputRejectionIsNotPublished ==
    IF inputRejection = NoInputRejection THEN TRUE
    ELSE IF inputRejection.status = "Rejected"
         THEN /\ inputRejection.operation = cursor
              /\ inputRejection.result = "Err"
              /\ inputRejection.error = "Preview(MalformedSource)"
              /\ Len(history) = cursor - 1
              /\ Len(publicResults) = cursor - 1
              /\ operations[cursor] = InvalidInputCase
              /\ InputValid(operations[cursor]) = FALSE
              /\ currentResult = "none"
         ELSE               /\ inputRejection.status = "Recovered"
              /\ inputRejection.result = "Ok(Match)"
              /\ inputRejection.error = "none"
              /\ inputRejection.input = "repaired-input"
              /\ operations[inputRejection.operation] = inputRejection.replacement
              /\ InputValid(inputRejection.replacement)
              /\ history[inputRejection.operation] = CaseOutcome(inputRejection.replacement)
              /\ publicResults[inputRejection.operation].status = CaseOutcome(inputRejection.replacement)
              /\ (IF Len(history) = inputRejection.operation
                  THEN /\ cursor = inputRejection.operation + 1
                       /\ Len(publicResults) = inputRejection.operation
                       /\ currentResult = CaseOutcome(inputRejection.replacement)
                  ELSE /\ Len(history) > inputRejection.operation
                       /\ Len(publicResults) > inputRejection.operation
                       /\ cursor > inputRejection.operation + 1
                       /\ currentResult = history[Len(history)])
CurrentResultMatchesLatestComparison ==
    IF inputRejection.status = "Rejected"
       \/ (inputRejection.status = "Recovered" /\ Len(history) < inputRejection.operation)
    THEN currentResult = "none"
    ELSE IF Len(history) = 0 THEN currentResult = "none"
    ELSE currentResult = history[Len(history)]

HappyWitness ==
    /\ Scenario = "happy"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Match", "Match">>
    /\ currentResult = "Match"
    /\ publicResults = <<PublicResult("Match", NoPayload), PublicResult("Match", NoPayload)>>
MismatchWitness ==
    /\ Scenario = "mismatch"
    /\ EvidenceVariant = "canonical"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Mismatch", "Mismatch">>
    /\ currentResult = "Mismatch"
    /\ publicResults = <<PublicResult("Mismatch", NoPayload), PublicResult("Mismatch", NoPayload)>>
FailureWitness ==
    /\ Scenario = "failure"
    /\ cursor = Len(operations) + 1
    /\ inputRejection = RecoveredInput
    /\ operations = <<ScalarCase(BoolTrue, Fact(BoolTrue)), RecoveryInput,
                      ScalarCase(BoolTrue, Fact(BoolTrue))>>
    /\ history = <<"Match", "Match", "Match">>
    /\ currentResult = "Match"
    /\ reportCounts = [matches |-> 3, mismatches |-> 0, unknowns |-> 0]
    /\ publicResults = <<PublicResult("Match", NoPayload), PublicResult("Match", NoPayload),
                         PublicResult("Match", NoPayload)>>
SensitiveUnknownWitness ==
    /\ Scenario = "sensitive-unknown"
    /\ EvidenceVariant = "canonical"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Unknown", "Unknown", "Unknown">>
    /\ currentResult = "Unknown"
    /\ CaseHasSensitiveEvidence(operations[1])
    /\ CaseHasSensitiveEvidence(operations[2])
    /\ CaseHasSensitiveEvidence(operations[3])
    /\ publicResults = <<PublicResult("Unknown", NoPayload), PublicResult("Unknown", NoPayload),
                         PublicResult("Unknown", NoPayload)>>
    /\ SensitivePayload \notin {publicResults[1].payload, publicResults[2].payload,
                                 publicResults[3].payload}
SensitiveLeakWitness ==
    /\ Scenario = "sensitive-unknown"
    /\ EvidenceVariant = "leak-sensitive"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Unknown", "Unknown", "Unknown">>
    /\ publicResults = <<PublicResult("Unknown", SensitivePayload),
                         PublicResult("Unknown", SensitivePayload),
                         PublicResult("Unknown", SensitivePayload)>>
    /\ SensitivePayload \in {publicResults[1].payload, publicResults[2].payload,
                              publicResults[3].payload}
RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ cursor = Len(operations) + 1
    /\ inputRejection = RecoveredInput
    /\ history = <<"Match", "Mismatch", "Match", "Match">>
    /\ currentResult = "Match"
    /\ operations[3] = RecoveryInput
    /\ operations[4] = RecoveryInput
    /\ publicResults = <<PublicResult("Match", NoPayload), PublicResult("Mismatch", NoPayload),
                         PublicResult("Match", NoPayload), PublicResult("Match", NoPayload)>>
BoundaryWitness ==
    /\ Scenario = "boundary"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Unknown", "Mismatch", "Unknown", "Mismatch">>
    /\ currentResult = "Mismatch"
    /\ publicResults = <<PublicResult("Unknown", NoPayload), PublicResult("Mismatch", NoPayload),
                         PublicResult("Unknown", NoPayload), PublicResult("Mismatch", NoPayload)>>
DepthBoundaryWitness ==
    /\ Scenario = "depth-boundary"
    /\ operations = DepthBoundaryCases
    /\ cursor = Len(operations) + 1
    /\ history = <<"Match", "Unknown">>
    /\ currentResult = "Unknown"
    /\ publicResults = <<PublicResult("Match", NoPayload), PublicResult("Unknown", NoPayload)>>
DepthBoundaryInvariant == Scenario = "depth-boundary" => operations = DepthBoundaryCases
ReportMismatchWitness ==
    /\ Scenario = "report-mismatch"
    /\ cursor = Len(operations) + 1
    /\ operations = ReportMismatchCases
    /\ history = <<"Match", "Mismatch", "Unknown", "Mismatch">>
    /\ reportCounts = [matches |-> 1, mismatches |-> 2, unknowns |-> 1]
    /\ currentResult = "Mismatch"
AdverseWitness ==
    /\ Scenario = "normal"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Match", "Mismatch", "Unknown", "Unknown">>
    /\ operations[3].observed = MissingFact
    /\ operations[4].observed.value.kind # operations[4].expected.kind
    /\ reportCounts = [matches |-> 1, mismatches |-> 1, unknowns |-> 2]
EdgeWitness ==
    /\ Scenario = "sensitive-unknown"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Unknown", "Unknown", "Unknown">>
    /\ reportCounts = [matches |-> 0, mismatches |-> 0, unknowns |-> 3]
FailureRecoveryWitness ==
    /\ Scenario = "failure"
    /\ inputRejection = RecoveredInput
    /\ inputRejection.operation = 2
    /\ RejectedInput.result = "Err"
    /\ RejectedInput.error = "Preview(MalformedSource)"
    /\ inputRejection.operation = 2
    /\ cursor = Len(operations) + 1
    /\ operations = <<ScalarCase(BoolTrue, Fact(BoolTrue)), RecoveryInput,
                      ScalarCase(BoolTrue, Fact(BoolTrue))>>
    /\ history = <<"Match", "Match", "Match">>
    /\ currentResult = "Match"
    /\ reportCounts = [matches |-> 3, mismatches |-> 0, unknowns |-> 0]
    /\ publicResults = <<PublicResult("Match", NoPayload), PublicResult("Match", NoPayload),
                         PublicResult("Match", NoPayload)>>
NotReachedHappy == ~HappyWitness
NotReachedMismatch == ~MismatchWitness
NotReachedFailure == ~FailureWitness
NotReachedSensitiveUnknown == ~SensitiveUnknownWitness
NotReachedSensitiveLeak == ~SensitiveLeakWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedBoundary == ~BoundaryWitness
NotReachedDepthBoundary == ~DepthBoundaryWitness
NotReachedReportMismatch == ~ReportMismatchWitness
NotReachedAdverse == ~AdverseWitness
NotReachedEdge == ~EdgeWitness
NotReachedFailureRecovery == ~FailureRecoveryWitness
InputPerturbationWitness ==
    /\ Scenario = "mismatch"
    /\ EvidenceVariant = "equalize-first-mismatch"
    /\ cursor = Len(operations) + 1
    /\ history = <<"Match", "Mismatch">>
    /\ currentResult = "Mismatch"
    /\ publicResults = <<PublicResult("Match", NoPayload), PublicResult("Mismatch", NoPayload)>>
    /\ operations[1] # MismatchCases[1]
    /\ CaseHasKnownEqualEvidence(operations[1])
    /\ CaseHasKnownMismatchEvidence(operations[2])
NotReachedInputPerturbation == ~InputPerturbationWitness
ResponsePerturbationWitness ==
    /\ Scenario = "mismatch"
    /\ EvidenceVariant = "canonical"
    /\ Response1 = "Match"
    /\ cursor = 1
    /\ history = <<>>
    /\ currentResult = "none"
    /\ publicResults = <<>>
    /\ responseRejection = RejectedResponse(1)
    /\ CaseHasKnownMismatchEvidence(operations[1])
    /\ Response1 # CaseOutcome(operations[1])
    /\ HistoryMatchesConfiguredResponses
InputRejectionWitness ==
    /\ Scenario = "failure"
    /\ EvidenceVariant = "canonical"
    /\ cursor = 2
    /\ history = <<"Match">>
    /\ currentResult = "none"
    /\ publicResults = <<PublicResult("Match", NoPayload)>>
    /\ inputRejection = RejectedInput
    /\ operations[2] = InvalidInputCase
    /\ inputRejection.input = "invalid-input"
    /\ SensitivePayload \notin {inputRejection.input}
RecoveredInputWitness ==
    /\ Scenario \in {"failure", "recovery"}
    /\ EvidenceVariant = "canonical"
    /\ inputRejection = RecoveredInput
    /\ cursor = Len(operations) + 1
    /\ history = ScenarioOracle
    /\ currentResult = "Match"
    /\ operations[inputRejection.operation] = RecoveryInput
    /\ inputRejection.result = "Ok(Match)"
    /\ inputRejection.error = "none"
    /\ publicResults[inputRejection.operation].status = "Match"
NotReachedResponsePerturbation == ~ResponsePerturbationWitness
NotReachedInputRejection == ~InputRejectionWitness
NotReachedRecoveredInput == ~RecoveredInputWitness

====
