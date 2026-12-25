--------------------------- MODULE AssessmentWdynamodb01 ---------------------------
EXTENDS Naturals, Integers, Sequences, TLC

CONSTANT Scenario

Policy == [idle_read_threshold |-> 0, min_lookback_hours |-> 336,
           retention_days |-> 30, savings_threshold |-> 100]

NoBinding == [resource |-> [account |-> "none", region |-> "none",
                            kind |-> "none", id |-> "none"],
              index_identity |-> "none", source |-> "none", period |-> 0,
              evidence_ref |-> "none", stable_id |-> "none"]
NoQuoteAuthority == [check |-> "none", binding |-> NoBinding,
                     sku |-> "", dimension |-> "", unit |-> "",
                     partition |-> "none"]

TableResource == [account |-> "123456789012", region |-> "us-east-1",
                  kind |-> "AWS::DynamoDB::Table", id |-> "tb-0abc1234"]
IndexResource == [account |-> "123456789012", region |-> "us-east-1",
                  kind |-> "AWS::DynamoDB::Table", id |-> "tb-0abc1234"]
TableEv(observations, lookback, reads, cuh, age) ==
    [kind |-> "table", index_identity |-> "none", mode |-> "provisioned", fresh |-> TRUE, observations |-> observations,
     lookback |-> [available |-> TRUE, hours |-> lookback],
     reads |-> [available |-> TRUE, units |-> reads],
     table_reads |-> [available |-> FALSE, units |-> 0],
     qty |-> cuh, age |-> age]
IndexEv(observations, lookback, index_reads, table_reads, cuh, age) ==
    [kind |-> "index", index_identity |-> "gsi-by-customer", mode |-> "provisioned", fresh |-> TRUE, observations |-> observations,
     lookback |-> [available |-> TRUE, hours |-> lookback],
     reads |-> [available |-> TRUE, units |-> index_reads],
     table_reads |-> [available |-> TRUE, units |-> table_reads],
     qty |-> cuh, age |-> age]
EvidenceRef(ev) == [evidence |-> ev, index_identity |-> ev.index_identity]
TableBinding == [resource |-> TableResource, index_identity |-> "none",
                 scope |-> "aws/123456789012", source |-> "cur://dynamodb",
                 period |-> 19,
                 evidence_ref |-> EvidenceRef(TableEv(TRUE, 336, 0, 100, 45)),
                 stable_id |-> "stable-table-v1"]
IndexBinding == [resource |-> IndexResource, index_identity |-> "gsi-by-customer",
                 scope |-> "aws/123456789012", source |-> "cur://dynamodb",
                 period |-> 20,
                 evidence_ref |-> EvidenceRef(IndexEv(TRUE, 336, 0, 500, 200, 45)),
                 stable_id |-> "stable-index-v1"]
ExpectedBinding(check, evidence) ==
    IF check = "idle-provisioned-table"
    THEN [TableBinding EXCEPT !.evidence_ref.evidence = evidence,
                             !.evidence_ref.index_identity = evidence.index_identity]
    ELSE [IndexBinding EXCEPT !.index_identity = evidence.index_identity,
                             !.evidence_ref.evidence = evidence,
                             !.evidence_ref.index_identity = evidence.index_identity]
ExpectedQuoteAuthority(check, evidence) ==
    [check |-> check,
     binding |-> ExpectedBinding(check, evidence),
     sku |-> "DDBREAD", dimension |-> "DDBREADDIM",
     unit |-> "ReadCapacityUnit-Hrs", partition |-> "aws"]
FullRates == [known |-> TRUE, rate |-> 10000,
              sku |-> "DDBREAD", dimension |-> "DDBREADDIM",
              unit |-> "ReadCapacityUnit-Hrs", currency |-> "USD",
              effective |-> TRUE, region |-> "us-east-1",
              authority |-> NoQuoteAuthority]
NoRates == [known |-> FALSE, rate |-> 0,
            sku |-> "", dimension |-> "", unit |-> "",
            currency |-> "", effective |-> FALSE, region |-> "",
            authority |-> NoQuoteAuthority]
