---- MODULE AssessmentAip07 ----
EXTENDS Naturals
CONSTANT Mode

VARIABLES phase, basis, cores, seconds, usageScaled, amount, tierSupported, prorationRemainder
vars == <<phase, basis, cores, seconds, usageScaled, amount, tierSupported, prorationRemainder>>
ProrationFactor == IF basis = 1 THEN cores ELSE 1
Init == /\ phase = "ready" /\ basis = 0 /\ cores = 0 /\ seconds = 0
       /\ usageScaled = 0 /\ amount = 0 /\ tierSupported = FALSE
       /\ prorationRemainder = 0
AttemptUnsupported == /\ phase = "priced" /\ Mode = "adverse"
                      /\ phase' = "rejected" /\ tierSupported' = FALSE
                      /\ basis' = 0 /\ cores' = 0 /\ seconds' = 0
                      /\ usageScaled' = 0 /\ amount' = 0 /\ prorationRemainder' = 0
PriceEligible == /\ phase = "ready" /\ Mode \in {"happy", "partial", "adverse"}
                 /\ phase' = "priced" /\ tierSupported' = TRUE
                 /\ basis' = IF Mode = "partial" THEN 1 ELSE 0
                 /\ cores' = 2
                 /\ seconds' = IF Mode = "partial" THEN 1800 ELSE 3600
                 /\ usageScaled' = seconds' * (IF basis' = 1 THEN cores' ELSE 1)
                 /\ amount' = usageScaled' \div 3600
                 /\ prorationRemainder' = 0
AttemptUnrepresentable == /\ phase = "priced" /\ Mode = "partial"
                          /\ phase' = "rejectedUnpriced"
                          /\ tierSupported' = TRUE
                          /\ basis' = 1
                          /\ cores' = 2
                          /\ seconds' = 1799
                          /\ usageScaled' = 0
                          /\ amount' = 0
                          /\ prorationRemainder' = (1799 * 2800 * 2) % 3600
Next == PriceEligible \/ AttemptUnsupported \/ AttemptUnrepresentable
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "priced", "rejected", "rejectedUnpriced"}
          /\ basis \in {0, 1} /\ cores \in Nat /\ seconds \in Nat
          /\ usageScaled \in Nat /\ amount \in Nat /\ tierSupported \in BOOLEAN
          /\ prorationRemainder \in Nat /\ prorationRemainder < 3600
EligibilityExactness == phase = "priced" => usageScaled % 3600 = 0
AcceptedProrationIsExact ==
    phase = "priced" => /\ usageScaled = seconds * ProrationFactor
                        /\ amount * 3600 = usageScaled
                        /\ cores = 2 /\ tierSupported
AcceptedAmountIsPositive == phase = "priced" => amount >= 1
UnsupportedRejectedUnpriced ==
    phase = "rejected" => /\ ~tierSupported /\ amount = 0 /\ usageScaled = 0
NonDivisibleSecondsFailsClosed ==
    phase = "rejectedUnpriced" =>
        /\ tierSupported /\ basis = 1 /\ cores = 2 /\ seconds = 1799
        /\ prorationRemainder = (1799 * 2800 * 2) % 3600
        /\ prorationRemainder # 0
        /\ usageScaled = 0 /\ amount = 0
PartialIsVcpuProrated ==
    phase = "priced" /\ basis = 1 => cores = 2 /\ seconds = 1800 /\ amount = 1
HappyIsFullHourInstance ==
    phase = "priced" /\ basis = 0 => cores = 2 /\ seconds = 3600 /\ amount = 1
NotReachedHappy == phase # "priced"
NotReachedAdverse == phase # "rejected"
NotReachedPartial == phase # "priced"
NotReachedUnrepresentable == phase # "rejectedUnpriced"
====
