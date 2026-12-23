---- MODULE AssessmentWcloudwatch02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "debug-recovery", "protection-exclusion", "scoped-batch"}
LegacyScenarios == Scenarios \ {"scoped-batch"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcloudwatch02"
CurInputID == "aws-inventory-v2-aiwcloudwatch01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"cloudwatch.old_debug_retention", "cloudwatch.duplicate_ingestion"}
Tags == {"debug", "production", "staging", "missing"}
Coverages == {"complete", "partial", "missing"}
ReplicationStates == {"confirmed-not-replicated", "intentional", "unknown"}
MissingRate == -1
MissingObservation == -1
PriceQuotes == {"missing", "USD", "EUR", "wrong-region", "wrong-unit", "wrong-sku", "missing-sku", "wrong-dimension", "wrong-service", "wrong-term", "stale", "unpublished", "future"}
RateDomain == {MissingRate, 1, 3, 4, 5}

RECURSIVE QuoteFor(_, _)

QuoteFor(label, rate) ==
    [currency |-> CASE label = "USD" -> "USD"
                    [] label = "EUR" -> "EUR"
                    [] OTHER -> "USD",
     currencyMatchesLabel |-> label \in {"USD", "EUR"},
     quoteExists |-> label # "missing",
     regionMatches |-> label # "wrong-region",
     unitMatches |-> label # "wrong-unit",
     skuMatches |-> label \notin {"wrong-sku", "missing-sku"},
     dimensionMatches |-> label # "wrong-dimension",
     serviceMatches |-> label # "wrong-service",
     termMatches |-> label # "wrong-term",
     published |-> label # "unpublished",
     fresh |-> label # "stale",
     effective |-> label # "future",
     rate |-> rate]

QuoteOf(input) == QuoteFor(input.quote, input.rate)

ValidUsdQuote(q, rate) ==
    /\ q.quoteExists
    /\ q.currencyMatchesLabel
    /\ q.currency = "USD"
    /\ q.regionMatches
    /\ q.unitMatches
    /\ q.skuMatches
    /\ q.dimensionMatches
    /\ q.serviceMatches
    /\ q.termMatches
    /\ q.published
    /\ q.fresh
    /\ q.effective
    /\ q.rate = rate
DebugThresholdDays == 30
DuplicateMinDestinations == 2
GroupSentinel == 1000000

DebugEv(tag, age, bytes, gb) ==
    [kind |-> "debug", tag |-> tag, retention |-> "eligible",
     age |-> age, bytes |-> bytes, gb |-> gb]
DestBytes(id, fp, billed, period, ingestedBytes, gb) ==
    [id |-> id, fp |-> fp, billed |-> billed, period |-> period,
     ingestedBytes |-> ingestedBytes, gb |-> gb]
Dest(id, fp, billed, period, gb) ==
    DestBytes(id, fp, billed, period, 1000, gb)
DupConfirmedEv(period, coverage, primary, dests) ==
    [kind |-> "dup", period |-> period, primary |-> primary,
     coverage |-> coverage, replication |-> "confirmed-not-replicated", dests |-> dests]
DupRepEv(period, coverage, primary, dests, replication) ==
    [kind |-> "dup", period |-> period, primary |-> primary,
     coverage |-> coverage, replication |-> replication, dests |-> dests]
MissingEv ==
    [kind |-> "missing"]

DebugInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "USD"]
DebugUnpricedInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "EUR"]
DebugMissingQuoteInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "missing"]
DebugEurInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "EUR",
     outputCurrency |-> "EUR"]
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
DebugMissingSkuInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "missing-sku"]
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
DebugWrongRegionInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "wrong-region"]
DebugWrongServiceInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "wrong-service"]
DebugWrongTermInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> 3, quote |-> "wrong-term"]
DebugMissingAgeInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", MissingObservation, 500, 2), rate |-> 3, quote |-> "USD"]
DebugMissingTagInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("missing", 31, 500, 2), rate |-> 3, quote |-> "USD"]
DebugProductionInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("production", 31, 500, 2), rate |-> 3, quote |-> "USD"]
DebugActiveRetentionInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> [DebugEv("debug", 31, 500, 2) EXCEPT !.retention = "active"],
     rate |-> 3, quote |-> "USD"]
DebugSecurityExceptionInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> [DebugEv("debug", 31, 500, 2) EXCEPT !.retention = "exception"],
     rate |-> 3, quote |-> "USD"]
DebugUnknownRetentionInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> [DebugEv("debug", 31, 500, 2) EXCEPT !.retention = "unknown"],
     rate |-> 3, quote |-> "USD"]
DebugMissingRateInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", 31, 500, 2), rate |-> MissingRate, quote |-> "USD"]
DebugInvalidAgeInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", -1, 500, 2), rate |-> 3, quote |-> "USD"]
DupInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupMissingPrimaryInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", -1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupWrongPrimaryInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 2,
             <<Dest(1, 7, TRUE, 100, 8), Dest(2, 7, TRUE, 100, 2)>>),
     rate |-> 1, quote |-> "USD"]
DupSingleInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1, <<Dest(1, 7, TRUE, 100, 2)>>),
     rate |-> 4, quote |-> "USD"]
DupZeroBytesInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<DestBytes(1, 7, TRUE, 100, 0, 0),
               DestBytes(2, 7, TRUE, 100, 0, 0)>>),
     rate |-> 4, quote |-> "USD"]
DupZeroBytesConflictInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<DestBytes(1, 7, TRUE, 100, 0, 2),
               DestBytes(2, 7, TRUE, 100, 0, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupDistinctFpInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 8, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupDifferentPeriodInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 99, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupUnbilledInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, FALSE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupMissingPeriodInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(MissingObservation, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupPartialCoverageInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "partial", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]
DupMissingRateInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> MissingRate, quote |-> "USD"]
DupIntentionalReplicationInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupRepEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>, "intentional"),
     rate |-> 4, quote |-> "USD"]
DupUnknownReplicationInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupRepEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>, "unknown"),
     rate |-> 4, quote |-> "USD"]
DupThreeCopiesInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 100, 3),
               Dest(3, 7, TRUE, 100, 1)>>),
     rate |-> 5, quote |-> "USD"]
DupDuplicateGroupInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 100, 1),
               Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 5, quote |-> "USD"]
DupCrossMatchInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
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
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 99, 1),
               Dest(3, 7, TRUE, 100, 1)>>),
     rate |-> 5, quote |-> "USD"]

CrossStaleBatchInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     findingCheck |-> "cloudwatch.duplicate_ingestion",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2),
               Dest(2, 7, TRUE, 100, 1),
               Dest(2, 7, TRUE, 100, 4)>>),
     rate |-> 5, quote |-> "USD"]

CrossBoundFindingInput ==
    [check |-> "cloudwatch.duplicate_ingestion",
     findingCheck |-> "cloudwatch.old_debug_retention",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]

CrossDupUnderDebugInput ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DupConfirmedEv(100, "complete", 1,
             <<Dest(1, 7, TRUE, 100, 2), Dest(2, 7, TRUE, 100, 1)>>),
     rate |-> 4, quote |-> "USD"]

AllInputs ==
    {DebugInput, DebugBoundaryInput, DebugWrongRegionInput, DebugMissingAgeInput, DebugMissingTagInput,
     DebugProductionInput, DebugActiveRetentionInput, DebugSecurityExceptionInput,
     DebugUnknownRetentionInput, DebugMissingRateInput, DebugInvalidAgeInput,
     DupInput, DupSingleInput, DupZeroBytesInput, DupZeroBytesConflictInput,
     DupDistinctFpInput, DupDifferentPeriodInput,
     DupUnbilledInput, DupMissingPeriodInput, DupPartialCoverageInput,
     DupMissingRateInput, DupIntentionalReplicationInput,
     DupUnknownReplicationInput, DupThreeCopiesInput, DupDuplicateGroupInput,
     DupCrossMatchInput, DebugUnpricedInput, DebugEurInput,
     DebugUsdOutputEurQuoteInput, DebugMissingQuoteInput, DebugWrongUnitInput,
     DebugWrongSkuInput, DebugMissingSkuInput, DebugWrongDimensionInput, DebugStaleInput, DebugUnpublishedInput,
     DebugWrongServiceInput, DebugWrongTermInput,
     DebugFutureInput,
     CrossDebugUnderDupInput,
     CrossDupUnderDebugInput, CrossBoundFindingInput, CrossStaleBatchInput,
     CrossMatchedBatchInput}

CandidateMatches(d, period) ==
    d.fp = 7 /\ d.billed /\ d.period = period

Matches(d, period) ==
    CandidateMatches(d, period) /\ d.ingestedBytes > 0

RECURSIVE InvalidCandidate(_, _, _)
InvalidCandidate(s, i, period) ==
    IF i > Len(s) THEN FALSE
    ELSE IF CandidateMatches(s[i], period) /\
            (s[i].ingestedBytes < 0 \/ s[i].gb < 0
             \/ (s[i].ingestedBytes = 0 /\ s[i].gb > 0))
    THEN TRUE
    ELSE InvalidCandidate(s, i + 1, period)

InvalidEvidence(ev) ==
    IF ev.period = MissingObservation THEN FALSE
    ELSE InvalidCandidate(ev.dests, 1, ev.period)

Matching(ev) ==
    IF ev.period = MissingObservation
    THEN <<>>
    ELSE SelectSeq(ev.dests, LAMBDA d : Matches(d, ev.period))

MatchingCount(ev) == Len(Matching(ev))

DuplicateGroupIds(ev) ==
    Cardinality({Matching(ev)[i].id : i \in 1..Len(Matching(ev))}) # MatchingCount(ev)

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