BadUnitRates == [FullRates EXCEPT !.unit = "Hrs"]
BadCurrencyRates == [FullRates EXCEPT !.currency = "EUR"]
BadDateRates == [FullRates EXCEPT !.effective = FALSE]
BoundRates(rates, check, evidence) ==
    [rates EXCEPT !.authority = ExpectedQuoteAuthority(check, evidence)]
BoundInput(ev, rates, check, binding) ==
    [ev |-> ev, rates |-> BoundRates(rates, check, ev), check |-> check,
     policy |-> Policy, binding |-> binding]
Input(ev, rates, check) ==
    BoundInput(ev, rates, check, ExpectedBinding(check, ev))
ClassifierInput(ev, rates, check) ==
    [ev |-> ev, rates |-> rates, check |-> check, policy |-> Policy,
     binding |-> ExpectedBinding(check, ev)]
UnboundTablePriced ==
    ClassifierInput(TableEv(TRUE, 336, 0, 100, 45), FullRates,
                    "idle-provisioned-table")
UnboundTableConsumerInput ==
    [ev |-> UnboundTablePriced.ev, rates |-> FullRates,
     check |-> "idle-provisioned-table", policy |-> Policy,
     binding |-> UnboundTablePriced.binding]

FullResourceMatches(left, right) ==
    /\ left.account = right.account
    /\ left.region = right.region
    /\ left.kind = right.kind
    /\ left.id = right.id
ScopeMatchesResource(binding) ==
    binding.scope = "aws/" \o binding.resource.account

ResourceShapeValid(binding) ==
    /\ binding.resource.account # ""
    /\ binding.resource.region # ""
    /\ binding.resource.kind # ""
    /\ binding.resource.id # ""

FullBindingMatches(left, right) ==
    /\ FullResourceMatches(left.resource, right.resource)
    /\ left.index_identity = right.index_identity
    /\ left.scope = right.scope
    /\ left.source = right.source
    /\ left.period = right.period
    /\ left.evidence_ref = right.evidence_ref
    /\ left.stable_id = right.stable_id
BindingShapeValid(binding) ==
    /\ ResourceShapeValid(binding)
    /\ ScopeMatchesResource(binding)
    /\ binding.source # ""
    /\ binding.period >= 0
    /\ binding.evidence_ref.evidence.kind # ""
    /\ binding.stable_id # ""



TablePriced == Input(TableEv(TRUE, 336, 0, 100, 45), FullRates,
                     "idle-provisioned-table")
TableStale == BoundInput(
    [TableEv(TRUE, 336, 0, 100, 45) EXCEPT !.fresh = FALSE], FullRates,
    "idle-provisioned-table",
    [TableBinding EXCEPT !.evidence_ref.evidence.fresh = FALSE])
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
TableMissingReadObservation == Input(
    [TableEv(TRUE, 336, 0, 100, 45) EXCEPT !.reads.available = FALSE],
    FullRates, "idle-provisioned-table")
TableMissingReads == TableMissingReadObservation
TableActiveReads == Input(TableEv(TRUE, 336, 5, 100, 45), FullRates,
                          "idle-provisioned-table")
TableNegativeReads == Input(TableEv(TRUE, 336, -1, 100, 45), FullRates,
                            "idle-provisioned-table")
TableYoung == Input(TableEv(TRUE, 336, 0, 100, 29), FullRates,
                    "idle-provisioned-table")
TableNoObs == Input(TableEv(FALSE, 336, 0, 100, 0), FullRates,
                    "idle-provisioned-table")
TableShortLookback == Input(TableEv(TRUE, 24, 0, 100, 0), FullRates,
                            "idle-provisioned-table")
TableNoLookback == Input([TableEv(TRUE, 0, 0, 100, 0) EXCEPT !.lookback.available = FALSE],
                         FullRates, "idle-provisioned-table")
TableInvalidLookback == Input(TableEv(TRUE, -2, 0, 100, 0), FullRates,
                              "idle-provisioned-table")
