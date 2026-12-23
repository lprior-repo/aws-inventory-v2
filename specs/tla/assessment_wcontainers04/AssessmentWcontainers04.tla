---- MODULE AssessmentWcontainers04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "profile-missing-rate", "profile-scope-recovery", "profile-active", "premium-wrong-unit", "premium-wrong-currency", "premium-wrong-tier", "premium-fractional-dollar", "interval-recovery"}
ASSUME Scenario \in Scenarios

Accounts == {"123456789012", "999999999999"}
SubjectIds == {1, 2}

AssessmentID == "aws-inventory-v2-aiwcontainers04"
CurInputID == "aws-inventory-v2-aiwebs02"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"extended-support-premium", "idle-fargate-profile"}
StableCheckIds == {"containers.extended_support_premium", "containers.idle_fargate_profile"}
CheckId(check) == IF check = "extended-support-premium"
                   THEN "containers.extended_support_premium"
                   ELSE "containers.idle_fargate_profile"
Kinds == {"eks-cluster", "fargate-profile"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible", "hygiene-only"}
PriceItems == {"eks-premium"}
MissingRate == -3


MissingQty == -1

USDScaledPerDollar == 10000
HalfDollarRate == USDScaledPerDollar \div 2
RateDomain == {MissingRate, -1, HalfDollarRate}
USDMinorUnitsPerDollar == 100
Threshold == 100 * USDScaledPerDollar
ThresholdInCents == 100 * USDMinorUnitsPerDollar
ThresholdInMinorUnitsNumerator == Threshold * USDMinorUnitsPerDollar
LookbackDays == 30

EligibleKind(check) == IF check = "extended-support-premium" THEN "eks-cluster" ELSE "fargate-profile"

ClusterEvid(days, hours, tasks) ==
    [kind |-> "eks-cluster", ended |-> days, hours |-> hours,
     lastTask |-> 0, tasks |-> tasks, tasksObserved |-> TRUE,
     standbyObserved |-> TRUE, standbyRole |-> FALSE, scopeComplete |-> TRUE,
     protected |-> FALSE, retention |-> 0,
     intervalStart |-> 365, intervalEnd |-> 0, intervalComplete |-> TRUE,
     intervalObserved |-> TRUE]
ProfileEvid(days, tasks, scope) ==
    [kind |-> "fargate-profile", ended |-> 0, hours |-> 0,
     lastTask |-> days, tasks |-> tasks, tasksObserved |-> TRUE,
     standbyObserved |-> TRUE, standbyRole |-> FALSE, scopeComplete |-> scope,
     protected |-> FALSE, retention |-> 0,
     intervalStart |-> 365, intervalEnd |-> 0, intervalComplete |-> TRUE,
     intervalObserved |-> TRUE]

PriceIndex(eksPremium) == [item \in PriceItems |-> eksPremium]
FullRates == PriceIndex(HalfDollarRate)

Input(check, evid, rates, account, subject) ==
    [check |-> check, evid |-> evid, rates |-> rates, threshold |-> Threshold,
     account |-> account, subject |-> subject, unitValid |-> TRUE, currencyValid |-> TRUE,
     tierValid |-> TRUE]

ClusterInput == Input("extended-support-premium", ClusterEvid(45, 200, 0), FullRates,
                      "123456789012", 1)


NoQtyInput == Input("extended-support-premium", ClusterEvid(45, MissingQty, 0), FullRates,
                    "123456789012", 1)
NoRateInput == Input("extended-support-premium", ClusterEvid(45, 200, 0), PriceIndex(MissingRate),
                     "123456789012", 1)
NoProfileRateInput == Input("idle-fargate-profile", ProfileEvid(200, 0, TRUE), PriceIndex(MissingRate),
                            "123456789012", 2)
NoProfileScopeInput == Input("idle-fargate-profile", ProfileEvid(200, 0, FALSE), FullRates,
                             "123456789012", 2)
ActiveProfileInput == Input("idle-fargate-profile", ProfileEvid(200, 1, TRUE), FullRates,
                            "123456789012", 2)
ProfileInput == Input("idle-fargate-profile", ProfileEvid(200, 0, TRUE), FullRates,
                      "123456789012", 2)
MissingTasksInput == [ProfileInput EXCEPT !.evid.tasksObserved = FALSE]
MissingStandbyInput == [ProfileInput EXCEPT !.evid.standbyObserved = FALSE]
DeclaredStandbyInput == [ProfileInput EXCEPT !.evid.standbyRole = TRUE]
BoundaryInput == Input("extended-support-premium", ClusterEvid(45, 200, 0), FullRates,
                       "123456789012", 1)
InsideSupportInput == Input("extended-support-premium", ClusterEvid(0, 100, 0), FullRates,
                            "123456789012", 1)
FutureSupportInput == Input("extended-support-premium", ClusterEvid(-3, 100, 0), FullRates,
                            "123456789012", 1)
InvalidUnitInput == [Input("extended-support-premium", ClusterEvid(45, 100, 0), FullRates,
                           "123456789012", 1) EXCEPT !.unitValid = FALSE]
InvalidCurrencyInput == [Input("extended-support-premium", ClusterEvid(45, 100, 0), FullRates,
                               "123456789012", 1) EXCEPT !.currencyValid = FALSE]
InvalidTierInput == [Input("extended-support-premium", ClusterEvid(45, 100, 0), FullRates,
                           "123456789012", 1) EXCEPT !.tierValid = FALSE]
FractionalRateInput == Input("extended-support-premium", ClusterEvid(45, 200, 0), PriceIndex(HalfDollarRate),
                            "123456789012", 1)
FractionalBelowInput == Input("extended-support-premium", ClusterEvid(45, 199, 0), PriceIndex(HalfDollarRate),
                              "123456789012", 1)
NegativeSubunitRateInput == Input("extended-support-premium", ClusterEvid(45, 1, 0), PriceIndex(-1),
                                  "123456789012", 1)
MissingIntervalInput == [ClusterInput EXCEPT !.evid.intervalObserved = FALSE]
StaleIntervalInput == [ClusterInput EXCEPT !.evid.intervalEnd = 1]
IncompleteIntervalInput == [ClusterInput EXCEPT !.evid.intervalComplete = FALSE]
InsufficientIntervalInput == [ClusterInput EXCEPT !.evid.intervalStart = 1]
InsufficientProfileIntervalInput == [ProfileInput EXCEPT !.evid.intervalStart = 30]
ReversedIntervalInput == [ClusterInput EXCEPT !.evid.intervalStart = 0, !.evid.intervalEnd = 1]
EmptyIntervalInput == [ClusterInput EXCEPT !.evid.intervalStart = 0, !.evid.intervalEnd = 0]
NonpositiveHoursInput == [Input("extended-support-premium", ClusterEvid(45, 0, 0), FullRates,
                               "123456789012", 1) EXCEPT !.evid.intervalStart = 365]



Quantity(input) ==
    IF input.check = "extended-support-premium" THEN input.evid.hours ELSE MissingQty

PriceItem(check) == IF check = "extended-support-premium" THEN "eks-premium" ELSE "no-priced-item"

Rate(input) ==
    IF PriceItem(input.check) \in DOMAIN input.rates
    THEN input.rates[PriceItem(input.check)]
    ELSE MissingRate

IndexedOfferPresent(input) ==
    PriceItem(input.check) \in DOMAIN input.rates
    /\ Rate(input) # MissingRate

RateOracleMatchesCheck(input) ==
    input.check = "extended-support-premium"
    /\ PriceItem(input.check) \in PriceItems
    /\ IndexedOfferPresent(input)

QuantityMissing(input) == Quantity(input) = MissingQty
RateMissing(input) == input.check = "extended-support-premium" /\ Rate(input) = MissingRate

Eligible(input) == input.evid.kind = EligibleKind(input.check)

InsideSupport(input) == input.check = "extended-support-premium" /\ input.evid.ended <= 0
ObservationValid(input) ==
    input.evid.intervalObserved
    /\ input.evid.intervalComplete
    /\ input.evid.intervalEnd = 0
    /\ input.evid.intervalStart > input.evid.intervalEnd
    /\ IF input.check = "extended-support-premium"
       THEN (input.evid.hours = MissingQty \/ input.evid.hours > 0)
            /\ input.evid.intervalStart >= IF input.evid.hours = MissingQty THEN 1 ELSE (input.evid.hours - 1) \div 24 + 1
       ELSE input.evid.intervalStart >= input.evid.lastTask
            /\ input.evid.intervalStart >= LookbackDays
IdleBeyondLookback(input) ==
    input.check = "idle-fargate-profile"
    /\ input.evid.lastTask > LookbackDays
DependencyScopeComplete(input) ==
    input.check # "idle-fargate-profile" \/ input.evid.scopeComplete

SignalReady(input) ==
    \/ (input.check = "extended-support-premium" /\ ~InsideSupport(input))
    \/ IdleBeyondLookback(input)

Delta(input) == Quantity(input) * Rate(input)
DeltaInMinorUnitsNumerator(input) == Delta(input) * USDMinorUnitsPerDollar



Classify(input) ==
    IF ~Eligible(input)
    THEN "not-eligible"
    ELSE IF ~ObservationValid(input)
    THEN "not-assessed"
    ELSE IF InsideSupport(input)
         THEN "not-eligible"
    ELSE IF ~SignalReady(input)
         THEN "not-eligible"
    ELSE IF input.check = "idle-fargate-profile" /\ ~input.evid.tasksObserved
         THEN "not-assessed"
    ELSE IF input.check = "idle-fargate-profile" /\ input.evid.tasks > 0
         THEN "not-eligible"
    ELSE IF input.check = "idle-fargate-profile" /\ ~input.evid.standbyObserved
         THEN "not-assessed"
    ELSE IF input.check = "idle-fargate-profile" /\ input.evid.standbyRole
         THEN "not-eligible"
    ELSE IF ~DependencyScopeComplete(input)
         THEN "not-assessed"
    ELSE IF input.check = "idle-fargate-profile"
         THEN "hygiene-only"
    ELSE IF QuantityMissing(input)
         THEN "not-assessed"
    ELSE IF RateMissing(input) \/ Rate(input) <= 0 \/ ~input.unitValid \/ ~input.currencyValid
              \/ ~input.tierValid
         THEN "not-assessed"
    ELSE IF Delta(input) >= input.threshold
         THEN "priced"
    ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
HygieneSavings(input) == IF Classify(input) = "hygiene-only" THEN 0 ELSE PricedSavings(input)

FindingPresent(input) == Classify(input) # "not-eligible"
FindingBasis(input) ==
    IF Classify(input) = "priced" THEN "gross"
    ELSE IF FindingPresent(input) THEN "uncertain-zero"
    ELSE "absent"
FindingCoverage(input) == IF FindingPresent(input) THEN "fresh" ELSE "none"
FindingSection(input) ==
    IF Classify(input) = "priced" THEN "complete"
    ELSE IF FindingPresent(input) THEN "partial"
    ELSE "none"
FindingReason(input) == "none"
FindingAmount(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
FindingCounts(input) == IF FindingPresent(input) THEN <<1, 1>> ELSE <<0, 0>>
Remediation(input) ==
    CASE Classify(input) = "priced" ->
           "plan and test an upgrade to a standard-support EKS version"
      [] Classify(input) = "below-threshold" ->
           "unknown: cost is below the savings recommendation threshold"
      [] Classify(input) = "hygiene-only" ->
           "review Fargate profile selectors and consider consolidation with the owner"
      [] Classify(input) = "not-eligible" ->
           "not eligible: workload evidence does not meet this check"
      [] OTHER ->
           "unknown: required workload, price, or observation evidence is incomplete"

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     remediation |-> Remediation(input),
     stableId |-> CheckId(input.check),
     findingPresent |-> FindingPresent(input),
     findingBasis |-> FindingBasis(input),
     findingAmount |-> FindingAmount(input),
     findingCoverage |-> FindingCoverage(input),
     findingReason |-> FindingReason(input),
     findingSection |-> FindingSection(input),
     findingCounts |-> FindingCounts(input),
     savingsInput |-> IF Classify(input) = "priced" THEN Delta(input) ELSE "none",
     input |-> input]

ResourceIdentity(input) ==
    <<input.account, input.check, input.subject>>

CrossAccountSameResourceNumber ==
    LET otherAccount == Input("extended-support-premium", ClusterEvid(45, 100, 0),
                              FullRates, "999999999999", 1)
    IN /\ otherAccount.subject = ClusterInput.subject
       /\ otherAccount.check = ClusterInput.check
       /\ otherAccount.account # ClusterInput.account
       /\ ResourceIdentity(otherAccount) # ResourceIdentity(ClusterInput)

NoResultInput == Input("extended-support-premium", ClusterEvid(0, 0, 0),
                       PriceIndex(MissingRate), "123456789012", 1)
NoResult == Result(NoResultInput)

Calls ==
    CASE Scenario = "happy" -> <<ClusterInput, ClusterInput>>
      [] Scenario = "failure" -> <<ClusterInput, NoQtyInput, NoRateInput>>
      [] Scenario = "edge" -> <<BoundaryInput>>
      [] Scenario = "profile-missing-rate" -> <<NoProfileRateInput>>
      [] Scenario = "profile-scope-recovery" -> <<ProfileInput, NoProfileScopeInput, ProfileInput>>
      [] Scenario = "profile-active" -> <<ProfileInput, ActiveProfileInput>>
      [] Scenario = "premium-wrong-unit" -> <<InvalidUnitInput>>
      [] Scenario = "premium-wrong-currency" -> <<InvalidCurrencyInput>>
      [] Scenario = "premium-wrong-tier" -> <<InvalidTierInput>>
      [] Scenario = "premium-fractional-dollar" -> <<FractionalRateInput, FractionalBelowInput>>
      [] Scenario = "interval-recovery" -> <<ProfileInput, InsufficientProfileIntervalInput, ProfileInput,
                                               ClusterInput, MissingIntervalInput, StaleIntervalInput,
                                               IncompleteIntervalInput, InsufficientIntervalInput,
                                               ReversedIntervalInput, EmptyIntervalInput, NonpositiveHoursInput,
                                               ClusterInput>>
CallLimit == Len(Calls)
AllInputs == {Calls[i] : i \in 1..CallLimit}
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
RateOracleIsEksOnly ==
    \A input \in AllInputs :
        (RateOracleMatchesCheck(input) => input.check = "extended-support-premium")
        /\ (input.check = "idle-fargate-profile" => Rate(input) = MissingRate)
PublishableAmounts == {<<PricedSavings(input)>> : input \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication, publication_history
vars == <<phase, call, public_result, consumer_result, history, publication, publication_history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
                            ELSE <<>>
          /\ publication_history' = Append(publication_history, publication')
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
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ Len(history) <= CallLimit
    /\ \A i \in 1..Len(history) : history[i] \in ResultDomain
    /\ publication \in {<<>>} \cup PublishableAmounts
    /\ Len(publication_history) <= CallLimit
    /\ \A i \in 1..Len(publication_history) :
         publication_history[i] \in {<<>>} \cup PublishableAmounts

EvidenceTypes ==
    /\ CrossAccountSameResourceNumber
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.account \in Accounts
         /\ input.subject \in SubjectIds
         /\ input.evid.kind \in Kinds
         /\ input.evid.ended \in -3..60
         /\ (input.evid.hours \in {-1} \cup 0..200)
         /\ input.evid.lastTask \in 0..300
         /\ input.evid.tasks \in 0..2
         /\ input.evid.tasksObserved \in BOOLEAN
         /\ input.evid.standbyObserved \in BOOLEAN
         /\ input.evid.standbyRole \in BOOLEAN
         /\ input.evid.intervalStart \in 0..400
         /\ input.evid.intervalEnd \in 0..400
         /\ input.evid.intervalComplete \in BOOLEAN
         /\ input.evid.intervalObserved \in BOOLEAN
         /\ input.evid.scopeComplete \in BOOLEAN
         /\ "eks-premium" \in DOMAIN input.rates
         /\ input.rates["eks-premium"] \in RateDomain
         /\ input.unitValid \in BOOLEAN
         /\ input.currencyValid \in BOOLEAN
         /\ input.tierValid \in BOOLEAN
         /\ input.threshold = Threshold

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) \/ Classify(input) = "not-eligible")
    /\ Classify(ProfileInput) = "hygiene-only"
    /\ Classify(ClusterInput) = "priced"

