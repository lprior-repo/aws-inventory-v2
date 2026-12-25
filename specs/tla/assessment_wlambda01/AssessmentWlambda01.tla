---- MODULE AssessmentWlambda01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary", "recovery"}
ASSUME Scenario \in Scenarios

IDs == {"lambda.idle_provisioned_concurrency", "lambda.excess_provisioned_concurrency"}
Max(a, b) == IF a >= b THEN a ELSE b
LambdaKind == "AWS::Lambda::Function"
Missing == -1
MissingDeployment == "missing-deployment"
MonthlyHours == 720
MinimumSpare == 2
HasRequiredFloor == FALSE
PriceAuthority == "aws-offer-index"
PriceUnit == "GB-Second"
PriceCurrency == "USD"
PriceRegion == "us-east-1"
PriceDate == 20260301
PriceSku == "LAMBDA-TEST"
PriceOffer == "LAMBDA-ONDEMAND"
PriceGroup == "AWS-Lambda-Provisioned-Concurrency-GB-Second"
Subject == "arn:aws:lambda:us-east-1:123456789012:function:fixture"
OtherSubject == "arn:aws:lambda:us-east-1:123456789012:function:other"
Base(id, provisioned, hours, invocations, peak, memory, metered, requiredFloor, rate) ==
    [id |-> id, kind |-> LambdaKind, provisioned |-> provisioned, hours |-> hours,
     invocations |-> invocations, peak |-> peak, deployed |-> Subject,
     resourceDigest |-> Subject, memory |-> memory, metered |-> metered,
     requiredFloor |-> requiredFloor, rate |-> rate, subject |-> Subject,
     source |-> IF id = "lambda.idle_provisioned_concurrency"
                THEN "lambda:GetProvisionedConcurrencyConfig+CloudWatch:Invocations"
                ELSE "lambda:GetProvisionedConcurrencyConfig+CloudWatch:ConcurrentExecutions",
     period |-> MonthlyHours,
     hasRequiredFloor |-> TRUE, evidenceRef |-> 1,
     rateMemory |-> memory, rateSource |-> PriceAuthority,
     rateUnit |-> PriceUnit, rateCurrency |-> PriceCurrency,
     rateRegion |-> PriceRegion, rateDate |-> PriceDate,
     rateSku |-> PriceSku, rateOffer |-> PriceOffer, rateGroup |-> PriceGroup]
Idle == Base("lambda.idle_provisioned_concurrency", 10, 720, 0, Missing, 128,
             3240000, HasRequiredFloor, 10000)
Excess == Base("lambda.excess_provisioned_concurrency", 10, 720, Missing, 8, 128,
               648000, HasRequiredFloor, 10000)
LargerExcessBatch == <<[Idle EXCEPT !.metered = 648000],
                        [Excess EXCEPT !.metered = 3240000]>>