TableOnDemand ==
    Input([TableEv(TRUE, 336, 0, 100, 45) EXCEPT !.mode = "on-demand"],
          FullRates, "idle-provisioned-table")
IndexOnDemand ==
    Input([IndexEv(TRUE, 336, 0, 500, 200, 45) EXCEPT !.mode = "on-demand"],
          FullRates, "unused-secondary-index")
IndexRunning == Input(IndexEv(TRUE, 336, 7, 500, 200, 45), FullRates,
                      "unused-secondary-index")
IndexActiveReads == Input(IndexEv(TRUE, 336, 5, 500, 200, 45), FullRates,
                          "unused-secondary-index")
IndexNegativeReads == Input(IndexEv(TRUE, 336, -1, 500, 200, 45), FullRates,
                            "unused-secondary-index")

IndexInvalidTableReads == Input(
    [IndexEv(TRUE, 336, 0, 500, 200, 45) EXCEPT !.table_reads.units = -1],
    FullRates, "unused-secondary-index")
IndexMissingTableObs == Input(
    [IndexEv(TRUE, 336, 0, 500, 200, 45) EXCEPT !.table_reads.available = FALSE],
    FullRates, "unused-secondary-index")
IndexInvalidNegativeTableReads == Input(
    [IndexEv(TRUE, 336, 0, 500, 200, 45) EXCEPT !.table_reads.units = -3],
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
IndexSecondEvidence ==
    [IndexEv(TRUE, 336, 0, 250, 100, 45) EXCEPT !.index_identity = "gsi-by-status"]
IndexSecondIdentity ==
    BoundInput(IndexSecondEvidence, FullRates, "unused-secondary-index",
               ExpectedBinding("unused-secondary-index", IndexSecondEvidence))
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
TableOtherScope == TableWithBinding(
    [TableBinding EXCEPT !.scope = "aws/999999999999"])
TableWrongResourceScope == TableWithBinding(
    [TableBinding EXCEPT !.scope = "wrong/123456789012"])
TableOtherRef == TableWithBinding(
    [TableBinding EXCEPT !.evidence_ref = EvidenceRef(TableEv(TRUE, 336, 0, 101, 45))])
TableOtherStable == TableWithBinding(
    [TableBinding EXCEPT !.stable_id = "stable-table-v2"])
IndexOtherAccount == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.account = "210987654321"])
IndexOtherRegion == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.region = "us-west-2"])
IndexOtherId == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.id = "ix-other"])
IndexOtherIdentity == IndexWithBinding(
    [IndexBinding EXCEPT !.index_identity = "gsi-by-status"])
IndexOtherSource == IndexWithBinding(
    [IndexBinding EXCEPT !.source = "cur://other",
                           !.stable_id = "stable-index-other-source"])
IndexOtherPeriod == IndexWithBinding([IndexBinding EXCEPT !.period = 21])
IndexOtherScope == IndexWithBinding(
    [IndexBinding EXCEPT !.scope = "aws/999999999999"])
IndexWrongResourceScope == IndexWithBinding(
    [IndexBinding EXCEPT !.scope = "wrong/123456789012"])
IndexOtherRef == IndexWithBinding(
    [IndexBinding EXCEPT !.evidence_ref = EvidenceRef(IndexEv(TRUE, 336, 0, 500, 201, 45))])
IndexOtherStable == IndexWithBinding(
    [IndexBinding EXCEPT !.stable_id = "stable-index-v2"])
IndexOtherKind == IndexWithBinding(
    [IndexBinding EXCEPT !.resource.kind = "AWS::EC2::Volume"])
BindingAdverseInputs ==
     {TableOtherAccount, TableOtherRegion, TableOtherKind, TableOtherId,
     TableOtherSource, TableOtherPeriod, TableOtherScope, TableWrongResourceScope, TableOtherRef, TableOtherStable,
     IndexOtherAccount, IndexOtherRegion, IndexOtherId, IndexOtherSource,
     IndexOtherPeriod, IndexOtherScope, IndexWrongResourceScope, IndexOtherRef, IndexOtherStable, IndexOtherKind,
     IndexOtherIdentity}
