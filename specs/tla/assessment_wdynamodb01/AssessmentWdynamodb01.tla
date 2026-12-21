--------------------------- MODULE AssessmentWdynamodb01 ---------------------------
EXTENDS Naturals, Integers, Sequences, TLC

CONSTANT Scenario

Policy == [idle_read_threshold |-> 0, min_lookback_hours |-> 336,
           retention_days |-> 30, savings_threshold |-> 100]

FullRates == [known |-> TRUE, rate |-> 1,
              sku |-> "DDBSKU", dimension |-> "DDBDIM",
              unit |-> "DatabaseThroughput", currency |-> "USD",
              effective |-> TRUE, region |-> "us-east-1"]
NoRates == [known |-> FALSE, rate |-> 0,
            sku |-> "", dimension |-> "", unit |-> "",
            currency |-> "", effective |-> FALSE, region |-> ""]
BadUnitRates == [FullRates EXCEPT !.unit = |-> "Hrs"]
BadCurrencyRates == [FullRates EXCEPT !.currency = |-> "EUR"]
BadDateRates == [FullRates EXCEPT !.effective = |-> FALSE]

TableResource == [account |-> "123456789012", region |-> "us-east-1",
                  kind |-> "AWS::DynamoDB::Table", id |-> "tb-0abc1234"]
IndexResource == [account |-> "123456789012", region |-> "us-east-1",
                  kind |-> "AWS::DynamoDB::Table", id |-> "ix-0abc1234"]
TableEv(observations, lookback, reads, cuh, age) ==
    [kind |-> "table", mode |-> "provisioned", observations |-> observations,
     lookback |-> lookback, reads |-> reads, table_reads |-> 0,
     qty |-> cuh, age |-> age]
IndexEv(observations, lookback, index_reads, table_reads, cuh, age) ==
    [kind |-> "index", mode |-> "provisioned", observations |-> observations,
     lookback |-> lookback, reads |-> index_reads,
     table_reads |-> table_reads, qty |-> cuh, age |-> age]
\* Abstract content commitment; the Rust implementation hashes these fields.
EvidenceRef(ev) == [evidence |-> ev]
TableBinding == [resource |-> TableResource, source |-> "cur://dynamodb",
                 period |-> 19,
                 evidence_ref |-> EvidenceRef(TableEv(TRUE, 336, 0, 100, 45)),
                 stable_id |-> "stable-table-v1"]
IndexBinding == [resource |-> IndexResource, source |-> "cur://dynamodb",
                 period |-> 20,
                 evidence_ref |-> EvidenceRef(IndexEv(TRUE, 336, 0, 500, 200, 45)),
                 stable_id |-> "stable-index-v1"]
NoBinding == [resource |-> [account |-> "none", region |-> "none",
                            kind |-> "none", id |-> "none"],
              source |-> "none", period |-> 0, evidence_ref |-> "none",
              stable_id |-> "none"]
ExpectedBinding(check, evidence) ==
    IF check = "idle-provisioned-table"
    THEN [TableBinding EXCEPT !.evidence_ref = |-> EvidenceRef(evidence)]
    ELSE [IndexBinding EXCEPT !.evidence_ref = |-> EvidenceRef(evidence)]
BoundInput(ev, rates, check, binding) ==
    [ev |-> ev, rates |-> rates, check |-> check, policy |-> Policy,
     binding |-> binding]
Input(ev, rates, check) ==
    BoundInput(ev, rates, check, ExpectedBinding(check, ev))

FullResourceMatches(left, right) ==
    /\ left.account = right.account
    /\ left.region = right.region
    /\ left.kind = right.kind
    /\ left.id = right.id
FullBindingMatches(left, right) ==
    /\ FullResourceMatches(left.resource, right.resource)
    /\ left.source = right.source
    /\ left.period = right.period
    /\ left.evidence_ref = right.evidence_ref
    /\ left.stable_id = right.stable_id
BindingShapeValid(binding) ==
    /\ binding.resource.account # ""
    /\ binding.resource.region # ""
    /\ binding.resource.kind # ""
    /\ binding.resource.id # ""
    /\ binding.source # ""
    /\ binding.period >= 0
    /\ binding.evidence_ref # ""
    /\ binding.stable_id # ""



TablePriced == Input(TableEv(TRUE, 336, 0, 100, 45), FullRates,
                     "idle-provisioned-table")