WrongSubject == [Idle EXCEPT !.deployed = OtherSubject]
WrongSkuRate == [Idle EXCEPT !.rateSku = "OTHER-SKU"]
WrongOfferRate == [Idle EXCEPT !.rateOffer = "OTHER-OFFER"]
WrongGroupRate == [Idle EXCEPT !.rateGroup = "AWS-Lambda-Execution-GB-Second"]
WrongProductFamily == [Idle EXCEPT !.kind = "AWS::EC2::Instance"]
MissingDeploymentScope == [Idle EXCEPT !.deployed = MissingDeployment]
MissingExcessDeploymentScope == [Excess EXCEPT !.deployed = MissingDeployment]
NoPriceAuthority == [Idle EXCEPT !.rateSource = "missing-authority"]
Below == [Idle EXCEPT !.metered = 0]
ZeroInvocationsMissingPeak == [Excess EXCEPT !.invocations = 0, !.peak = Missing]
OneInvocation == [Idle EXCEPT !.invocations = 1]
IncompleteHours == [Idle EXCEPT !.hours = 719]
WrongMemoryRate == [Idle EXCEPT !.memory = 2]
MissingFloor == [Idle EXCEPT !.hasRequiredFloor = FALSE]
ExcludedFloor == [Idle EXCEPT !.requiredFloor = TRUE]
WrongUnitRate == [Idle EXCEPT !.rateUnit = "Hrs"]
WrongCurrencyRate == [Idle EXCEPT !.rateCurrency = "EUR"]
WrongRegionRate == [Idle EXCEPT !.rateRegion = "us-west-2"]
ExpiredPrice == [Idle EXCEPT !.rateDate = 20260401]
CallerMintedRate == [Idle EXCEPT !.rateSource = "caller-digest"]
ConflictingIdle == [Idle EXCEPT !.provisioned = 3, !.evidenceRef = 2]
ExactDuplicate == Idle
MissingHours == [Idle EXCEPT !.hours = Missing]
ZeroHours == [Idle EXCEPT !.hours = 0]
MissingExcessLookback == [Excess EXCEPT !.hours = Missing]
Busy == [Idle EXCEPT !.invocations = 1]
Hot == [Excess EXCEPT !.peak = 10]
WrongKind == [Idle EXCEPT !.kind = "other"]
NoRate == [Idle EXCEPT !.rate = Missing]
NonpositiveRate == [Idle EXCEPT !.rate = 0]
TinyPositive == [Idle EXCEPT !.metered = 1]
AtExcessBoundary == [Excess EXCEPT !.peak = 8, !.metered = 648000]
Retained == Idle
NearMiss == [Excess EXCEPT !.peak = 9]
RequiredFloorExcess == [Excess EXCEPT !.requiredFloor = TRUE]
MissingPeak == [Excess EXCEPT !.peak = Missing]
Inputs == {Idle, Excess, MissingHours, ZeroHours, MissingExcessLookback, Busy, Hot, WrongKind, NoRate, Below, TinyPositive,
           ZeroInvocationsMissingPeak, OneInvocation, IncompleteHours, MissingPeak, AtExcessBoundary,
           NearMiss, MissingFloor, ExcludedFloor, RequiredFloorExcess, WrongMemoryRate, ConflictingIdle,
           WrongSubject, WrongUnitRate, WrongCurrencyRate, WrongRegionRate, ExpiredPrice,
           CallerMintedRate, WrongSkuRate, WrongOfferRate, WrongGroupRate, WrongProductFamily,
           MissingDeploymentScope, MissingExcessDeploymentScope, NoPriceAuthority, NonpositiveRate,
           Retained}
Calls == CASE Scenario = "happy" -> <<Idle, Excess, Idle, Excess>>
          [] Scenario = "adverse" -> <<Idle, WrongSubject, Idle, MissingHours, ZeroHours, Excess, MissingExcessLookback,
              MissingDeploymentScope, MissingExcessDeploymentScope, WrongProductFamily, NoRate, WrongUnitRate, WrongCurrencyRate,
              WrongRegionRate, ExpiredPrice, CallerMintedRate, WrongSkuRate, WrongOfferRate,
              WrongGroupRate, NoPriceAuthority, ZeroInvocationsMissingPeak, Hot, Busy, Excess, MissingExcessDeploymentScope>>
          [] Scenario = "boundary" -> <<NearMiss, TinyPositive, AtExcessBoundary>>
          [] Scenario = "recovery" -> <<Excess, MissingExcessLookback, Excess>>
CallLimit == Len(Calls)
PriceAuthorityBound(x) == x.rateSource = PriceAuthority
    /\ x.rateUnit = PriceUnit /\ x.rateCurrency = PriceCurrency
    /\ x.rateRegion = PriceRegion
    /\ x.rateSku = PriceSku /\ x.rateOffer = PriceOffer /\ x.rateGroup = PriceGroup
    /\ x.rateMemory = x.memory
    /\ x.rateDate <= PriceDate
Eligible(x) == x.kind = LambdaKind /\ x.id \in IDs
Required(x) == x.provisioned >= 0 /\ x.hours = MonthlyHours
             /\ x.deployed # MissingDeployment /\ x.deployed = x.resourceDigest
             /\ x.memory > 0 /\ x.metered >= 0 /\ x.rate # Missing
             /\ x.rate >= 0 /\ x.hasRequiredFloor
             /\ PriceAuthorityBound(x)
             /\ IF x.id = "lambda.idle_provisioned_concurrency"
                THEN x.invocations >= 0 ELSE x.peak >= 0
Delta(x) == (x.metered * x.rate) \div 10000
Classify(x) == IF ~Eligible(x) THEN "not-eligible"
               ELSE IF ~Required(x) THEN "not-assessed"
               ELSE IF x.requiredFloor THEN "not-eligible"
               ELSE IF x.id = "lambda.idle_provisioned_concurrency" /\ x.invocations # 0
                    THEN "not-eligible"
               ELSE IF x.id = "lambda.excess_provisioned_concurrency"
                       /\ x.provisioned - x.peak < MinimumSpare
                    THEN "not-eligible"
               ELSE IF Delta(x) > 0 THEN "priced"
               ELSE "not-eligible"
