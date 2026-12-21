---- MODULE AssessmentWcontainers08 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers08"
CurInputID == "aws-inventory-v2-aiwcontainers08"
ConsumerID == "aws-inventory-v2-aitsavings"

CheckId == "wcontainers08.expired_preview_environment"

States == {"active", "expired", "terminated", "unobserved"}
DAY_SECONDS == 86400
ThresholdSeconds == 7 * DAY_SECONDS
LookbackSeconds == 30 * DAY_SECONDS
ProvenCost == 4500
MissingRate == -999999
MissingDependencyScope == "missing"

Env(state, expiredAtSeconds, evaluatedSeconds, cost, priceAtSeconds, protection) ==
     [state |-> state, expiredAtSeconds |-> expiredAtSeconds, evaluatedSeconds |-> evaluatedSeconds,
      cost |-> cost, priceAtSeconds |-> priceAtSeconds, protection |-> protection,
      subject |-> "preview-a", dependencyScope |-> "team-a/cluster-a",
      quotePresent |-> FALSE,
     quoteAuthority |-> "caller-claim", quoteAmount |-> 4500,
     quoteCurrency |-> "USD", quoteUnit |-> "USD/month",
     quoteSubject |-> "preview-a", quoteScope |-> "team-a/cluster-a"]

ExpiredEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "clear")
ExpiredUnpricedEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, MissingRate, MissingRate, "clear")
ProtectedEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "proven")
UnknownProtectionEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "unknown")
UnknownProtectionInsideEnv == Env("expired", 1000, 1000 + 7 * DAY_SECONDS - 1, ProvenCost, 1000, "unknown")
BoundaryEnv == Env("expired", 1000, 1000 + 7 * DAY_SECONDS, ProvenCost, 1000, "clear")
InsideEnv == Env("expired", 1000, 1000 + 7 * DAY_SECONDS - 1, ProvenCost, 1000, "clear")
ActiveEnv == Env("active", MissingRate, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "clear")
TerminatedEnv == Env("terminated", MissingRate, 1000, ProvenCost, MissingRate, "clear")
NoExpiryEnv == Env("expired", MissingRate, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "clear")
NoStateEnv == Env("unobserved", 1000, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "clear")
InvalidEnv == Env("expired", -1, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "clear")
UndatedPriceEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, ProvenCost, MissingRate, "clear")
InvalidPriceDateEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000 + 8 * DAY_SECONDS + 1, "clear")
InvalidCostEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, -1, 1000, "clear")
FreshPriceEnv == Env("expired", 1000, 1000 + 8 * DAY_SECONDS, ProvenCost, 1000, "clear")
StalePriceEnv == Env("expired", 1000 + 20 * DAY_SECONDS, 1000 + 40 * DAY_SECONDS, ProvenCost, 1000, "clear")
LookbackBoundaryEnv == Env("expired", 1000, 1000 + LookbackSeconds, ProvenCost, 1000, "clear")
OutsideLookbackEnv == Env("expired", 1000, 1000 + LookbackSeconds + 1, ProvenCost, 1000, "clear")
FutureExpiryEnv == Env("expired", 2000, 1000, ProvenCost, 1000, "clear")

ValidCallerQuoteEnv ==
    [ExpiredEnv EXCEPT !.quotePresent = TRUE]
WrongQuoteScopeEnv ==
    [ValidCallerQuoteEnv EXCEPT !.quoteScope = "team-a/cluster-b"]
WrongQuoteCurrencyEnv ==
    [ValidCallerQuoteEnv EXCEPT !.quoteCurrency = "EUR"]
WrongQuoteUnitEnv ==
    [ValidCallerQuoteEnv EXCEPT !.quoteUnit = "USD/hour"]
WrongQuoteSubjectEnv ==
    [ValidCallerQuoteEnv EXCEPT !.quoteSubject = "preview-b"]
NegativeQuoteEnv ==
    [ValidCallerQuoteEnv EXCEPT !.quoteAmount = -1]
MissingScopeEnv ==
    [ValidCallerQuoteEnv EXCEPT !.dependencyScope = MissingDependencyScope]
