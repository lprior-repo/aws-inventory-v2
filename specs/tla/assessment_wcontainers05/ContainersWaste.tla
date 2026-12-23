---- MODULE ContainersWaste ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, taskEvidence, serviceEvidence, taskSignal, serviceSignal, result, published
vars == <<phase, taskEvidence, serviceEvidence, taskSignal, serviceSignal, result, published>>

TaskPolicyId == "containers.orphaned_fargate_tasks"
ServicePolicyId == "containers.underutilized_ecs_cpu"

ClassifyTaskEvidence(scopeComplete, running, fargate, stoppedAge, taskOwned, billedBytesPerHour, continuingCharge, ownerVerifiedCharge, dataInUse, resourcePresent) ==
    IF scopeComplete = "incomplete" THEN "incomplete"
    ELSE IF running = "true" \/ fargate = "false" \/ taskOwned = "false" \/ billedBytesPerHour = "zero" \/ continuingCharge = "false" \/ ownerVerifiedCharge = "false" \/ dataInUse = "true" THEN "no-match"
    ELSE IF scopeComplete = "missing" \/ running = "missing" \/ fargate = "missing" \/ stoppedAge = "missing" \/ taskOwned = "missing" \/ billedBytesPerHour = "missing" \/ continuingCharge = "missing" \/ ownerVerifiedCharge = "missing" \/ dataInUse = "missing" \/ resourcePresent = "missing" THEN "unknown"
    ELSE IF stoppedAge = "future" THEN "invalid"
    ELSE IF resourcePresent = "false" THEN "unknown"
    ELSE IF stoppedAge \in {"exactly-24h", "less-than-or-equal-24h"} THEN "no-match"
    ELSE "eligible"

ClassifyCpuEvidence(scopeComplete, reservation, p95, window, complete, latencyHeadroom) ==
    IF scopeComplete = "incomplete" THEN "incomplete"
    ELSE IF complete = "false" THEN "unknown"
    ELSE IF latencyHeadroom = "true" THEN "no-match"
    ELSE IF scopeComplete = "missing" \/ reservation = "missing" \/ p95 = "missing" \/ window = "missing" \/ complete = "missing" \/ latencyHeadroom = "missing" THEN "unknown"
    ELSE IF window = "short" THEN "unknown"
    ELSE IF window = "overlong" THEN "invalid"
    ELSE IF reservation = "zero" \/ p95 = "above-20-percent" THEN "no-match"
    ELSE "eligible"

ClassifierContractWitnesses ==
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "true", "true", "false", "true") = "eligible"
    /\ ClassifyTaskEvidence("complete", "false", "true", "exactly-24h", "true", "positive", "true", "true", "false", "true") = "no-match"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "false", "positive", "true", "true", "false", "true") = "no-match"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "true", "true", "true", "true") = "no-match"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "zero", "true", "true", "false", "true") = "no-match"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "false", "true", "false", "true") = "no-match"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "true", "false", "false", "true") = "no-match"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "true", "true", "false", "true") = "eligible"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "true", "missing", "false", "true") = "unknown"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "missing", "true", "true", "false", "true") = "unknown"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "missing", "true", "false", "true") = "unknown"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "true", "positive", "true", "missing", "false", "true") = "unknown"
    /\ ClassifyTaskEvidence("complete", "false", "true", "future", "true", "positive", "true", "true", "false", "true") = "invalid"
    /\ ClassifyTaskEvidence("complete", "false", "true", "missing", "true", "positive", "true", "true", "false", "true") = "unknown"
    /\ ClassifyTaskEvidence("complete", "false", "true", "over-24h", "missing", "positive", "true", "true", "false", "true") = "unknown"
    /\ ClassifyCpuEvidence("complete", "positive", "at-or-below-20-percent", "exactly-30d", "true", "false") = "eligible"
    /\ ClassifyCpuEvidence("complete", "positive", "above-20-percent", "exactly-30d", "true", "false") = "no-match"
    /\ ClassifyCpuEvidence("complete", "positive", "at-or-below-20-percent", "short", "true", "false") = "unknown"
    /\ ClassifyCpuEvidence("complete", "positive", "at-or-below-20-percent", "overlong", "true", "false") = "invalid"
    /\ ClassifyCpuEvidence("complete", "positive", "at-or-below-20-percent", "exactly-30d", "false", "false") = "unknown"
    /\ ClassifyCpuEvidence("complete", "positive", "at-or-below-20-percent", "exactly-30d", "true", "true") = "no-match"
    /\ ClassifyCpuEvidence("complete", "positive", "at-or-below-20-percent", "exactly-30d", "true", "missing") = "unknown"

Init ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ serviceEvidence = "valid"
    /\ taskSignal = "eligible"
    /\ serviceSignal = "eligible"
    /\ result = "none"
    /\ published = {}

ObserveTask ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ taskSignal = "eligible"
    /\ result' = "evidence-only"
    /\ published' = {TaskPolicyId}
    /\ phase' = "task-finding"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

RejectTaskEvidence ==
    /\ phase = "task-finding"
    /\ taskEvidence' = "missing"
    /\ taskSignal' = "unknown"
    /\ result' = "not-assessed"
    /\ published' = {}
    /\ phase' = "task-rejected"
    /\ UNCHANGED <<serviceEvidence, serviceSignal>>

RecoverTaskEvidence ==
    /\ phase = "task-rejected"
    /\ taskEvidence' = "valid"
    /\ taskSignal' = "eligible"
    /\ result' = "evidence-only"
    /\ published' = {TaskPolicyId}
    /\ phase' = "task-recovered"
    /\ UNCHANGED <<serviceEvidence, serviceSignal>>