SignalGatesEligibility ==
    \A input \in AllInputs :
        (input.check = "extended-support-premium" /\ InsideSupport(input) =>
            Classify(input) = "not-eligible")
    /\ Classify(InsideSupportInput) = "not-eligible"
    /\ Classify(FutureSupportInput) = "not-eligible"
    /\ Classify(FutureSupportInput) # "below-threshold"

ProfileHygieneNeverBills ==
    /\ Classify(ProfileInput) = "hygiene-only"
    /\ Classify(MissingTasksInput) = "not-assessed"
    /\ Classify(MissingStandbyInput) = "not-assessed"
    /\ Classify(DeclaredStandbyInput) = "not-eligible"
    /\ QuantityMissing(ProfileInput)
    /\ DependencyScopeComplete(ProfileInput)
    /\ ProfileInput.evid.tasks = 0
    /\ ProfileInput.evid.lastTask > LookbackDays
    /\ Classify(ProfileInput) # "priced"
    /\ PricedSavings(ProfileInput) = 0
    /\ HygieneSavings(ProfileInput) = 0
    /\ ProfileInput.evid.scopeComplete
ProfileActiveNotEligible ==
    /\ Classify(ActiveProfileInput) = "not-eligible"
    /\ Classify(ActiveProfileInput) # "priced"
    /\ PricedSavings(ActiveProfileInput) = 0
    /\ ActiveProfileInput.evid.tasks > 0



