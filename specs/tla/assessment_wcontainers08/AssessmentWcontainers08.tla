---- MODULE AssessmentWcontainers08 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers08"
CurInputID == "aws-inventory-v2-aiwcontainers08"
ConsumerID == "aws-inventory-v2-aitsavings"

\* The single stable Containers check ID of this slice.
CheckId == "wcontainers08.expired_preview_environment"

States == {"active", "expired", "terminated", "unobserved"}
DAYMS == 86400000
ThresholdMs == 7 * DAYMS
LookbackMs == 30 * DAYMS
\* Classifier input is a caller-asserted 4,500 USD cents amount; without an
\* AWS-resolved resource quote, the public consumer must keep it unpriced.
ProvenCost == 4500
MissingRate == -1

Env(state, expiredAt, evaluatedMs, cost, priceAt, protection) ==
     [state |-> state, expiredAt |-> expiredAt, evaluatedMs |-> evaluatedMs,
      cost |-> cost, priceAt |-> priceAt, protection |-> protection,
      subject |-> "preview-a", dependencyScope |-> "team-a/cluster-a",
      quotePresent |-> FALSE,
     quoteAuthority |-> "caller-claim", quoteAmount |-> 4500,
     quoteCurrency |-> "USD", quoteUnit |-> "USD/month",
     quoteSubject |-> "preview-a", quoteScope |-> "team-a/cluster-a"]

\* Deployed preview environment example: expired 8 days ago with the proven
\* monthly cost joined.
ExpiredEnv == Env("expired", 1000, 1000 + 8 * DAYMS, ProvenCost, 1000, "clear")
\* The same environment without a proven cost.
ExpiredUnpricedEnv == Env("expired", 1000, 1000 + 8 * DAYMS, MissingRate, MissingRate, "clear")
\* Protection or retention blocks cleanup guidance.
ProtectedEnv == Env("expired", 1000, 1000 + 8 * DAYMS, ProvenCost, 1000, "proven")
\* Protection unknown: not assessed (missing protection), never priced.
UnknownProtectionEnv == Env("expired", 1000, 1000 + 8 * DAYMS, ProvenCost, 1000, "unknown")
\* Unknown protection inside the grace period: still not assessed.
UnknownProtectionInsideEnv == Env("expired", 1000, 1000 + 7 * DAYMS - 1, ProvenCost, 1000, "unknown")
\* Boundary: expired exactly at the grace threshold.
BoundaryEnv == Env("expired", 1000, 1000 + 7 * DAYMS, ProvenCost, 1000, "clear")
\* One millisecond inside the grace threshold.
InsideEnv == Env("expired", 1000, 1000 + 7 * DAYMS - 1, ProvenCost, 1000, "clear")
\* Active counterexample: no match, no savings.
ActiveEnv == Env("active", MissingRate, 1000 + 8 * DAYMS, ProvenCost, 1000, "clear")
\* Observation interval removed: no proven expiry timestamp.
NoExpiryEnv == Env("expired", MissingRate, 1000 + 8 * DAYMS, ProvenCost, 1000, "clear")
\* Required field removed: lifecycle state unobserved.
NoStateEnv == Env("unobserved", 1000, 1000 + 8 * DAYMS, ProvenCost, 1000, "clear")
\* Invalid value: negative expiry timestamp.
InvalidEnv == Env("expired", -1, 1000 + 8 * DAYMS, ProvenCost, 1000, "clear")
UndatedPriceEnv == Env("expired", 1000, 1000 + 8 * DAYMS, ProvenCost, MissingRate, "clear")
InvalidPriceDateEnv == Env("expired", 1000, 1000 + 8 * DAYMS, ProvenCost, 1000 + 8 * DAYMS + 1, "clear")
\* A price is fresh when observed within the same supported lookback window.
FreshPriceEnv == Env("expired", 1000, 1000 + 8 * DAYMS, ProvenCost, 1000, "clear")
\* Price is stale while the expiry observation remains inside its lookback.
StalePriceEnv == Env("expired", 1000 + 20 * DAYMS, 1000 + 40 * DAYMS, ProvenCost, 1000, "clear")
\* The inclusive observation window boundary is still eligible.
LookbackBoundaryEnv == Env("expired", 1000, 1000 + LookbackMs, ProvenCost, 1000, "clear")
\* One millisecond beyond the supported observation window is unknown.
OutsideLookbackEnv == Env("expired", 1000, 1000 + LookbackMs + 1, ProvenCost, 1000, "clear")