EmptyScopeEnv ==
    [ValidCallerQuoteEnv EXCEPT !.dependencyScope = ""]
ScopedSiblingEnv ==
    [ValidCallerQuoteEnv EXCEPT !.dependencyScope = "team-a/cluster-b",
                                !.quoteScope = "team-a/cluster-b"]
ConflictingEvidenceEnv ==
    [ValidCallerQuoteEnv EXCEPT !.expiredAtSeconds = 2000]

AllInputs == {ExpiredEnv, ExpiredUnpricedEnv, ProtectedEnv, UnknownProtectionEnv,
              UnknownProtectionInsideEnv, BoundaryEnv, InsideEnv, ActiveEnv,
              NoExpiryEnv, NoStateEnv, InvalidEnv, UndatedPriceEnv, InvalidPriceDateEnv,
              LookbackBoundaryEnv, OutsideLookbackEnv, StalePriceEnv, FreshPriceEnv,
              InvalidCostEnv, FutureExpiryEnv,
              ValidCallerQuoteEnv, WrongQuoteScopeEnv, WrongQuoteCurrencyEnv,
              WrongQuoteUnitEnv, WrongQuoteSubjectEnv, NegativeQuoteEnv, MissingScopeEnv,
              ScopedSiblingEnv, ConflictingEvidenceEnv, EmptyScopeEnv, TerminatedEnv}

StateObserved(input) == input.state \in {"active", "expired", "terminated"}
ExpiryProven(input) == input.expiredAtSeconds # MissingRate
TimestampsValid(input) ==
    /\ input.expiredAtSeconds >= 0
    /\ input.evaluatedSeconds >= 0
CostValid(input) == input.cost >= 0
Elapsed(input) == input.evaluatedSeconds - input.expiredAtSeconds
WithinLookback(input) == Elapsed(input) <= LookbackSeconds
PriceDateValid(input) == input.priceAtSeconds # MissingRate
    /\ input.priceAtSeconds >= 0
    /\ input.priceAtSeconds <= input.evaluatedSeconds
PriceFresh(input) == PriceDateValid(input)
    /\ input.evaluatedSeconds - input.priceAtSeconds <= LookbackSeconds
ExpiryFresh(input) == WithinLookback(input)

QuoteClaimError(input) ==
    IF input.dependencyScope \in {"", MissingDependencyScope}
    THEN "missing-dependency-scope"
    ELSE IF ~input.quotePresent
         THEN "none"
         ELSE IF input.quoteAmount < 0
              THEN "invalid-quote-amount"
              ELSE IF input.quoteCurrency # "USD"
                   THEN "wrong-quote-currency"
                   ELSE IF input.quoteUnit # "USD/month"
                        THEN "wrong-quote-unit"
                         ELSE IF input.quoteSubject # input.subject
                             THEN "wrong-quote-subject"
                             ELSE IF input.quoteScope # input.dependencyScope
                                  THEN "wrong-quote-scope"
                                  ELSE "none"

Classify(input) ==
    IF ~StateObserved(input)
    THEN "not-assessed"
    ELSE IF input.state # "expired"
         THEN "not-eligible"
         ELSE IF ~ExpiryProven(input)
              THEN "not-assessed"
              ELSE IF ~TimestampsValid(input)
                   THEN "not-assessed"
                   ELSE IF Elapsed(input) > LookbackSeconds
                        THEN "not-assessed"
                        ELSE IF input.protection = "unknown"
                             THEN "not-assessed"
                             ELSE IF Elapsed(input) < ThresholdSeconds
                             THEN "below-threshold"
                             ELSE IF input.protection = "proven"
                                  THEN "excluded"
                                  ELSE IF input.cost = MissingRate
                                       THEN "expired-unpriced"
                                       ELSE IF ~CostValid(input)
                                            THEN "not-assessed"
                                                 ELSE IF ~PriceFresh(input)
                                                      THEN "not-assessed"
                                                      ELSE "priced"

SavingsOf(input) == IF Classify(input) = "priced" THEN input.cost ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> SavingsOf(input),
     remediation |-> "none",
     input |-> input]