ThresholdEitherSide ==
    \A input \in AllInputs :
        (ObservationValid(input) /\ Eligible(input) /\ SignalReady(input) /\ DependencyScopeComplete(input) /\ input.check = "extended-support-premium" /\ ~QuantityMissing(input) /\ ~RateMissing(input) /\ Rate(input) > 0 /\ input.unitValid /\ input.currencyValid /\ input.tierValid =>
            (Classify(input) = "priced" <=> Delta(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> Delta(input) < input.threshold))
    /\ Delta(ClusterInput) = Threshold
    /\ Delta(FractionalRateInput) = Threshold
    /\ Delta(BoundaryInput) = Threshold
    /\ DeltaInMinorUnitsNumerator(ClusterInput) \div USDScaledPerDollar = ThresholdInCents
    /\ DeltaInMinorUnitsNumerator(ClusterInput) % USDScaledPerDollar = 0
    /\ Classify(BoundaryInput) = "priced"

FractionalPriceIsKnownAndPriced ==
    /\ Classify(FractionalRateInput) = "priced"
    /\ PricedSavings(FractionalRateInput) = Delta(FractionalRateInput)
    /\ Delta(FractionalRateInput) = Threshold
    /\ Rate(FractionalRateInput) = HalfDollarRate
    /\ DeltaInMinorUnitsNumerator(FractionalRateInput) = ThresholdInMinorUnitsNumerator
    /\ DeltaInMinorUnitsNumerator(FractionalRateInput) \div USDScaledPerDollar = ThresholdInCents
    /\ DeltaInMinorUnitsNumerator(FractionalRateInput) % USDScaledPerDollar = 0
    /\ Delta(FractionalBelowInput) = 995000
    /\ Classify(FractionalBelowInput) = "below-threshold"
    /\ DeltaInMinorUnitsNumerator(FractionalBelowInput) = 99500000
    /\ DeltaInMinorUnitsNumerator(FractionalBelowInput) % USDScaledPerDollar = 0
    /\ DeltaInMinorUnitsNumerator(FractionalBelowInput) \div USDScaledPerDollar = 9950
    /\ Threshold - Delta(FractionalBelowInput) = 5000

PriceMisalignedRatesNeverEarnSavings ==
    /\ ~InvalidUnitInput.unitValid
    /\ ~InvalidCurrencyInput.currencyValid
    /\ Classify(InvalidUnitInput) = "not-assessed"
    /\ Classify(InvalidUnitInput) # "priced"
    /\ Classify(InvalidCurrencyInput) = "not-assessed"
    /\ Classify(InvalidCurrencyInput) # "priced"
    /\ Classify(InvalidTierInput) = "not-assessed"
    /\ Classify(InvalidTierInput) # "priced"
    /\ PricedSavings(InvalidUnitInput) = 0
    /\ PricedSavings(InvalidCurrencyInput) = 0
    /\ PricedSavings(InvalidTierInput) = 0

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ QuantityMissing(NoQtyInput)
    /\ Classify(NoQtyInput) = "not-assessed"
    /\ Classify(NoQtyInput) # "below-threshold"
    /\ PricedSavings(NoQtyInput) = 0
    /\ RateMissing(NoRateInput)
    /\ Classify(NoRateInput) = "not-assessed"
    /\ PricedSavings(NoRateInput) = 0
    /\ Classify(NoProfileScopeInput) = "not-assessed"
    /\ Classify(NoProfileScopeInput) # "below-threshold"
    /\ PricedSavings(NoProfileScopeInput) = 0
    /\ Rate(NegativeSubunitRateInput) = -1
    /\ Classify(NegativeSubunitRateInput) = "not-assessed"
    /\ PricedSavings(NegativeSubunitRateInput) = 0
    /\ Delta(NegativeSubunitRateInput) = -1
    /\ DeltaInMinorUnitsNumerator(NegativeSubunitRateInput) = -100
    /\ DeltaInMinorUnitsNumerator(NegativeSubunitRateInput) < 0
    /\ -DeltaInMinorUnitsNumerator(NegativeSubunitRateInput) < USDScaledPerDollar

NoUnverifiedIntervalPricing ==
    \A input \in AllInputs :
        ~ObservationValid(input) => Classify(input) = "not-assessed" /\ PricedSavings(input) = 0

ProfileScopeIsUnknown ==
    /\ ~DependencyScopeComplete(NoProfileScopeInput)
    /\ Classify(NoProfileScopeInput) = "not-assessed"
    /\ Classify(NoProfileScopeInput) # "below-threshold"
    /\ Classify(NoProfileScopeInput) # "hygiene-only"
    /\ PricedSavings(NoProfileScopeInput) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ Len(publication_history) = Len(history)
    /\ \A i \in 1..Len(history) :
         publication_history[i] = IF history[i].classification = "priced" THEN <<history[i].savings>> ELSE <<>>
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ consumer_result.stableId = CheckId(consumer_result.input.check)
    /\ (consumer_result.input.check = "extended-support-premium" =>
          consumer_result.stableId = "containers.extended_support_premium")
    /\ (consumer_result.input.check = "idle-fargate-profile" =>
          consumer_result.stableId = "containers.idle_fargate_profile")
    /\ consumer_result.stableId \in StableCheckIds
    /\ (consumer_result.findingPresent =>
          consumer_result.findingSection \in {"complete", "partial"})
    /\ (consumer_result.classification = "priced" =>
          consumer_result.stableId = CheckId(consumer_result.input.check))
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])
    /\ consumer_result.savingsInput = IF consumer_result.classification = "priced"
                                           THEN consumer_result.savings ELSE "none"
    /\ (consumer_result.findingPresent => consumer_result.findingCounts = <<1, 1>>)
    /\ (~consumer_result.findingPresent => consumer_result.findingCounts = <<0, 0>>)

