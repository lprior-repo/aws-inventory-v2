---- MODULE AssessmentWcontainers01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery"}
ASSUME Scenario \in Scenarios

Checks == {"idle-eks-node-group", "low-requested-cpu"}
Kinds == {"eks-node-group", "kubernetes-pod"}
Classifications == {"hygiene-finding", "no-waste", "protected", "not-assessed", "not-eligible"}
Missing == -1
Lookback == 720
RequiredDays == 30
CpuLimit == 20

Input(check, kind, subject, nodes, pods, systemPods, requested, cpu, complete, hours, days, protected, cpuHeadroomExcluded) ==
    [check |-> check, kind |-> kind, subject |-> subject, nodes |-> nodes,
     pods |-> pods, systemPods |-> systemPods, requested |-> requested,
     cpu |-> cpu, complete |-> complete, hours |-> hours, days |-> days,
     protected |-> protected,
     cpuHeadroomExcluded |-> cpuHeadroomExcluded]

IdleFinding == Input("idle-eks-node-group", "eks-node-group", "ng-1", 3, 0, 4, Missing, Missing, TRUE, 720, 30, FALSE, FALSE)
IdleSystemOnly == Input("idle-eks-node-group", "eks-node-group", "ng-1", 3, 0, 4, Missing, Missing, TRUE, 720, 30, FALSE, FALSE)
IdlePodNearMiss == Input("idle-eks-node-group", "eks-node-group", "ng-1", 3, 1, 4, Missing, Missing, TRUE, 720, 30, FALSE, FALSE)
IdleNearMiss == IdlePodNearMiss
IdleMissing == Input("idle-eks-node-group", "eks-node-group", "ng-1", 3, 0, 4, Missing, Missing, FALSE, 720, 30, FALSE, FALSE)
IdleShortWindow == Input("idle-eks-node-group", "eks-node-group", "ng-1", 3, 0, 4, Missing, Missing, TRUE, 719, 30, FALSE, FALSE)
CpuFinding == Input("low-requested-cpu", "kubernetes-pod", "pod-1", Missing, Missing, Missing, 4000, 800, TRUE, 720, 30, FALSE, FALSE)
CpuHeadroomExcluded == Input("low-requested-cpu", "kubernetes-pod", "pod-2", Missing, Missing, Missing, 4000, 800, TRUE, 720, 30, FALSE, TRUE)
CpuNearMiss == Input("low-requested-cpu", "kubernetes-pod", "pod-1", Missing, Missing, Missing, 4000, 804, TRUE, 720, 30, FALSE, FALSE)
CpuMissing == Input("low-requested-cpu", "kubernetes-pod", "pod-1", Missing, Missing, Missing, 4000, 800, FALSE, 720, 30, FALSE, FALSE)
ProtectedIdle == Input("idle-eks-node-group", "eks-node-group", "ng-1", 3, 0, 4, Missing, Missing, TRUE, 720, 30, TRUE, FALSE)
WrongKind == Input("idle-eks-node-group", "kubernetes-pod", "pod-1", Missing, Missing, Missing, 4000, 800, TRUE, 720, 30, FALSE, FALSE)
Inputs == {IdleFinding, IdleSystemOnly, IdlePodNearMiss, IdleNearMiss, IdleMissing, IdleShortWindow, CpuFinding, CpuHeadroomExcluded, CpuNearMiss, CpuMissing, ProtectedIdle, WrongKind}

Eligible(input) ==
    (input.check = "idle-eks-node-group" /\ input.kind = "eks-node-group") \/
    (input.check = "low-requested-cpu" /\ input.kind = "kubernetes-pod")

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.hours # Lookback \/ ~input.complete \/ input.days # RequiredDays THEN "not-assessed"
    ELSE IF input.check = "idle-eks-node-group"
         THEN IF input.nodes = Missing \/ input.nodes <= 0 \/ input.pods = Missing \/ input.pods < 0
              THEN "not-assessed"
              ELSE IF input.pods # 0 THEN "no-waste"
                   ELSE IF input.protected THEN "protected" ELSE "hygiene-finding"
         ELSE IF input.requested = Missing \/ input.requested <= 0 \/ input.cpu = Missing \/ input.cpu < 0
              THEN "not-assessed"
               ELSE IF input.cpu * 5 > input.requested THEN "no-waste"
                   ELSE IF input.cpuHeadroomExcluded THEN "not-eligible"
                   ELSE IF input.protected THEN "protected" ELSE "hygiene-finding"