Savings(x) == IF Classify(x) = "priced" THEN Delta(x) ELSE 0
DeploymentDiagnostic(x) ==
    [field |-> IF x.deployed = MissingDeployment THEN "deployed_resource_digest"
              ELSE IF x.deployed # x.resourceDigest THEN "deployed_resource_digest"
              ELSE IF x.hours = Missing THEN "lookback_hours" ELSE "deployed_resource_digest",
     reason |-> IF x.deployed = MissingDeployment THEN "MissingDeployedIdentity"
                ELSE IF x.deployed # x.resourceDigest THEN "InvalidBinding"
                ELSE IF x.hours = Missing THEN "MissingLookbackHours" ELSE "None",
     bindingSubject |-> x.resourceDigest, deployedSubject |-> x.deployed]
Result(x) == [input |-> x, classification |-> Classify(x), savings |-> Savings(x),
              diagnostic |-> DeploymentDiagnostic(x)]
NoResult == [input |-> Idle, classification |-> "not-eligible", savings |-> 0,
             diagnostic |-> DeploymentDiagnostic(Idle)]
ResultDomain == {NoResult} \cup {Result(x) : x \in Inputs}
PricedInputs == {x \in Inputs : Classify(x) = "priced"}
PublicationDomain == {<<>>} \cup {<<x.id, Savings(x)>> : x \in PricedInputs}
VARIABLES phase, call, current, consumer, history, publication, publicationHistory
vars == <<phase, call, current, consumer, history, publication, publicationHistory>>
Init == /\ phase = "ready" /\ call = 1 /\ current = NoResult /\ consumer = NoResult
        /\ history = <<>> /\ publication = <<>> /\ publicationHistory = <<>>
Step == /\ phase = "ready" /\ call \in 1..CallLimit
        /\ LET r == Result(Calls[call])
               p == IF r.classification = "priced" THEN <<r.input.id, r.savings>> ELSE <<>>
           IN /\ current' = r /\ consumer' = r /\ history' = Append(history, r)
              /\ publication' = p /\ publicationHistory' = Append(publicationHistory, p)
        /\ IF call < CallLimit THEN /\ phase' = "ready" /\ call' = call + 1
           ELSE /\ phase' = "done" /\ call' = call
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Step \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "done"} /\ call \in 1..CallLimit
         /\ current \in ResultDomain /\ consumer \in ResultDomain
         /\ history \in Seq(ResultDomain) /\ Len(history) <= CallLimit
         /\ publication \in PublicationDomain /\ publicationHistory \in Seq(PublicationDomain)
         /\ Len(publicationHistory) <= CallLimit
CheckIsolation == /\ Classify(Idle) = "priced" /\ Classify(Excess) = "priced"
                  /\ Idle.id # Excess.id /\ Classify(Busy) = "not-eligible"
                  /\ Classify(Hot) = "not-eligible" /\ Classify(WrongKind) = "not-eligible"
                  /\ Classify(OneInvocation) = "not-eligible"
                  /\ Classify(NearMiss) = "not-eligible"
                  /\ Classify(AtExcessBoundary) = "priced"
                  /\ Classify(RequiredFloorExcess) = "not-eligible"
                  /\ Classify(ExcludedFloor) = "not-eligible"
                  /\ Classify(MissingFloor) = "not-assessed"
MissingIsUnknown == /\ Classify(MissingHours) = "not-assessed"
                   /\ Classify(ZeroHours) = "not-assessed"
                   /\ Classify(IncompleteHours) = "not-assessed"
                   /\ Savings(IncompleteHours) = 0
                   /\ Classify(MissingPeak) = "not-assessed"
                   /\ Savings(MissingPeak) = 0
                   /\ Savings(MissingHours) = 0
                   /\ Savings(ZeroHours) = 0
                   /\ Classify(MissingExcessLookback) = "not-assessed"
                   /\ Savings(MissingExcessLookback) = 0 /\ Classify(NoRate) = "not-assessed"
                   /\ Classify(WrongMemoryRate) = "not-assessed"
                   /\ Savings(WrongMemoryRate) = 0
                  /\ Classify(ZeroInvocationsMissingPeak) = "not-assessed"
                  /\ Savings(ZeroInvocationsMissingPeak) = 0