StableIdsMatchChecks ==
    /\ StableCheckIds = {"containers.extended_support_premium", "containers.idle_fargate_profile"}
    /\ \A input \in AllInputs :
         CheckId(input.check) \in StableCheckIds
         /\ Result(input).stableId = CheckId(input.check)
    /\ CheckId("extended-support-premium") = "containers.extended_support_premium"
    /\ CheckId("idle-fargate-profile") = "containers.idle_fargate_profile"

UnpricedFindingsArePartialAndUncertain ==
    /\ \A input \in AllInputs :
         (FindingPresent(input) /\ Classify(input) # "priced" =>
             FindingSection(input) = "partial"
             /\ FindingBasis(input) = "uncertain-zero"
             /\ FindingAmount(input) = 0
             /\ FindingCoverage(input) = "fresh"
             /\ FindingReason(input) = "none"
             /\ Result(input).findingCounts = <<1, 1>>
             /\ Result(input).savingsInput = "none")
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" =>
             FindingSection(input) = "complete"
             /\ FindingBasis(input) = "gross"
             /\ FindingAmount(input) = PricedSavings(input))
    /\ \A input \in AllInputs :
         (Classify(input) = "not-eligible" =>
             FindingPresent(input) = FALSE
             /\ FindingBasis(input) = "absent"
             /\ FindingAmount(input) = 0
             /\ FindingCoverage(input) = "none")

