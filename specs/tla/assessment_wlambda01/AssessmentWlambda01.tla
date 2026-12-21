---- MODULE AssessmentWlambda01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary"}
ASSUME Scenario \in Scenarios

IDs == {"wlambda01.idle_provisioned_concurrency", "wlambda01.excess_provisioned_concurrency"}
LambdaKind == "AWS::Lambda::Function"
Missing == -1
MissingDeployment == "missing-deployment"
Threshold == 10
PriceAuthority == "aws-offer-index"
PriceUnit == "GB-Second"
PriceCurrency == "USD"
PriceRegion == "us-east-1"
PriceDate == 20260301
PriceSku == "LAMBDA-TEST"
PriceOffer == "LAMBDA-ONDEMAND"
Subject == "arn:aws:lambda:us-east-1:123456789012:function:fixture"
OtherSubject == "arn:aws:lambda:us-east-1:123456789012:function:other"
Base(id, provisioned, hours, invocations, peak, memory, age, rate) ==
    [id |-> id, kind |-> LambdaKind, provisioned |-> provisioned, hours |-> hours,
     invocations |-> invocations, peak |-> peak, deployed |-> Subject,
     memory |-> memory, age |-> age, rate |-> rate, threshold |-> Threshold,
     subject |-> Subject,
     source |-> "lambda:GetFunctionConfiguration+CloudWatch", period |-> 744,
     evidenceRef |-> 1, rateMemory |-> memory, rateSource |-> PriceAuthority,
     rateUnit |-> PriceUnit, rateCurrency |-> PriceCurrency,
     rateRegion |-> PriceRegion, rateDate |-> PriceDate,
     rateSku |-> PriceSku, rateOffer |-> PriceOffer]
Idle == Base("wlambda01.idle_provisioned_concurrency", 2, 5, 0, Missing, 1, 7, 1)
Excess == Base("wlambda01.excess_provisioned_concurrency", 4, 5, 12, 2, 1, 7, 1)
WrongSubject == [Idle EXCEPT !.deployed = OtherSubject]
WrongSkuRate == [Idle EXCEPT !.rateSku = "OTHER-SKU"]
WrongOfferRate == [Idle EXCEPT !.rateOffer = "OTHER-OFFER"]
NoPriceAuthority == [Idle EXCEPT !.rateSource = Missing]
Below == [Idle EXCEPT !.provisioned = 1]
ZeroInvocations == [Excess EXCEPT !.invocations = 0]
ZeroInvocationsMissingPeak == [Excess EXCEPT !.invocations = 0, !.peak = Missing]
WrongMemoryRate == [Idle EXCEPT !.rateMemory = 2]
WrongUnitRate == [Idle EXCEPT !.rateUnit = "Hrs"]
WrongCurrencyRate == [Idle EXCEPT !.rateCurrency = "EUR"]
WrongRegionRate == [Idle EXCEPT !.rateRegion = "us-west-2"]
ExpiredPrice == [Idle EXCEPT !.rateDate = 20260401]
CallerMintedRate == [Idle EXCEPT !.rateSource = "caller-digest"]
ConflictingIdle == [Idle EXCEPT !.provisioned = 3, !.evidenceRef = 2]
ExactDuplicate == Idle
MissingHours == [Excess EXCEPT !.hours = Missing]
Busy == [Idle EXCEPT !.invocations = 1]
Hot == [Excess EXCEPT !.peak = 4]
WrongKind == [Idle EXCEPT !.kind = "other"]
NoRate == [Idle EXCEPT !.rate = Missing]
NonpositiveRate == [Idle EXCEPT !.rate = 0]
AtThreshold == [Idle EXCEPT !.provisioned = 2, !.hours = 5]
Inputs == {Idle, Excess, MissingHours, Busy, Hot, WrongKind, NoRate, Below, AtThreshold,
           ZeroInvocations, ZeroInvocationsMissingPeak, WrongMemoryRate, ConflictingIdle,
           WrongSubject, WrongUnitRate, WrongCurrencyRate, WrongRegionRate, ExpiredPrice,
           CallerMintedRate, WrongSkuRate, WrongOfferRate, NoPriceAuthority, NonpositiveRate}