IndexPriced == Input(IndexEv(TRUE, 336, 0, 500, 200, 45), FullRates,
                     "unused-secondary-index")
TableBoundary == Input(TableEv(TRUE, 336, 0, 100, 45), FullRates,
                       "idle-provisioned-table")
TableBelow == Input(TableEv(TRUE, 336, 0, 99, 45), FullRates,
                    "idle-provisioned-table")
TableAbove == Input(TableEv(TRUE, 336, 0, 101, 45), FullRates,
                    "idle-provisioned-table")
TableNoRate == Input(TableEv(TRUE, 336, 0, 100, 0), NoRates,
                     "idle-provisioned-table")
TableWrongUnit == Input(TableEv(TRUE, 336, 0, 100, 45), BadUnitRates,
                        "idle-provisioned-table")
TableWrongCurrency == Input(TableEv(TRUE, 336, 0, 100, 45), BadCurrencyRates,
                            "idle-provisioned-table")
TableWrongDate == Input(TableEv(TRUE, 336, 0, 100, 45), BadDateRates,
                        "idle-provisioned-table")
TableInvalidQty == Input(TableEv(TRUE, 336, 0, -1, 0), FullRates,
                         "idle-provisioned-table")
TableActiveReads == Input(TableEv(TRUE, 336, 5, 100, 45), FullRates,
                          "idle-provisioned-table")
TableYoung == Input(TableEv(TRUE, 336, 0, 100, 29), FullRates,
                    "idle-provisioned-table")
TableNoObs == Input(TableEv(FALSE, 336, 0, 100, 0), FullRates,
                    "idle-provisioned-table")
TableShortLookback == Input(TableEv(TRUE, 24, 0, 100, 0), FullRates,
                            "idle-provisioned-table")
TableNoLookback == Input(TableEv(TRUE, "missing", 0, 100, 0), FullRates,
                         "idle-provisioned-table")
TableOnDemand ==
    Input([TableEv(TRUE, 336, 0, 100, 45) EXCEPT !.mode = |-> "on-demand"],
          FullRates, "idle-provisioned-table")
IndexOnDemand ==
    Input([IndexEv(TRUE, 336, 0, 500, 200, 45) EXCEPT !.mode = |-> "on-demand"],
          FullRates, "unused-secondary-index")
IndexRunning == Input(IndexEv(TRUE, 336, 7, 500, 200, 45), FullRates,
                      "unused-secondary-index")
IndexInvalidTableReads == Input(
    [IndexEv(TRUE, 336, 0, 500, 200, 45) EXCEPT !.table_reads = |-> -1],
    FullRates, "unused-secondary-index")
IndexMissingTableObs == Input(
    [IndexEv(TRUE, 336, 0, 500, 200, 45) EXCEPT !.table_reads = |-> "missing"],
    FullRates, "unused-secondary-index")
IndexTableIdle == Input(IndexEv(TRUE, 336, 0, 0, 200, 45), FullRates,
                        "unused-secondary-index")
IndexYoung == Input(IndexEv(TRUE, 336, 0, 500, 200, 29), FullRates,
                    "unused-secondary-index")

TableWithBinding(binding) ==
    BoundInput(TableEv(TRUE, 336, 0, 100, 45), FullRates,
               "idle-provisioned-table", binding)
IndexWithBinding(binding) ==
    BoundInput(IndexEv(TRUE, 336, 0, 500, 200, 45), FullRates,
               "unused-secondary-index", binding)
TableOtherAccount == TableWithBinding(
    [TableBinding EXCEPT !.resource.account = "210987654321"])
TableOtherRegion == TableWithBinding(
    [TableBinding EXCEPT !.resource.region = "us-west-2"])
TableOtherKind == TableWithBinding(
    [TableBinding EXCEPT !.resource.kind = "AWS::EKS::Cluster"])
TableOtherId == TableWithBinding(
    [TableBinding EXCEPT !.resource.id = "tb-other"])
TableOtherSource == TableWithBinding(
    [TableBinding EXCEPT !.source = "cur://other",
                           !.stable_id = "stable-table-other-source"])
TableOtherPeriod == TableWithBinding([TableBinding EXCEPT !.period = 20])
TableOtherRef == TableWithBinding(
    [TableBinding EXCEPT !.evidence_ref = "ref-table-32"])
