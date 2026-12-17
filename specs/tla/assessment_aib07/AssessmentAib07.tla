---- MODULE AssessmentAib07 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "zero-happy", "zero-failure"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aib07"
CurInputID == "aws-inventory-v2-aib05"
ArtifactInputID == "aws-inventory-v2-aifact"
FinancePlanInputID == "aws-inventory-v2-aiplanfinance"
ConsumerID == "aws-inventory-v2-aitsavings"
AmountScale == 10000000000

LineIDs == {"matched-1", "matched-2", "unresolved-2", "unknown-1"}
LineData ==
    ["matched-1" |->
        [row_number |-> 51,
         line_item_type |-> "Usage",
         attribution_evidence |-> "matched",
         amount_scaled |-> 7 * AmountScale,
         currency |-> "USD"],
     "matched-2" |->
        [row_number |-> 52,
         line_item_type |-> "Usage",
         attribution_evidence |-> "matched",
         amount_scaled |-> 3 * AmountScale,
         currency |-> "USD"],
     "unresolved-2" |->
        [row_number |-> 53,
         line_item_type |-> "Usage",
         attribution_evidence |-> "unresolved",
         amount_scaled |-> 3 * AmountScale,
         currency |-> "USD"],
     "unknown-1" |->
        [row_number |-> 54,
         line_item_type |-> "Usage",
         attribution_evidence |-> "unknown",
         amount_scaled |-> 2 * AmountScale,
         currency |-> "USD"],
     "matched-zero" |->
        [row_number |-> 55,
         line_item_type |-> "Usage",
         attribution_evidence |-> "matched",
         amount_scaled |-> 0,
         currency |-> "USD"],
     "unresolved-zero" |->
        [row_number |-> 56,
         line_item_type |-> "Usage",
         attribution_evidence |-> "unresolved",
         amount_scaled |-> 0,
         currency |-> "USD"]]

MatchedBatch == <<"matched-1", "matched-2">>
PartialBatch == <<"matched-1", "unresolved-2", "unknown-1">>
NoObservedLines == <<>>
ZeroMatchedBatch == <<"matched-zero">>
ZeroPartialBatch == <<"matched-1", "unresolved-zero">>
HappyCalls == <<MatchedBatch, MatchedBatch>>
FailureCalls == <<MatchedBatch, PartialBatch>>
EdgeCalls == <<NoObservedLines>>
ZeroHappyCalls == <<ZeroMatchedBatch, ZeroMatchedBatch>>
ZeroFailureCalls == <<MatchedBatch, ZeroPartialBatch>>
Calls == CASE Scenario = "happy" -> HappyCalls
           [] Scenario = "failure" -> FailureCalls
           [] Scenario = "zero-happy" -> ZeroHappyCalls
           [] Scenario = "zero-failure" -> ZeroFailureCalls
           [] OTHER -> EdgeCalls
CallLimit == Len(Calls)

SourceIDs ==
    [assessment |-> AssessmentID,
     cur |-> CurInputID,
     artifact |-> ArtifactInputID,
     finance_plan |-> FinancePlanInputID,
     consumer |-> ConsumerID]

RECURSIVE SumFor(_, _, _)
SumFor(lines, evidence, index) ==
    IF index > Len(lines)
    THEN 0
    ELSE (IF LineData[lines[index]].attribution_evidence = evidence
          THEN LineData[lines[index]].amount_scaled ELSE 0)
         + SumFor(lines, evidence, index + 1)

CountFor(lines, evidence) ==
    Cardinality({i \in 1..Len(lines) :
        LineData[lines[i]].attribution_evidence = evidence})

FinancialContext ==
    [cur_reconciled_amount |-> 10 * AmountScale,
     unallocated_amount |-> 2 * AmountScale,
     commitment_amount |-> 10 * AmountScale,
     net_realized_savings |-> 3 * AmountScale,
     unit_cost |-> 4 * AmountScale,
     ai_cost |-> 5 * AmountScale]

NoResult ==
    [status |-> "none",
     coverage |-> "none",
     observed_lines |-> "none",
     attributed_lines |-> "none",
     unresolved_lines |-> "none",
     attributed_total_scaled |-> "none",
     unresolved_total_scaled |-> "none",
     observed_total_scaled |-> "none",
     currency |-> "none",
     coverage_evidence |-> "none",
     financial_context |-> "none",
     sources |-> "none"]

