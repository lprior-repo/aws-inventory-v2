---- MODULE AssessmentWebs02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwec208"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"compute-plan-unscoped", "ec2-instance-plan-unscoped"}
PlanKinds == {"compute", "ec2-instance"}
Scopes == {"unscoped", "subject-scoped", "unknown"}
Classifications == {"flagged", "below-threshold", "not-assessed", "not-eligible"}
Components == {"priced", "missing-price", "none"}

Threshold == 950
Lookback == 720

Input(check, instanceType, plan, scope, coverage, lookback, hours, pricePresent) ==
    [check |-> check, instanceType |-> instanceType, plan |-> plan,
     scope |-> scope, coverage |-> coverage, lookback |-> lookback,
     hours |-> hours, pricePresent |-> pricePresent]

ComputeInput == Input("compute-plan-unscoped", "m7i.large", "compute", "unscoped", 900, 720, 720, TRUE)
Ec2Input == Input("ec2-instance-plan-unscoped", "c7i.large", "ec2-instance", "unscoped", 900, 720, 720, TRUE)
MissingScopeInput == Input("compute-plan-unscoped", "m7i.large", "compute", "unknown", 900, 720, 720, TRUE)
MissingLookbackInput == Input("compute-plan-unscoped", "m7i.large", "compute", "unscoped", 900, 719, 720, TRUE)
MissingPriceInput == Input("compute-plan-unscoped", "m7i.large", "compute", "unscoped", 900, 720, 720, FALSE)
SubjectScopedInput == Input("compute-plan-unscoped", "m7i.large", "compute", "subject-scoped", 900, 720, 720, TRUE)
ThresholdInput == Input("compute-plan-unscoped", "m7i.large", "compute", "unscoped", 950, 720, 720, TRUE)
AdjacentInput == Input("compute-plan-unscoped", "m7i.large", "compute", "unscoped", 949, 720, 720, TRUE)
AllInputs == {ComputeInput, Ec2Input, MissingScopeInput, MissingLookbackInput,
              MissingPriceInput, SubjectScopedInput, ThresholdInput, AdjacentInput}