BindingCalls ==
    <<TableOtherAccount, TableOtherRegion, TableOtherKind, TableOtherId,
      TableOtherSource, TableOtherPeriod, TableOtherScope, TableWrongResourceScope, TableOtherRef, TableOtherStable,
      IndexOtherAccount, IndexOtherRegion, IndexOtherId, IndexOtherSource,
      IndexOtherPeriod, IndexOtherScope, IndexWrongResourceScope, IndexOtherRef, IndexOtherStable, IndexOtherKind,
      IndexOtherIdentity>>
AllInputs == {TablePriced, TableStale, IndexPriced, TableBoundary, TableBelow, TableAbove,
              TableMissingReads,
              TableNoRate, TableWrongUnit, TableWrongCurrency, TableWrongDate,
              TableInvalidQty, TableActiveReads, TableNegativeReads, TableYoung,
              TableNoObs, TableShortLookback, TableNoLookback, TableInvalidLookback,
              TableOnDemand, IndexOnDemand,
              IndexRunning, IndexActiveReads, IndexNegativeReads,
              IndexInvalidTableReads, IndexMissingTableObs,
              IndexInvalidNegativeTableReads,
              IndexTableIdle, IndexYoung}
             \cup BindingAdverseInputs

MonthlyCost(input) == (input.ev.qty * input.rates.rate) \div 10000

RateTermsValid(input) ==
    /\ input.rates.known
    /\ input.rates.sku # ""
    /\ input.rates.dimension # ""
    /\ input.rates.unit = "ReadCapacityUnit-Hrs"
    /\ input.rates.currency = "USD"
    /\ input.rates.effective
    /\ input.rates.region = input.binding.resource.region

QuoteAuthorityMatches(input) ==
    /\ input.rates.authority.check = input.check
    /\ input.rates.authority.binding = ExpectedBinding(input.check, input.ev)
    /\ input.rates.authority.sku = input.rates.sku
    /\ input.rates.authority.dimension = input.rates.dimension
    /\ input.rates.authority.unit = input.rates.unit
    /\ input.rates.authority.partition = "aws"
    /\ input.rates.currency = "USD"
    /\ input.rates.effective
    /\ input.rates.region = input.binding.resource.region

QuoteValid(input) ==
    /\ RateTermsValid(input)
    /\ QuoteAuthorityMatches(input)

Signal(input) ==
    IF input.check = "idle-provisioned-table"
    THEN IF input.ev.kind # "table" \/ input.ev.mode # "provisioned"
         THEN "not-eligible"
         ELSE IF ~input.ev.observations
         THEN "not-assessed"
         ELSE IF ~input.ev.lookback.available
         THEN "not-assessed"
         ELSE IF input.ev.lookback.hours < input.policy.min_lookback_hours
         THEN "not-assessed"
         ELSE IF ~input.ev.reads.available
         THEN "not-assessed"
         ELSE IF input.ev.reads.units < 0
         THEN "not-assessed"
         ELSE IF input.ev.reads.units > input.policy.idle_read_threshold
         THEN "not-eligible"
         ELSE "eligible"
    ELSE IF input.ev.kind # "index" \/ input.ev.mode # "provisioned"
         THEN "not-eligible"
         ELSE IF ~input.ev.observations
         THEN "not-assessed"
         ELSE IF ~input.ev.lookback.available
         THEN "not-assessed"
         ELSE IF input.ev.lookback.hours < input.policy.min_lookback_hours
         THEN "not-assessed"
         ELSE IF ~input.ev.table_reads.available
         THEN "not-assessed"
         ELSE IF ~input.ev.reads.available
         THEN "not-assessed"
         ELSE IF input.ev.reads.units < 0
                  \/ input.ev.table_reads.units < 0
         THEN "not-assessed"
         ELSE IF input.ev.reads.units > input.policy.idle_read_threshold
         THEN "not-eligible"
         ELSE IF input.ev.table_reads.units <= 0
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