MissingExcessLookbackUnknown == Classify(MissingExcessLookback) = "not-assessed"
    /\ Savings(MissingExcessLookback) = 0 /\ MissingExcessLookback.hours = Missing
    /\ Result(MissingExcessLookback).diagnostic.field = "lookback_hours"
    /\ Result(MissingExcessLookback).diagnostic.reason = "MissingLookbackHours"
CheckIdleAndExcessDoNotOverlap == /\ Classify(Idle) = "priced"
                       /\ Classify(NearMiss) = "not-eligible"
                       /\ Savings(Idle) + Savings(NearMiss) = Savings(Idle)
BatchClassify(x, batch) ==
    IF \E i \in 1..Len(batch): batch[i].subject = x.subject /\ batch[i].id = x.id
                                 /\ batch[i].evidenceRef # x.evidenceRef
    THEN "not-assessed" ELSE Classify(x)
BatchClassifyAt(batch, i) ==
    IF BatchClassify(batch[i], batch) = "priced"
       /\ \E j \in 1..Len(batch): j # i /\ batch[j].subject = batch[i].subject
             /\ batch[j].id # batch[i].id /\ BatchClassify(batch[j], batch) = "priced"
             /\ ((Savings(batch[j]) > Savings(batch[i]))
                 \/ (Savings(batch[j]) = Savings(batch[i]) /\ j < i))
    THEN "finding-without-savings" ELSE BatchClassify(batch[i], batch)
BatchSavingsAt(batch, i) ==
    IF BatchClassifyAt(batch, i) # "priced" THEN 0
    ELSE IF \E j \in 1..(i - 1): batch[j].subject = batch[i].subject
                                      /\ batch[j].id = batch[i].id
                                      /\ batch[j].evidenceRef = batch[i].evidenceRef
    THEN 0 ELSE Delta(batch[i])
RECURSIVE SumSavings(_, _)
SumSavings(batch, n) == IF n = 0 THEN 0
                       ELSE SumSavings(batch, n - 1) + BatchSavingsAt(batch, n)
ConflictingEvidenceRejected ==
    /\ Idle.subject = ConflictingIdle.subject /\ Idle.id = ConflictingIdle.id
    /\ Idle.evidenceRef # ConflictingIdle.evidenceRef
    /\ BatchClassify(Idle, <<Idle, ConflictingIdle>>) = "not-assessed"
    /\ BatchClassify(ConflictingIdle, <<Idle, ConflictingIdle>>) = "not-assessed"
    /\ SumSavings(<<Idle, ConflictingIdle>>, 2) = 0
ExactDuplicateRetainedOnce ==
    /\ BatchClassify(Idle, <<Idle, Idle>>) = "priced"
    /\ SumSavings(<<Idle, Idle>>, 2) = Delta(Idle)
SharedCapacityOverlapCountedOnce ==
    LET batch == <<Idle, Excess>>
    IN /\ BatchClassifyAt(batch, 1) = "priced"
       /\ BatchClassifyAt(batch, 2) = "finding-without-savings"
       /\ SumSavings(batch, 2) = Delta(Idle)
       /\ SumSavings(batch, 2) = Max(Delta(Idle), Delta(Excess))
       /\ BatchClassifyAt(<<Excess, Idle>>, 1) = "finding-without-savings"
       /\ BatchClassifyAt(<<Excess, Idle>>, 2) = "priced"
       /\ SumSavings(<<Excess, Idle>>, 2) = Delta(Idle)
       /\ BatchClassifyAt(LargerExcessBatch, 1) = "finding-without-savings"
       /\ BatchClassifyAt(LargerExcessBatch, 2) = "priced"
       /\ SumSavings(LargerExcessBatch, 2)
            = Max(Delta(LargerExcessBatch[1]), Delta(LargerExcessBatch[2]))
ExactQuantityPricing == /\ Classify(TinyPositive) = "priced" /\ Delta(TinyPositive) = 1
                       /\ Classify(Below) = "not-eligible" /\ Delta(Below) = 0
                       /\ Classify(NearMiss) = "not-eligible"
                       /\ Classify(AtExcessBoundary) = "priced"
                       /\ Delta(AtExcessBoundary) = 648000
                       /\ Classify(NonpositiveRate) = "not-eligible"