\* This policy slice currently has no public resolved-quote input; caller
\* claims are validated but cannot establish price authority.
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
    [ValidCallerQuoteEnv EXCEPT !.dependencyScope = ""]
ScopedSiblingEnv ==
    [ValidCallerQuoteEnv EXCEPT !.dependencyScope = "team-a/cluster-b",
                                !.quoteScope = "team-a/cluster-b"]
ConflictingEvidenceEnv ==
    [ValidCallerQuoteEnv EXCEPT !.expiredAt = 2000]

AllInputs == {ExpiredEnv, ExpiredUnpricedEnv, ProtectedEnv, UnknownProtectionEnv,
              UnknownProtectionInsideEnv, BoundaryEnv, InsideEnv, ActiveEnv,
              NoExpiryEnv, NoStateEnv, InvalidEnv, UndatedPriceEnv, InvalidPriceDateEnv,
              LookbackBoundaryEnv, OutsideLookbackEnv, StalePriceEnv, FreshPriceEnv,
              ValidCallerQuoteEnv, WrongQuoteScopeEnv, WrongQuoteCurrencyEnv,
              WrongQuoteUnitEnv, WrongQuoteSubjectEnv, NegativeQuoteEnv, MissingScopeEnv,
              ScopedSiblingEnv, ConflictingEvidenceEnv}

StateObserved(input) == input.state \in {"active", "expired", "terminated"}
ExpiryProven(input) == input.expiredAt # MissingRate
TimestampsValid(input) ==
    /\ input.expiredAt >= 0
    /\ input.evaluatedMs >= 0
CostValid(input) == input.cost >= 0
Elapsed(input) == input.evaluatedMs - input.expiredAt
WithinLookback(input) == Elapsed(input) >= 0 /\ Elapsed(input) <= LookbackMs
PriceDateValid(input) == input.priceAt # MissingRate
    /\ input.priceAt >= 0
    /\ input.priceAt <= input.evaluatedMs
PriceFresh(input) == PriceDateValid(input)
    /\ input.evaluatedMs - input.priceAt <= LookbackMs
ExpiryFresh(input) == WithinLookback(input)

QuoteClaimError(input) ==
    IF input.dependencyScope = ""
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

\* The single classification path, mirroring cargo `classify` ordering:
\* observed state, expiry evidence, timestamp validity, missing protection
\* (gated before the threshold), threshold, proven protection, cost, dated price.
Classify(input) ==
    IF ~StateObserved(input)
    THEN "not-assessed"
    ELSE IF input.state # "expired"
         THEN "not-eligible"
         ELSE IF ~ExpiryProven(input)
              THEN "not-assessed"
              ELSE IF ~TimestampsValid(input)
                   THEN "not-assessed"
                   ELSE IF ~WithinLookback(input)
                        THEN "not-assessed"
                        ELSE IF input.protection = "unknown"
                             THEN "not-assessed"
                             ELSE IF Elapsed(input) < ThresholdMs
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

\* This public consumer receives no resolved AWS quote bound to the exact
\* subject and dependency scope; pricing is unavailable.
ResourceBoundQuoteAvailable(input) == FALSE