InvalidQuantity(input) ==
    \/ input.ev.age < 0
    \/ input.ev.qty < 0
    \/ (input.ev.reads.available /\ input.ev.reads.units < 0)
    \/ (input.ev.lookback.available /\ input.ev.lookback.hours < 0)
    \/ (input.ev.table_reads.available /\ input.ev.table_reads.units < 0)

PublicBindingMatches(input) ==
    /\ BindingShapeValid(input.binding)
    /\ FullBindingMatches(input.binding, ExpectedBinding(input.check, input.ev))

RawClassify(input) ==
    IF InvalidQuantity(input) THEN "not-assessed"
    ELSE IF Signal(input) = "not-assessed" THEN "not-assessed"
    ELSE IF Signal(input) = "not-eligible" THEN "not-eligible"
    ELSE IF ~EvidenceValid(input) THEN "not-assessed"
    ELSE IF ~RateTermsValid(input) THEN "not-assessed"
    ELSE IF input.ev.age < input.policy.retention_days THEN "not-eligible"
    ELSE IF MonthlyCost(input) <= 0 THEN "below-threshold"
    ELSE IF MonthlyCost(input) < input.policy.savings_threshold THEN "below-threshold"
    ELSE "priced"

RawReason(input) ==
    IF RawClassify(input) = "not-assessed"
    THEN IF InvalidQuantity(input) THEN "invalid-quantity"
         ELSE IF Signal(input) = "not-assessed"
         THEN IF ~input.ev.observations THEN "missing-observation"
              ELSE IF ~input.ev.lookback.available THEN "missing-lookback"
              ELSE IF input.check = "unused-secondary-index"
                       /\ ~input.ev.table_reads.available
              THEN "missing-table-observation"
              ELSE IF ~input.ev.reads.available
              THEN "missing-observation"
              ELSE IF ~RateTermsValid(input) THEN "missing-rate"
              ELSE IF input.ev.lookback.hours < input.policy.min_lookback_hours
              THEN "invalid-observation"
              ELSE "invalid-observation"
         ELSE IF ~EvidenceValid(input) THEN "invalid-evidence"
         ELSE "missing-rate"
    ELSE IF RawClassify(input) = "below-threshold" THEN "below-threshold"
    ELSE IF RawClassify(input) = "not-eligible" THEN "not-eligible"
    ELSE "priced"

ConsumerClassify(input) ==
    IF ~PublicBindingMatches(input) THEN "not-assessed"
    ELSE IF ~input.ev.fresh THEN "not-assessed"
    ELSE IF RawClassify(input) = "not-eligible" THEN "not-eligible"
    ELSE IF ~QuoteValid(input) THEN "not-assessed"
    ELSE RawClassify(input)

ConsumerReason(input) ==
    IF ~PublicBindingMatches(input) THEN "invalid-binding"
    ELSE IF ~input.ev.fresh THEN "stale-evidence"
    ELSE IF RawClassify(input) = "not-eligible" THEN "not-eligible"
    ELSE IF ~QuoteValid(input) THEN "missing-rate"
    ELSE RawReason(input)

ClassifierClassify(input) == RawClassify(input)
Classify(input) == ConsumerClassify(input)

Reason(input) == ConsumerReason(input)

ClassifierSavings(input) ==
    IF ClassifierClassify(input) = "priced" THEN MonthlyCost(input) ELSE 0
PricedSavings(input) ==
    IF Classify(input) = "priced" THEN MonthlyCost(input) ELSE 0

Result(input) == [check |-> input.check, evidence |-> input.ev,
                  binding |-> input.binding, classification |-> ConsumerClassify(input),
                  reason |-> Reason(input), savings |-> PricedSavings(input)]

Publication(input) == [check |-> input.check, evidence |-> input.ev,
                       binding |-> input.binding, savings |-> PricedSavings(input)]

NoResult == [check |-> "none", evidence |-> [kind |-> "none"],
             binding |-> NoBinding, classification |-> "none",
             reason |-> "none", savings |-> 0]