NoResult ==
    [classification |-> "no-result",
     savings |-> 0,
     remediation |-> "none",
     input |-> ExpiredEnv]

ResourceBoundQuoteAvailable(input) == FALSE

PublicResult(input) ==
    IF Classify(input) = "not-eligible"
    THEN NoResult
    ELSE IF QuoteClaimError(input) # "none"
    THEN [classification |-> "not-assessed", savings |-> 0,
          remediation |-> "none", input |-> input]
    ELSE IF Classify(input) = "priced" /\ ResourceBoundQuoteAvailable(input)
         THEN Result(input)
         ELSE IF Classify(input) = "priced"
              THEN [classification |-> "expired-unpriced", savings |-> 0,
                    remediation |-> "none", input |-> input]
              ELSE Result(input)

ConsumerPublication(input) ==
    LET item == PublicResult(input)
    IN IF item = NoResult THEN <<>> ELSE <<item>>

ConsumerResult(rows) == IF Len(rows) = 0 THEN NoResult ELSE Head(rows)

Calls ==
    CASE Scenario = "happy" -> <<ValidCallerQuoteEnv, ScopedSiblingEnv,
                                  ValidCallerQuoteEnv, WrongQuoteScopeEnv,
                                  ValidCallerQuoteEnv>>
      [] Scenario = "failure" -> <<ExpiredEnv, NoExpiryEnv, ActiveEnv>>
      [] Scenario = "edge" -> <<BoundaryEnv>>
CallLimit == Len(Calls)
ResultValue(value) == value = NoResult \/ \E input \in AllInputs : value = PublicResult(input)
PublicationValue(value) == \E input \in AllInputs : value = PublicResult(input)

VARIABLES phase, call, public_result, consumer_result, history, publication, scoped_publication, scoped_batch_published
vars == <<phase, call, public_result, consumer_result, history, publication, scoped_publication, scoped_batch_published>>

ScopeKey(input) == <<CheckId, input.subject, input.dependencyScope>>
ScopedBatch == <<ValidCallerQuoteEnv, ScopedSiblingEnv, ValidCallerQuoteEnv>>
ConflictingBatch == <<ValidCallerQuoteEnv, ConflictingEvidenceEnv>>
ReverseConflictingBatch == <<ConflictingEvidenceEnv, ValidCallerQuoteEnv>>
ScopedBatchFirstPositions(batch) ==
    {index \in 1..Len(batch) :
        ~\E prior \in 1..(index - 1) :
            ScopeKey(batch[prior]) = ScopeKey(batch[index])}
ScopedBatchRows(batch) ==
    {<<ScopeKey(batch[index]), batch[index]>> :
        index \in ScopedBatchFirstPositions(batch)}
ScopedBatchConflictFree(batch) ==
    \A index \in 1..Len(batch) :
        \A prior \in 1..(index - 1) :
            (ScopeKey(batch[prior]) = ScopeKey(batch[index]) =>
                batch[prior] = batch[index])

ScopedBatchPublication(batch) ==
    IF ScopedBatchConflictFree(batch)
    THEN ScopedBatchRows(batch)
    ELSE {}

ScopedBatchExpectedItems ==
    {<<ScopeKey(ScopedBatch[1]), ScopedBatch[1]>>,
     <<ScopeKey(ScopedBatch[2]), ScopedBatch[2]>>}