PublicResult(input) ==
    IF QuoteClaimError(input) # "none"
    THEN [classification |-> "not-assessed", savings |-> 0,
          remediation |-> "none", input |-> input]
    ELSE IF Classify(input) = "priced" /\ ResourceBoundQuoteAvailable(input)
         THEN Result(input)
         ELSE IF Classify(input) = "priced"
              THEN [classification |-> "expired-unpriced", savings |-> 0,
                    remediation |-> "none", input |-> input]
              ELSE Result(input)

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     remediation |-> "none",
     input |-> Env("unobserved", MissingRate, 0, MissingRate, MissingRate, "unknown")]

Calls ==
    CASE Scenario = "happy" -> <<ValidCallerQuoteEnv, ScopedSiblingEnv,
                                  ValidCallerQuoteEnv, WrongQuoteScopeEnv,
                                  ValidCallerQuoteEnv>>
      [] Scenario = "failure" -> <<ExpiredEnv, NoExpiryEnv>>
      [] Scenario = "edge" -> <<BoundaryEnv>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {PublicResult(i) : i \in AllInputs}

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
    /\ LET result == PublicResult(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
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
    /\ publication \in {<<n>> : n \in 0..10000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.dependencyScope \in {"", "team-a/cluster-a", "team-a/cluster-b"}
         /\ input.subject \in {"preview-a"}
         /\ input.quotePresent \in BOOLEAN
         /\ input.quoteAmount \in -1..10000
         /\ input.quoteCurrency \in {"USD", "EUR"}
         /\ input.quoteUnit \in {"USD/month", "USD/hour"}
         /\ input.quoteSubject \in {"preview-a", "preview-b"}
         /\ input.quoteScope \in {"team-a/cluster-a", "team-a/cluster-b"}
         /\ input.state \in States
         /\ input.expiredAt \in {MissingRate} \cup 0..100000
         /\ input.evaluatedMs \in 0..3000000000
         /\ input.cost \in {MissingRate} \cup 0..10000
         /\ input.priceAt \in {MissingRate} \cup 0..3000000000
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

ThresholdEitherSide ==
    \A input \in AllInputs :
        (StateObserved(input) /\ input.state = "expired"
            /\ ExpiryProven(input) /\ TimestampsValid(input)
            /\ WithinLookback(input) /\ input.protection # "unknown" =>
            (Classify(input) = "priced" \/ Classify(input) = "expired-unpriced"
                \/ Classify(input) = "excluded"
                <=> Elapsed(input) >= ThresholdMs)
            /\ (Classify(input) = "below-threshold" <=> Elapsed(input) < ThresholdMs))
    /\ Elapsed(ExpiredEnv) = 8 * DAYMS
    /\ Elapsed(BoundaryEnv) = ThresholdMs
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
            /\ Elapsed(input) >= ThresholdMs =>
            Classify(input) = "excluded")
    /\ Classify(ProtectedEnv) = "excluded"
    /\ SavingsOf(ProtectedEnv) = 0

\* Unknown protection is not assessed, distinct from the proven exclusion,
\* and gates before the threshold: even inside grace it is not BelowThreshold.
UnknownProtectionIsNotAssessed ==
    /\ Classify(UnknownProtectionEnv) = "not-assessed"
    /\ Classify(UnknownProtectionEnv) # "excluded"
    /\ SavingsOf(UnknownProtectionEnv) = 0
    /\ Classify(UnknownProtectionInsideEnv) = "not-assessed"
    /\ Elapsed(UnknownProtectionInsideEnv) < ThresholdMs
    /\ \A input \in AllInputs :
        (input.protection = "unknown" =>
            /\ Classify(input) = "not-assessed"
            /\ Classify(input) # "below-threshold")

InvalidValueIsNotPriced ==
    \A input \in AllInputs :
        (~TimestampsValid(input) \/ ~WithinLookback(input)
            \/ (~CostValid(input) /\ input.cost # MissingRate)
            \/ (input.cost # MissingRate /\ ~PriceDateValid(input))
            \/ (input.cost # MissingRate /\ PriceDateValid(input) /\ ~PriceFresh(input)))
        => Classify(input) = "not-assessed"
    /\ Classify(InvalidEnv) = "not-assessed"
    /\ Classify(UndatedPriceEnv) = "not-assessed"
    /\ Classify(InvalidPriceDateEnv) = "not-assessed"
    /\ Classify(FreshPriceEnv) = "priced"
    /\ PriceFresh(FreshPriceEnv)
    /\ Elapsed(FreshPriceEnv) = 8 * DAYMS
    /\ ExpiryFresh(StalePriceEnv)
    /\ ~PriceFresh(StalePriceEnv)
    /\ Classify(StalePriceEnv) = "not-assessed"
    /\ Elapsed(StalePriceEnv) = 20 * DAYMS
    /\ Classify(OutsideLookbackEnv) = "not-assessed"
    /\ ~ExpiryFresh(OutsideLookbackEnv)
    /\ Elapsed(LookbackBoundaryEnv) = LookbackMs
    /\ Classify(LookbackBoundaryEnv) = "priced"
    /\ Elapsed(OutsideLookbackEnv) = LookbackMs + 1
    /\ Classify(OutsideLookbackEnv) = "not-assessed"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = PublicResult(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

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

ScopedIdentityBatchSafety ==
    /\ ValidCallerQuoteEnv.subject = ScopedSiblingEnv.subject
    /\ ValidCallerQuoteEnv.dependencyScope # ScopedSiblingEnv.dependencyScope
    /\ ScopeKey(ScopedBatch[1]) = ScopeKey(ScopedBatch[3])
    /\ ScopeKey(ScopedBatch[1]) # ScopeKey(ScopedBatch[2])
    /\ ScopedBatchFirstPositions(ScopedBatch) = {1, 2}
    /\ ScopedBatchConflictFree(ScopedBatch)
    /\ Cardinality(ScopedBatchRows(ScopedBatch)) = 2
    /\ ScopedBatchRows(ScopedBatch) =
        {<<ScopeKey(ScopedBatch[index]), ScopedBatch[index]>> :
            index \in {1, 2}}
    /\ ~ScopedBatchConflictFree(ConflictingBatch)
    /\ ~ScopedBatchConflictFree(ReverseConflictingBatch)
    /\ ScopedBatchConflictFree(ScopedBatch)
    /\ ScopedBatchRows(ScopedBatch) =
        ScopedBatchRows(<<ValidCallerQuoteEnv, ScopedSiblingEnv, ValidCallerQuoteEnv>>)

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoPublicPricedResultWithoutResolvedQuote ==
    /\ \A input \in AllInputs : ~ResourceBoundQuoteAvailable(input)
    /\ \A input \in AllInputs : PublicResult(input).remediation = "none"
    /\ (public_result # NoResult => public_result.remediation = "none")
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" =>
             /\ PublicResult(input).classification = "expired-unpriced"
             /\ PublicResult(input).savings = 0)
    /\ \A input \in AllInputs : PublicResult(input).classification # "priced"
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
         (Classify(input) = "priced" =>
             (PublicResult(input).classification = "expired-unpriced"
                 /\ PublicResult(input).savings = 0))
    /\ \A input \in AllInputs : PublicResult(input).classification # "priced"
    /\ \A input \in AllInputs :
         (PublicResult(input).classification = "expired-unpriced"
             => PublicResult(input).savings = 0)
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "expired-unpriced" => publication = <<>>)
    /\ (public_result.classification = "expired-unpriced"
        /\ public_result.input.cost # MissingRate => public_result.savings = 0)
    /\ (public_result.classification = "excluded" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

NoStalePublication ==
    /\ (Len(history) > 0 /\
        history[Len(history)].classification # "priced") => publication = <<>>
    /\ (public_result # NoResult =>
        public_result = history[Len(history)])

HappyWitness ==
    /\ Scenario = "happy"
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
    /\ publication = <<>>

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
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = PublicResult(BoundaryEnv)
    /\ history[1].classification = "expired-unpriced"
    /\ history[1].savings = 0
    /\ Elapsed(BoundaryEnv) = ThresholdMs
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