TableOtherStable == TableWithBinding(
    [TableBinding EXCEPT !.stable_id = "stable-table-v2"])
IndexOtherAccount == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.account = "210987654321"])
IndexOtherRegion == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.region = "us-west-2"])
IndexOtherId == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.id = "ix-other"])
IndexOtherSource == IndexWithBinding(
    [IndexBinding EXCEPT !.source = "cur://other",
                           !.stable_id = "stable-index-other-source"])
IndexOtherPeriod == IndexWithBinding([IndexBinding EXCEPT !.period = 21])
IndexOtherRef == IndexWithBinding(
    [IndexBinding EXCEPT !.evidence_ref = "ref-index-33"])
IndexOtherStable == IndexWithBinding(
    [IndexBinding EXCEPT !.stable_id = "stable-index-v2"])
IndexOtherKind == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.kind = "AWS::EC2::Volume"])

BindingAdverseInputs ==
    {TableOtherAccount, TableOtherRegion, TableOtherKind, TableOtherId,
     TableOtherSource, TableOtherPeriod, TableOtherRef, TableOtherStable,
     IndexOtherAccount, IndexOtherRegion, IndexOtherId, IndexOtherSource,
     IndexOtherPeriod, IndexOtherRef, IndexOtherStable, IndexOtherKind}
BindingCalls ==
    <<TableOtherAccount, TableOtherRegion, TableOtherKind, TableOtherId,
      TableOtherSource, TableOtherPeriod, TableOtherRef, TableOtherStable,
      IndexOtherAccount, IndexOtherRegion, IndexOtherId, IndexOtherSource,
      IndexOtherPeriod, IndexOtherRef, IndexOtherStable, IndexOtherKind>>

AllInputs == {TablePriced, IndexPriced, TableBoundary, TableBelow, TableAbove,
              TableNoRate, TableInvalidQty, TableActiveReads, TableYoung,
              TableNoObs, TableShortLookback, TableNoLookback, TableOnDemand, IndexOnDemand,
              IndexRunning, IndexInvalidTableReads, IndexMissingTableObs,
              IndexTableIdle, IndexYoung}
             \cup BindingAdverseInputs

MonthlyCost(input) == input.ev.qty * input.rates.rate

QuoteValid(input) ==
    /\ input.rates.known
    /\ input.rates.sku # ""
    /\ input.rates.dimension # ""
    /\ input.rates.unit = "DatabaseThroughput"
    /\ input.rates.currency = "USD"
    /\ input.rates.effective
    /\ input.rates.region = input.binding.resource.region

Signal(input) ==
    IF input.check = "idle-provisioned-table"
    THEN IF input.ev.kind # "table" \/ input.ev.mode # "provisioned"
         THEN "not-eligible"
         ELSE IF ~input.ev.observations
         THEN "not-assessed"
         ELSE IF input.ev.lookback = "missing"
         THEN "not-assessed"
         ELSE IF input.ev.lookback < input.policy.min_lookback_hours
         THEN "not-assessed"
         ELSE IF input.ev.reads < 0
         THEN "not-assessed"
         ELSE IF input.ev.reads > input.policy.idle_read_threshold
         THEN "not-eligible"
         ELSE "eligible"
    ELSE IF input.ev.kind # "index" \/ input.ev.mode # "provisioned"
         THEN "not-eligible"
         ELSE IF ~input.ev.observations
         THEN "not-assessed"
         ELSE IF input.ev.lookback = "missing"
         THEN "not-assessed"
         ELSE IF input.ev.lookback < input.policy.min_lookback_hours
         THEN "not-assessed"
         ELSE IF input.ev.table_reads = "missing"
         THEN "not-assessed"
         ELSE IF input.ev.reads < 0
                  \/ (IF input.ev.table_reads = "missing" THEN FALSE
                      ELSE input.ev.table_reads < 0)
         THEN "not-assessed"
         ELSE IF input.ev.reads > input.policy.idle_read_threshold
         THEN "not-eligible"
         ELSE IF input.ev.table_reads = 0
         THEN "not-eligible"
         ELSE "eligible"

EvidenceValid(input) ==
    /\ input.ev.age >= 0
    /\ input.ev.qty >= 0
    /\ input.rates.rate >= 0
    /\ input.policy.retention_days >= 0
    /\ input.policy.idle_read_threshold >= 0
    /\ input.policy.min_lookback_hours >= 0
    /\ input.policy.savings_threshold >= 0
    /\ BindingShapeValid(input.binding)