ThresholdBoundary == /\ Classify(NearMiss) = "not-eligible"
                     /\ Classify(AtExcessBoundary) = "priced"
                     /\ Delta(AtExcessBoundary) = 648000
BoundaryEvidence == /\ Idle.source = "lambda:GetProvisionedConcurrencyConfig+CloudWatch:Invocations"
                    /\ Excess.source = "lambda:GetProvisionedConcurrencyConfig+CloudWatch:ConcurrentExecutions"
                    /\ Idle.hours = MonthlyHours /\ Idle.metered = 3240000
                    /\ Excess.peak = 8 /\ Excess.provisioned = 10
RequiredFloorExcluded == /\ Classify(Retained) = "priced"
                        /\ Classify(RequiredFloorExcess) = "not-eligible"
IdentityBound == /\ Idle.subject = Excess.subject /\ Idle.id # Excess.id
                  /\ Idle.resourceDigest = Idle.subject
                  /\ Idle.deployed = Idle.resourceDigest /\ Idle.memory = 128
MissingDeploymentAndFamilyRejected ==
    /\ Classify(MissingDeploymentScope) = "not-assessed"
    /\ Savings(MissingDeploymentScope) = 0
    /\ Result(MissingDeploymentScope).diagnostic.reason = "MissingDeployedIdentity"
    /\ Classify(MissingExcessDeploymentScope) = "not-assessed"
    /\ Savings(MissingExcessDeploymentScope) = 0
    /\ Result(MissingExcessDeploymentScope).diagnostic.reason = "MissingDeployedIdentity"
    /\ Classify(WrongProductFamily) = "not-eligible"
    /\ Savings(WrongProductFamily) = 0
DeploymentIdentityRejected ==
    /\ WrongSubject.subject = Subject /\ WrongSubject.resourceDigest = Subject
    /\ WrongSubject.deployed = OtherSubject
    /\ WrongSubject.resourceDigest # WrongSubject.deployed
    /\ ~Required(WrongSubject)
    /\ Classify(WrongSubject) = "not-assessed" /\ Savings(WrongSubject) = 0
    /\ Result(WrongSubject).diagnostic.field = "deployed_resource_digest"
    /\ Result(WrongSubject).diagnostic.reason = "InvalidBinding"
    /\ Result(WrongSubject).diagnostic.bindingSubject = Subject
    /\ Result(WrongSubject).diagnostic.deployedSubject = OtherSubject
NoUnverifiedPublication == \A r \in ResultDomain: r.classification # "priced" => r.savings = 0
NoOverlapDoubleCount == /\ CheckIdleAndExcessDoNotOverlap
                        /\ ConflictingEvidenceRejected
                        /\ ExactDuplicateRetainedOnce
                        /\ SharedCapacityOverlapCountedOnce
EvidenceConflictSafe == ConflictingEvidenceRejected
RateAuthorityBound == /\ Classify(WrongUnitRate) = "not-assessed"
                      /\ Classify(WrongGroupRate) = "not-assessed"
                      /\ Classify(WrongCurrencyRate) = "not-assessed"
                      /\ Classify(WrongRegionRate) = "not-assessed"
                      /\ Classify(ExpiredPrice) = "not-assessed"
                      /\ Classify(CallerMintedRate) = "not-assessed"
                      /\ Classify(WrongSkuRate) = "not-assessed"
                      /\ Classify(WrongOfferRate) = "not-assessed"
                      /\ Classify(NoPriceAuthority) = "not-assessed"
                      /\ Classify(NonpositiveRate) = "not-eligible"
                      /\ PriceAuthorityBound(Idle)
                      /\ ~PriceAuthorityBound(NoPriceAuthority)
                      /\ Savings(WrongUnitRate) = 0 /\ Savings(WrongGroupRate) = 0
                      /\ Savings(WrongCurrencyRate) = 0
                      /\ Savings(WrongRegionRate) = 0 /\ Savings(ExpiredPrice) = 0
                      /\ Savings(CallerMintedRate) = 0
                      /\ Savings(WrongSkuRate) = 0 /\ Savings(WrongOfferRate) = 0
                      /\ Savings(NoPriceAuthority) = 0