ObserveService ==
    /\ phase = "empty"
    /\ serviceEvidence = "valid"
    /\ serviceSignal = "eligible"
    /\ result' = "evidence-only"
    /\ published' = {ServicePolicyId}
    /\ phase' = "service-finding"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

RejectServiceEvidence ==
    /\ phase = "service-finding"
    /\ serviceEvidence' = "missing"
    /\ serviceSignal' = "unknown"
    /\ result' = "not-assessed"
    /\ published' = {}
    /\ phase' = "service-rejected"
    /\ UNCHANGED <<taskEvidence, taskSignal>>

RecoverServiceEvidence ==
    /\ phase = "service-rejected"
    /\ serviceEvidence' = "valid"
    /\ serviceSignal' = "eligible"
    /\ result' = "evidence-only"
    /\ published' = {ServicePolicyId}
    /\ phase' = "service-recovered"
    /\ UNCHANGED <<taskEvidence, taskSignal>>

RejectAttachedTask ==
    /\ phase = "empty"
    /\ taskSignal' = "attached"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "attached-task"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, serviceSignal>>

RejectActiveService ==
    /\ phase = "empty"
    /\ serviceSignal' = "active-deployment"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "active-service"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal>>

ActiveCounterexample ==
    /\ phase = "empty"
    /\ serviceSignal' = "active-deployment"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "counterexample"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal>>

ZeroReducibleCpu ==
    /\ phase = "empty"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "zero-reducible"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

ZeroTargetCpu ==
    /\ phase = "empty"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "zero-target"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

MisboundTaskIdPublication ==
    /\ phase = "task-recovered"
    /\ result' = "evidence-only"
    /\ published' = {ServicePolicyId}
    /\ phase' = "orphan-id-misbound-witness"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

MisboundServiceIdPublication ==
    /\ phase = "service-recovered"
    /\ result' = "evidence-only"
    /\ published' = {TaskPolicyId}
    /\ phase' = "service-id-misbound-witness"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

Next == ObserveTask \/ RejectTaskEvidence \/ RecoverTaskEvidence \/ ObserveService \/ RejectServiceEvidence \/ RecoverServiceEvidence \/ RejectAttachedTask \/ RejectActiveService \/ ActiveCounterexample \/ ZeroReducibleCpu \/ ZeroTargetCpu \/ MisboundTaskIdPublication \/ MisboundServiceIdPublication

TypeOK ==
    /\ phase \in {"empty", "task-finding", "task-rejected", "task-recovered", "service-finding", "service-rejected", "service-recovered", "attached-task", "active-service", "counterexample", "zero-reducible", "zero-target", "orphan-id-misbound-witness", "service-id-misbound-witness"}
    /\ taskEvidence \in {"valid", "missing"}
    /\ serviceEvidence \in {"valid", "missing"}
    /\ taskSignal \in {"eligible", "attached", "unknown"}
    /\ serviceSignal \in {"eligible", "active-deployment", "unknown"}
    /\ result \in {"none", "evidence-only", "not-assessed", "no-match"}
    /\ published \subseteq {TaskPolicyId, ServicePolicyId}

PublishedOnlyAfterProof == published # {} => result = "evidence-only"
RejectedHasNoStaleResult == phase \in {"task-rejected", "service-rejected"} => published = {} /\ result = "not-assessed"
AttachedTaskClassifierExcluded == phase = "attached-task" => taskSignal = "attached" /\ result = "no-match" /\ published = {}
ActiveServiceClassifierExcluded == phase = "active-service" => serviceSignal = "active-deployment" /\ result = "no-match" /\ published = {}
RejectedServiceClassifierUnknown == phase = "service-rejected" => serviceEvidence = "missing" /\ serviceSignal = "unknown" /\ result = "not-assessed" /\ published = {}
RecoveredServiceClassifierEligible == phase = "service-recovered" => serviceSignal = "eligible" /\ result = "evidence-only" /\ published = {ServicePolicyId}
ActiveCounterexampleExcluded == phase = "counterexample" => serviceSignal = "active-deployment" /\ result = "no-match" /\ published = {}
ZeroReducibleCpuExcluded == phase = "zero-reducible" => result = "no-match" /\ published = {}
ZeroTargetCpuExcluded == phase = "zero-target" => result = "no-match" /\ published = {}
OrphanTaskClassifierPublished == phase = "task-finding" => taskSignal = "eligible" /\ result = "evidence-only" /\ published = {TaskPolicyId}
UnderutilizedServiceClassifierPublished == phase = "service-finding" => serviceSignal = "eligible" /\ result = "evidence-only" /\ published = {ServicePolicyId}
OrphanPolicyIdPreserved == phase \in {"task-finding", "task-recovered", "orphan-id-misbound-witness"} => published = {TaskPolicyId}
ServicePolicyIdPreserved == phase \in {"service-finding", "service-recovered", "service-id-misbound-witness"} => published = {ServicePolicyId}

OrphanIdWitnessSpec ==
    /\ Init
    /\ [][ObserveTask \/ RejectTaskEvidence \/ RecoverTaskEvidence \/ MisboundTaskIdPublication]_vars

ServiceIdWitnessSpec ==
    /\ Init
    /\ [][ObserveService \/ RejectServiceEvidence \/ RecoverServiceEvidence \/ MisboundServiceIdPublication]_vars

NextNoMisbound == ObserveTask \/ RejectTaskEvidence \/ RecoverTaskEvidence \/ ObserveService \/ RejectServiceEvidence \/ RecoverServiceEvidence \/ RejectAttachedTask \/ RejectActiveService \/ ActiveCounterexample \/ ZeroReducibleCpu \/ ZeroTargetCpu

Spec == Init /\ [][NextNoMisbound]_vars
====