InvalidQuantity(input) ==
    \/ input.ev.age < 0
    \/ input.ev.qty < 0
    \/ input.ev.reads < 0
    \/ (IF input.ev.lookback = "missing" THEN FALSE
        ELSE input.ev.lookback < 0)
    \/ (IF input.ev.table_reads = "missing" THEN FALSE
        ELSE input.ev.table_reads < 0)

PublicBindingMatches(input) ==
    FullBindingMatches(input.binding, ExpectedBinding(input.check, input.ev))

RawClassify(input) ==
    IF InvalidQuantity(input) THEN "not-assessed"
    ELSE IF Signal(input) = "not-assessed" THEN "not-assessed"
    ELSE IF Signal(input) = "not-eligible" THEN "not-eligible"
    ELSE IF ~EvidenceValid(input) THEN "not-assessed"
    ELSE IF ~QuoteValid(input) THEN "not-assessed"
    ELSE IF input.ev.age < input.policy.retention_days THEN "not-eligible"
    ELSE IF MonthlyCost(input) <= 0 THEN "below-threshold"
    ELSE IF MonthlyCost(input) < input.policy.savings_threshold THEN "below-threshold"
    ELSE "priced"

RawReason(input) ==
    IF RawClassify(input) = "not-assessed"
    THEN IF InvalidQuantity(input) THEN "invalid-quantity"
         ELSE IF Signal(input) = "not-assessed"
         THEN IF ~input.ev.observations THEN "missing-observation"
              ELSE IF input.ev.lookback = "missing" THEN "missing-lookback"
              ELSE IF input.check = "unused-secondary-index"
                       /\ input.ev.table_reads = "missing"
              THEN "missing-table-observation"
              ELSE IF ~QuoteValid(input) THEN "missing-rate"
              ELSE IF input.ev.lookback < input.policy.min_lookback_hours
              THEN "invalid-observation"
              ELSE "invalid-observation"
         ELSE IF ~EvidenceValid(input) THEN "invalid-evidence"
         ELSE "missing-rate"
    ELSE IF RawClassify(input) = "below-threshold" THEN "below-threshold"
    ELSE IF RawClassify(input) = "not-eligible" THEN "not-eligible"
    ELSE "priced"

Classify(input) ==
    IF ~PublicBindingMatches(input) THEN "not-assessed" ELSE RawClassify(input)

Reason(input) ==
    IF ~PublicBindingMatches(input) THEN "invalid-binding" ELSE RawReason(input)

PricedSavings(input) == IF Classify(input) = "priced" THEN MonthlyCost(input) ELSE 0

Result(input) == [check |-> input.check, evidence |-> input.ev,
                  binding |-> input.binding, classification |-> Classify(input),
                  reason |-> Reason(input), savings |-> PricedSavings(input)]

Publication(input) == [check |-> input.check, evidence |-> input.ev,
                       binding |-> input.binding, savings |-> PricedSavings(input)]

NoResult == [check |-> "none", evidence |-> [kind |-> "none"],
             binding |-> NoBinding, classification |-> "none",
             reason |-> "none", savings |-> 0]

Calls ==
    CASE Scenario = "happy" -> <<TablePriced, IndexPriced>>
      [] Scenario = "failure" ->
           <<TablePriced, TableNoRate, TableWrongUnit, TableWrongCurrency,
              TableWrongDate, TablePriced, TableNoObs, TableShortLookback,
             TableNoLookback, TablePriced, TableInvalidQty, TableActiveReads,
             IndexRunning, IndexInvalidTableReads,
             TableOnDemand, IndexTableIdle>>
      [] Scenario = "binding" -> BindingCalls
      [] Scenario = "ondemand" -> <<IndexOnDemand>>
      [] OTHER -> <<TableBoundary, TableAbove, TableBelow, TableYoung,
                    IndexYoung>>

CallLimit == Len(Calls)

VARIABLE phase, call, history, public_result, consumer_result, publication,
         publication_history