Calls == CASE Scenario = "happy" -> <<Idle, Excess, Idle, Excess>>
          [] Scenario = "adverse" -> <<Idle, WrongSubject, Idle, NoRate, WrongUnitRate, WrongCurrencyRate, WrongRegionRate, ExpiredPrice, CallerMintedRate, WrongSkuRate, WrongOfferRate, NoPriceAuthority, MissingHours, ZeroInvocationsMissingPeak, Busy, Idle>>
          [] Scenario = "boundary" -> <<AtThreshold, Below>>
CallLimit == Len(Calls)
PriceAuthorityBound(x) == x.rateSource = PriceAuthority
    /\ x.rateUnit = PriceUnit /\ x.rateCurrency = PriceCurrency
    /\ x.rateRegion = PriceRegion /\ x.rateDate <= PriceDate
    /\ x.rateSku = PriceSku /\ x.rateOffer = PriceOffer
    /\ x.rateMemory = x.memory
Eligible(x) == x.kind = LambdaKind /\ x.id \in IDs
Required(x) == x.provisioned >= 0 /\ x.hours >= 0 /\ x.invocations >= 0
             /\ x.deployed # MissingDeployment /\ x.deployed = x.subject
             /\ x.memory > 0 /\ x.rate >= 0 /\ x.age >= 0
             /\ PriceAuthorityBound(x)
             /\ IF x.id = "wlambda01.idle_provisioned_concurrency"
                THEN x.invocations >= 0 ELSE x.peak >= 0
Delta(x) == IF x.id = "wlambda01.idle_provisioned_concurrency"
            THEN x.provisioned * x.hours * x.rate
            ELSE (x.provisioned - x.peak) * x.hours * x.rate
Classify(x) == IF ~Eligible(x) THEN "not-eligible"
               ELSE IF ~Required(x) THEN "not-assessed"
               ELSE IF x.id = "wlambda01.idle_provisioned_concurrency" /\ x.invocations # 0
                    THEN "not-eligible"
               ELSE IF x.id = "wlambda01.excess_provisioned_concurrency" /\ x.invocations = 0
                    THEN "not-eligible"
               ELSE IF x.id = "wlambda01.excess_provisioned_concurrency" /\ x.peak >= x.provisioned
                    THEN "not-eligible"
               ELSE IF x.age < 7 THEN "not-eligible"
               ELSE IF Delta(x) > 0 /\ Delta(x) >= x.threshold THEN "priced"
               ELSE "below-threshold"
Savings(x) == IF Classify(x) = "priced" THEN Delta(x) ELSE 0
DeploymentDiagnostic(x) ==
    [field |-> "deployed_resource_digest",
     reason |-> IF x.deployed = MissingDeployment THEN "MissingDeployedIdentity"
                ELSE IF x.deployed # x.subject THEN "InvalidBinding" ELSE "None",
     bindingSubject |-> x.subject, deployedSubject |-> x.deployed]
Result(x) == [input |-> x, classification |-> Classify(x), savings |-> Savings(x),
              diagnostic |-> DeploymentDiagnostic(x)]
NoResult == [input |-> Idle, classification |-> "not-eligible", savings |-> 0,
             diagnostic |-> DeploymentDiagnostic(Idle)]
ResultDomain == {NoResult} \cup {Result(x) : x \in Inputs}
VARIABLES phase, call, current, consumer, history, publication
vars == <<phase, call, current, consumer, history, publication>>
Init == /\ phase = "ready" /\ call = 1 /\ current = NoResult /\ consumer = NoResult
        /\ history = <<>> /\ publication = <<>>