Calls ==
    CASE Scenario = "happy" -> <<TablePriced, IndexPriced>>
      [] Scenario = "recovery" ->
           <<TablePriced, TableNoLookback, IndexPriced, IndexMissingTableObs>>
      [] Scenario = "failure" ->
           <<TablePriced, TableNoRate, TableWrongUnit, TableWrongCurrency,
              TableStale, TableWrongDate, TablePriced, TableNoObs,
              TableMissingReadObservation, TableShortLookback, TableNoLookback,
              TablePriced, TableInvalidQty, TableActiveReads,
              IndexRunning, IndexActiveReads, IndexInvalidTableReads, IndexMissingTableObs,
              TableOnDemand, IndexTableIdle, TableNegativeReads, IndexNegativeReads>>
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
          /\ publication' = IF ConsumerClassify(input) = "priced"
                            THEN <<Publication(input)>> ELSE <<>>
          /\ publication_history' = Append(
                 publication_history,
                 IF ConsumerClassify(input) = "priced"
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
    /\ Classify(IndexActiveReads) = "not-eligible"
    /\ Classify(IndexTableIdle) = "not-eligible"
    /\ Classify(IndexYoung) = "not-eligible"
    /\ Classify(TableMissingReadObservation) = "not-assessed"
    /\ Classify(TableNoObs) = "not-assessed"
    /\ Classify(TablePriced) = "priced"
    /\ Classify(IndexPriced) = "priced"
    /\ ClassifierClassify(TableStale) = "priced"
    /\ Classify(TableStale) = "not-assessed"
    /\ Reason(TableStale) = "stale-evidence"
    /\ ClassifierClassify(UnboundTablePriced) = "priced"
    /\ ClassifierSavings(UnboundTablePriced) = 100
    /\ ~QuoteAuthorityMatches(UnboundTableConsumerInput)
    /\ ConsumerClassify(UnboundTableConsumerInput) = "not-assessed"
    /\ ConsumerReason(UnboundTableConsumerInput) = "missing-rate"
    /\ PricedSavings(UnboundTableConsumerInput) = 0
    /\ Publication(UnboundTableConsumerInput).savings = 0
    /\ \A i \in 1..Len(history) :
        (history[i].classification = "not-eligible" =>
            (Calls[i].check = "idle-provisioned-table" =>
                history[i].evidence.kind = "table")
            /\ (Calls[i].check = "unused-secondary-index" =>
                history[i].evidence.kind = "index"))

