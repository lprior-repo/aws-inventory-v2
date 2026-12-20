---- MODULE ContainersWaste ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, taskEvidence, serviceEvidence, priceEvidence, result, published
vars == <<phase, taskEvidence, serviceEvidence, priceEvidence, result, published>>

Init ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ serviceEvidence = "valid"
    /\ priceEvidence = "valid"
    /\ result = "none"
    /\ published = {}

ObserveValid ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ priceEvidence = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "valid"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence>>

ObserveLatestActivePrice ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ priceEvidence' = "older-and-latest-active"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "latest-price-valid"
    /\ UNCHANGED <<taskEvidence, serviceEvidence>>

ObserveHourlyAlias ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ priceEvidence' = "canonical-hour-alias"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "hour-alias-valid"
    /\ UNCHANGED <<taskEvidence, serviceEvidence>>

RejectInvalidPriceScope ==
    /\ phase = "empty"
    /\ taskEvidence = "valid"
    /\ priceEvidence' \in {"unrelated-usage-type", "future-only-price", "distinct-active-offers"}
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "price-rejected"
    /\ UNCHANGED <<taskEvidence, serviceEvidence>>

RecoverPriceScope ==
    /\ phase = "price-rejected"
    /\ taskEvidence = "valid"
    /\ priceEvidence \in {"unrelated-usage-type", "future-only-price", "distinct-active-offers"}
    /\ priceEvidence' = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "price-recovered"
    /\ UNCHANGED <<taskEvidence, serviceEvidence>>

ObserveValidService ==
    /\ phase = "empty"
    /\ serviceEvidence = "valid"
    /\ priceEvidence = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.underutilized_ecs_cpu"}
    /\ phase' = "valid-service"
    /\ UNCHANGED <<taskEvidence, serviceEvidence, priceEvidence>>

RejectMissingField ==
    /\ phase = "valid"
    /\ taskEvidence = "valid"
    /\ taskEvidence' = "missing-scope"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "rejected"
    /\ UNCHANGED <<serviceEvidence, priceEvidence>>

RejectServiceEvidence ==
    /\ phase = "valid-service"
    /\ serviceEvidence = "valid"
    /\ serviceEvidence' = "missing-window"
    /\ result' = "unknown"
    /\ published' = {}
    /\ phase' = "rejected-service"
    /\ UNCHANGED <<taskEvidence, priceEvidence>>

RecoverCurrentEvidence ==
    /\ phase = "rejected"
    /\ taskEvidence = "missing-scope"
    /\ taskEvidence' = "valid"
    /\ priceEvidence = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.orphaned_fargate_task"}
    /\ phase' = "recovered"
    /\ UNCHANGED <<serviceEvidence, priceEvidence>>

RecoverServiceEvidence ==
    /\ phase = "rejected-service"
    /\ serviceEvidence = "missing-window"
    /\ serviceEvidence' = "valid"
    /\ priceEvidence = "valid"
    /\ result' = "priced"
    /\ published' = {"wcontainers05.underutilized_ecs_cpu"}
    /\ phase' = "recovered-service"
    /\ UNCHANGED <<taskEvidence, priceEvidence>>

ActiveCounterexample ==
    /\ phase = "empty"
    /\ serviceEvidence' = "active-deployment"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "counterexample"
    /\ UNCHANGED <<taskEvidence, priceEvidence>>

ZeroReducibleCpu ==
    /\ phase = "empty"
    /\ serviceEvidence' = "zero-reducible"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "zero-reducible"
    /\ UNCHANGED <<taskEvidence, priceEvidence>>

ZeroTargetCpu ==
    /\ phase = "empty"
    /\ serviceEvidence' = "zero-target"
    /\ result' = "no-match"
    /\ published' = {}
    /\ phase' = "zero-target"
    /\ UNCHANGED <<taskEvidence, priceEvidence>>

Next == ObserveValid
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
    /\ phase \in {"empty", "valid", "valid-service", "rejected", "rejected-service", "recovered", "recovered-service", "counterexample", "zero-reducible", "zero-target", "latest-price-valid", "hour-alias-valid", "price-rejected", "price-recovered"}
    /\ result \in {"none", "priced", "unknown", "no-match"}
    /\ published \subseteq {"wcontainers05.orphaned_fargate_task", "wcontainers05.underutilized_ecs_cpu"}
    /\ priceEvidence \in {"valid", "older-and-latest-active", "canonical-hour-alias", "unrelated-usage-type", "future-only-price", "distinct-active-offers"}

PublishedOnlyAfterProof == published # {} => result = "priced"
RejectedHasNoStaleResult == phase \in {"rejected", "rejected-service"} => result = "unknown" /\ published = {}
PriceRejectHasNoPublication == phase = "price-rejected" => result = "unknown" /\ published = {}
ScopedPricePublication == phase \in {"valid", "valid-service", "recovered", "recovered-service", "latest-price-valid", "hour-alias-valid", "price-recovered"} => result = "priced" /\ published # {}
PublishedOnlyWithScopedPrice == published # {} => priceEvidence \in {"valid", "older-and-latest-active", "canonical-hour-alias"}
PriceScopeRecoveryWitness == phase = "price-recovered" => priceEvidence = "valid" /\ result = "priced" /\ published = {"wcontainers05.orphaned_fargate_task"}
ActiveCounterexampleExcluded == phase = "counterexample" => result = "no-match" /\ published = {}
ZeroReducibleCpuExcluded == phase = "zero-reducible" => result = "no-match" /\ published = {}
ZeroTargetCpuExcluded == phase = "zero-target" => result = "no-match" /\ published = {}

Spec == Init /\ [][Next]_vars
====