ValidPublicationOnly ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "hygiene-only" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (Len(publication) > 0 =>
          public_result.classification = "priced"
              /\ publication = <<public_result.savings>>)
RemediationSafety ==
    /\ \A input \in AllInputs :
         (Classify(input) = "not-assessed" =>
             Remediation(input) = "unknown: required workload, price, or observation evidence is incomplete")
    /\ \A input \in AllInputs :
         (Classify(input) = "hygiene-only" =>
             Remediation(input) = "review Fargate profile selectors and consider consolidation with the owner")
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" =>
             Remediation(input) = "plan and test an upgrade to a standard-support EKS version")
    /\ \A input \in AllInputs :
         (Classify(input) = "below-threshold" =>
             Remediation(input) = "unknown: cost is below the savings recommendation threshold")
    /\ Remediation(MissingTasksInput) = "unknown: required workload, price, or observation evidence is incomplete"
    /\ Remediation(MissingStandbyInput) = "unknown: required workload, price, or observation evidence is incomplete"
    /\ Remediation(DeclaredStandbyInput) = "not eligible: workload evidence does not meet this check"
    /\ ~ (Classify(MissingTasksInput) = "hygiene-only")
    /\ ~ (Classify(MissingStandbyInput) = "hygiene-only")
    /\ ~ (Classify(DeclaredStandbyInput) = "hygiene-only")