RateBoundToMemory == Classify(WrongMemoryRate) = "not-assessed" /\ Savings(WrongMemoryRate) = 0
                    /\ PriceAuthorityBound(Idle)
                    /\ WrongMemoryRate.rateMemory = 128
                    /\ WrongMemoryRate.memory = 2
                    /\ WrongMemoryRate.rateMemory # WrongMemoryRate.memory
                    /\ ~PriceAuthorityBound(WrongMemoryRate)
                    /\ RateAuthorityBound
ConsumerMatches == consumer = current

NoStalePublication == /\ (current.classification = "priced" => publication = <<current.input.id, current.savings>>)
    /\ (current.classification # "priced" => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
HistoryMatches == /\ (phase = "ready" => Len(history) = call - 1)
                 /\ (phase = "done" => Len(history) = call)
                 /\ (Len(history) = 0 => current = NoResult)
                 /\ (Len(history) > 0 => current = history[Len(history)])
                 /\ Len(publicationHistory) = Len(history)
                 /\ \A i \in 1..Len(history): publicationHistory[i] =
                      IF history[i].classification = "priced"
                      THEN <<history[i].input.id, history[i].savings>> ELSE <<>>
HappyWitness == Scenario = "happy" /\ phase = "done" /\ Len(history) = 4
                /\ history[1] = Result(Idle) /\ history[2] = Result(Excess)
                 /\ history[3] = Result(Idle) /\ history[4] = Result(Excess)
                 /\ current = history[4] /\ consumer = current
                 /\ publication = <<Excess.id, 648000>>
AdverseWitness == Scenario = "adverse" /\ phase = "done" /\ Len(history) = CallLimit
                  /\ history[1] = Result(Idle) /\ history[1].classification = "priced"
                  /\ history[2] = Result(WrongSubject)
                  /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
                  /\ history[2].diagnostic.reason = "InvalidBinding"
                  /\ publicationHistory[2] = <<>>
                  /\ history[3] = Result(Idle) /\ history[3].classification = "priced"
                  /\ history[3].savings = 3240000
                  /\ publicationHistory[3] = <<Idle.id, 3240000>>
                  /\ history[CallLimit - 3] = Result(Hot)
                  /\ history[CallLimit - 3].classification = "not-eligible"
                  /\ history[CallLimit - 3].savings = 0
                  /\ publicationHistory[CallLimit - 3] = <<>>
                  /\ history[CallLimit - 2] = Result(Busy)
                  /\ history[CallLimit - 2].classification = "not-eligible"
                  /\ history[CallLimit - 2].savings = 0
                  /\ publicationHistory[CallLimit - 2] = <<>>
                  /\ history[CallLimit - 1] = Result(Excess)
                  /\ history[CallLimit - 1].classification = "priced"
                  /\ history[CallLimit - 1].savings = 648000
                  /\ publicationHistory[CallLimit - 1] = <<Excess.id, 648000>>
                  /\ history[CallLimit] = Result(MissingExcessDeploymentScope)
                  /\ history[CallLimit].classification = "not-assessed"
                  /\ history[CallLimit].savings = 0
                  /\ history[CallLimit].diagnostic.reason = "MissingDeployedIdentity"
                  /\ publicationHistory[CallLimit] = <<>>
                  /\ current = history[CallLimit] /\ consumer = current
BoundaryWitness == Scenario = "boundary" /\ phase = "done" /\ Len(history) = 3
                   /\ history[1] = Result(NearMiss) /\ history[1].classification = "not-eligible"
                   /\ history[1].savings = 0
                   /\ history[2] = Result(TinyPositive) /\ history[2].savings = 1
                   /\ history[3] = Result(AtExcessBoundary) /\ history[3].savings = 648000
                   /\ publication = <<AtExcessBoundary.id, 648000>>
                   /\ current = history[3] /\ consumer = current
RecoveryWitness == Scenario = "recovery" /\ phase = "done" /\ Len(history) = 3
                  /\ history[1] = Result(Excess)
                  /\ history[1].classification = "priced"
                  /\ history[2] = Result(MissingExcessLookback)
                  /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
                  /\ history[2].input.hours = Missing
                  /\ history[2].diagnostic.field = "lookback_hours"
                  /\ history[2].diagnostic.reason = "MissingLookbackHours"
                  /\ history[3] = Result(Excess)
                  /\ history[3].classification = "priced" /\ history[3].savings = 648000
                  /\ current = history[3] /\ consumer = current
                  /\ publication = <<Excess.id, 648000>>
NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
NotReachedRecovery == ~RecoveryWitness
====