Step == /\ phase = "ready" /\ call \in 1..CallLimit
        /\ LET r == Result(Calls[call])
           IN /\ current' = r /\ consumer' = r /\ history' = Append(history, r)
              /\ publication' = IF r.classification = "priced" THEN <<r.input.id, r.savings>> ELSE <<>>
        /\ IF call < CallLimit THEN /\ phase' = "ready" /\ call' = call + 1
           ELSE /\ phase' = "done" /\ call' = call
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Step \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "done"} /\ call \in 1..CallLimit
         /\ current \in ResultDomain /\ consumer \in ResultDomain
         /\ history \in Seq(ResultDomain) /\ Len(history) <= CallLimit
CheckIsolation == /\ Classify(Idle) = "priced" /\ Classify(Excess) = "priced"
                  /\ Idle.id # Excess.id /\ Classify(Busy) = "not-eligible"
                  /\ Classify(Hot) = "not-eligible" /\ Classify(WrongKind) = "not-eligible"
MissingIsUnknown == /\ Classify(MissingHours) = "not-assessed"
                   /\ Savings(MissingHours) = 0 /\ Classify(NoRate) = "not-assessed"
                   /\ Classify(WrongMemoryRate) = "not-assessed"
                   /\ Savings(WrongMemoryRate) = 0
                   /\ Classify(ZeroInvocationsMissingPeak) = "not-assessed"
                   /\ Savings(ZeroInvocationsMissingPeak) = 0
CheckSameZeroDemand == /\ Classify(Idle) = "priced"
                       /\ Classify(ZeroInvocations) = "not-eligible"
                       /\ Savings(Idle) + Savings(ZeroInvocations) = Savings(Idle)
BatchClassify(x, batch) ==
    IF \E i \in 1..Len(batch): batch[i].subject = x.subject /\ batch[i].id = x.id
                                 /\ batch[i].evidenceRef # x.evidenceRef
    THEN "not-assessed" ELSE Classify(x)
BatchSavingsAt(batch, i) ==
    IF BatchClassify(batch[i], batch) # "priced" THEN 0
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
ThresholdBoundary == /\ Classify(AtThreshold) = "priced" /\ Delta(AtThreshold) = Threshold
                    /\ Classify(Below) = "below-threshold"
BoundaryEvidence == /\ Idle.source = "lambda:GetFunctionConfiguration+CloudWatch"
                    /\ Idle.hours = 5 /\ Excess.peak < Excess.provisioned
IdentityBound == /\ Idle.subject = Excess.subject /\ Idle.id # Excess.id
                  /\ Idle.deployed = Idle.subject /\ Idle.memory = 1
DeploymentIdentityRejected ==
    /\ WrongSubject.subject = Subject /\ WrongSubject.deployed = OtherSubject
    /\ WrongSubject.subject # WrongSubject.deployed
    /\ ~Required(WrongSubject)
    /\ Classify(WrongSubject) = "not-assessed" /\ Savings(WrongSubject) = 0
    /\ Result(WrongSubject).diagnostic.field = "deployed_resource_digest"
    /\ Result(WrongSubject).diagnostic.reason = "InvalidBinding"
    /\ Result(WrongSubject).diagnostic.bindingSubject = Subject
    /\ Result(WrongSubject).diagnostic.deployedSubject = OtherSubject
NoUnverifiedPublication == \A r \in ResultDomain: r.classification # "priced" => r.savings = 0
NoOverlapDoubleCount == /\ Classify(Idle) = "priced" => Classify(ZeroInvocations) # "priced"
                        /\ CheckSameZeroDemand
                        /\ ConflictingEvidenceRejected
                        /\ ExactDuplicateRetainedOnce
EvidenceConflictSafe == ConflictingEvidenceRejected
RateBoundToMemory == Classify(WrongMemoryRate) = "not-assessed" /\ Savings(WrongMemoryRate) = 0
                    /\ RateAuthorityBound
