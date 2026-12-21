---- MODULE ContainersWaste ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, taskEvidence, serviceEvidence, priceEvidence, taskSignal, serviceSignal, result, published
vars == <<phase, taskEvidence, serviceEvidence, priceEvidence, taskSignal, serviceSignal, result, published>>

Init ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ serviceEvidence = "valid"
    /\ priceEvidence = "valid"
    /\ taskSignal = "eligible"
    /\ serviceSignal = "eligible"
    /\ result = "none"
    /\ published = {}

UnpricedInit ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ serviceEvidence = "valid"
    /\ priceEvidence = "missing"
    /\ taskSignal = "eligible"
    /\ serviceSignal = "eligible"
    /\ result = "none"
    /\ published = {}

RejectAttachedTask ==
    /\ phase = "empty"
    /\ taskSignal = "eligible"
    /\ taskSignal' = "attached"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "attached-task"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence, serviceSignal>>

RejectActiveService ==
    /\ phase = "empty"
    /\ serviceSignal = "eligible"
    /\ serviceSignal' = "active-deployment"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "active-service"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence, taskSignal>>

ObserveValid ==
    /\ phase = "empty"
    /\ taskSignal = "eligible"
    /\ taskEvidence = "valid"
    /\ priceEvidence = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "valid"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence, taskSignal, serviceSignal>>

ObserveLatestActivePrice ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ priceEvidence' = "older-and-latest-active"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "latest-price-valid"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

ObserveHourlyAlias ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ priceEvidence' = "canonical-hour-alias"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "hour-alias-valid"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

RejectInvalidPriceScope ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ priceEvidence' \in {"unrelated-usage-type", "future-only-price", "distinct-active-offers"}
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "price-rejected"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

RecoverPriceScope ==
    /\ phase = "price-rejected"
    /\ taskEvidence = "valid"
    /\ priceEvidence \in {"unrelated-usage-type", "future-only-price", "distinct-active-offers"}
    /\ priceEvidence' = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "price-recovered"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, taskSignal, serviceSignal>>

ObserveValidService ==
    /\ phase = "empty"
    /\ serviceSignal = "eligible"
    /\ serviceEvidence = "valid"
    /\ priceEvidence = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.underutilized_ecs_cpu"}
    /\ phase' = "valid-service"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence, taskSignal, serviceSignal>>

RejectMissingField ==
    /\ phase = "valid"
    /\ taskEvidence = "valid"
    /\ taskEvidence' = "missing-scope"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "rejected"
    /\ UNCHANGED <<serviceEvidence, priceEvidence, taskSignal, serviceSignal>>

RejectServiceEvidence ==
    /\ phase = "valid-service"
    /\ serviceEvidence = "valid"
    /\ serviceEvidence' = "missing-window"
    /\ serviceSignal' = "unknown"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "rejected-service"
    /\ UNCHANGED <<taskEvidence, priceEvidence, taskSignal>>

RecoverCurrentEvidence ==
    /\ phase = "rejected"
    /\ taskEvidence = "missing-scope"
    /\ taskEvidence' = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "recovered"
    /\ UNCHANGED <<serviceEvidence, priceEvidence, taskSignal, serviceSignal>>

RecoverServiceEvidence ==
    /\ phase = "rejected-service"
    /\ serviceEvidence = "missing-window"
    /\ serviceEvidence' = "valid"
    /\ serviceSignal' = "eligible"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.underutilized_ecs_cpu"}
    /\ phase' = "recovered-service"
    /\ UNCHANGED <<taskEvidence, priceEvidence, taskSignal>>

ActiveCounterexample ==
    /\ phase = "empty"
    /\ serviceSignal' = "active-deployment"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "counterexample"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence, taskSignal>>

ZeroReducibleCpu ==
    /\ phase = "empty"
    /\ serviceEvidence' = "zero-reducible"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "zero-reducible"
    /\ UNCHANGED <<taskEvidence, priceEvidence, taskSignal, serviceSignal>>

ZeroTargetCpu ==
    /\ phase = "empty"
    /\ serviceEvidence' = "zero-target"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "zero-target"
    /\ UNCHANGED <<taskEvidence, priceEvidence, taskSignal, serviceSignal>>

ObserveUnpricedTask ==
    /\ phase = "empty"
    /\ taskSignal = "eligible"
    /\ taskEvidence = "valid"
    /\ priceEvidence = "missing"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "task-unpriced"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence, taskSignal, serviceSignal>>

ObserveUnpricedService ==
    /\ phase = "empty"
    /\ serviceSignal = "eligible"
    /\ serviceEvidence = "valid"
    /\ priceEvidence = "missing"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "service-unpriced"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence, taskSignal, serviceSignal>>

RejectUnpricedTaskEvidence ==
    /\ phase = "task-unpriced"
    /\ taskEvidence = "valid"
    /\ taskEvidence' = "missing-scope"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "rejected"
    /\ UNCHANGED <<serviceEvidence, priceEvidence, taskSignal, serviceSignal>>

RejectUnpricedServiceEvidence ==
    /\ phase = "service-unpriced"
    /\ serviceEvidence = "valid"
    /\ serviceEvidence' = "missing-window"
    /\ serviceSignal' = "unknown"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "rejected-service"
    /\ UNCHANGED <<taskEvidence, priceEvidence, taskSignal>>