ThresholdEitherSide ==
    /\ MonthlyCost(TablePriced) = 100
    /\ MonthlyCost(IndexPriced) = 200
    /\ Classify(TableBoundary) = "priced"
    /\ Classify(TableBelow) = "below-threshold"
    /\ Classify(TableAbove) = "priced"
    /\ PricedSavings(TableBoundary) = 100
    /\ PricedSavings(TableBelow) = 0
    /\ PricedSavings(TableAbove) = 101
    /\ (Scenario = "edge" /\ Len(history) >= 3 =>
        /\ history[1].classification = "priced"
        /\ history[1].savings = 100
        /\ history[2].classification = "priced"
        /\ history[2].savings = 101
        /\ history[3].classification = "below-threshold"
        /\ history[3].savings = 0)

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
    /\ Classify(TableStale) = "not-assessed"
    /\ Reason(TableStale) = "stale-evidence"
    /\ PricedSavings(TableStale) = 0
    /\ Classify(TableNoObs) = "not-assessed"
    /\ Reason(TableNoObs) = "missing-observation"
    /\ Classify(TableMissingReads) = "not-assessed"
    /\ Reason(TableMissingReads) = "missing-observation"
    /\ PricedSavings(TableMissingReads) = 0
    /\ PricedSavings(TableNoObs) = 0
    /\ Classify(TableInvalidQty) = "not-assessed"
    /\ Reason(TableInvalidQty) = "invalid-quantity"
    /\ PricedSavings(TableInvalidQty) = 0
    /\ Classify(TableNegativeReads) = "not-assessed"
    /\ Reason(TableNegativeReads) = "invalid-quantity"
    /\ PricedSavings(TableNegativeReads) = 0
    /\ Classify(TableShortLookback) = "not-assessed"
    /\ Reason(TableShortLookback) = "invalid-observation"
    /\ PricedSavings(TableShortLookback) = 0
    /\ Classify(TableNoLookback) = "not-assessed"
    /\ Reason(TableNoLookback) = "missing-lookback"
    /\ PricedSavings(TableNoLookback) = 0
    /\ Classify(TableInvalidLookback) = "not-assessed"
    /\ Reason(TableInvalidLookback) = "invalid-quantity"
    /\ PricedSavings(TableInvalidLookback) = 0
    /\ Classify(IndexInvalidTableReads) = "not-assessed"
    /\ Reason(IndexInvalidTableReads) = "invalid-quantity"
    /\ PricedSavings(IndexInvalidTableReads) = 0
    /\ Classify(IndexNegativeReads) = "not-assessed"
    /\ Reason(IndexNegativeReads) = "invalid-quantity"
    /\ PricedSavings(IndexNegativeReads) = 0
    /\ Classify(IndexMissingTableObs) = "not-assessed"
    /\ Reason(IndexMissingTableObs) = "missing-table-observation"
    /\ PricedSavings(IndexMissingTableObs) = 0
    /\ Classify(IndexInvalidNegativeTableReads) = "not-assessed"
    /\ Reason(IndexInvalidNegativeTableReads) = "invalid-quantity"
    /\ PricedSavings(IndexInvalidNegativeTableReads) = 0
    /\ \A i \in 1..Len(history) :
        (history[i].classification = "not-assessed" =>
            /\ history[i].savings = 0
            /\ publication_history[i] = <<>>)