PublishScopedBatch ==
    /\ Scenario = "happy"
    /\ phase = "ready"
    /\ scoped_publication = {}
    /\ scoped_publication' = ScopedBatchPublication(ScopedBatch)
    /\ scoped_batch_published' = TRUE
    /\ UNCHANGED <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ scoped_publication = {}
    /\ scoped_batch_published = FALSE

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == PublicResult(Calls[call])
       IN /\ public_result' = result
          /\ publication' = ConsumerPublication(Calls[call])
          /\ consumer_result' = ConsumerResult(publication')
          /\ history' = IF result = NoResult THEN history ELSE Append(history, result)
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call
    /\ UNCHANGED <<scoped_publication, scoped_batch_published>>

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ PublishScopedBatch \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ \A i \in 1..CallLimit : Calls[i] \in AllInputs
    /\ Len(Calls) = CallLimit
    /\ ResultValue(public_result)
    /\ ResultValue(consumer_result)
    /\ Len(history) <= CallLimit
    /\ \A i \in 1..Len(history) : ResultValue(history[i])
    /\ Len(publication) <= 1
    /\ (Len(publication) = 0 \/ \E input \in AllInputs : publication = <<PublicResult(input)>>)
    /\ scoped_publication \subseteq {<<ScopeKey(input), input>> : input \in AllInputs}
    /\ scoped_batch_published \in BOOLEAN
    /\ (scoped_batch_published => scoped_publication = ScopedBatchExpectedItems)
    /\ (~scoped_batch_published => scoped_publication = {})

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.dependencyScope \in {"", MissingDependencyScope,
                                         "team-a/cluster-a", "team-a/cluster-b"}
         /\ input.subject \in {"preview-a"}
         /\ input.quotePresent \in BOOLEAN
         /\ input.quoteAmount \in {-1, 4500}
         /\ input.quoteCurrency \in {"USD", "EUR"}
         /\ input.quoteUnit \in {"USD/month", "USD/hour"}
         /\ input.quoteSubject \in {"preview-a", "preview-b"}
         /\ input.quoteScope \in {"team-a/cluster-a", "team-a/cluster-b"}
         /\ input.state \in States
         /\ input.expiredAtSeconds \in {MissingRate, -1, 1000, 2000, 1000 + 20 * DAY_SECONDS}
         /\ input.evaluatedSeconds \in {1000, 1000 + 7 * DAY_SECONDS - 1,
                                         1000 + 7 * DAY_SECONDS, 1000 + 8 * DAY_SECONDS,
                                         1000 + 8 * DAY_SECONDS + 1, 1000 + LookbackSeconds,
                                         1000 + LookbackSeconds + 1, 1000 + 40 * DAY_SECONDS}
         /\ input.cost \in {MissingRate, -1, ProvenCost}
         /\ input.priceAtSeconds \in {MissingRate, 1000, 2000, 1000 + 8 * DAY_SECONDS,
                                      1000 + 8 * DAY_SECONDS + 1, 1000 + 20 * DAY_SECONDS}
         /\ input.protection \in {"proven", "clear", "unknown"}