PrimaryId(ev) == ev.primary
PrimaryIsMatching(ev) ==
    \E i \in 1..Len(Matching(ev)) : Matching(ev)[i].id = ev.primary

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
            IF input.ev.retention = "active" \/ input.ev.retention = "exception" THEN "not-assessed"
            ELSE IF input.ev.retention = "unknown" THEN "not-assessed"
            ELSE IF input.ev.tag = "missing" THEN "not-assessed"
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
            ELSE IF ~ValidUsdQuote(QuoteOf(input), input.rate) THEN "not-assessed"
             ELSE "priced"
      [] input.ev.kind = "dup" ->
            IF input.ev.replication = "intentional" THEN "not-assessed"
            ELSE IF input.ev.replication = "unknown" THEN "not-assessed"
            ELSE IF input.ev.period = MissingObservation THEN "not-assessed"
            ELSE IF input.ev.coverage # "complete" THEN "not-assessed"
            ELSE IF InvalidEvidence(input.ev) THEN "not-assessed"
            ELSE IF MatchingCount(input.ev) < DuplicateMinDestinations THEN "below-threshold"
            ELSE IF DuplicateGroupIds(input.ev) THEN "not-assessed"
            ELSE IF ~PrimaryIsMatching(input.ev) THEN "not-assessed"
            ELSE IF MatchingGb(input.ev) < 0 THEN "not-assessed"
            ELSE IF input.rate = MissingRate THEN "not-assessed"
            ELSE IF input.rate < 0 THEN "not-assessed"
            ELSE IF input.quote # "USD" THEN "not-assessed"
            ELSE IF IncrementalGb(input.ev) = 0 THEN "hygiene-only"
            ELSE IF ~ValidUsdQuote(QuoteOf(input), input.rate) THEN "not-assessed"
             ELSE "priced"
      [] OTHER -> "not-assessed"

DupPrimaryIdentityInvariant ==
    /\ Classify(DupInput) = "priced"
    /\ PrimaryGb(DupInput.ev) = 2
    /\ IncrementalGb(DupInput.ev) = 1
    /\ Classify(DupWrongPrimaryInput) = "priced"
    /\ PrimaryGb(DupWrongPrimaryInput.ev) = 2
    /\ IncrementalGb(DupWrongPrimaryInput.ev) = 8
    /\ Classify(DupMissingPrimaryInput) = "not-assessed"

CheckOf(input) == input.check

RECURSIVE PricedComponent(_)
PricedComponent(input) ==
    CASE Classify(input) = "priced" ->
            IF input.ev.kind = "debug"
            THEN [id |-> input.check, quantity |-> input.ev.gb * input.rate,
                  currency |-> input.quote, status |-> "known"]
            ELSE [id |-> input.check,
                  quantity |-> IncrementalGb(input.ev) * input.rate,
                  currency |-> input.quote, status |-> "known"]
      [] Classify(input) = "not-assessed" ->
            [id |-> input.check, quantity |-> 0, currency |-> "USD", status |-> "unknown"]
      [] OTHER -> [id |-> "", quantity |-> 0, currency |-> "", status |-> ""]