NoUnverifiedPublication ==
    /\ StableIdsMatchChecks
    /\ (public_result.classification = "not-assessed" =>
          public_result.findingPresent
          /\ public_result.findingSection = "partial"
          /\ public_result.findingBasis = "uncertain-zero"
          /\ public_result.findingCoverage = "fresh"
          /\ public_result.savingsInput = "none")
    /\ UnpricedFindingsArePartialAndUncertain
    /\ RemediationSafety
    /\ (public_result.classification = "below-threshold" => public_result.savings = 0)
    /\ (public_result.classification # "priced" => public_result.savingsInput = "none")
    /\ ValidPublicationOnly
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
    /\ (public_result.findingPresent
          /\ public_result.classification # "priced" =>
          publication = <<>>
          /\ public_result.findingSection = "partial"
          /\ public_result.findingBasis = "uncertain-zero")

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ClusterInput)
    /\ history[2] = Result(ClusterInput)
    /\ history[1] = history[2]
    /\ history[1].classification = "priced"
    /\ history[2].savings = Threshold
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<Threshold>>

IntervalRecoveryWitness ==
    /\ Scenario = "interval-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 12
    /\ history[1].classification = "hygiene-only"
    /\ history[1].savings = 0
    /\ history[1].input.evid.intervalObserved
    /\ history[1].input.evid.intervalComplete
    /\ history[1].input.evid.intervalEnd = 0
    /\ history[1].input.evid.intervalStart >= history[1].input.evid.lastTask
    /\ history[1].input.evid.intervalStart >= LookbackDays
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].input = InsufficientProfileIntervalInput
    /\ history[3].classification = "hygiene-only"
    /\ history[3].savings = 0
    /\ history[4].classification = "priced"
    /\ history[4].savings = Threshold
    /\ history[4].input.evid.intervalObserved
    /\ history[4].input.evid.intervalComplete
    /\ history[4].input.evid.intervalEnd = 0
    /\ history[4].input.evid.intervalStart >= (history[4].input.evid.hours - 1) \div 24 + 1
    /\ \A i \in 5..11 : history[i].classification = "not-assessed" /\ history[i].savings = 0
    /\ history[5].input = MissingIntervalInput
    /\ history[6].input = StaleIntervalInput
    /\ history[7].input = IncompleteIntervalInput
    /\ history[8].input = InsufficientIntervalInput
    /\ history[9].input = ReversedIntervalInput
    /\ history[10].input = EmptyIntervalInput
    /\ history[11].input = NonpositiveHoursInput
    /\ history[11].classification = "not-assessed"
    /\ history[11].savings = 0
    /\ history[12] = Result(ClusterInput)
    /\ history[12].classification = "priced"
    /\ public_result = history[12]
    /\ consumer_result = public_result
    /\ publication = <<Threshold>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ QuantityMissing(history[2].input)

    /\ history[2].classification # "below-threshold"
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ RateMissing(history[3].input)
    /\ history[3].input.check = "extended-support-premium"
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