UnknownResult ==
    [status |-> "unknown",
     coverage |-> "unknown",
     observed_lines |-> 0,
     attributed_lines |-> 0,
     unresolved_lines |-> 0,
     unknown_lines |-> 0,
     attributed_total_scaled |-> "unknown",
     unresolved_total_scaled |-> "unknown",
     unknown_total_scaled |-> "unknown",
     observed_total_scaled |-> "unknown",
     currency |-> "USD",
     coverage_evidence |->
        [observed_lines |-> 0,
         attributed_lines |-> 0,
         unresolved_lines |-> 0,
         unknown_lines |-> 0],
     financial_context |-> FinancialContext,
     sources |-> SourceIDs]

Assess(lines) ==
    IF Len(lines) = 0
    THEN UnknownResult
    ELSE LET attributedCount == CountFor(lines, "matched")
             unresolvedCount == CountFor(lines, "unresolved")
             unknownCount == CountFor(lines, "unknown")
             attributedTotal == SumFor(lines, "matched", 1)
             unresolvedTotal == SumFor(lines, "unresolved", 1)
             unknownTotal == SumFor(lines, "unknown", 1)
             observedTotal == attributedTotal + unresolvedTotal + unknownTotal
             coverage == IF unresolvedCount > 0 THEN "partial"
                        ELSE IF unknownCount > 0 THEN "unknown" ELSE "complete"
         IN [status |-> IF coverage = "complete" THEN "complete" ELSE "unverified",
             coverage |-> coverage,
             observed_lines |-> Len(lines),
             attributed_lines |-> attributedCount,
             unresolved_lines |-> unresolvedCount,
             unknown_lines |-> unknownCount,
             attributed_total_scaled |-> attributedTotal,
             unresolved_total_scaled |-> unresolvedTotal,
             unknown_total_scaled |-> unknownTotal,
             observed_total_scaled |-> observedTotal,
             currency |-> "USD",
             coverage_evidence |->
                [observed_lines |-> Len(lines),
                 attributed_lines |-> attributedCount,
                 unresolved_lines |-> unresolvedCount,
                 unknown_lines |-> unknownCount],
             financial_context |-> FinancialContext,
             sources |-> SourceIDs]

ResultDomain ==
    {NoResult, UnknownResult, Assess(MatchedBatch), Assess(PartialBatch),
     Assess(ZeroMatchedBatch), Assess(ZeroPartialBatch)}

VARIABLES phase, call, public_result, published_result, result_history, publication_history
vars == <<phase, call, public_result, published_result, result_history, publication_history>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ published_result = NoResult
    /\ result_history = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Assess(Calls[call])
           publication == IF result.status = "complete" THEN result ELSE NoResult
       IN /\ public_result' = result
          /\ published_result' = publication
          /\ result_history' = Append(result_history, result)
          /\ publication_history' = Append(publication_history, publication)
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
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ public_result \in ResultDomain
    /\ published_result \in ResultDomain
    /\ result_history \in Seq(ResultDomain)
    /\ publication_history \in Seq(ResultDomain)
    /\ Len(result_history) = Len(publication_history)
    /\ Len(result_history) \in 0..CallLimit
    /\ Calls \in Seq(Seq(LineIDs))
    /\ Len(Calls) = CallLimit
    /\ \A i \in 1..CallLimit :
         /\ Len(Calls[i]) \in 0..3
         /\ \A j \in 1..Len(Calls[i]) :
              /\ Calls[i][j] \in LineIDs
              /\ LineData[Calls[i][j]].attribution_evidence \in {"matched", "unresolved", "unknown"}
              /\ LineData[Calls[i][j]].amount_scaled \in 0..(10 * AmountScale)
              /\ LineData[Calls[i][j]].currency = "USD"
         /\ \A j, k \in 1..Len(Calls[i]) :
              j # k => Calls[i][j] # Calls[i][k]
    /\ (phase = "ready" => Len(result_history) = call - 1)
    /\ (phase = "done" => Len(result_history) = call)