vars == <<phase, call, history, public_result, consumer_result, publication,
          publication_history>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ history = <<>>
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ LET input == Calls[call]
       IN /\ history' = Append(history, Result(input))
          /\ public_result' = Result(input)
          /\ consumer_result' = Result(input)
          /\ publication' = IF Classify(input) = "priced"
                            THEN <<Publication(input)>> ELSE <<>>
          /\ publication_history' = Append(
                 publication_history,
                 IF Classify(input) = "priced"
                 THEN <<Publication(input)>> ELSE <<>>)
          /\ phase' = IF call = CallLimit THEN "done" ELSE "ready"
          /\ call' = IF call = CallLimit THEN call ELSE call + 1

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Len(history) <= CallLimit
    /\ public_result \in {Result(i) : i \in AllInputs} \cup {NoResult}
    /\ consumer_result = public_result
    /\ publication \in {<<>>} \cup {<<Publication(i)>> : i \in AllInputs}
    /\ Len(publication_history) <= CallLimit
    /\ publication_history \in Seq({<<>>} \cup
          {<<Publication(i)>> : i \in AllInputs})

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (Classify(input) # "not-eligible" =>
            (input.check = "idle-provisioned-table" => input.ev.kind = "table")
            /\ (input.check = "unused-secondary-index" => input.ev.kind = "index"))
    /\ Classify(TableActiveReads) = "not-eligible"
    /\ Classify(TableOnDemand) = "not-eligible"
    /\ Classify(TableYoung) = "not-eligible"
    /\ Classify(IndexRunning) = "not-eligible"
    /\ Classify(IndexTableIdle) = "not-eligible"
    /\ Classify(IndexYoung) = "not-eligible"
    /\ Classify(TableNoObs) = "not-assessed"
    /\ Classify(TablePriced) = "priced"
    /\ Classify(IndexPriced) = "priced"

ThresholdEitherSide ==
    /\ MonthlyCost(TablePriced) = 100
    /\ MonthlyCost(IndexPriced) = 200
    /\ Classify(TableBoundary) = "priced"
    /\ Classify(TableBelow) = "below-threshold"
    /\ Classify(TableAbove) = "priced"
    /\ PricedSavings(TableBoundary) = 100
    /\ PricedSavings(TableBelow) = 0
    /\ PricedSavings(TableAbove) = 101

NotAssessedHasNoSavings ==
    /\ Classify(TableNoRate) = "not-assessed"
    /\ Reason(TableNoRate) = "missing-rate"
    /\ PricedSavings(TableNoRate) = 0
    /\ PricedSavings(TableWrongUnit) = 0
    /\ PricedSavings(TableWrongCurrency) = 0
    /\ PricedSavings(TableWrongDate) = 0
    /\ Classify(TableWrongUnit) = "not-assessed"
    /\ Classify(TableWrongCurrency) = "not-assessed"
    /\ Classify(TableWrongDate) = "not-assessed"
    /\ Classify(TableNoObs) = "not-assessed"
    /\ Reason(TableNoObs) = "missing-observation"
    /\ PricedSavings(TableNoObs) = 0
    /\ Classify(TableInvalidQty) = "not-assessed"
    /\ Reason(TableInvalidQty) = "invalid-quantity"
    /\ PricedSavings(TableInvalidQty) = 0
    /\ Classify(TableShortLookback) = "not-assessed"
    /\ Reason(TableShortLookback) = "invalid-observation"
    /\ PricedSavings(TableShortLookback) = 0
    /\ Classify(TableNoLookback) = "not-assessed"
    /\ Reason(TableNoLookback) = "missing-lookback"
    /\ PricedSavings(TableNoLookback) = 0
    /\ Classify(IndexInvalidTableReads) = "not-assessed"
    /\ Reason(IndexInvalidTableReads) = "invalid-quantity"
    /\ PricedSavings(IndexInvalidTableReads) = 0
    /\ Classify(IndexMissingTableObs) = "not-assessed"
    /\ Reason(IndexMissingTableObs) = "missing-table-observation"
    /\ PricedSavings(IndexMissingTableObs) = 0