ProfileMissingRateWitness ==
    /\ Scenario = "profile-missing-rate"
    /\ Classify(NoProfileRateInput) = "hygiene-only"
    /\ QuantityMissing(NoProfileRateInput)
    /\ Classify(NoProfileRateInput) # "priced"
    /\ PricedSavings(NoProfileRateInput) = 0
    /\ ~RateMissing(NoProfileRateInput)
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(NoProfileRateInput)
    /\ history[1].classification = "hygiene-only"
    /\ history[1].savings = 0
    /\ history[1].input.check = "idle-fargate-profile"
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ Delta(BoundaryInput) = Threshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<Threshold>>

NotReachedIntervalRecovery == ~IntervalRecoveryWitness

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedProfileMissingRate == ~ProfileMissingRateWitness

ProfileScopeRecoveryWitness ==
    /\ Scenario = "profile-scope-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(ProfileInput)
    /\ history[1].classification = "hygiene-only"
    /\ history[1].savings = 0
    /\ history[2] = Result(NoProfileScopeInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ ~history[2].input.evid.scopeComplete
    /\ history[2].classification # "below-threshold"
    /\ history[3] = Result(ProfileInput)
    /\ history[3].classification = "hygiene-only"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>
    /\ publication_history = <<<<>>, <<>>, <<>>>>

ProfileActiveWitness ==
    /\ Scenario = "profile-active"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ProfileInput)
    /\ history[1].classification = "hygiene-only"
    /\ history[1].savings = 0
    /\ history[2] = Result(ActiveProfileInput)
    /\ history[2].classification = "not-eligible"
    /\ history[2].savings = 0
    /\ history[2].classification # "priced"
    /\ history[2].input.evid.tasks > 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>
    /\ publication_history = <<<<>>, <<>>>>

