---- MODULE AssessmentAib06 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aib06"
CurInputID == "aws-inventory-v2-aib05"
SnapshotInputID == "aws-inventory-v2-aisnap"
CommitmentInputID == "aws-inventory-v2-aiplanfinance"
ConsumerID == "aws-inventory-v2-aitsavings"

SweepCompletions == {"complete", "incomplete"}
ScopeOutcomes == {"complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}
Classifications == {"deleted", "never-seen", "present", "unknown"}

DeletedRow ==
    [payer_account |-> "123456789012",
     usage_account |-> "210987654321",
     region |-> "us-east-1",
     service |-> "AmazonEC2",
     usage |-> "BoxUsage:m7i.large",
     billing_period |-> "2026-10",
     currency |-> "USD",
     resource_id |-> "i-123",
     amount_scaled |-> 300]

NeverSeenRow == [DeletedRow EXCEPT !.resource_id = "i-456", !.amount_scaled = 200]
PresentRow == [DeletedRow EXCEPT !.resource_id = "i-789", !.amount_scaled = 100]
CurRows == <<DeletedRow, NeverSeenRow, PresentRow>>

HistoricalIDs == {"i-123"}

FinancialContext ==
    [cur_reconciled_amount |-> 600,
     unallocated_amount |-> 17,
     commitment_amount |-> 250,
     net_realized_savings |-> 25,
     unit_cost |-> 50,
     ai_cost |-> 75]

SourceIDs ==
    [assessment |-> AssessmentID,
     cur |-> CurInputID,
     snapshot |-> SnapshotInputID,
     commitment |-> CommitmentInputID,
     consumer |-> ConsumerID]

Evidence(completion, outcome, account, region, service, members) ==
    [completion |-> completion,
     outcome |-> outcome,
     account |-> account,
     region |-> region,
     service |-> service,
     members |-> members]

CompleteEvidence == Evidence("complete", "complete", "210987654321", "us-east-1", "AmazonEC2", {"i-789"})
FailedEvidence == Evidence("complete", "failed", "210987654321", "us-east-1", "AmazonEC2", {})
UnobservedEvidence == Evidence("complete", "unobserved", "210987654321", "us-east-1", "AmazonEC2", {})
PartialEvidence == Evidence("complete", "partial", "210987654321", "us-east-1", "AmazonEC2", {})
InaccessibleEvidence == Evidence("complete", "inaccessible", "210987654321", "us-east-1", "AmazonEC2", {})
UnsupportedEvidence == Evidence("complete", "unsupported", "210987654321", "us-east-1", "AmazonEC2", {})
IncompleteEvidence == Evidence("incomplete", "complete", "210987654321", "us-east-1", "AmazonEC2", {})
WrongAccountEvidence == Evidence("complete", "complete", "999999999999", "us-east-1", "AmazonEC2", {})
WrongRegionEvidence == Evidence("complete", "complete", "210987654321", "us-west-2", "AmazonEC2", {})
WrongServiceEvidence == Evidence("complete", "complete", "210987654321", "us-east-1", "AmazonS3", {})
PresentEvidence == Evidence("complete", "complete", "210987654321", "us-east-1", "AmazonEC2", {"i-123", "i-789"})
EvidenceDomain ==
    {CompleteEvidence, FailedEvidence, UnobservedEvidence, PartialEvidence,
     InaccessibleEvidence, UnsupportedEvidence, IncompleteEvidence,
     WrongAccountEvidence, WrongRegionEvidence, WrongServiceEvidence, PresentEvidence}

ScopeMatches(row, evidence) ==
    /\ row.usage_account = evidence.account
    /\ row.region = evidence.region
    /\ row.service = evidence.service

CompleteFor(row, evidence) ==
    /\ evidence.completion = "complete"
    /\ evidence.outcome = "complete"
    /\ ScopeMatches(row, evidence)

Classify(row, evidence) ==
    IF ~CompleteFor(row, evidence)
    THEN "unknown"
    ELSE IF row.resource_id \in evidence.members
    THEN "present"
    ELSE IF row.resource_id \in HistoricalIDs
    THEN "deleted"
    ELSE "never-seen"

DeletedCost(evidence) ==
    IF CompleteFor(DeletedRow, evidence)
    THEN
        LET sum == (IF Classify(DeletedRow, evidence) = "deleted" THEN DeletedRow.amount_scaled ELSE 0)
                  + (IF Classify(NeverSeenRow, evidence) = "deleted" THEN NeverSeenRow.amount_scaled ELSE 0)
        IN CASE sum = 0 -> "cost:0"
           [] sum = 100 -> "cost:100"
           [] sum = 200 -> "cost:200"
           [] sum = 300 -> "cost:300"
           [] sum = 400 -> "cost:400"
           [] sum = 500 -> "cost:500"
           [] sum = 600 -> "cost:600"
           [] TRUE -> "cost:other"
    ELSE "cost:unknown"





UnknownClassifications ==
    [deleted_id |-> "unknown",
     never_seen_id |-> "unknown",
     present_id |-> "unknown"]

ClassifiedResult(evidence) ==
    [status |-> "classified",
     evidence |-> evidence,
     classifications |->
         [deleted_id |-> Classify(DeletedRow, evidence),
          never_seen_id |-> Classify(NeverSeenRow, evidence),
          present_id |-> Classify(PresentRow, evidence)],
     deleted_cost_scaled |-> DeletedCost(evidence),
     financial_context |-> FinancialContext,
     sources |-> SourceIDs]

UnknownResult(evidence) ==
    [status |-> "unknown",
     evidence |-> evidence,
     classifications |-> UnknownClassifications,
     deleted_cost_scaled |-> "cost:unknown",
     financial_context |-> FinancialContext,
     sources |-> SourceIDs]

Assess(evidence) ==
    IF CompleteFor(DeletedRow, evidence)
    THEN ClassifiedResult(evidence)
    ELSE UnknownResult(evidence)

NoEvidence == [completion |-> "none", outcome |-> "none", account |-> "none", region |-> "none", service |-> "none", members |-> {}]

NoResult ==
    [status |-> "none",
     evidence |-> NoEvidence,
     classifications |-> [deleted_id |-> "none", never_seen_id |-> "none", present_id |-> "none"],
     deleted_cost_scaled |-> "cost:none",
     financial_context |-> FinancialContext,
     sources |-> SourceIDs]

Calls ==
    CASE Scenario = "happy" -> <<CompleteEvidence, CompleteEvidence>>
      [] Scenario = "failure" -> <<CompleteEvidence, FailedEvidence>>
      [] Scenario = "edge" -> <<UnobservedEvidence>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Assess(evidence) : evidence \in EvidenceDomain}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = "none"

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Assess(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.status = "classified" THEN "classified" ELSE "none"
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
    /\ Calls \in Seq(EvidenceDomain)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {"none", "classified"}
    /\ public_result.deleted_cost_scaled \in {"cost:none", "cost:unknown", "cost:0", "cost:100", "cost:200", "cost:300", "cost:400", "cost:500", "cost:600", "cost:other"}
    /\ FinancialContext.cur_reconciled_amount =
         DeletedRow.amount_scaled + NeverSeenRow.amount_scaled + PresentRow.amount_scaled
    /\ FinancialContext.cur_reconciled_amount \in 0..1000
    /\ FinancialContext.unallocated_amount \in 0..1000
    /\ FinancialContext.commitment_amount \in 0..1000
    /\ FinancialContext.net_realized_savings \in 0..1000
    /\ FinancialContext.unit_cost \in 0..1000
    /\ FinancialContext.ai_cost \in 0..1000

EvidenceTypes ==
    /\ \A evidence \in EvidenceDomain :
         /\ evidence.completion \in SweepCompletions
         /\ evidence.outcome \in ScopeOutcomes
         /\ evidence.account \in {"210987654321", "999999999999"}
         /\ evidence.region \in {"us-east-1", "us-west-2"}
         /\ evidence.service \in {"AmazonEC2", "AmazonS3"}
         /\ evidence.members \subseteq {"i-123", "i-456", "i-789"}
    /\ \A row \in {DeletedRow, NeverSeenRow, PresentRow} :
         /\ row.payer_account = "123456789012"
         /\ row.usage_account = "210987654321"
         /\ row.region = "us-east-1"
         /\ row.service = "AmazonEC2"
         /\ row.billing_period = "2026-10"
         /\ row.currency = "USD"
         /\ row.amount_scaled \in 0..1000

EvidenceGatesClassification ==
    \A evidence \in EvidenceDomain :
        (CompleteFor(DeletedRow, evidence) =>
            /\ Assess(evidence).status = "classified"
            /\ Assess(evidence).classifications.deleted_id = Classify(DeletedRow, evidence)
            /\ Assess(evidence).classifications.never_seen_id = Classify(NeverSeenRow, evidence)
            /\ Assess(evidence).classifications.present_id = Classify(PresentRow, evidence)
            /\ Assess(evidence).deleted_cost_scaled = DeletedCost(evidence))
        /\ (~CompleteFor(DeletedRow, evidence) =>
            /\ Assess(evidence).status = "unknown"
            /\ Assess(evidence).classifications = UnknownClassifications
            /\ Assess(evidence).deleted_cost_scaled = "cost:unknown")

CompleteEvidenceClassifiesIds ==
    /\ Classify(DeletedRow, CompleteEvidence) = "deleted"
    /\ Classify(NeverSeenRow, CompleteEvidence) = "never-seen"
    /\ Classify(PresentRow, CompleteEvidence) = "present"
    /\ DeletedCost(CompleteEvidence) = "cost:300"
    /\ DeletedRow.amount_scaled + NeverSeenRow.amount_scaled + PresentRow.amount_scaled =
         FinancialContext.cur_reconciled_amount

NonCompleteEvidenceIsUnknown ==
    /\ \A evidence \in EvidenceDomain \ {CompleteEvidence, PresentEvidence} :
         /\ Assess(evidence).status = "unknown"
         /\ Assess(evidence).deleted_cost_scaled = "cost:unknown"
         /\ Assess(evidence).classifications = UnknownClassifications
    /\ Assess(PresentEvidence).status = "classified"
    /\ Assess(PresentEvidence).classifications.deleted_id = "present"
    /\ Assess(PresentEvidence).deleted_cost_scaled = "cost:0"

FinanceInputsAndSourcesPreserved ==
    \A result \in {public_result, consumer_result} \ {NoResult} :
        /\ result.financial_context = FinancialContext
        /\ result.sources = SourceIDs
        /\ result.sources.assessment = "aws-inventory-v2-aib06"
        /\ result.sources.cur = "aws-inventory-v2-aib05"
        /\ result.sources.snapshot = "aws-inventory-v2-aisnap"
        /\ result.sources.commitment = "aws-inventory-v2-aiplanfinance"
        /\ result.sources.consumer = "aws-inventory-v2-aitsavings"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Assess(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.status = "unknown" => publication \in {"none", "classified"} /\ public_result.deleted_cost_scaled \in {"cost:none", "cost:unknown", "cost:0", "cost:100", "cost:200", "cost:300", "cost:400", "cost:500", "cost:600", "cost:other"})
    /\ (public_result.status = "classified" => publication = "classified")
    /\ (phase = "ready" /\ call = 1 => publication = "none")

NoStaleSuccessAfterFailedSnapshot ==
    (Scenario = "failure" /\ phase = "done") =>
        /\ history[1] = Assess(CompleteEvidence)
        /\ history[1].status = "classified"
        /\ history[1].deleted_cost_scaled = "cost:300"
        /\ history[2] = Assess(FailedEvidence)
        /\ public_result = history[2]
        /\ consumer_result = history[2]
        /\ public_result.status = "unknown"
        /\ public_result.deleted_cost_scaled = "cost:unknown"
        /\ public_result.classifications = UnknownClassifications
        /\ publication = "none"

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Assess(CompleteEvidence)
    /\ history[2] = Assess(CompleteEvidence)
    /\ history[1] = history[2]
    /\ history[1].status = "classified"
    /\ history[1].classifications.deleted_id = "deleted"
    /\ history[1].deleted_cost_scaled = "cost:300"
    /\ history[1].classifications.never_seen_id = "never-seen"
    /\ history[1].classifications.present_id = "present"
    /\ history[1].financial_context = FinancialContext
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = "classified"

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Assess(CompleteEvidence)
    /\ history[1].deleted_cost_scaled = "cost:300"
    /\ history[2] = Assess(FailedEvidence)
    /\ history[2].status = "unknown"
    /\ history[2].deleted_cost_scaled = "cost:unknown"
    /\ history[2].classifications = UnknownClassifications
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = "none"

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Assess(UnobservedEvidence)
    /\ history[1].evidence.outcome = "unobserved"
    /\ history[1].status = "unknown"
    /\ history[1].deleted_cost_scaled = "cost:unknown"
    /\ history[1].classifications = UnknownClassifications
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = "none"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