Result(input) ==
    [classification |-> Classify(input),
     check |-> CheckOf(input),
     component |-> PricedComponent(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     check |-> "",
     component |-> [id |-> "", quantity |-> 0, currency |-> "", status |-> ""],
     input |-> [check |-> "", ev |-> MissingEv, rate |-> MissingRate, quote |-> "USD"]]

Calls ==
    CASE Scenario = "happy" -> <<DebugInput, DupInput>>
      [] Scenario = "failure" -> <<DebugInput, DebugMissingAgeInput, DebugUnpricedInput>>
      [] Scenario = "edge" -> <<DebugBoundaryInput, DupSingleInput, DupZeroBytesInput, DupZeroBytesConflictInput>>
      [] Scenario = "recovery" -> <<DupInput, DupIntentionalReplicationInput, DupUnknownReplicationInput, DupDuplicateGroupInput, DupInput>>
      [] Scenario = "debug-recovery" -> <<DebugInput, DebugMissingAgeInput, DebugInput>>
      [] Scenario = "protection-exclusion" -> <<DebugInput, DebugActiveRetentionInput, DebugSecurityExceptionInput, DebugUnknownRetentionInput>>
      [] Scenario = "scoped-batch" -> <<>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication, scoped_view
vars == <<phase, call, public_result, consumer_result, history, publication, scoped_view>>

Init ==
    /\ Scenario \in LegacyScenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ scoped_view = <<>>

Evaluate ==
    /\ Scenario \in LegacyScenarios
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.component>>
                            ELSE IF result.classification = "not-assessed"
                                 THEN <<result.component>>
                                 ELSE <<>>
          /\ UNCHANGED scoped_view
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal ==
    /\ Scenario \in LegacyScenarios
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal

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
    /\ publication \in {<<[id |-> c, quantity |-> n, currency |-> m, status |-> s]>> :
                          c \in Checks, n \in 0..1000, m \in {"USD", "EUR"},
                          s \in {"known", "unknown"}} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.rate \in RateDomain
         /\ input.quote \in PriceQuotes
         /\ QuoteOf(input).rate = input.rate
         /\ ("findingCheck" \in DOMAIN input => input.findingCheck \in Checks)
         /\ ("outputCurrency" \in DOMAIN input => input.outputCurrency \in {"USD", "EUR"})
         /\ (input.ev.kind = "debug" =>
               /\ input.ev.tag \in Tags
               /\ input.ev.retention \in {"eligible", "active", "exception", "unknown"}
               /\ input.ev.age \in {MissingObservation} \cup -1..1000
               /\ input.ev.bytes \in {MissingObservation} \cup 0..100000
               /\ input.ev.gb \in {MissingObservation} \cup 0..1000)
         /\ (input.ev.kind = "dup" =>
               /\ input.ev.period \in {MissingObservation} \cup 0..1000
               /\ input.ev.coverage \in Coverages
               /\ input.ev.replication \in ReplicationStates
               /\ input.ev.primary \in {-1} \cup 1..1000
               /\ \A i \in 1..Len(input.ev.dests) :
                    input.ev.dests[i].ingestedBytes \in 0..100000
                    /\ input.ev.dests[i].gb \in 0..1000)

DebugWrongRegionIsNotAssessed ==
    /\ Classify(DebugMissingQuoteInput) = "not-assessed"
    /\ Classify(DebugWrongRegionInput) = "not-assessed"
    /\ Classify(DebugWrongUnitInput) = "not-assessed"
    /\ Classify(DebugWrongSkuInput) = "not-assessed"
    /\ Classify(DebugMissingSkuInput) = "not-assessed"
    /\ Classify(DebugWrongDimensionInput) = "not-assessed"
    /\ Classify(DebugStaleInput) = "not-assessed"
    /\ Classify(DebugUnpublishedInput) = "not-assessed"
    /\ Classify(DebugFutureInput) = "not-assessed"
    /\ PricedComponent(DebugWrongRegionInput).quantity = 0
    /\ PricedComponent(DebugWrongUnitInput).quantity = 0
    /\ PricedComponent(DebugWrongSkuInput).quantity = 0
    /\ PricedComponent(DebugMissingSkuInput).quantity = 0
    /\ PricedComponent(DebugWrongDimensionInput).quantity = 0
    /\ PricedComponent(DebugStaleInput).quantity = 0
    /\ PricedComponent(DebugUnpublishedInput).quantity = 0
    /\ PricedComponent(DebugFutureInput).quantity = 0
    /\ Classify(DebugWrongServiceInput) = "not-assessed"
    /\ PricedComponent(DebugWrongServiceInput).quantity = 0
    /\ Classify(DebugWrongTermInput) = "not-assessed"
    /\ PricedComponent(DebugWrongTermInput).quantity = 0

DebugInputAtAge(age) ==
    [check |-> "cloudwatch.old_debug_retention",
     ev |-> DebugEv("debug", age, 500, 2), rate |-> 3, quote |-> "USD"]

DebugThresholdEitherSide ==
    /\ (\A age \in 0..1000 :
         (Classify(DebugInputAtAge(age)) = "priced") = (age > DebugThresholdDays))
    /\ (\A age \in 0..1000 :
         (Classify(DebugInputAtAge(age)) = "below-threshold") = (age <= DebugThresholdDays))
    /\ Classify(DebugBoundaryInput) = "below-threshold"
    /\ Classify(DebugInput) = "priced"
    /\ PricedComponent(DebugInput).quantity = 6
    /\ Classify(DebugUnpricedInput) = "not-assessed"
    /\ PricedComponent(DebugUnpricedInput).quantity = 0
    /\ Classify(DebugMissingQuoteInput) = "not-assessed"
    /\ PricedComponent(DebugMissingQuoteInput).quantity = 0
    /\ Classify(DebugEurInput) = "not-assessed"
    /\ Classify(DebugUsdOutputEurQuoteInput) = "not-assessed"
    /\ PricedComponent(DebugUsdOutputEurQuoteInput).quantity = 0
    /\ PricedComponent(DebugEurInput).quantity = 0
    /\ PricedComponent(DebugEurInput).currency = "USD"
    /\ Classify(DebugWrongUnitInput) = "not-assessed"
    /\ Classify(DebugWrongSkuInput) = "not-assessed"
    /\ Classify(DebugWrongDimensionInput) = "not-assessed"
    /\ Classify(DebugStaleInput) = "not-assessed"
    /\ Classify(DebugUnpublishedInput) = "not-assessed"
    /\ Classify(DebugFutureInput) = "not-assessed"
    /\ PricedComponent(DebugWrongUnitInput).quantity = 0
    /\ PricedComponent(DebugWrongSkuInput).quantity = 0
    /\ Classify(DebugMissingSkuInput) = "not-assessed"
    /\ PricedComponent(DebugMissingSkuInput).quantity = 0
    /\ PricedComponent(DebugWrongDimensionInput).quantity = 0
    /\ PricedComponent(DebugStaleInput).quantity = 0
    /\ PricedComponent(DebugUnpublishedInput).quantity = 0
    /\ PricedComponent(DebugFutureInput).quantity = 0
    /\ PricedComponent(DebugWrongRegionInput).quantity = 0
    /\ PricedComponent(DebugWrongServiceInput).quantity = 0
    /\ PricedComponent(DebugWrongTermInput).quantity = 0
    /\ Classify(DebugWrongRegionInput) = "not-assessed"
    /\ Classify(DebugWrongServiceInput) = "not-assessed"
    /\ Classify(DebugWrongTermInput) = "not-assessed"

DuplicateZeroBytesSafety ==
    /\ Classify(DupZeroBytesInput) = "below-threshold"
    /\ MatchingCount(DupZeroBytesInput.ev) = 0
    /\ PricedComponent(DupZeroBytesInput).quantity = 0
    /\ Classify(DupZeroBytesConflictInput) = "not-assessed"
    /\ PricedComponent(DupZeroBytesConflictInput).quantity = 0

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
    /\ Classify(CrossMatchedBatchInput) = "priced"
    /\ PricedComponent(CrossMatchedBatchInput).quantity = 5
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
    /\ Classify(DebugActiveRetentionInput) = "not-assessed"
    /\ Classify(DebugSecurityExceptionInput) = "not-assessed"
    /\ Classify(DebugUnknownRetentionInput) = "not-assessed"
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
    /\ (public_result.classification = "not-assessed" =>
        publication = <<public_result.component>>)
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
    /\ publication = <<[id |-> "cloudwatch.duplicate_ingestion", quantity |-> 4,
                         currency |-> "USD", status |-> "known"]>>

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
    /\ publication = <<[id |-> "cloudwatch.old_debug_retention", quantity |-> 0,
                         currency |-> "USD", status |-> "unknown"]>>

ProtectionExclusionWitness ==
    /\ Scenario = "protection-exclusion"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(DebugInput)
    /\ history[1].classification = "priced"
    /\ history[2] = Result(DebugActiveRetentionInput)
    /\ history[2].classification = "not-assessed"
    /\ history[3] = Result(DebugSecurityExceptionInput)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = Result(DebugUnknownRetentionInput)
    /\ history[4].classification = "not-assessed"
    /\ \A i \in 2..4 : history[i].component.quantity = 0
    /\ consumer_result = history[4]
    /\ public_result = history[4]
    /\ publication = <<[id |-> "cloudwatch.old_debug_retention", quantity |-> 0,
                         currency |-> "USD", status |-> "unknown"]>>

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
    /\ history[2].component.id = "cloudwatch.old_debug_retention"
    /\ history[2].component.quantity = 0
    /\ history[3] = Result(DebugInput)
    /\ history[3].classification = "priced"
    /\ history[3].component.id = "cloudwatch.old_debug_retention"
    /\ history[3].component.quantity = 6
    /\ consumer_result = history[3]
    /\ public_result = history[3]
    /\ publication = <<[id |-> "cloudwatch.old_debug_retention", quantity |-> 6,
                         currency |-> "USD", status |-> "known"]>>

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
    /\ history[2].component.id = "cloudwatch.duplicate_ingestion"
    /\ history[2].component.quantity = 0
    /\ history[3] = Result(DupUnknownReplicationInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].component.id = "cloudwatch.duplicate_ingestion"
    /\ history[3].component.quantity = 0
    /\ history[4] = Result(DupDuplicateGroupInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].component.id = "cloudwatch.duplicate_ingestion"
    /\ history[4].component.quantity = 0
    /\ history[5] = Result(DupInput)
    /\ history[5].classification = "priced"
    /\ history[5].component.quantity = 4
    /\ consumer_result = history[5]
    /\ public_result = history[5]
    /\ publication = <<[id |-> "cloudwatch.duplicate_ingestion", quantity |-> 4,
                         currency |-> "USD", status |-> "known"]>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(DebugBoundaryInput)
    /\ history[1].classification = "below-threshold"
    /\ history[1].component.quantity = 0
    /\ history[2] = Result(DupSingleInput)
    /\ history[2].classification = "below-threshold"
    /\ history[2].component.id = ""
    /\ history[2].component.quantity = 0
    /\ history[3] = Result(DupZeroBytesInput)
    /\ history[3].classification = "below-threshold"
    /\ history[3].component.quantity = 0
    /\ history[4] = Result(DupZeroBytesConflictInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].component.quantity = 0
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<[id |-> "cloudwatch.duplicate_ingestion", quantity |-> 0,
                         currency |-> "USD", status |-> "unknown"]>>

ScopedResource(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]

ScopedResourceA ==
    ScopedResource("123456789012", "us-east-1", "AWS::Logs::LogGroup", "/aws/lambda/shared-log-group")
ScopedResourceB ==
    ScopedResource("210987654321", "us-east-1", "AWS::Logs::LogGroup", "/aws/lambda/shared-log-group")

ScopedFinding(id, period, provenance, source) ==
    [stableId |-> id, period |-> period, provenance |-> provenance, source |-> source]

ScopedFindingA ==
    ScopedFinding("finding-a", 41, "provenance-a", "logs://account-123456789012")
ScopedFindingB ==
    ScopedFinding("finding-b", 42, "provenance-b", "logs://account-210987654321")
ScopedFindingBRecovery ==
    ScopedFinding("finding-b-recovered", 43, "provenance-b-recovered", "logs://account-210987654321-recovered")

ScopedViewBinding(finding, resource, rank) ==
    [finding |-> finding, resource |-> resource, rank |-> rank]

ScopedInitialView ==
    <<ScopedViewBinding(ScopedFindingA, ScopedResourceA, 1),
      ScopedViewBinding(ScopedFindingB, ScopedResourceB, 1)>>
ScopedRecoveredView ==
    <<ScopedViewBinding(ScopedFindingA, ScopedResourceA, 1),
      ScopedViewBinding(ScopedFindingBRecovery, ScopedResourceB, 1)>>

ScopedCandidate(resource, finding, classification, monthly_savings, amount, rank) ==
    [resource |-> resource, subject |-> "shared-log-group",
     check |-> "cloudwatch.old_debug_retention", finding |-> finding, rank |-> rank,
     bindingFinding |-> finding, bindingResource |-> resource,
     bindingSource |-> finding.source,
     evidenceSupplierResource |-> resource,
     evidenceSupplierSource |-> finding.source,
     evidenceProvenance |-> finding.provenance,
     classification |-> classification, monthly_savings |-> monthly_savings,
     amount |-> amount, currency |-> "USD"]

ScopedFirst ==
    ScopedCandidate(ScopedResourceA, ScopedFindingA, "priced", 6, "6", 1)

ScopedEvidenceMismatchResource ==
    [ScopedFirst EXCEPT !.evidenceSupplierResource = ScopedResourceB]
ScopedEvidenceMismatchSource ==
    [ScopedFirst EXCEPT !.evidenceSupplierSource = "logs://another-supplier"]
ScopedFirstConflict ==
    ScopedCandidate(ScopedResourceA, ScopedFindingA, "priced", 9, "9", 1)
ScopedSecond ==
    ScopedCandidate(ScopedResourceB, ScopedFindingB, "priced", 9, "9", 1)
ScopedAdverse ==
    ScopedCandidate(ScopedResourceB, ScopedFindingB, "not-assessed", 0, "", 1)
ScopedStaleAdverse ==
    ScopedCandidate(ScopedResourceB, ScopedFindingB, "not-assessed", 0, "", 1)
ScopedSecondRecovery ==
    ScopedCandidate(ScopedResourceB, ScopedFindingBRecovery, "priced", 9, "9", 1)

ScopedBatchKey(candidate) == <<candidate.check, candidate.subject, candidate.resource>>

ScopedSameOutcome(left, right) ==
    left.finding = right.finding /\ left.rank = right.rank
    /\ left.classification = right.classification
    /\ left.monthly_savings = right.monthly_savings
    /\ left.amount = right.amount

ScopedMatchesView(view, candidate) ==
    \E i \in 1..Len(view) :
        view[i].finding.stableId = candidate.finding.stableId
        /\ view[i].finding = candidate.finding
        /\ view[i].resource = candidate.resource
        /\ view[i].rank = candidate.rank
        /\ view[i].finding.period = candidate.finding.period
        /\ view[i].finding.provenance = candidate.finding.provenance

ScopedBindingMatches(candidate) ==
    candidate.bindingFinding = candidate.finding
     /\ candidate.bindingResource = candidate.resource
     /\ candidate.bindingSource = candidate.finding.source
     /\ candidate.evidenceSupplierResource = candidate.resource
     /\ candidate.evidenceSupplierSource = candidate.finding.source
     /\ candidate.evidenceProvenance = candidate.finding.provenance

ScopedIsCurrent(view, candidate) ==
    ScopedMatchesView(view, candidate) /\ ScopedBindingMatches(candidate)

RECURSIVE EncodeScopedBatch(_, _, _, _)
EncodeScopedBatch(view, candidates, seen, rows) ==
    IF Len(candidates) = 0
    THEN [status |-> "ok", rows |-> rows]
    ELSE LET candidate == Head(candidates)
             rest == Tail(candidates)
             previous == SelectSeq(seen,
                 LAMBDA p : ScopedBatchKey(p) = ScopedBatchKey(candidate))
         IN IF ~ScopedMatchesView(view, candidate)
            THEN EncodeScopedBatch(view, rest, seen, rows)
            ELSE IF ~ScopedBindingMatches(candidate)
                 THEN [status |-> "unbound", rows |-> <<>>]
                 ELSE IF Len(previous) > 0
                      THEN IF ScopedSameOutcome(previous[1], candidate)
                           THEN EncodeScopedBatch(view, rest, seen, rows)
                           ELSE [status |-> "conflict", rows |-> <<>>]
                      ELSE LET nextRows ==
                               IF candidate.classification = "priced"
                                  \/ candidate.classification = "not-assessed"
                               THEN Append(rows, candidate)
                               ELSE rows
                           IN EncodeScopedBatch(view, rest, Append(seen, candidate), nextRows)

ScopedBatch(view, candidates) == EncodeScopedBatch(view, candidates, <<>>, <<>>)

ScopedResult(input) ==
    LET batch == ScopedBatch(input.view, input.candidates)
    IN [status |-> batch.status, rows |-> batch.rows,
        view |-> input.view, candidates |-> input.candidates]

ScopedCalls ==
    <<[view |-> ScopedInitialView,
       candidates |-> <<ScopedFirst, ScopedSecond>>],
      [view |-> ScopedInitialView,
       candidates |-> <<ScopedFirst, ScopedSecond, ScopedFirst, ScopedSecond>>],
      [view |-> ScopedInitialView, candidates |-> <<ScopedFirst, ScopedFirstConflict>>],
      [view |-> ScopedInitialView, candidates |-> <<ScopedFirstConflict, ScopedFirst>>],
      [view |-> ScopedInitialView, candidates |-> <<ScopedAdverse>>],
      [view |-> ScopedRecoveredView, candidates |-> <<ScopedStaleAdverse>>],
      [view |-> ScopedRecoveredView,
       candidates |-> <<ScopedFirst, ScopedSecondRecovery>>],
      [view |-> ScopedRecoveredView,
       candidates |-> <<ScopedEvidenceMismatchResource>>],
      [view |-> ScopedRecoveredView,
       candidates |-> <<ScopedEvidenceMismatchSource>>],
      [view |-> ScopedRecoveredView, candidates |-> <<ScopedFirst>>]>>
ScopedCallLimit == Len(ScopedCalls)
ScopedNoResult ==
    [status |-> "ready", rows |-> <<>>, view |-> <<>>, candidates |-> <<>>]
ScopedResultDomain == {ScopedResult(ScopedCalls[i]) : i \in 1..ScopedCallLimit}
ScopedCandidateDomain ==
    {ScopedFirst, ScopedFirstConflict, ScopedSecond, ScopedAdverse,
     ScopedStaleAdverse, ScopedSecondRecovery,
     ScopedEvidenceMismatchResource, ScopedEvidenceMismatchSource}

ScopedInit ==
    /\ Scenario = "scoped-batch"
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = ScopedNoResult
    /\ consumer_result = ScopedNoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ scoped_view = ScopedInitialView

ScopedEvaluate ==
    /\ Scenario = "scoped-batch"
    /\ phase = "ready"
    /\ call \in 1..ScopedCallLimit
    /\ LET input == ScopedCalls[call]
           result == ScopedResult(input)
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = result.rows
          /\ scoped_view' = input.view
    /\ IF call < ScopedCallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

ScopedTerminal ==
    /\ Scenario = "scoped-batch"
    /\ phase = "done"
    /\ UNCHANGED vars

ScopedNext == ScopedEvaluate \/ ScopedTerminal
ScopedSpec == ScopedInit /\ [][ScopedNext]_vars

ScopedTypeOK ==
    /\ Scenario = "scoped-batch"
    /\ phase \in {"ready", "done"}
    /\ call \in 1..ScopedCallLimit
    /\ public_result \in {ScopedNoResult} \cup ScopedResultDomain
    /\ consumer_result \in {ScopedNoResult} \cup ScopedResultDomain
    /\ history \in Seq(ScopedResultDomain)
    /\ Len(history) <= ScopedCallLimit
    /\ publication \in Seq(ScopedCandidateDomain)
    /\ scoped_view \in {ScopedInitialView, ScopedRecoveredView}

ScopedHistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = ScopedResult(ScopedCalls[i])
    /\ (Len(history) = 0 => public_result = ScopedNoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ consumer_result = public_result
    /\ (Len(history) = 0 => scoped_view = ScopedCalls[1].view)
    /\ (Len(history) > 0 => scoped_view = history[Len(history)].view)

ScopedPublicationMatchesResult ==
    /\ (Len(history) = 0 => publication = <<>>)
    /\ (Len(history) > 0 => publication = history[Len(history)].rows)

ScopedNoPartialConflict ==
    /\ (Len(history) > 0 /\ history[Len(history)].status = "conflict"
        => publication = <<>>)
    /\ \A i \in 1..Len(publication) : ScopedIsCurrent(scoped_view, publication[i])

ScopedNoDuplicateKeys ==
    \A i \in 1..Len(publication) :
        \A j \in 1..Len(publication) :
            i # j => ScopedBatchKey(publication[i]) # ScopedBatchKey(publication[j])

ScopedAmountSafety ==
    \A i \in 1..Len(publication) :
        (publication[i].classification = "priced" =>
            publication[i].monthly_savings >= 0
            /\ publication[i].amount # "" /\ publication[i].currency = "USD")
        /\ (publication[i].classification = "not-assessed" =>
            publication[i].monthly_savings = 0 /\ publication[i].amount = "")

ScopedPositiveContract ==
    Len(history) >= 1 =>
        /\ ScopedCalls[1].candidates = <<ScopedFirst, ScopedSecond>>
        /\ history[1].status = "ok" /\ Len(history[1].rows) = 2
        /\ history[1].rows[1].resource # history[1].rows[2].resource
        /\ history[1].rows[1].finding = ScopedFindingA
        /\ history[1].rows[2].finding = ScopedFindingB
        /\ history[1].rows[1].monthly_savings = 6
        /\ history[1].rows[2].monthly_savings = 9

ScopedReplayContract ==
    Len(history) >= 2 =>
        /\ ScopedCalls[2].candidates =
            <<ScopedFirst, ScopedSecond, ScopedFirst, ScopedSecond>>
        /\ history[2].status = "ok"
        /\ history[2].rows = ScopedBatch(ScopedInitialView,
                <<ScopedFirst, ScopedSecond>>).rows

ScopedConflictContract ==
    /\ (Len(history) < 3 \/
        (ScopedCalls[3].candidates = <<ScopedFirst, ScopedFirstConflict>>
         /\ history[3].status = "conflict" /\ history[3].rows = <<>>))
    /\ (Len(history) < 4 \/
        (ScopedCalls[4].candidates = <<ScopedFirstConflict, ScopedFirst>>
         /\ history[4].status = "conflict" /\ history[4].rows = <<>>))

ScopedAdverseContract ==
    Len(history) >= 5 =>
        /\ ScopedCalls[5].candidates = <<ScopedAdverse>>
        /\ history[5].status = "ok" /\ Len(history[5].rows) = 1
        /\ history[5].rows[1].resource = ScopedResourceB
        /\ history[5].rows[1].classification = "not-assessed"
        /\ history[5].rows[1].monthly_savings = 0
        /\ history[5].rows[1].amount = ""

ScopedStaleContract ==
    Len(history) >= 6 =>
        /\ ScopedCalls[6].candidates = <<ScopedStaleAdverse>>
        /\ ScopedCalls[6].view = ScopedRecoveredView
        /\ history[6].status = "ok" /\ history[6].rows = <<>>

ScopedRecoveryContract ==
    Len(history) >= 7 =>
        /\ ScopedCalls[7].candidates = <<ScopedFirst, ScopedSecondRecovery>>
        /\ history[7].status = "ok" /\ Len(history[7].rows) = 2
        /\ history[7].rows[1].finding = ScopedFindingA
        /\ history[7].rows[1].monthly_savings = 6
        /\ history[7].rows[2].finding = ScopedFindingBRecovery
        /\ history[7].rows[2].classification = "priced"
        /\ history[7].rows[2].monthly_savings = 9
        /\ history[7].rows[2].amount = "9"

ScopedEvidenceBindingResourceContract ==
    Len(history) >= 8 =>
        /\ ScopedCalls[8].candidates = <<ScopedEvidenceMismatchResource>>
        /\ history[8].status = "unbound"
        /\ history[8].rows = <<>>

ScopedEvidenceBindingSourceContract ==
    Len(history) >= 9 =>
        /\ ScopedCalls[9].candidates = <<ScopedEvidenceMismatchSource>>
        /\ history[9].status = "unbound"
        /\ history[9].rows = <<>>

ScopedEvidenceBindingRecoveryContract ==
    Len(history) >= 10 =>
        /\ ScopedCalls[10].candidates = <<ScopedFirst>>
        /\ history[10].status = "ok"
        /\ Len(history[10].rows) = 1
        /\ history[10].rows[1].finding = ScopedFindingA
        /\ history[10].rows[1].classification = "priced"
        /\ history[10].rows[1].monthly_savings = 6
        /\ publication = history[10].rows

ScopedSafety ==
    /\ ScopedTypeOK
    /\ ScopedHistoryMatchesCalls
    /\ ScopedPublicationMatchesResult
    /\ ScopedNoPartialConflict
    /\ ScopedNoDuplicateKeys
    /\ ScopedAmountSafety
    /\ ScopedPositiveContract
    /\ ScopedReplayContract
    /\ ScopedConflictContract
    /\ ScopedAdverseContract
    /\ ScopedStaleContract
    /\ ScopedRecoveryContract
    /\ ScopedEvidenceBindingResourceContract
    /\ ScopedEvidenceBindingSourceContract
    /\ ScopedEvidenceBindingRecoveryContract

ScopedBatchWitness ==
    IF Scenario = "scoped-batch" /\ phase = "done"
       /\ call = ScopedCallLimit /\ Len(history) = ScopedCallLimit
    THEN
        /\ \A i \in 1..ScopedCallLimit : history[i] = ScopedResult(ScopedCalls[i])
        /\ ScopedBatchKey(ScopedFirst) # ScopedBatchKey(ScopedSecond)
        /\ ScopedPositiveContract
        /\ ScopedReplayContract
        /\ ScopedConflictContract
        /\ ScopedAdverseContract
        /\ ScopedStaleContract
        /\ ScopedRecoveryContract
        /\ ScopedEvidenceBindingResourceContract
        /\ ScopedEvidenceBindingSourceContract
        /\ ScopedEvidenceBindingRecoveryContract
        /\ scoped_view = ScopedRecoveredView
    ELSE FALSE

NotReachedScopedBatch == ~ScopedBatchWitness

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedDebugRecovery == ~DebugRecoveryWitness
NotReachedProtectionExclusion == ~ProtectionExclusionWitness

Spec == IF Scenario = "scoped-batch"
        THEN ScopedSpec
        ELSE Init /\ [][Next]_vars

====