RecoverTaskWithMisboundId ==
    /\ phase = "rejected"
    /\ taskEvidence = "missing-scope"
    /\ priceEvidence = "missing"
    /\ taskEvidence' = "valid"
    /\ priceEvidence' = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.underutilized_ecs_cpu"}
    /\ phase' = "orphan-id-misbound-witness"
    /\ UNCHANGED <<serviceEvidence, taskSignal, serviceSignal>>

RecoverServiceWithMisboundId ==
    /\ phase = "rejected-service"
    /\ serviceEvidence = "missing-window"
    /\ priceEvidence = "missing"
    /\ serviceEvidence' = "valid"
    /\ serviceSignal' = "eligible"
    /\ priceEvidence' = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "service-id-misbound-witness"
    /\ UNCHANGED <<taskEvidence, taskSignal>>

OrphanIdWitnessSpec ==
    /\ UnpricedInit
    /\ [][ObserveUnpricedTask \/ RejectUnpricedTaskEvidence \/ RecoverTaskWithMisboundId]_vars

ServiceIdWitnessSpec ==
    /\ UnpricedInit
    /\ [][ObserveUnpricedService \/ RejectUnpricedServiceEvidence \/ RecoverServiceWithMisboundId]_vars

Next == RejectAttachedTask
    \/ RejectActiveService
    \/ ObserveValid
    \/ ObserveLatestActivePrice
    \/ ObserveHourlyAlias
    \/ RejectInvalidPriceScope
    \/ RecoverPriceScope
    \/ ObserveValidService
    \/ RejectMissingField
    \/ RejectServiceEvidence
    \/ RecoverCurrentEvidence
    \/ RecoverServiceEvidence
    \/ ActiveCounterexample
    \/ ZeroReducibleCpu
    \/ ZeroTargetCpu

TypeOK ==
    /\ phase \in {"empty", "valid", "valid-service", "rejected", "rejected-service", "recovered", "recovered-service", "counterexample", "zero-reducible", "zero-target", "latest-price-valid", "hour-alias-valid", "price-rejected", "price-recovered", "attached-task", "active-service", "task-unpriced", "service-unpriced", "orphan-id-misbound-witness", "service-id-misbound-witness"}
    /\ taskSignal \in {"eligible", "attached"}
    /\ serviceSignal \in {"eligible", "active-deployment", "unknown"}
    /\ result \in {"none", "priced", "unknown", "no-match"}
    /\ published \subseteq {"wcontainers05.orphaned_fargate_task", "wcontainers05.underutilized_ecs_cpu"}
    /\ priceEvidence \in {"missing", "valid", "older-and-latest-active", "canonical-hour-alias", "unrelated-usage-type", "future-only-price", "distinct-active-offers"}

PublishedOnlyAfterProof == published # {} => result = "priced"
RejectedHasNoStaleResult == phase \in {"rejected", "rejected-service"} => result = "unknown" /\ published = {}
PriceRejectHasNoPublication == phase = "price-rejected" => result = "unknown" /\ published = {}
ScopedPricePublication == phase \in {"valid", "valid-service", "recovered", "recovered-service", "latest-price-valid", "hour-alias-valid", "price-recovered"} => result = "priced" /\ published # {}
PublishedOnlyWithScopedPrice == published # {} => priceEvidence \in {"valid", "older-and-latest-active", "canonical-hour-alias"}
PriceScopeRecoveryWitness == phase = "price-recovered" => priceEvidence = "valid" /\ result = "priced" /\ published = {"wcontainers05.orphaned_fargate_task"}
AttachedTaskClassifierExcluded == phase = "attached-task" => taskSignal = "attached" /\ result = "no-match" /\ published = {}
OrphanTaskClassifierPublished == phase = "valid" => taskSignal = "eligible" /\ result = "priced" /\ published = {"wcontainers05.orphaned_fargate_task"}
UnderutilizedServiceClassifierPublished == phase = "valid-service" => serviceSignal = "eligible" /\ result = "priced" /\ published = {"wcontainers05.underutilized_ecs_cpu"}
ActiveServiceClassifierExcluded == phase = "active-service" => serviceSignal = "active-deployment" /\ result = "no-match" /\ published = {}
RejectedServiceClassifierUnknown == phase = "rejected-service" => serviceSignal = "unknown" /\ result = "unknown" /\ published = {}
RecoveredServiceClassifierEligible == phase = "recovered-service" => serviceSignal = "eligible" /\ result = "priced" /\ published = {"wcontainers05.underutilized_ecs_cpu"}

ActiveCounterexampleExcluded == phase = "counterexample" => serviceSignal = "active-deployment" /\ result = "no-match" /\ published = {}
ZeroReducibleCpuExcluded == phase = "zero-reducible" => result = "no-match" /\ published = {}
ZeroTargetCpuExcluded == phase = "zero-target" => result = "no-match" /\ published = {}
OrphanPolicyIdPreserved == phase = "orphan-id-misbound-witness" => published = {"wcontainers05.orphaned_fargate_task"}
ServicePolicyIdPreserved == phase = "service-id-misbound-witness" => published = {"wcontainers05.underutilized_ecs_cpu"}


Spec == Init /\ [][Next]_vars
====