Result(input) ==
    [check |-> input.check, subject |-> input.subject,
     classification |-> Classify(input), savings |-> 0,
     economic_effect |-> "no-economic-claim", input |-> input]

Calls ==
    CASE Scenario = "happy" -> <<IdleFinding, CpuFinding, IdleNearMiss, CpuNearMiss>>
      [] Scenario = "failure" -> <<IdleFinding, IdleMissing, CpuMissing>>
      [] Scenario = "edge" -> <<IdleNearMiss, CpuNearMiss, WrongKind>>
      [] Scenario = "recovery" -> <<CpuMissing, CpuFinding, IdleFinding>>
CallLimit == Len(Calls)
ResultDomain == {Result(input) : input \in Inputs}
NoResult == [check |-> "", subject |-> "", classification |-> "not-assessed", savings |-> 0,
             economic_effect |-> "no-economic-claim", input |-> IdleMissing]

VARIABLES phase, call, history, current
vars == <<phase, call, history, current>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ history = <<>>
    /\ current = NoResult

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ history' = Append(history, result)
          /\ current' = result
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ current \in {NoResult} \cup ResultDomain

EvidenceTypes ==
    /\ \A input \in Inputs :
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.nodes \in {Missing} \cup 1..10
        /\ input.pods \in {Missing} \cup 0..10
        /\ input.systemPods \in {Missing} \cup 0..10
        /\ input.requested \in {Missing} \cup 1..10000
        /\ input.cpu \in {Missing} \cup 0..10000
        /\ input.hours \in {720, 719}
        /\ input.days \in {RequiredDays, RequiredDays - 1}
        /\ input.cpuHeadroomExcluded \in BOOLEAN

EligibilityIsolatesCheck ==
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(IdleFinding) = "hygiene-finding"
    /\ Classify(IdleSystemOnly) = "hygiene-finding"
    /\ Classify(CpuFinding) = "hygiene-finding"
    /\ Classify(CpuHeadroomExcluded) = "not-eligible"
    /\ Classify(ProtectedIdle) = "protected"
    /\ Classify(IdleNearMiss) = "no-waste"
    /\ Classify(CpuNearMiss) = "no-waste"
    /\ Classify(IdleMissing) = "not-assessed"
    /\ Classify(CpuMissing) = "not-assessed"

NoEconomicSavings ==
    /\ \A input \in Inputs : Result(input).savings = 0
    /\ \A input \in Inputs : Result(input).economic_effect = "no-economic-claim"

HistoryMatchesCalls ==
    /\ Len(history) <= CallLimit
    /\ \A index \in 1..Len(history) : history[index] = Result(Calls[index])
    /\ (Len(history) = 0 => current = NoResult)
    /\ (Len(history) > 0 => current = history[Len(history)])

NoFindingForUnknown ==
    /\ Classify(IdleMissing) = "not-assessed"
    /\ Classify(CpuMissing) = "not-assessed"
    /\ Classify(IdleShortWindow) = "not-assessed"
    /\ Result(IdleMissing).savings = 0
    /\ Result(CpuMissing).savings = 0

FindingIdentityIsolated ==
    /\ Result(IdleFinding).check # Result(CpuFinding).check
    /\ Result(IdleFinding).subject # Result(CpuFinding).subject

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(IdleFinding)
    /\ history[2] = Result(CpuFinding)
    /\ history[3] = Result(IdleNearMiss)
    /\ history[4] = Result(CpuNearMiss)
    /\ current = history[4]

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(IdleFinding)
    /\ history[2] = Result(IdleMissing)
    /\ history[3] = Result(CpuMissing)
    /\ current = history[3]

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(IdleNearMiss)
    /\ history[2] = Result(CpuNearMiss)
    /\ history[3] = Result(WrongKind)
    /\ current = history[3]

RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(CpuMissing)
    /\ history[2] = Result(CpuFinding)
    /\ history[3] = Result(IdleFinding)
    /\ current = history[3]

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness

=============================================================================