RateAuthorityBound == /\ Classify(WrongUnitRate) = "not-assessed"
                      /\ Classify(WrongCurrencyRate) = "not-assessed"
                      /\ Classify(WrongRegionRate) = "not-assessed"
                      /\ Classify(ExpiredPrice) = "not-assessed"
                      /\ Classify(CallerMintedRate) = "not-assessed"
                      /\ Classify(WrongSkuRate) = "not-assessed"
                      /\ Classify(WrongOfferRate) = "not-assessed"
                      /\ Classify(NoPriceAuthority) = "not-assessed"
                      /\ Classify(NonpositiveRate) = "below-threshold"
                      /\ PriceAuthorityBound(Idle)
                      /\ ~PriceAuthorityBound(NoPriceAuthority)
                      /\ Savings(WrongUnitRate) = 0 /\ Savings(WrongCurrencyRate) = 0
                      /\ Savings(WrongRegionRate) = 0 /\ Savings(ExpiredPrice) = 0
                      /\ Savings(CallerMintedRate) = 0
                      /\ Savings(WrongSkuRate) = 0 /\ Savings(WrongOfferRate) = 0
                      /\ Savings(NoPriceAuthority) = 0
ConsumerMatches == consumer = current
NoStalePublication == /\ (current.classification = "priced" => Len(publication) = 2)
                    /\ (current.classification # "priced" => publication = <<>>)
                    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
HistoryMatches == /\ (phase = "ready" => Len(history) = call - 1)
                 /\ (phase = "done" => Len(history) = call)
                 /\ (Len(history) = 0 => current = NoResult)
                 /\ (Len(history) > 0 => current = history[Len(history)])
HappyWitness == Scenario = "happy" /\ phase = "done" /\ Len(history) = 4
                /\ history[1] = Result(Idle) /\ history[2] = Result(Excess)
                /\ history[3] = Result(Idle) /\ history[4] = Result(Excess)
                /\ current = history[4] /\ consumer = current
                /\ publication = <<Excess.id, 10>>
AdverseWitness == Scenario = "adverse" /\ phase = "done" /\ Len(history) = 16
                  /\ history[1] = Result(Idle) /\ history[1].classification = "priced"
                  /\ history[2] = Result(WrongSubject)
                  /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
                  /\ history[2].diagnostic.reason = "InvalidBinding"
                  /\ history[2].diagnostic.field = "deployed_resource_digest"
                  /\ history[3] = Result(Idle) /\ history[3].classification = "priced"
                  /\ history[4] = Result(NoRate)
                  /\ history[4].classification = "not-assessed" /\ history[4].savings = 0
                  /\ history[5] = Result(WrongUnitRate) /\ history[5].classification = "not-assessed"
                  /\ history[6] = Result(WrongCurrencyRate) /\ history[6].classification = "not-assessed"
                  /\ history[7] = Result(WrongRegionRate) /\ history[7].classification = "not-assessed"
                  /\ history[8] = Result(ExpiredPrice) /\ history[8].classification = "not-assessed"
                  /\ history[9] = Result(CallerMintedRate) /\ history[9].classification = "not-assessed"
                  /\ history[10] = Result(WrongSkuRate) /\ history[10].classification = "not-assessed"
                  /\ history[11] = Result(WrongOfferRate) /\ history[11].classification = "not-assessed"
                  /\ history[12] = Result(NoPriceAuthority)
                  /\ history[12].classification = "not-assessed" /\ history[12].savings = 0
                  /\ history[13] = Result(MissingHours)
                  /\ history[13].classification = "not-assessed" /\ history[13].savings = 0
                  /\ history[14] = Result(ZeroInvocationsMissingPeak)
                  /\ history[14].classification = "not-assessed" /\ history[14].savings = 0
                  /\ history[15].classification = "not-eligible"
                  /\ history[16] = Result(Idle) /\ publication = <<Idle.id, 10>>
                  /\ current = history[16] /\ consumer = current
BoundaryWitness == Scenario = "boundary" /\ phase = "done" /\ Len(history) = 2
                   /\ history[1] = Result(AtThreshold) /\ history[1].savings = Threshold
                   /\ history[2] = Result(Below) /\ history[2].classification = "below-threshold"
                   /\ history[2].savings = 0 /\ publication = <<>>
NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
====