PremiumWrongUnitWitness ==
    /\ Scenario = "premium-wrong-unit"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(InvalidUnitInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ ~history[1].input.unitValid
    /\ history[1].classification # "priced"
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>
    /\ publication_history = <<<<>>>>

PremiumWrongCurrencyWitness ==
    /\ Scenario = "premium-wrong-currency"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(InvalidCurrencyInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ ~history[1].input.currencyValid
    /\ history[1].classification # "priced"
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>
    /\ publication_history = <<<<>>>>

PremiumWrongTierWitness ==
    /\ Scenario = "premium-wrong-tier"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(InvalidTierInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ ~history[1].input.tierValid
    /\ history[1].classification # "priced"
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<>>
    /\ publication_history = <<<<>>>>

PremiumFractionWitness ==
    /\ Scenario = "premium-fractional-dollar"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(FractionalRateInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = Threshold
    /\ history[1].input.rates["eks-premium"] = HalfDollarRate
    /\ history[2] = Result(FractionalBelowInput)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ history[2].findingPresent
    /\ history[2].findingSection = "partial"
    /\ history[2].findingBasis = "uncertain-zero"
    /\ history[2].savingsInput = "none"
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>
    /\ publication_history = <<<<Threshold>>, <<>>>>

NotReachedProfileScopeRecovery == ~ProfileScopeRecoveryWitness
NotReachedProfileActive == ~ProfileActiveWitness
NotReachedPremiumWrongUnit == ~PremiumWrongUnitWitness
NotReachedPremiumWrongCurrency == ~PremiumWrongCurrencyWitness
NotReachedPremiumWrongTier == ~PremiumWrongTierWitness
NotReachedPremiumFraction == ~PremiumFractionWitness

====
