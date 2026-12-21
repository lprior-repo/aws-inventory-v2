---- MODULE AssessmentWcloudwatch02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "debug-recovery", "scoped-batch"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcloudwatch02"
\* This finite model abstracts a successful typed quote as a USD GB-Mo rate;
\* concrete PriceIndex provenance, freshness and item binding stay in runtime tests.
CurInputID == "aws-inventory-v2-aiwcloudwatch01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"cloudwatch.old_debug_retention", "cloudwatch.duplicate_ingestion"}
Tags == {"debug", "production", "staging", "missing"}
Coverages == {"complete", "partial", "missing"}
ReplicationStates == {"confirmed-not-replicated", "intentional", "unknown"}
MissingRate == -1
MissingObservation == -1
PriceQuotes == {"missing", "USD", "EUR", "wrong-unit", "wrong-sku", "wrong-dimension", "stale", "unpublished", "future"}
RateDomain == {MissingRate, 3, 4, 5}
DebugThresholdDays == 30
DuplicateMinDestinations == 2
GroupSentinel == 1000000

DebugEv(tag, age, bytes, gb) ==
    [kind |-> "debug", tag |-> tag, age |-> age, bytes |-> bytes, gb |-> gb]
Dest(id, fp, billed, period, gb) ==
    [id |-> id, fp |-> fp, billed |-> billed, period |-> period, gb |-> gb]
DupConfirmedEv(period, coverage, dests) ==
    [kind |-> "dup", period |-> period, coverage |-> coverage,
     replication |-> "confirmed-not-replicated", dests |-> dests]
DupRepEv(period, coverage, dests, replication) ==
    [kind |-> "dup", period |-> period, coverage |-> coverage,
     replication |-> replication, dests |-> dests]
MissingEv ==
    [kind |-> "missing"]

DebugInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "USD"]
DebugUnpricedInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "EUR"]
DebugEurInput ==
    [check |-> "cloudwatch.old_debug_retention",
             ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "EUR", outputCurrency |-> "EUR"]
DebugUsdOutputEurQuoteInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3,
     quote |-> "EUR", outputCurrency |-> "USD"]
DebugWrongUnitInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "wrong-unit"]
DebugWrongSkuInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "wrong-sku"]
DebugWrongDimensionInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "wrong-dimension"]
DebugStaleInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "stale"]
DebugUnpublishedInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "unpublished"]
DebugFutureInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "future"]
DebugBoundaryInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 30, 500, 2), rate |-> 3, quote |-> "USD"]
DebugMissingAgeInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", MissingObservation, 500, 2), rate |-> 3, quote |-> "USD"]
DebugMissingTagInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("missing", 31, 500, 2), rate |-> 3, quote |-> "USD"]
DebugProductionInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("production", 31, 500, 2), rate |-> 3, quote |-> "USD"]
DebugMissingRateInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> MissingRate, quote |-> "USD"]
DebugInvalidAgeInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", -1, 500, 2), rate |-> 3, quote |-> "USD"]
DupInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupSingleInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", <<Dest(1, 7, TRUE, 100, 2)>>),
     rate |-> 4, quote |-> "USD"]
DupDistinctFpInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 8, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupDifferentPeriodInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 99, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupUnbilledInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, FALSE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupMissingPeriodInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(MissingObservation, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupPartialCoverageInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "partial",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupMissingRateInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> MissingRate, quote |-> "USD"]
DupIntentionalReplicationInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupRepEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>, "intentional"),
     rate |-> 4, quote |-> "USD"]
DupUnknownReplicationInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupRepEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>, "unknown"),
     rate |-> 4, quote |-> "USD"]
DupThreeCopiesInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 100, 3),
               Dest(3, 7, TRUE, 100, 1)>>),
     rate |-> 5, quote |-> "USD"]
DupDuplicateGroupInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 100, 1),
               Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 5, quote |-> "USD"]
DupCrossMatchInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 99, 1),
               Dest(2, 8, TRUE, 100, 1)>>),
     rate |-> 5, quote |-> "USD"]
CrossDebugUnderDupInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 4, quote |-> "USD"]
CrossMatchedBatchInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     findingCheck |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 99, 1),
               Dest(3, 7, TRUE, 100, 1)>>),
     rate |-> 5, quote |-> "USD"]

CrossStaleBatchInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     findingCheck |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 100, 1),
               Dest(2, 7, TRUE, 100, 4)>>),
     rate |-> 5, quote |-> "USD"]

CrossBoundFindingInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     findingCheck |-> "cloudwatch.old_debug_retention",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]

CrossDupUnderDebugInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DupConfirmedEv(100, "complete",
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]

AllInputs ==
    {DebugInput, DebugBoundaryInput, DebugMissingAgeInput, DebugMissingTagInput,
     DebugProductionInput, DebugMissingRateInput, DebugInvalidAgeInput,
     DupInput, DupSingleInput, DupDistinctFpInput, DupDifferentPeriodInput,
     DupUnbilledInput, DupMissingPeriodInput, DupPartialCoverageInput,
     DupMissingRateInput, DupIntentionalReplicationInput,
     DupUnknownReplicationInput, DupThreeCopiesInput, DupDuplicateGroupInput,
     DupCrossMatchInput, DebugUnpricedInput, DebugEurInput,
     DebugUsdOutputEurQuoteInput, DebugWrongUnitInput,
     DebugWrongSkuInput, DebugWrongDimensionInput, DebugStaleInput, DebugUnpublishedInput,
     DebugFutureInput,
     CrossDebugUnderDupInput,
     CrossDupUnderDebugInput, CrossBoundFindingInput, CrossStaleBatchInput,
     CrossMatchedBatchInput}

Matches(d, period) ==
    d.fp = 7 /\ d.billed /\ d.period = period

Matching(ev) ==
    IF ev.period = MissingObservation
    THEN <<>>
    ELSE SelectSeq(ev.dests, LAMBDA d : Matches(d, ev.period))

MatchingCount(ev) == Len(Matching(ev))

DuplicateGroupIds(ev) ==
    Cardinality({d.id : d \in Range(Matching(ev))}) # MatchingCount(ev)

RECURSIVE SumGb(_, _)
SumGb(s, i) ==
    IF i > Len(s) THEN 0
    ELSE s[i].gb + SumGb(s, i + 1)

MatchingGb(ev) ==
    IF ev.period = MissingObservation THEN 0 ELSE SumGb(Matching(ev), 1)

RECURSIVE MinGroup(_, _, _)
MinGroup(s, i, cur) ==
    IF i > Len(s) THEN cur
    ELSE IF s[i].id < cur THEN MinGroup(s, i + 1, s[i].id)
    ELSE MinGroup(s, i + 1, cur)

PrimaryId(ev) == MinGroup(Matching(ev), 1, GroupSentinel)

RECURSIVE GbOfGroup(_, _, _, _)
GbOfGroup(s, i, gid, acc) ==
    IF i > Len(s) THEN acc
    ELSE IF s[i].id = gid THEN GbOfGroup(s, i + 1, gid, acc + s[i].gb)
    ELSE GbOfGroup(s, i + 1, gid, acc)

PrimaryGb(ev) == GbOfGroup(Matching(ev), 1, PrimaryId(ev), 0)

IncrementalGb(ev) == MatchingGb(ev) - PrimaryGb(ev)