BindingIdentityIsolated ==
    /\ FullBindingMatches(TablePriced.binding, TableBinding)
    /\ FullBindingMatches(IndexPriced.binding, IndexBinding)
    /\ FullBindingMatches(IndexSecondIdentity.binding,
                          ExpectedBinding(IndexSecondIdentity.check,
                                          IndexSecondIdentity.ev))
    /\ Classify(IndexPriced) = "priced"
    /\ Classify(IndexSecondIdentity) = "priced"
    /\ IndexPriced.binding.resource = IndexSecondIdentity.binding.resource
    /\ IndexPriced.binding.index_identity # IndexSecondIdentity.binding.index_identity
    /\ IndexPriced.binding.evidence_ref # IndexSecondIdentity.binding.evidence_ref
    /\ IndexPriced.binding.index_identity = IndexPriced.ev.index_identity
    /\ IndexSecondIdentity.binding.index_identity = IndexSecondIdentity.ev.index_identity
    /\ \A input \in BindingAdverseInputs :
        /\ EvidenceValid(input)
        /\ ~PublicBindingMatches(input)
        /\ Classify(input) = "not-assessed"
        /\ Reason(input) = "invalid-binding"
        /\ PricedSavings(input) = 0
        /\ Result(input).binding = input.binding
        /\ Publication(input).binding = input.binding
    /\ (Scenario = "binding" =>
        \A i \in 1..Len(history) :
            /\ history[i].classification = "not-assessed"
            /\ history[i].reason = "invalid-binding"
            /\ history[i].savings = 0
            /\ publication_history[i] = <<>>)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ Len(publication_history) = Len(history)
    /\ \A i \in 1..Len(history) :
        /\ history[i] = Result(Calls[i])
        /\ publication_history[i] =
             IF ConsumerClassify(Calls[i]) = "priced"
             THEN <<Publication(Calls[i])>> ELSE <<>>
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])
    /\ (Scenario = "recovery" =>
        \A i \in 2..Len(history) :
            (history[i - 1].classification = "priced"
                /\ history[i].classification = "not-assessed" =>
                    /\ history[i].savings = 0
                    /\ publication_history[i] = <<>>
                    /\ (i = Len(history) =>
                        /\ consumer_result = history[i]
                        /\ publication = <<>>)))
    /\ \A i \in 2..Len(history) :
        (history[i - 1].classification = "priced"
            /\ history[i].classification = "not-assessed" =>
                history[i].savings = 0
                /\ publication_history[i] = <<>>)

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ \A i \in 1..Len(history) :
        (history[i].classification = "not-assessed" =>
            /\ history[i].savings = 0
            /\ publication_history[i] = <<>>)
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
    /\ Len(history) = 22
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
    /\ history[5] = Result(TableStale)
    /\ history[5].classification = "not-assessed"
    /\ history[5].reason = "stale-evidence"
    /\ history[5].savings = 0
    /\ publication_history[5] = <<>>
    /\ history[6] = Result(TableWrongDate)
    /\ history[6].classification = "not-assessed"
    /\ history[6].reason = "missing-rate"
    /\ history[6].savings = 0
    /\ publication_history[6] = <<>>
    /\ history[7] = Result(TablePriced)
    /\ history[7].classification = "priced"
    /\ history[7].savings = 100
    /\ publication_history[7] = <<Publication(TablePriced)>>
    /\ history[8].classification = "not-assessed"
    /\ history[8].reason = "missing-observation"
    /\ history[8].savings = 0
    /\ history[9].classification = "not-assessed"
    /\ history[9].reason = "missing-observation"
    /\ history[9].savings = 0
    /\ history[10].classification = "not-assessed"
    /\ history[10].reason = "invalid-observation"
    /\ history[10].savings = 0
    /\ history[11].classification = "not-assessed"
    /\ history[11].reason = "missing-lookback"
    /\ history[11].savings = 0
    /\ history[12] = Result(TablePriced)
    /\ history[12].classification = "priced"
    /\ history[12].savings = 100
    /\ publication_history[12] = <<Publication(TablePriced)>>
    /\ history[13].classification = "not-assessed"
    /\ history[13].reason = "invalid-quantity"
    /\ history[13].savings = 0
    /\ history[14].classification = "not-eligible"
    /\ history[15].classification = "not-eligible"
    /\ history[16].classification = "not-eligible"
    /\ history[17].classification = "not-assessed"
    /\ history[17].reason = "invalid-quantity"
    /\ history[17].savings = 0
    /\ history[18].classification = "not-assessed"
    /\ history[18].reason = "missing-table-observation"
    /\ history[18].savings = 0
    /\ publication_history[18] = <<>>
    /\ history[19].classification = "not-eligible"
    /\ history[20].classification = "not-eligible"
    /\ history[21].classification = "not-assessed"
    /\ history[21].reason = "invalid-quantity"
    /\ history[21].savings = 0
    /\ publication_history[21] = <<>>
    /\ history[22].classification = "not-assessed"
    /\ history[22].reason = "invalid-quantity"
    /\ history[22].savings = 0
    /\ publication_history[22] = <<>>
    /\ public_result = history[22]
    /\ consumer_result = history[22]
    /\ publication = <<>>
RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(TablePriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ publication_history[1] = <<Publication(TablePriced)>>
    /\ history[2] = Result(TableNoLookback)
    /\ history[2].reason = "missing-lookback"
    /\ history[2].savings = 0
    /\ publication_history[2] = <<>>
    /\ history[3] = Result(IndexPriced)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 200
    /\ publication_history[3] = <<Publication(IndexPriced)>>
    /\ history[4] = Result(IndexMissingTableObs)
    /\ history[4].reason = "missing-table-observation"
    /\ history[4].savings = 0
    /\ publication_history[4] = <<>>
    /\ public_result = history[4]
    /\ consumer_result = history[4]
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

NotReachedHappy == (Scenario # "happy") \/ ~HappyWitness
NotReachedFailure == (Scenario # "failure") \/ ~FailureWitness
NotReachedEdge == (Scenario # "edge") \/ ~EdgeWitness
NotReachedBinding == (Scenario # "binding") \/ ~BindingWitness
NotReachedOnDemand == (Scenario # "ondemand") \/ ~OnDemandIndexWitness
NotReachedRecovery == (Scenario # "recovery") \/ ~RecoveryWitness
====