ClassificationIsolation ==
    /\ \A input \in AllInputs :
         (input.state = "expired" => Classify(input) # "not-eligible")
    /\ \A input \in AllInputs :
        (input.state \in {"active", "terminated"} => Classify(input) = "not-eligible")
    /\ Classify(NoStateEnv) = "not-assessed"
    /\ Classify(ActiveEnv) = "not-eligible"
    /\ Classify(ExpiredEnv) = "priced"
    /\ PublicResult(ExpiredEnv).classification = "expired-unpriced"
    /\ PublicResult(ExpiredEnv).savings = 0
    /\ Classify(BoundaryEnv) = "priced"
    /\ Elapsed(FutureExpiryEnv) = -1000
    /\ Classify(FutureExpiryEnv) = "below-threshold"
    /\ PublicResult(FutureExpiryEnv).classification = "below-threshold"
    /\ PublicResult(ActiveEnv) = NoResult

ThresholdEitherSide ==
    /\ (\A input \in AllInputs :
        ((StateObserved(input) /\ input.state = "expired"
            /\ ExpiryProven(input) /\ TimestampsValid(input)
            /\ WithinLookback(input)
            /\ input.protection # "unknown"
            /\ (input.cost = MissingRate \/ (CostValid(input) /\ PriceFresh(input)))) =>
            (((Classify(input) = "priced" \/ Classify(input) = "expired-unpriced"
                \/ Classify(input) = "excluded")
                <=> Elapsed(input) >= ThresholdSeconds)
            /\ ((Classify(input) = "below-threshold")
                <=> Elapsed(input) < ThresholdSeconds))))
    /\ Elapsed(ExpiredEnv) = 8 * DAY_SECONDS
    /\ Elapsed(BoundaryEnv) = ThresholdSeconds
    /\ Classify(BoundaryEnv) = "priced"
    /\ Classify(InsideEnv) = "below-threshold"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        (Classify(input) \in {"not-assessed", "expired-unpriced"} =>
            SavingsOf(input) = 0)
    /\ Classify(NoExpiryEnv) = "not-assessed"
    /\ Classify(NoStateEnv) = "not-assessed"
    /\ Classify(InvalidEnv) = "not-assessed"
    /\ Classify(ExpiredUnpricedEnv) = "expired-unpriced"
    /\ SavingsOf(ExpiredUnpricedEnv) = 0

PricedSavingsEqualsProvenCost ==
    \A input \in AllInputs :
        Classify(input) = "priced" => SavingsOf(input) = input.cost /\ input.cost >= 0

ProtectionBlocksGuidance ==
    \A input \in AllInputs :
        (input.protection = "proven" /\ input.state = "expired"
            /\ ExpiryProven(input) /\ TimestampsValid(input)
            /\ WithinLookback(input) /\ Elapsed(input) >= ThresholdSeconds =>
             Classify(input) = "excluded")
    /\ Classify(ProtectedEnv) = "excluded"
    /\ SavingsOf(ProtectedEnv) = 0

UnknownProtectionIsNotAssessed ==
    /\ Classify(UnknownProtectionEnv) = "not-assessed"
    /\ Classify(UnknownProtectionEnv) # "excluded"
    /\ SavingsOf(UnknownProtectionEnv) = 0
    /\ Classify(UnknownProtectionInsideEnv) = "not-assessed"
    /\ Elapsed(UnknownProtectionInsideEnv) < ThresholdSeconds
    /\ \A input \in AllInputs :
        (input.protection = "unknown" =>
            /\ Classify(input) = "not-assessed"
            /\ Classify(input) # "below-threshold")

InvalidExpiryIsNotPriced ==
    /\ \A input \in AllInputs :
        ((StateObserved(input) /\ input.state = "expired"
            /\ ExpiryProven(input)
            /\ (~TimestampsValid(input) \/ Elapsed(input) > LookbackSeconds))
            => Classify(input) = "not-assessed")
    /\ Elapsed(FutureExpiryEnv) < 0
    /\ Classify(FutureExpiryEnv) = "below-threshold"

InvalidCostOrPriceIsNotPriced ==
    \A input \in AllInputs :
        ((StateObserved(input) /\ input.state = "expired" /\ ExpiryProven(input)
            /\ TimestampsValid(input) /\ Elapsed(input) >= 0
            /\ WithinLookback(input)
            /\ input.protection = "clear" /\ Elapsed(input) >= ThresholdSeconds
            /\ ((~CostValid(input) /\ input.cost # MissingRate)
                \/ (input.cost # MissingRate /\ ~PriceDateValid(input))
                \/ (input.cost # MissingRate /\ PriceDateValid(input) /\ ~PriceFresh(input))))
            => Classify(input) = "not-assessed")

InvalidValueIsNotPriced ==
    /\ InvalidExpiryIsNotPriced
    /\ InvalidCostOrPriceIsNotPriced
    /\ Classify(InvalidEnv) = "not-assessed"
    /\ Classify(UndatedPriceEnv) = "not-assessed"
    /\ Classify(InvalidPriceDateEnv) = "not-assessed"
    /\ Classify(InvalidCostEnv) = "not-assessed"
    /\ Classify(FreshPriceEnv) = "priced"
    /\ PriceFresh(FreshPriceEnv)
    /\ Elapsed(FreshPriceEnv) = 8 * DAY_SECONDS
    /\ ExpiryFresh(StalePriceEnv)
    /\ ~PriceFresh(StalePriceEnv)
    /\ Classify(StalePriceEnv) = "not-assessed"
    /\ Elapsed(StalePriceEnv) = 20 * DAY_SECONDS
    /\ Classify(OutsideLookbackEnv) = "not-assessed"
    /\ ~ExpiryFresh(OutsideLookbackEnv)
    /\ Elapsed(LookbackBoundaryEnv) = LookbackSeconds
    /\ Classify(LookbackBoundaryEnv) = "priced"
    /\ Elapsed(OutsideLookbackEnv) = LookbackSeconds + 1
    /\ Classify(OutsideLookbackEnv) = "not-assessed"

EvaluatedCalls == IF phase = "ready" THEN call - 1 ELSE call
VisibleCalls == {i \in 1..EvaluatedCalls : PublicResult(Calls[i]) # NoResult}
VisibleCallsThrough(i) == {j \in 1..i : PublicResult(Calls[j]) # NoResult}
HistoryMatchesCalls ==
    /\ Len(history) = Cardinality(VisibleCalls)
    /\ \A i \in VisibleCalls :
        history[Cardinality(VisibleCallsThrough(i))] = PublicResult(Calls[i])
    /\ public_result = IF EvaluatedCalls = 0 THEN NoResult
                       ELSE PublicResult(Calls[EvaluatedCalls])
    /\ consumer_result = public_result

ScopedIdentityBatchSafety ==
    /\ ValidCallerQuoteEnv.subject = ScopedSiblingEnv.subject
    /\ (scoped_batch_published => scoped_publication = ScopedBatchExpectedItems)
    /\ (~scoped_batch_published => scoped_publication = {})
    /\ ValidCallerQuoteEnv.dependencyScope # ScopedSiblingEnv.dependencyScope
    /\ ScopeKey(ScopedBatch[1]) = ScopeKey(ScopedBatch[3])
    /\ ScopeKey(ScopedBatch[1]) # ScopeKey(ScopedBatch[2])
    /\ ScopedBatchFirstPositions(ScopedBatch) = {1, 2}
    /\ ScopedBatchConflictFree(ScopedBatch)
    /\ Cardinality(ScopedBatchRows(ScopedBatch)) = 2
    /\ ScopedBatchRows(ScopedBatch) =
        {<<ScopeKey(ScopedBatch[index]), ScopedBatch[index]>> :
            index \in {1, 2}}
    /\ (scoped_publication # {} => scoped_publication = ScopedBatchExpectedItems)
    /\ ~ScopedBatchConflictFree(ConflictingBatch)
    /\ ~ScopedBatchConflictFree(ReverseConflictingBatch)
    /\ ScopedBatchConflictFree(ScopedBatch)
    /\ ScopedBatchRows(ScopedBatch) =
        ScopedBatchRows(<<ValidCallerQuoteEnv, ScopedSiblingEnv, ValidCallerQuoteEnv>>)

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (public_result # NoResult =>
        Len(history) > 0 /\ consumer_result = history[Len(history)])

NoPublicPricedResultWithoutResolvedQuote ==
    /\ \A input \in AllInputs : ~ResourceBoundQuoteAvailable(input)
    /\ \A input \in AllInputs :
         (PublicResult(input) = NoResult
             \/ PublicResult(input).remediation = "none")
    /\ PublicResult(ActiveEnv) = NoResult
    /\ PublicResult(TerminatedEnv) = NoResult
    /\ PublicResult(MissingScopeEnv).classification = "not-assessed"
    /\ PublicResult(EmptyScopeEnv).classification = "not-assessed"
    /\ QuoteClaimError(MissingScopeEnv) = "missing-dependency-scope"
    /\ QuoteClaimError(EmptyScopeEnv) = "missing-dependency-scope"
    /\ (public_result = NoResult \/ public_result.remediation = "none")
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" /\ QuoteClaimError(input) = "none" =>
             PublicResult(input) =
                 [classification |-> "expired-unpriced", savings |-> 0,
                  remediation |-> "none", input |-> input])
    /\ \A input \in AllInputs :
         (PublicResult(input) = NoResult
             \/ PublicResult(input).classification # "priced")
CallerQuoteClaimsAreNotAuthority ==
    /\ \A input \in AllInputs : input.quotePresent => ~ResourceBoundQuoteAvailable(input)
    /\ ~ResourceBoundQuoteAvailable(ValidCallerQuoteEnv)
    /\ QuoteClaimError(ValidCallerQuoteEnv) = "none"
    /\ PublicResult(ValidCallerQuoteEnv).classification = "expired-unpriced"
    /\ PublicResult(ValidCallerQuoteEnv).savings = 0
    /\ QuoteClaimError(WrongQuoteScopeEnv) = "wrong-quote-scope"
    /\ QuoteClaimError(WrongQuoteCurrencyEnv) = "wrong-quote-currency"
    /\ QuoteClaimError(WrongQuoteUnitEnv) = "wrong-quote-unit"
    /\ QuoteClaimError(WrongQuoteSubjectEnv) = "wrong-quote-subject"
    /\ QuoteClaimError(NegativeQuoteEnv) = "invalid-quote-amount"
    /\ QuoteClaimError(MissingScopeEnv) = "missing-dependency-scope"
    /\ \A input \in {WrongQuoteScopeEnv, WrongQuoteCurrencyEnv,
                       WrongQuoteUnitEnv, WrongQuoteSubjectEnv,
                       NegativeQuoteEnv, MissingScopeEnv} :
         /\ PublicResult(input).classification = "not-assessed"
         /\ PublicResult(input).savings = 0

NoUnverifiedPublication ==
    /\ \A input \in AllInputs :
         (Classify(input) # "priced" => SavingsOf(input) = 0)
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" /\ QuoteClaimError(input) = "none" =>
             (PublicResult(input).classification = "expired-unpriced"
                 /\ PublicResult(input).savings = 0))
    /\ \A input \in AllInputs :
         (PublicResult(input) = NoResult \/ PublicResult(input).classification # "priced")
    /\ PublicResult(FutureExpiryEnv).classification = "below-threshold"
    /\ PublicResult(FutureExpiryEnv).savings = 0
    /\ \A input \in AllInputs :
         (PublicResult(input) = NoResult
             \/ PublicResult(input).savings = 0)
    /\ (public_result = NoResult => publication = <<>>)
    /\ (public_result # NoResult => publication = <<public_result>>)
    /\ (consumer_result = NoResult => publication = <<>>)
    /\ (consumer_result # NoResult =>
         /\ Len(publication) = 1
         /\ Head(publication) = consumer_result
         /\ consumer_result.savings = 0)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

NoStalePublication ==
    /\ (public_result # NoResult =>
        Len(history) > 0 /\ public_result = history[Len(history)])
    /\ (public_result = NoResult => publication = <<>>)
    /\ (consumer_result = NoResult => publication = <<>>)
    /\ (consumer_result # NoResult =>
         /\ Len(publication) = 1
         /\ Head(publication) = consumer_result)
    /\ (phase = "done" /\ Calls[call] = ActiveEnv => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ scoped_batch_published
    /\ scoped_publication = ScopedBatchExpectedItems
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = PublicResult(ValidCallerQuoteEnv)
    /\ history[1].classification = "expired-unpriced"
    /\ history[1].savings = 0
    /\ history[2] = PublicResult(ScopedSiblingEnv)
    /\ history[2].classification = "expired-unpriced"
    /\ history[2].savings = 0
    /\ ScopeKey(history[1].input) # ScopeKey(history[2].input)
    /\ history[3] = history[1]
    /\ history[4] = PublicResult(WrongQuoteScopeEnv)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = PublicResult(ValidCallerQuoteEnv)
    /\ history[5] = history[1]
    /\ public_result = history[5]
    /\ consumer_result = history[5]
    /\ publication = <<history[5]>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = PublicResult(ExpiredEnv)
    /\ history[1].classification = "expired-unpriced"
    /\ history[1].savings = 0
    /\ history[2] = PublicResult(NoExpiryEnv)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ PublicResult(ActiveEnv) = NoResult
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = PublicResult(BoundaryEnv)
    /\ history[1].classification = "expired-unpriced"
    /\ history[1].savings = 0
    /\ Elapsed(BoundaryEnv) = ThresholdSeconds
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<history[1]>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
