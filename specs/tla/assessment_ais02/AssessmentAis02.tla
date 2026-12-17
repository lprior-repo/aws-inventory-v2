---- MODULE AssessmentAis02 ----
EXTENDS Naturals, FiniteSets
CONSTANTS Partitions, Accounts, Regions, Services, Operations
VARIABLES phase, partition, account, region, service, operation, start, finish,
          completion, coverage, attempt, reads, published, selectedScope
vars == <<phase, partition, account, region, service, operation, start, finish,
          completion, coverage, attempt, reads, published, selectedScope>>
SelectedScopes == {<<p, account, region, service, operation>> : p \in Partitions}
CoverageScope(c) == <<c[1], c[2], c[3], c[4], c[5]>>
CoverageScopes == {CoverageScope(c) : c \in coverage}
InitialCoverage == {<<p, account, region, service, operation, "complete">> : p \in Partitions}
Init ==
    /\ phase = "ready"
    /\ partition \in Partitions
    /\ account \in Accounts
    /\ region \in Regions
    /\ service \in Services
    /\ operation \in Operations
    /\ start = 1 /\ finish = 1
    /\ completion = "complete"
    /\ coverage = InitialCoverage
    /\ attempt = 1 /\ reads = 0 /\ published = FALSE
    /\ selectedScope = <<partition, account, region, service, operation>>
ReadSelected ==
    /\ phase = "ready"
    /\ start <= finish
    /\ completion = "complete"
    /\ CoverageScopes = SelectedScopes
    /\ \A c \in coverage : c[6] = "complete"
    /\ phase' = "published"
    /\ reads' = reads + 1
    /\ published' = TRUE
    /\ UNCHANGED <<partition, account, region, service, operation, start, finish,
                    completion, coverage, attempt, selectedScope>>
BeginInvalidRetry ==
    /\ phase = "published" /\ attempt = 1
    /\ phase' = "retry"
    /\ start' = 2 /\ finish' = 1
    /\ completion' = "incomplete" /\ coverage' = {}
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
    /\ phase = "ready" /\ coverage = InitialCoverage
    /\ coverage' = {<<c[1], c[2], c[3], c[4], c[5], "partial">> : c \in coverage}
    /\ UNCHANGED <<phase, partition, account, region, service, operation, start, finish,
                    completion, attempt, reads, published, selectedScope>>
RejectInvalidCoverage ==
    /\ phase = "ready" /\ start <= finish
    /\ completion = "complete"
    /\ coverage # {}
    /\ \A c \in coverage : c[6] \in {"partial", "failed", "unobserved"}
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ UNCHANGED <<partition, account, region, service, operation, start, finish,
                    completion, coverage, attempt, reads, selectedScope>>
RejectMissingPartitionCoverage ==
    /\ phase = "ready"
    /\ coverage' = {c \in coverage : c[1] # partition}
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ UNCHANGED <<partition, account, region, service, operation, start, finish,
                    completion, attempt, reads, selectedScope>>
RejectDuplicateScopeOutcome ==
    /\ phase = "ready"
    /\ <<partition, account, region, service, operation, "complete">> \in coverage
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ UNCHANGED <<partition, account, region, service, operation, start, finish,
                    completion, coverage, attempt, reads, selectedScope>>
Terminal ==
    /\ phase = "rejected" /\ UNCHANGED vars
Next == ReadSelected \/ BeginInvalidRetry \/ RejectInvalidInterval \/ IntroducePartialEvidence
        \/ RejectInvalidCoverage \/ RejectMissingPartitionCoverage
        \/ RejectDuplicateScopeOutcome \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"ready", "published", "retry", "rejected"}
    /\ partition \in Partitions /\ account \in Accounts /\ region \in Regions
    /\ service \in Services /\ operation \in Operations
    /\ start \in 1..2 /\ finish \in 1..2
    /\ completion \in {"complete", "incomplete"}
    /\ coverage \subseteq Partitions \X Accounts \X Regions \X Services \X Operations
                      \X {"complete", "partial", "failed", "unobserved"}
    /\ attempt \in 1..2 /\ reads \in 0..1 /\ published \in BOOLEAN
    /\ selectedScope = <<partition, account, region, service, operation>>
UniqueScopeCoverage ==
    \A first \in coverage : \A second \in coverage :
        CoverageScope(first) = CoverageScope(second) => first = second
PublishedCoverageCardinality ==
    published => Cardinality(coverage) = Cardinality(SelectedScopes)
CoverageHasOneRecordPerPartition ==
    published =>
        \A p \in Partitions :
            Cardinality({c \in coverage :
                c[1] = p /\ c[2] = account /\ c[3] = region
                /\ c[4] = service /\ c[5] = operation}) = 1
GlobalCoverageOncePerPartition ==
    published /\ region = "global" =>
        \A p \in Partitions :
            Cardinality({c \in coverage : c[1] = p /\ c[3] = "global"}) = 1
ValidPublishedEvidence ==
    published => phase = "published" /\ start <= finish
        /\ completion = "complete" /\ CoverageScopes = SelectedScopes
        /\ \A c \in coverage : c[6] = "complete"
RejectedHasNoPublication == phase = "rejected" => ~published
RetryDoesNotReusePriorPublication == attempt = 2 => ~published
NotReachedHappy ==
    ~(phase = "published" /\ reads = 1
        /\ selectedScope = <<partition, account, region, service, operation>>)
NotReachedFailure ==
    ~(phase = "rejected" /\ attempt = 2 /\ start > finish /\ reads = 1 /\ ~published)
NotReachedEdge ==
    ~(phase = "rejected" /\ attempt = 1 /\ coverage # {}
        /\ \A c \in coverage : c[6] = "partial"
        /\ completion = "complete" /\ ~published)
====