Classify(input) ==
    IF ("findingCheck" \in DOMAIN input /\ input.findingCheck # input.check)
    THEN "unbound"
    ELSE IF (input.check \notin Checks
             \/ (input.check = "cloudwatch.old_debug_retention" /\ input.ev.kind = "dup")
             \/ (input.check = "cloudwatch.duplicate_ingestion" /\ input.ev.kind = "debug"))
    THEN "not-eligible"
    ELSE CASE input.ev.kind = "debug" ->
            IF input.ev.tag = "missing" THEN "not-assessed"
            ELSE IF input.ev.tag # "debug" THEN "not-eligible"
            ELSE IF input.ev.age = MissingObservation THEN "not-assessed"
            ELSE IF input.ev.age < 0 THEN "not-assessed"
            ELSE IF input.ev.age <= DebugThresholdDays THEN "below-threshold"
            ELSE IF input.ev.bytes = MissingObservation THEN "not-assessed"
            ELSE IF input.ev.bytes < 0 THEN "not-assessed"
            ELSE IF input.ev.bytes = 0 THEN "below-threshold"
            ELSE IF input.ev.gb = MissingObservation THEN "not-assessed"
            ELSE IF input.ev.gb < 0 THEN "not-assessed"
            ELSE IF input.rate = MissingRate THEN "not-assessed"
            ELSE IF input.rate < 0 THEN "not-assessed"
            ELSE IF input.ev.gb = 0 THEN "hygiene-only"
            ELSE IF input.quote \in {"unpublished", "future"} THEN "not-assessed"
            ELSE IF input.quote # "USD" THEN "not-assessed"
             ELSE "priced"
      [] input.ev.kind = "dup" ->
            IF input.ev.replication = "intentional" THEN "not-assessed"
            ELSE IF input.ev.replication = "unknown" THEN "not-assessed"
            ELSE IF input.ev.period = MissingObservation THEN "not-assessed"
            ELSE IF input.ev.coverage # "complete" THEN "not-assessed"
            ELSE IF MatchingCount(input.ev) < DuplicateMinDestinations THEN "below-threshold"
            ELSE IF DuplicateGroupIds(input.ev) THEN "not-assessed"
            ELSE IF MatchingGb(input.ev) < 0 THEN "not-assessed"
            ELSE IF input.rate = MissingRate THEN "not-assessed"
            ELSE IF input.rate < 0 THEN "not-assessed"
            ELSE IF IncrementalGb(input.ev) = 0 THEN "hygiene-only"
            ELSE IF input.quote \in {"unpublished", "future"} THEN "not-assessed"
            ELSE IF input.quote # "USD" THEN "not-assessed"
             ELSE "priced"
      [] OTHER -> "not-assessed"

CheckOf(input) == input.check

PricedComponent(input) ==
    CASE Classify(input) = "priced" ->
            IF input.ev.kind = "debug"
            THEN [id |-> input.check, quantity |-> input.ev.gb * input.rate,
                  currency |-> input.quote]
            ELSE [id |-> input.check,
                  quantity |-> IncrementalGb(input.ev) * input.rate,
                  currency |-> input.quote]
      [] OTHER -> [id |-> "", quantity |-> 0, currency |-> ""]

Result(input) ==
    [classification |-> Classify(input),
     check |-> CheckOf(input),
     component |-> PricedComponent(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     check |-> "",
     component |-> [id |-> "", quantity |-> 0, currency |-> ""],
     input |-> [check |-> "", ev |-> MissingEv, rate |-> MissingRate, quote |-> "USD"]]

Calls ==
    CASE Scenario = "happy" -> <<DebugInput, DupInput>>
      [] Scenario = "failure" -> <<DebugInput, DebugMissingAgeInput, DebugUnpricedInput>>
      [] Scenario = "edge" -> <<DebugBoundaryInput, DupSingleInput>>
      [] Scenario = "recovery" -> <<DupInput, DupIntentionalReplicationInput, DupUnknownReplicationInput, DupDuplicateGroupInput, DupInput>>
      [] Scenario = "debug-recovery" -> <<DebugInput, DebugMissingAgeInput, DebugInput>>
      [] Scenario = "scoped-batch" -> <<DebugInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.component>>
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
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<[id |-> c, quantity |-> n, currency |-> m]>> :
                          c \in Checks, n \in 0..1000, m \in {"USD", "EUR"}} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.rate \in RateDomain
         /\ input.quote \in PriceQuotes
         /\ ("findingCheck" \in DOMAIN input => input.findingCheck \in Checks)
         /\ ("outputCurrency" \in DOMAIN input => input.outputCurrency \in {"USD", "EUR"})
         /\ (input.ev.kind = "debug" =>
               /\ input.ev.tag \in Tags
               /\ input.ev.age \in {MissingObservation} \cup -1..1000
               /\ input.ev.bytes \in {MissingObservation} \cup 0..100000
               /\ input.ev.gb \in {MissingObservation} \cup 0..1000)
         /\ (input.ev.kind = "dup" =>
               /\ input.ev.period \in {MissingObservation} \cup 0..1000
               /\ input.ev.coverage \in Coverages
               /\ input.ev.replication \in ReplicationStates)

DebugThresholdEitherSide ==
    \A age \in 0..1000 :
        LET input ==
            [check |-> "cloudwatch.old_debug_retention",
             ev |-> DebugEv("debug", age, 500, 2), rate |-> 3, quote |-> "USD"]
        IN (Classify(input) = "priced" <=> age > DebugThresholdDays)
           /\ (Classify(input) = "below-threshold" <=> age <= DebugThresholdDays)
    /\ Classify(DebugBoundaryInput) = "below-threshold"
    /\ Classify(DebugInput) = "priced"
    /\ PricedComponent(DebugInput).quantity = 6
    /\ Classify(DebugUnpricedInput) = "not-assessed"
    /\ PricedComponent(DebugUnpricedInput).quantity = 0
    /\ Classify(DebugEurInput) = "not-assessed"
    /\ Classify(DebugUsdOutputEurQuoteInput) = "not-assessed"
    /\ PricedComponent(DebugUsdOutputEurQuoteInput).quantity = 0
    /\ PricedComponent(DebugEurInput).quantity = 0
    /\ PricedComponent(DebugEurInput).currency = ""
    /\ Classify(DebugWrongUnitInput) = "not-assessed"
    /\ Classify(DebugWrongSkuInput) = "not-assessed"
    /\ Classify(DebugWrongDimensionInput) = "not-assessed"
    /\ Classify(DebugStaleInput) = "not-assessed"
    /\ Classify(DebugUnpublishedInput) = "not-assessed"
    /\ Classify(DebugFutureInput) = "not-assessed"
    /\ PricedComponent(DebugWrongUnitInput).quantity = 0
    /\ PricedComponent(DebugWrongSkuInput).quantity = 0
    /\ PricedComponent(DebugWrongDimensionInput).quantity = 0
    /\ PricedComponent(DebugStaleInput).quantity = 0
    /\ PricedComponent(DebugUnpublishedInput).quantity = 0
    /\ PricedComponent(DebugFutureInput).quantity = 0

DuplicateThresholdEitherSide ==
    /\ Classify(DupSingleInput) = "below-threshold"
    /\ Classify(DupInput) = "priced"
    /\ Classify(DupDistinctFpInput) = "below-threshold"
    /\ Classify(DupDifferentPeriodInput) = "below-threshold"
    /\ Classify(DupUnbilledInput) = "below-threshold"
    /\ PricedComponent(DupInput).quantity = 4
    /\ PricedComponent(DupThreeCopiesInput).quantity = 20
    /\ DuplicateGroupIds(DupDuplicateGroupInput.ev)
    /\ Classify(DupDuplicateGroupInput) = "not-assessed"
    /\ PricedComponent(DupDuplicateGroupInput).quantity = 0
    /\ Classify(DupIntentionalReplicationInput) = "not-assessed"
    /\ PricedComponent(DupIntentionalReplicationInput).quantity = 0
    /\ Classify(DupUnknownReplicationInput) = "not-assessed"
    /\ PricedComponent(DupUnknownReplicationInput).quantity = 0
    /\ Classify(CrossStaleBatchInput) = "not-assessed"
    /\ PricedComponent(CrossStaleBatchInput).quantity = 0
    /\ DuplicateGroupIds(DupCrossMatchInput.ev) = FALSE
    /\ Classify(DupCrossMatchInput) = "below-threshold"
    /\ PricedComponent(DupCrossMatchInput).quantity = 0
    /\ Classify(CrossMatchedBatchInput) = "below-threshold"
    /\ PricedComponent(CrossMatchedBatchInput).quantity = 0
    /\ MatchingCount(DupInput.ev) = 2
    /\ IncrementalGb(DupInput.ev) = 1

EligibilityIsolatesCheck ==
    /\ Classify(CrossDebugUnderDupInput) = "not-eligible"
    /\ Classify(CrossDupUnderDebugInput) = "not-eligible"
    /\ Classify(CrossBoundFindingInput) = "unbound"
    /\ PricedComponent(CrossBoundFindingInput).quantity = 0
    /\ Classify(CrossStaleBatchInput) = "not-assessed"
    /\ PricedComponent(CrossStaleBatchInput).quantity = 0
    /\ Classify(DebugProductionInput) = "not-eligible"
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" =>
            PricedComponent(input).id = input.check)

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs :
         (Classify(input) \in {"not-assessed", "not-eligible", "below-threshold", "hygiene-only", "unbound"}
          => PricedComponent(input).quantity = 0)
    /\ Classify(DebugMissingAgeInput) = "not-assessed"
    /\ Classify(DebugMissingTagInput) = "not-assessed"
    /\ Classify(DebugMissingRateInput) = "not-assessed"
    /\ Classify(DebugInvalidAgeInput) = "not-assessed"
    /\ Classify(DupMissingPeriodInput) = "not-assessed"
    /\ Classify(DupPartialCoverageInput) = "not-assessed"
    /\ Classify(DupMissingRateInput) = "not-assessed"
    /\ PricedComponent(DebugMissingAgeInput).quantity = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "unbound" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "hygiene-only" => publication = <<>>)
    /\ (public_result.classification = "priced"
        => publication = <<public_result.component>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(DebugInput)
    /\ history[1].classification = "priced"
    /\ history[1].component.id = "cloudwatch.old_debug_retention"
    /\ history[1].component.quantity = 6
    /\ history[2] = Result(DupInput)
    /\ history[2].classification = "priced"
    /\ history[2].component.id = "cloudwatch.duplicate_ingestion"
    /\ history[2].component.quantity = 4
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<[id |-> "cloudwatch.duplicate_ingestion", quantity |-> 4, currency |-> "USD"]>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(DebugInput)
    /\ history[1].classification = "priced"
    /\ history[1].component.quantity = 6
    /\ history[2] = Result(DebugMissingAgeInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].component.quantity = 0
    /\ history[3] = Result(DebugUnpricedInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].component.quantity = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

DebugRecoveryWitness ==
    /\ Scenario = "debug-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(DebugInput)
    /\ history[1].classification = "priced"
    /\ history[1].component.id = "cloudwatch.old_debug_retention"
    /\ history[1].component.quantity = 6
    /\ history[2] = Result(DebugMissingAgeInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].component.id = ""
    /\ history[2].component.quantity = 0
    /\ history[3] = Result(DebugInput)
    /\ history[3].classification = "priced"
    /\ history[3].component.id = "cloudwatch.old_debug_retention"
    /\ history[3].component.quantity = 6
    /\ consumer_result = history[3]
    /\ public_result = history[3]
    /\ publication = <<[id |-> "cloudwatch.old_debug_retention", quantity |-> 6, currency |-> "USD"]>>

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Result(DupInput)
    /\ history[1].classification = "priced"
    /\ history[1].component.quantity = 4
    /\ history[2] = Result(DupIntentionalReplicationInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].component.quantity = 0
    /\ history[3] = Result(DupUnknownReplicationInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].component.quantity = 0
    /\ history[4] = Result(DupDuplicateGroupInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].component.quantity = 0
    /\ history[5] = Result(DupInput)
    /\ history[5].classification = "priced"
    /\ history[5].component.quantity = 4
    /\ consumer_result = history[5]
    /\ public_result = history[5]
    /\ publication = <<[id |-> "cloudwatch.duplicate_ingestion", quantity |-> 4, currency |-> "USD"]>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(DebugBoundaryInput)
    /\ history[1].classification = "below-threshold"
    /\ history[1].component.quantity = 0
    /\ history[2] = Result(DupSingleInput)
    /\ history[2].classification = "below-threshold"
    /\ history[2].component.quantity = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>


ScopedFinding(id, period, provenance) ==
    [stableId |-> id, period |-> period, provenance |-> provenance]

ScopedCandidate(resource, finding, classification, amount, current) ==
    [resource |-> resource, subject |-> "shared-log-group",
     check |-> "cloudwatch.old_debug_retention", finding |-> finding, rank |-> 1,
     classification |-> classification, amount |-> amount, current |-> current]

ScopedBatchKey(candidate) == <<candidate.check, candidate.subject, candidate.resource>>

ScopedSameOutcome(left, right) ==
    left.finding = right.finding /\ left.rank = right.rank
    /\ left.classification = right.classification /\ left.amount = right.amount

RECURSIVE EncodeScopedBatch(_, _, _)
EncodeScopedBatch(candidates, seen, rows) ==
    IF Len(candidates) = 0
    THEN [status |-> "ok", rows |-> rows]
    ELSE LET candidate == Head(candidates)
             rest == Tail(candidates)
             previous == SelectSeq(seen,
                 LAMBDA p : ScopedBatchKey(p) = ScopedBatchKey(candidate))
         IN IF ~candidate.current
            THEN EncodeScopedBatch(rest, seen, rows)
            ELSE IF Len(previous) > 0
                 THEN IF ScopedSameOutcome(previous[1], candidate)
                      THEN EncodeScopedBatch(rest, seen, rows)
                      ELSE [status |-> "conflict", rows |-> <<>>]
                 ELSE LET nextRows ==
                          IF candidate.classification \in {"priced", "not-assessed"}
                          THEN Append(rows, candidate)
                          ELSE rows
                      IN EncodeScopedBatch(rest, Append(seen, candidate), nextRows)

ScopedBatch(candidates) == EncodeScopedBatch(candidates, <<>>, <<>>)

ScopedFindingA == ScopedFinding("finding-a", 41, "provenance-a")
ScopedFindingB == ScopedFinding("finding-b", 42, "provenance-b")
ScopedFindingBRecovery == ScopedFinding("finding-b-recovered", 43, "provenance-b-recovered")
ScopedFirst ==
    ScopedCandidate("123456789012/us-east-1/shared-log-group",
        ScopedFindingA, "priced", "6", TRUE)
ScopedFirstConflict ==
    ScopedCandidate("123456789012/us-east-1/shared-log-group",
        ScopedFindingA, "priced", "9", TRUE)
ScopedSecond ==
    ScopedCandidate("210987654321/us-east-1/shared-log-group",
        ScopedFindingB, "priced", "9", TRUE)
ScopedAdverse ==
    ScopedCandidate("210987654321/us-east-1/shared-log-group",
        ScopedFindingB, "not-assessed", "", TRUE)
ScopedStaleAdverse ==
    ScopedCandidate("210987654321/us-east-1/shared-log-group",
        ScopedFindingB, "not-assessed", "", FALSE)
ScopedSecondRecovery ==
    ScopedCandidate("210987654321/us-east-1/shared-log-group",
        ScopedFindingBRecovery, "priced", "9", TRUE)

ScopedBatchWitness ==
    LET initial == ScopedBatch(<<ScopedFirst, ScopedSecond>>)
        replay == ScopedBatch(<<ScopedFirst, ScopedSecond, ScopedFirst, ScopedSecond>>)
        forward == ScopedBatch(<<ScopedFirst, ScopedFirstConflict>>)
        reversed == ScopedBatch(<<ScopedFirstConflict, ScopedFirst>>)
        adverse == ScopedBatch(<<ScopedAdverse>>)
        stale == ScopedBatch(<<ScopedStaleAdverse>>)
        recovery == ScopedBatch(<<ScopedFirst, ScopedSecondRecovery>>)
    IN ScopedBatchKey(ScopedFirst) # ScopedBatchKey(ScopedSecond)
       /\ initial.status = "ok" /\ Len(initial.rows) = 2
       /\ initial.rows[1].resource # initial.rows[2].resource
       /\ replay.status = "ok" /\ replay.rows = initial.rows
       /\ forward.status = "conflict" /\ reversed.status = "conflict"
       /\ adverse.status = "ok" /\ Len(adverse.rows) = 1
       /\ adverse.rows[1].classification = "not-assessed"
       /\ stale.status = "ok" /\ stale.rows = <<>>
       /\ recovery.status = "ok" /\ Len(recovery.rows) = 2
       /\ recovery.rows[2].classification = "priced"
       /\ recovery.rows[2].finding = ScopedFindingBRecovery

NotReachedScopedBatch == ~ScopedBatchWitness

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedDebugRecovery == ~DebugRecoveryWitness
====
