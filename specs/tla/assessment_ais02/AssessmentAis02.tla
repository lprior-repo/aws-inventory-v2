---- MODULE AssessmentAis02 ----
EXTENDS Naturals
CONSTANTS Partitions, Accounts, Regions, Services, Operations
VARIABLES phase, partition, account, region, service, operation, start, finish,
          completion, coverage, attempt, reads, published, selectedScope
vars == <<phase, partition, account, region, service, operation, start, finish,
          completion, coverage, attempt, reads, published, selectedScope>>
Init ==
    /\ phase = "ready"
    /\ partition \in Partitions
    /\ account \in Accounts
    /\ region \in Regions
    /\ service \in Services
    /\ operation \in Operations
    /\ start = 1 /\ finish = 1
    /\ completion = "complete"
    /\ coverage = "complete"
    /\ attempt = 1 /\ reads = 0 /\ published = FALSE
    /\ selectedScope = <<partition, account, region, service, operation>>
ReadSelected ==
    /\ phase = "ready"
    /\ start <= finish
    /\ completion = "complete"
    /\ coverage = "complete"
    /\ phase' = "published"
    /\ reads' = reads + 1
    /\ published' = TRUE
    /\ UNCHANGED <<partition, account, region, service, operation, start, finish,
                    completion, coverage, attempt, selectedScope>>
BeginInvalidRetry ==
    /\ phase = "published" /\ attempt = 1
    /\ phase' = "retry"
    /\ start' = 2 /\ finish' = 1
    /\ completion' = "incomplete" /\ coverage' = "unobserved"
    /\ attempt' = 2
    /\ published' = FALSE
    /\ UNCHANGED <<partition, account, region, service, operation, reads, selectedScope>>
RejectInvalidInterval ==
    /\ phase = "retry" /\ start > finish
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ UNCHANGED <<partition, account, region, service, operation, start, finish,
                    completion, coverage, attempt, reads, selectedScope>>
IntroducePartialEvidence ==
    /\ phase = "ready" /\ coverage = "complete"
    /\ coverage' = "partial"
    /\ UNCHANGED <<phase, partition, account, region, service, operation, start, finish,
                    completion, attempt, reads, published, selectedScope>>
RejectInvalidCoverage ==
    /\ phase = "ready" /\ start <= finish
    /\ completion = "complete" /\ coverage \in {"partial", "failed", "unobserved"}
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ UNCHANGED <<partition, account, region, service, operation, start, finish,
                    completion, coverage, attempt, reads, selectedScope>>
Terminal ==
    /\ phase = "rejected" /\ UNCHANGED vars
Next == ReadSelected \/ BeginInvalidRetry \/ RejectInvalidInterval \/ IntroducePartialEvidence \/ RejectInvalidCoverage \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"ready", "published", "retry", "rejected"}
    /\ partition \in Partitions /\ account \in Accounts /\ region \in Regions
    /\ service \in Services /\ operation \in Operations
    /\ start \in 1..2 /\ finish \in 1..2
    /\ completion \in {"complete", "incomplete"}
    /\ coverage \in {"complete", "partial", "failed", "unobserved"}
    /\ attempt \in 1..2 /\ reads \in 0..1 /\ published \in BOOLEAN
    /\ selectedScope = <<partition, account, region, service, operation>>
ValidPublishedEvidence == published => phase = "published" /\ start <= finish /\ coverage = "complete"
RejectedHasNoPublication == phase = "rejected" => ~published
RetryDoesNotReusePriorPublication == attempt = 2 => ~published
NotReachedHappy == ~(phase = "published" /\ reads = 1 /\ selectedScope = <<partition, account, region, service, operation>>)
NotReachedFailure == ~(phase = "rejected" /\ attempt = 2 /\ start > finish /\ reads = 1 /\ ~published)
NotReachedEdge == ~(phase = "rejected" /\ attempt = 1 /\ coverage = "partial" /\ completion = "complete" /\ ~published)
====