SourcesPreserved ==
    /\ SourceIDs.assessment = "aws-inventory-v2-aib07"
    /\ SourceIDs.cur = "aws-inventory-v2-aib05"
    /\ SourceIDs.artifact = "aws-inventory-v2-aifact"
    /\ SourceIDs.finance_plan = "aws-inventory-v2-aiplanfinance"
    /\ SourceIDs.consumer = "aws-inventory-v2-aitsavings"
    /\ \A i \in 1..Len(result_history) : result_history[i].sources = SourceIDs
    /\ \A i \in 1..Len(result_history) :
         result_history[i].financial_context = FinancialContext

HistoryMatchesCalls ==
    /\ \A i \in 1..Len(result_history) : result_history[i] = Assess(Calls[i])
    /\ \A i \in 1..Len(publication_history) :
         publication_history[i] =
             IF Assess(Calls[i]).status = "complete" THEN Assess(Calls[i]) ELSE NoResult
    /\ (Len(result_history) = 0 => public_result = NoResult)
    /\ (Len(result_history) > 0 => public_result = result_history[Len(result_history)])
    /\ (Len(publication_history) = 0 => published_result = NoResult)
    /\ (Len(publication_history) > 0 =>
         published_result = publication_history[Len(publication_history)])

AccountingIsExact ==
    \A i \in 1..Len(result_history) :
        LET result == result_history[i]
            lines == Calls[i]
        IN IF Len(lines) = 0
           THEN /\ result.status = "unknown"
                /\ result.coverage = "unknown"
                /\ result.attributed_total_scaled = "unknown"
                /\ result.unresolved_total_scaled = "unknown"
                /\ result.unknown_total_scaled = "unknown"
                /\ result.observed_total_scaled = "unknown"
           ELSE /\ result.observed_lines = Len(lines)
                /\ result.attributed_lines = CountFor(lines, "matched")
                /\ result.unresolved_lines = CountFor(lines, "unresolved")
                /\ result.unknown_lines = CountFor(lines, "unknown")
                /\ result.attributed_total_scaled = SumFor(lines, "matched", 1)
                /\ result.unresolved_total_scaled = SumFor(lines, "unresolved", 1)
                /\ result.unknown_total_scaled = SumFor(lines, "unknown", 1)
                /\ result.observed_total_scaled =
                     result.attributed_total_scaled + result.unresolved_total_scaled
                     + result.unknown_total_scaled
                /\ result.coverage_evidence.observed_lines = result.observed_lines
                /\ result.coverage_evidence.attributed_lines = result.attributed_lines
                /\ result.coverage_evidence.unresolved_lines = result.unresolved_lines
                /\ result.coverage_evidence.unknown_lines = result.unknown_lines

CoverageMatchesEvidence ==
    \A i \in 1..Len(result_history) :
        LET result == result_history[i]
        IN IF result.status = "unknown"
           THEN /\ result.coverage = "unknown"
                /\ result.observed_lines = 0
           ELSE IF result.unresolved_lines > 0
                THEN /\ result.coverage = "partial"
                     /\ result.status = "unverified"
                     /\ result.status # "complete"
                ELSE IF result.unknown_lines > 0
                     THEN /\ result.coverage = "unknown"
                          /\ result.status = "unverified"
                          /\ result.status # "complete"
                     ELSE /\ result.coverage = "complete"
                          /\ result.status = "complete"

CompleteTotalsReconcile ==
    \A i \in 1..Len(result_history) :
        (result_history[i].coverage = "complete" =>
            /\ result_history[i].unresolved_lines = 0
            /\ result_history[i].unknown_lines = 0
            /\ result_history[i].unresolved_total_scaled = 0
            /\ result_history[i].unknown_total_scaled = 0
            /\ result_history[i].attributed_lines = result_history[i].observed_lines
            /\ result_history[i].attributed_total_scaled = result_history[i].observed_total_scaled)

