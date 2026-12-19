---- MODULE AssessmentAip07 ----
EXTENDS Naturals
CONSTANT Mode

VARIABLES phase, status, cores, seconds, vcpuHours, amount, previous
vars == <<phase, status, cores, seconds, vcpuHours, amount, previous>>
Init == /\ phase = "ready" /\ status = "unpriced" /\ cores = 0 /\ seconds = 0
       /\ vcpuHours = 0 /\ amount = 0 /\ previous = 0
PriceEligible == /\ phase = "ready" /\ Mode \in {"happy", "adverse", "partial"}
                 /\ phase' = "priced" /\ status' = "priced" /\ cores' = 2
                 /\ seconds' = IF Mode = "partial" THEN 1800 ELSE 3600
                 /\ vcpuHours' = IF Mode = "partial" THEN 1 ELSE 2
                 /\ amount' = vcpuHours' /\ previous' = amount'
RejectUnsupported == /\ phase = "priced" /\ Mode = "adverse"
                      /\ phase' = "rejected" /\ status' = "unpriced"
                      /\ amount' = 0 /\ UNCHANGED <<cores, seconds, vcpuHours, previous>>
Next == PriceEligible \/ RejectUnsupported
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "priced", "rejected"}
          /\ status \in {"unpriced", "priced"} /\ cores \in Nat /\ seconds \in Nat
          /\ vcpuHours \in Nat /\ amount \in Nat /\ previous \in Nat
EligibleIsPriced == phase = "priced" => status = "priced" /\ amount = vcpuHours
UnsupportedUnpriced == phase = "rejected" => status = "unpriced" /\ amount = 0
PartialProrated == phase = "priced" /\ seconds = 1800 => vcpuHours = 1
NotReachedHappy == phase # "priced"
NotReachedAdverse == phase # "rejected"
NotReachedPartial == phase # "priced"
====