PolicyPlan(check) == IF check = "compute-plan-unscoped" THEN "compute" ELSE "ec2-instance"
PolicyType(check) == IF check = "compute-plan-unscoped" THEN "m7i.large" ELSE "c7i.large"
Eligible(input) == input.plan = PolicyPlan(input.check) /\ input.instanceType = PolicyType(input.check)
Valid(input) == input.scope = "unscoped" /\ input.lookback >= Lookback /\ 0 <= input.coverage /\ input.coverage <= 1000
Classification(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.scope = "unknown" THEN "not-assessed"
    ELSE IF input.scope = "subject-scoped" THEN "not-eligible"
    ELSE IF input.lookback < Lookback \lor input.coverage < 0 \lor input.coverage > 1000 THEN "not-assessed"
    ELSE IF input.coverage >= Threshold THEN "below-threshold"
    ELSE "flagged"

Component(input) ==
    IF Classification(input) # "flagged" THEN "none"
    ELSE IF input.pricePresent THEN "priced" ELSE "missing-price"
ObservedCostCents(input) == IF Component(input) = "priced" THEN input.hours * 20 ELSE 0
SavingsClaim(input) == 0
Result(input) ==
    [id |-> input.check, instanceType |-> input.instanceType,
     classification |-> Classification(input), component |-> Component(input),
     unpricedReason |-> IF Component(input) = "missing-price" THEN "missing-price" ELSE "none",
     observedCostCents |-> ObservedCostCents(input), savingsClaim |-> SavingsClaim(input), input |-> input]

NoResult == Result(Input("", "", "", "unknown", 0, 0, 0, FALSE))
Calls == CASE Scenario = "happy" -> <<ComputeInput, ComputeInput, Ec2Input>>
       [] Scenario = "failure" -> <<ComputeInput, MissingScopeInput>>
       [] Scenario = "edge" -> <<ThresholdInput, AdjacentInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

VARIABLES phase, call, publicResult, consumerResult, history, publishedSavings
vars == <<phase, call, publicResult, consumerResult, history, publishedSavings>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ publicResult = NoResult
    /\ consumerResult = NoResult
    /\ history = <<>>
    /\ publishedSavings = 0

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ publicResult' = result
          /\ consumerResult' = result
          /\ history' = Append(history, result)
          /\ publishedSavings' = SavingsClaim(Calls[call])
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(history) <= CallLimit
    /\ history \in Seq(ResultDomain)
    /\ publicResult \in ResultDomain
    /\ consumerResult \in ResultDomain
    /\ publishedSavings = 0
EvidenceTypes ==
    /\ \A input \in AllInputs : input.check \in Checks
    /\ \A input \in AllInputs : input.plan \in PlanKinds
    /\ \A input \in AllInputs : input.scope \in Scopes
    /\ \A input \in AllInputs : input.coverage \in 0..1000
    /\ \A input \in AllInputs : input.lookback \in 0..Lookback
    /\ \A input \in AllInputs : input.hours \in 0..Lookback
    /\ \A input \in AllInputs : input.pricePresent \in BOOLEAN
EligibilityIsolatesCheck ==
    /\ Eligible(ComputeInput) /\ Eligible(Ec2Input)
    /\ ComputeInput.check # Ec2Input.check
    /\ Classification(SubjectScopedInput) = "not-eligible"
ThresholdEitherSide ==
    /\ Classification(ThresholdInput) = "below-threshold"
    /\ Classification(AdjacentInput) = "flagged"
    /\ Classification(AdjacentInput) # "below-threshold"
NotAssessedHasNoSavings ==
    /\ Classification(MissingScopeInput) = "not-assessed"
    /\ Classification(MissingLookbackInput) = "not-assessed"
    /\ SavingsClaim(MissingScopeInput) = 0
    /\ SavingsClaim(MissingLookbackInput) = 0
    /\ Component(MissingPriceInput) = "missing-price"
    /\ Result(MissingPriceInput).unpricedReason = "missing-price"
    /\ ObservedCostCents(MissingPriceInput) = 0
ObservedCostBounded ==
    /\ \A input \in AllInputs : ObservedCostCents(input) <= 14400
    /\ \A input \in AllInputs : ObservedCostCents(input) >= 0
NoUnverifiedPublication == publishedSavings = 0
HistoryMatchesCalls ==
    /\ Len(history) = IF phase = "done" THEN call ELSE call - 1
    /\ (Len(history) = 0 => publicResult = NoResult)
    /\ (Len(history) > 0 => publicResult = history[Len(history)])
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
ConsumerBoundaryMatchesPublic == consumerResult = publicResult

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ Len(history) = 3
    /\ history[1] = Result(ComputeInput)
    /\ history[2] = Result(ComputeInput)
    /\ history[3] = Result(Ec2Input)
    /\ history[1] = history[2]
    /\ history[1].id # history[3].id
    /\ Cardinality({<<history[i].id, history[i].instanceType>> : i \in 1..Len(history)}) = 2
    /\ history[1].classification = "flagged"
    /\ history[1].component = "priced"
    /\ history[1].observedCostCents = 14400
    /\ history[1].savingsClaim = 0
    /\ history[3].classification = "flagged"
    /\ consumerResult = history[3]
    /\ publishedSavings = 0
FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].classification = "flagged"
    /\ history[2] = Result(MissingScopeInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].component = "none"
    /\ history[2].observedCostCents = 0
    /\ consumerResult = history[2]
    /\ publishedSavings = 0
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ Len(history) = 2
    /\ history[1] = Result(ThresholdInput)
    /\ history[1].classification = "below-threshold"
    /\ history[2] = Result(AdjacentInput)
    /\ history[2].classification = "flagged"
    /\ consumerResult = history[2]
    /\ publishedSavings = 0
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