NoPartialPublication ==
    /\ \A i \in 1..Len(result_history) :
         (result_history[i].status # "complete" => publication_history[i] = NoResult)
    /\ (public_result.status # "complete" => published_result = NoResult)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(result_history) = 2
    /\ result_history[1] = Assess(MatchedBatch)
    /\ result_history[2] = Assess(MatchedBatch)
    /\ result_history[1] = result_history[2]
    /\ result_history[2].coverage = "complete"
    /\ result_history[2].status = "complete"
    /\ result_history[2].observed_lines = 2
    /\ result_history[2].attributed_lines = 2
    /\ result_history[2].unresolved_lines = 0
    /\ result_history[2].attributed_total_scaled = 10 * AmountScale
    /\ result_history[2].unresolved_total_scaled = 0
    /\ result_history[2].observed_total_scaled = 10 * AmountScale
    /\ publication_history[1] = result_history[1]
    /\ publication_history[2] = result_history[2]
    /\ published_result = result_history[2]

ZeroHappyWitness ==
    /\ Scenario = "zero-happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(result_history) = 2
    /\ result_history[1] = Assess(ZeroMatchedBatch)
    /\ result_history[2] = Assess(ZeroMatchedBatch)
    /\ result_history[1] = result_history[2]
    /\ result_history[2].coverage = "complete"
    /\ result_history[2].status = "complete"
    /\ result_history[2].observed_lines = 1
    /\ result_history[2].attributed_lines = 1
    /\ result_history[2].unresolved_lines = 0
    /\ result_history[2].attributed_total_scaled = 0
    /\ result_history[2].unresolved_total_scaled = 0
    /\ result_history[2].observed_total_scaled = 0
    /\ publication_history[1] = result_history[1]
    /\ publication_history[2] = result_history[2]
    /\ published_result = result_history[2]

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(result_history) = 2
    /\ result_history[1] = Assess(MatchedBatch)
    /\ result_history[1].status = "complete"
    /\ result_history[2] = Assess(PartialBatch)
    /\ result_history[2].coverage = "partial"
    /\ result_history[2].status = "unverified"
    /\ result_history[2].observed_lines = 3
    /\ result_history[2].attributed_lines = 1
    /\ result_history[2].unresolved_lines = 1
    /\ result_history[2].unknown_lines = 1
    /\ result_history[2].attributed_total_scaled = 7 * AmountScale
    /\ result_history[2].unresolved_total_scaled = 3 * AmountScale
    /\ result_history[2].unknown_total_scaled = 2 * AmountScale
    /\ result_history[2].observed_total_scaled = 12 * AmountScale
    /\ publication_history[1] = result_history[1]
    /\ publication_history[2] = NoResult
    /\ public_result = result_history[2]
    /\ published_result = NoResult

ZeroFailureWitness ==
    /\ Scenario = "zero-failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(result_history) = 2
    /\ result_history[1] = Assess(MatchedBatch)
    /\ result_history[1].status = "complete"
    /\ result_history[2] = Assess(ZeroPartialBatch)
    /\ result_history[2].coverage = "partial"
    /\ result_history[2].status = "unverified"
    /\ result_history[2].observed_lines = 2
    /\ result_history[2].attributed_lines = 1
    /\ result_history[2].unresolved_lines = 1
    /\ result_history[2].unknown_lines = 0
    /\ result_history[2].attributed_total_scaled = 7 * AmountScale
    /\ result_history[2].unresolved_total_scaled = 0
    /\ result_history[2].unknown_total_scaled = 0
    /\ result_history[2].observed_total_scaled = 7 * AmountScale
    /\ publication_history[1] = result_history[1]
    /\ publication_history[2] = NoResult
    /\ public_result = result_history[2]
    /\ published_result = NoResult

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(result_history) = 1
    /\ Calls[1] = NoObservedLines
    /\ result_history[1] = UnknownResult
    /\ result_history[1].status = "unknown"
    /\ result_history[1].coverage = "unknown"
    /\ result_history[1].observed_lines = 0
    /\ result_history[1].attributed_lines = 0
    /\ result_history[1].unresolved_lines = 0
    /\ result_history[1].attributed_total_scaled = "unknown"
    /\ result_history[1].unresolved_total_scaled = "unknown"
    /\ result_history[1].observed_total_scaled = "unknown"
    /\ published_result = NoResult

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedZeroHappy == ~ZeroHappyWitness
NotReachedZeroFailure == ~ZeroFailureWitness
====