BindingIdentityIsolated ==
    /\ FullBindingMatches(TablePriced.binding, TableBinding)
    /\ FullBindingMatches(IndexPriced.binding, IndexBinding)
    /\ \A input \in BindingAdverseInputs :
        /\ EvidenceValid(input)
        /\ ~PublicBindingMatches(input)
        /\ Classify(input) = "not-assessed"
        /\ Reason(input) = "invalid-binding"
        /\ PricedSavings(input) = 0
        /\ Result(input).binding = input.binding
        /\ Publication(input).binding = input.binding

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ Len(publication_history) = Len(history)
    /\ \A i \in 1..Len(history) :
        /\ history[i] = Result(Calls[i])
        /\ publication_history[i] =
             IF Classify(Calls[i]) = "priced"
             THEN <<Publication(Calls[i])>> ELSE <<>>
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "priced" =>
        /\ public_result.savings > 0
        /\ publication = <<[check |-> public_result.check,
                            evidence |-> public_result.evidence,
                            binding |-> public_result.binding,
                            savings |-> public_result.savings]>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(TablePriced)
    /\ history[2] = Result(IndexPriced)
    /\ history[1].check = "idle-provisioned-table"
    /\ history[1].evidence = TablePriced.ev
    /\ history[1].binding = TableBinding
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[2].check = "unused-secondary-index"
    /\ history[2].evidence = IndexPriced.ev
    /\ history[2].binding = IndexBinding
    /\ history[2].classification = "priced"
    /\ history[2].savings = 200
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<Publication(IndexPriced)>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 16
    /\ \A i \in 1..Len(history) : history[i].binding = Calls[i].binding
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "missing-rate"
    /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed"
    /\ history[3].reason = "missing-rate"
    /\ history[3].savings = 0
    /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "missing-rate"
    /\ history[4].savings = 0
    /\ history[5].classification = "not-assessed"
    /\ history[5].reason = "missing-rate"
    /\ history[5].savings = 0
    /\ history[6] = Result(TablePriced)
    /\ history[6].classification = "priced"
    /\ history[6].savings = 100
    /\ publication_history[6] = <<Publication(TablePriced)>>
    /\ history[7].classification = "not-assessed"
    /\ history[7].reason = "missing-observation"
    /\ history[7].savings = 0
    /\ history[8].classification = "not-assessed"
    /\ history[8].reason = "invalid-observation"
    /\ history[8].savings = 0
    /\ history[9].classification = "not-assessed"
    /\ history[9].reason = "missing-lookback"
    /\ history[9].savings = 0
    /\ history[10] = Result(TablePriced)
    /\ history[10].classification = "priced"
    /\ history[10].savings = 100
    /\ publication_history[10] = <<Publication(TablePriced)>>
    /\ history[11].classification = "not-assessed"
    /\ history[11].reason = "invalid-quantity"
    /\ history[11].savings = 0
    /\ history[12].classification = "not-eligible"
    /\ history[13].classification = "not-eligible"
    /\ history[14].classification = "not-assessed"
    /\ history[14].reason = "invalid-quantity"
    /\ history[14].savings = 0
    /\ history[15].classification = "not-eligible"
    /\ history[16].classification = "not-eligible"
    /\ public_result = history[16]
    /\ consumer_result = history[16]
    /\ publication = <<>>
OnDemandIndexWitness ==
    /\ Scenario = "ondemand"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result(IndexOnDemand)
    /\ history[1].classification = "not-eligible"
    /\ history[1].savings = 0
    /\ publication_history[1] = <<>>
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ \A i \in 1..Len(history) : history[i].binding = Calls[i].binding
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[2].classification = "priced"
    /\ history[2].savings = 101
    /\ history[3].classification = "below-threshold"
    /\ history[3].savings = 0
    /\ history[4].classification = "not-eligible"
    /\ history[5].classification = "not-eligible"
    /\ public_result = history[5]
    /\ consumer_result = history[5]
    /\ publication = <<>>

BindingWitness ==
    /\ Scenario = "binding"
    /\ phase = "done"
    /\ Len(history) = Len(BindingCalls)
    /\ \A i \in 1..Len(BindingCalls) :
        /\ history[i] = Result(BindingCalls[i])
        /\ history[i].classification = "not-assessed"
        /\ history[i].reason = "invalid-binding"
        /\ history[i].savings = 0
        /\ history[i].binding = BindingCalls[i].binding
        /\ EvidenceValid(BindingCalls[i])
        /\ ~PublicBindingMatches(BindingCalls[i])
    /\ public_result = history[Len(history)]
    /\ consumer_result = history[Len(history)]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedBinding == ~BindingWitness
NotReachedOnDemand == ~OnDemandIndexWitness
====
