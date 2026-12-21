---- MODULE AssessmentWContainers07 ----
EXTENDS Integers, Sequences, FiniteSets
SeqToSet(seq) == { seq[i] : i \in 1..Len(seq) }

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "missing-scope"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers07"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"wcontainers07.empty_ecs_capacity_provider", "wcontainers07.unreferenced_ecr_layer_bytes"}
Missing == -1
GiB == 1073741824
Threshold == 30
LookbackDays == 30

VARIABLES stage, history, current, published, submitted, ecr_scope, provider_scope,
          ecr_bytes, rate, outside_lookback, retained, protected,
          retention_observed, protection_observed, clusters, running_tasks,
          provider_referenced

vars == <<stage, history, current, published, submitted, ecr_scope, provider_scope,
          ecr_bytes, rate, outside_lookback, retained, protected,
          retention_observed, protection_observed, clusters, running_tasks,
          provider_referenced>>

Classifications == {"priced", "below-threshold", "unpriced", "not-assessed", "not-eligible"}

EcrClass(scope, bytes, r, observed, outside, ret, prot,
         retentionObserved, protectionObserved) ==
    IF ~scope THEN "not-assessed"
    ELSE IF retentionObserved /\ ret THEN "unpriced"
    ELSE IF protectionObserved /\ prot THEN "unpriced"
    ELSE IF ~retentionObserved THEN "not-assessed"
    ELSE IF ~protectionObserved THEN "not-assessed"
    ELSE IF bytes = Missing THEN "not-assessed"
    ELSE IF outside = Missing THEN "not-assessed"
    ELSE IF bytes < 0 THEN "not-assessed"
    ELSE IF bytes = 0 \/ ~outside THEN "not-eligible"
    ELSE IF ~observed \/ r = Missing THEN "not-assessed"
    ELSE "not-assessed"

ProviderClass(scope, c, t, referenced) ==
    IF ~scope \/ c = Missing \/ t = Missing \/ referenced = Missing
    THEN "not-assessed"
    ELSE IF c < 0 \/ t < 0 THEN "not-assessed"
    ELSE IF c > 0 /\ t = 0 /\ referenced = FALSE THEN "unpriced"
    ELSE "not-eligible"

EcrSavings(bytes, r, cls) == 0
ProviderSavings(cls) == 0

\* Abstract helper-only threshold outcomes; they are not ECR offers or prices.
ThresholdClass(delta, threshold) ==
    IF delta > 0 /\ delta >= threshold THEN "priced" ELSE "below-threshold"

Result(check, subject, cls, savings, evidence) ==
    [check |-> check, subject |-> subject, classification |-> cls,
     savings |-> savings, evidence |-> evidence]

RECURSIVE DeduplicateFrom(_, _)
DeduplicateFrom(batch, seen) ==
    IF Len(batch) = 0 THEN <<>>
    ELSE LET item == batch[1]
             identity == <<item.check, item.subject>>
         IN IF identity \in seen
            THEN DeduplicateFrom(Tail(batch), seen)
            ELSE <<item>> \o DeduplicateFrom(Tail(batch), seen \cup {identity})

Deduplicate(batch) == DeduplicateFrom(batch, {})

Init ==
    /\ stage = "start"
    /\ history = <<>>
    /\ current = <<>>
    /\ published = <<>>
    /\ submitted = <<>>
    /\ ecr_scope = TRUE
    /\ provider_scope = TRUE
    /\ ecr_bytes = 16 * GiB
    /\ rate = Missing
    /\ outside_lookback = TRUE
    /\ retained = FALSE
    /\ protected = FALSE
    /\ retention_observed = TRUE
    /\ protection_observed = TRUE
    /\ clusters = 1
    /\ running_tasks = 0
    /\ provider_referenced = FALSE

PublishHappy ==
    /\ Scenario = "happy"
    /\ stage = "start"
    /\ LET ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository",
                        EcrClass(ecr_scope, ecr_bytes, rate, TRUE,
                                 outside_lookback, retained, protected,
                                 retention_observed, protection_observed),
                        EcrSavings(ecr_bytes, rate,
                                   EcrClass(ecr_scope, ecr_bytes, rate, TRUE,
                                            outside_lookback, retained, protected,
                                            retention_observed, protection_observed)),
                        <<"scope", ecr_scope, "bytes", ecr_bytes, "rate", rate,
                          "lookback", LookbackDays, "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", Threshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider",
                              ProviderClass(provider_scope, clusters, running_tasks,
                                            provider_referenced),
                              ProviderSavings(ProviderClass(provider_scope, clusters,
                                                           running_tasks, provider_referenced)),
                              <<"scope", provider_scope, "cluster-count", clusters,
                                "running-tasks", running_tasks, "referenced", provider_referenced>>)
        IN /\ current' = <<ecr, provider>>
           /\ submitted' = current'
           /\ published' = <<ecr, provider>>
           /\ history' = Append(history, <<"valid", current', current'>>)
           /\ stage' = "done"
    /\ UNCHANGED <<ecr_scope, provider_scope, ecr_bytes, rate, outside_lookback,
                   retained, protected, retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

AcceptBeforeFailure ==
    /\ Scenario = "failure"
    /\ stage = "start"
    /\ LET ecrClass == EcrClass(ecr_scope, ecr_bytes, rate, rate # Missing, outside_lookback,
                                retained, protected, retention_observed, protection_observed)
           providerClass == ProviderClass(provider_scope, clusters, running_tasks,
                                          provider_referenced)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository", ecrClass,
                        EcrSavings(ecr_bytes, rate, ecrClass),
                        <<"scope", ecr_scope, "bytes", ecr_bytes, "rate", rate,
                          "lookback", LookbackDays, "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", Threshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider", providerClass,
                              ProviderSavings(providerClass),
                              <<"scope", provider_scope, "cluster-count", clusters,
                                "running-tasks", running_tasks, "referenced", provider_referenced>>)
        IN /\ current' = <<ecr, provider>>
           /\ submitted' = current'
           /\ published' = current'
           /\ history' = Append(history, <<"valid", current', current'>>)
           /\ stage' = "valid"
    /\ UNCHANGED <<ecr_scope, provider_scope, ecr_bytes, rate, outside_lookback,
                   retained, protected, retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

RejectMissingClusters ==
    /\ Scenario = "failure"
    /\ stage = "valid"
    /\ ecr_scope' = TRUE
    /\ provider_scope' = TRUE
    /\ clusters' = Missing
    /\ LET ecrClass == EcrClass(ecr_scope', ecr_bytes, rate, TRUE, outside_lookback,
                                retained, protected, retention_observed, protection_observed)
           providerClass == ProviderClass(provider_scope', clusters', running_tasks,
                                          provider_referenced)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository", ecrClass,
                        EcrSavings(ecr_bytes, rate, ecrClass),
                        <<"scope", ecr_scope', "bytes", ecr_bytes, "rate", rate,
                          "lookback", LookbackDays, "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", Threshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider", providerClass,
                              ProviderSavings(providerClass),
                              <<"scope", provider_scope', "cluster-count", clusters',
                                "running-tasks", running_tasks, "referenced", provider_referenced>>)
        IN /\ current' = <<ecr, provider>>
           /\ submitted' = current'
           /\ published' = current'
           /\ history' = Append(history, <<"rejected", current', current'>>)
           /\ stage' = "rejected"
    /\ UNCHANGED <<ecr_bytes, rate, outside_lookback, retained, protected,
                   retention_observed, protection_observed, running_tasks,
                   provider_referenced>>

RecoverScope ==
    /\ Scenario = "failure"
    /\ stage = "rejected"
    /\ ecr_scope' = TRUE
    /\ provider_scope' = TRUE
    /\ clusters' = 1
    /\ LET ecrClass == EcrClass(ecr_scope', ecr_bytes, rate, TRUE, outside_lookback,
                                retained, protected, retention_observed, protection_observed)
           providerClass == ProviderClass(provider_scope', clusters', running_tasks,
                                          provider_referenced)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository", ecrClass,
                        EcrSavings(ecr_bytes, rate, ecrClass),
                        <<"scope", ecr_scope', "bytes", ecr_bytes, "rate", rate,
                          "lookback", LookbackDays, "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", Threshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider", providerClass,
                              ProviderSavings(providerClass),
                              <<"scope", provider_scope', "cluster-count", clusters',
                                "running-tasks", running_tasks, "referenced", provider_referenced>>)
        IN /\ current' = <<ecr, provider>>
           /\ submitted' = current'
           /\ published' = current'
           /\ history' = Append(history, <<"recovered", current', current'>>)
           /\ stage' = "done"
    /\ UNCHANGED <<ecr_bytes, rate, outside_lookback, retained, protected,
                   retention_observed, protection_observed, running_tasks,
                   provider_referenced>>

ReachThresholdEdge ==
    /\ Scenario = "edge"
    /\ stage = "start"
    /\ LET exactClass == EcrClass(TRUE, 10 * GiB, Missing, TRUE, TRUE, FALSE, FALSE, TRUE, TRUE)
           belowClass == EcrClass(TRUE, 9 * GiB, Missing, TRUE, TRUE, FALSE, FALSE, TRUE, TRUE)
           exactHelperClass == ThresholdClass(Threshold, Threshold)
           belowHelperClass == ThresholdClass(Threshold - 1, Threshold)
           providerClass == ProviderClass(TRUE, 1, 0, FALSE)
           exact == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository-exact",
                           exactClass, EcrSavings(10 * GiB, Missing, exactClass),
                           <<"scope", TRUE, "bytes", 10 * GiB, "rate", Missing,
                             "lookback", LookbackDays, "retention-observed", TRUE,
                             "protection-observed", TRUE, "retained", FALSE,
                             "protected", FALSE, "threshold", Threshold,
                             "threshold-helper", exactHelperClass>>)
           below == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository-below",
                           belowClass, EcrSavings(9 * GiB, Missing, belowClass),
                           <<"scope", TRUE, "bytes", 9 * GiB, "rate", Missing,
                             "lookback", LookbackDays, "retention-observed", TRUE,
                             "protection-observed", TRUE, "retained", FALSE,
                             "protected", FALSE, "threshold", Threshold,
                             "threshold-helper", belowHelperClass>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider",
                              providerClass, ProviderSavings(providerClass),
                              <<"scope", TRUE, "cluster-count", 1, "running-tasks", 0,
                                "referenced", FALSE>>)
           submittedBatch == <<exact, below, provider, exact>>
           consumerBatch == Deduplicate(submittedBatch)
        IN /\ submitted' = submittedBatch
           /\ current' = consumerBatch
           /\ published' = consumerBatch
           /\ history' = Append(history, <<"edge", current', submitted'>>)
           /\ stage' = "done"
    /\ UNCHANGED <<ecr_scope, provider_scope, ecr_bytes, rate, outside_lookback,
                   retained, protected, retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

\* Terminal stuttering is explicit so done is intentional, not a deadlock.
Terminal == stage = "done" /\ UNCHANGED vars

ReachMissingScope ==
    /\ Scenario = "missing-scope"
    /\ stage = "start"
    /\ LET ecrClass == EcrClass(FALSE, 20 * GiB, 3, TRUE, TRUE,
                                FALSE, FALSE, TRUE, TRUE)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository",
                        ecrClass, EcrSavings(20 * GiB, 3, ecrClass),
                        <<"scope", FALSE, "bytes", 20 * GiB, "rate", 3,
                          "lookback", LookbackDays, "retention-observed", TRUE,
                          "protection-observed", TRUE, "retained", FALSE,
                          "protected", FALSE, "threshold", Threshold>>)
           providerClass == ProviderClass(FALSE, 1, 0, FALSE)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider",
                              providerClass, ProviderSavings(providerClass),
                              <<"scope", FALSE, "cluster-count", 1,
                                "running-tasks", 0, "referenced", FALSE>>)
           adverseBatch == <<ecr, provider>>
        IN /\ ecr_scope' = FALSE
           /\ provider_scope' = FALSE
           /\ submitted' = adverseBatch
           /\ current' = Deduplicate(adverseBatch)
           /\ published' = current'
           /\ history' = Append(history, <<"edge-missing", current', submitted'>>)
           /\ stage' = "missing-scope"
    /\ UNCHANGED <<ecr_bytes, rate, outside_lookback, retained, protected,
                   retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

RecoverMissingScope ==
    /\ Scenario = "missing-scope"
    /\ stage = "missing-scope"
    /\ LET ecrClass == EcrClass(TRUE, 20 * GiB, Missing, TRUE, TRUE,
                                FALSE, FALSE, TRUE, TRUE)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository",
                        ecrClass, EcrSavings(20 * GiB, Missing, ecrClass),
                        <<"scope", TRUE, "bytes", 20 * GiB, "rate", Missing,
                          "lookback", LookbackDays, "retention-observed", TRUE,
                          "protection-observed", TRUE, "retained", FALSE,
                          "protected", FALSE, "threshold", Threshold>>)
           providerClass == ProviderClass(TRUE, 1, 0, FALSE)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider",
                              providerClass, ProviderSavings(providerClass),
                              <<"scope", TRUE, "cluster-count", 1,
                                "running-tasks", 0, "referenced", FALSE>>)
           recoveredBatch == <<ecr, provider>>
        IN /\ ecr_scope' = TRUE
           /\ provider_scope' = TRUE
           /\ submitted' = recoveredBatch
           /\ current' = Deduplicate(recoveredBatch)
           /\ published' = current'
           /\ history' = Append(history, <<"recovered", current', submitted'>>)
           /\ stage' = "done"
    /\ UNCHANGED <<ecr_bytes, rate, outside_lookback, retained, protected,
                   retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

Next == PublishHappy \/ AcceptBeforeFailure \/ RejectMissingClusters \/ RecoverScope
       \/ ReachThresholdEdge \/ ReachMissingScope \/ RecoverMissingScope \/ Terminal
Spec ==
    /\ Init
    /\ [][Next]_vars
    /\ WF_vars(Next)

\* Refinement map: PublishHappy/AcceptBeforeFailure/RejectMissingClusters/
\* RecoverScope/ReachThresholdEdge model successive calls to the pure Rust
\* classify function and the savings projection; published is the consumer
\* visible batch, and history records accepted, rejected, and recovered calls.

EvidenceType == Seq(STRING \cup Int \cup BOOLEAN)
ResultType ==     [check: Checks, subject: STRING, classification: Classifications,
     savings: Int, evidence: EvidenceType]
BatchType == Seq(ResultType)
HistoryEntryType == {"valid", "rejected", "recovered", "edge-missing", "edge"}
                   \X BatchType \X BatchType

TypeOK ==
    /\ stage \in {"start", "valid", "rejected", "missing-scope", "done"}
    /\ history \in Seq(HistoryEntryType)
    /\ current \in BatchType
    /\ published \in BatchType
    /\ submitted \in BatchType
    /\ ecr_scope \in BOOLEAN
    /\ provider_scope \in BOOLEAN
    /\ ecr_bytes \in Int
    /\ rate \in Int
    /\ outside_lookback \in (BOOLEAN \cup {Missing})
    /\ retained \in BOOLEAN
    /\ protected \in BOOLEAN
    /\ retention_observed \in BOOLEAN
    /\ protection_observed \in BOOLEAN
    /\ clusters \in (Int \cup {Missing})
    /\ running_tasks \in Int
    /\ provider_referenced \in (BOOLEAN \cup {Missing})

OnlyKnownChecks ==
    \A item \in SeqToSet(published) : item.check \in Checks

NoUnverifiedPublication ==
    \A item \in SeqToSet(published) :
        (item.classification = "priced" => item.savings > 0)
        /\ (item.classification # "priced" => item.savings = 0)

EcrPricingHasEvidence ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
        => item.subject \in {"ecr-repository", "ecr-repository-exact", "ecr-repository-below"}
           /\ item.classification # "priced" /\ item.savings = 0
           /\ item.evidence[1] = "scope"
           /\ item.evidence[2] \in BOOLEAN
           /\ item.evidence[3] = "bytes"
           /\ item.evidence[4] \in Int
           /\ item.evidence[5] = "rate"
           /\ item.evidence[6] \in Int
           /\ item.evidence[7] = "lookback"
           /\ item.evidence[8] = LookbackDays
           /\ item.evidence[9] = "retention-observed"
           /\ item.evidence[10] \in BOOLEAN
           /\ item.evidence[11] = "protection-observed"
           /\ item.evidence[12] \in BOOLEAN
           /\ item.evidence[13] = "retained"
           /\ item.evidence[14] \in BOOLEAN
           /\ item.evidence[15] = "protected"
           /\ item.evidence[16] \in BOOLEAN
           /\ item.evidence[17] = "threshold"
           /\ item.evidence[18] = Threshold

ProtectionAndRetentionBlockClaims ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
        => (item.classification = "priced"
            => item.evidence[13] = "retained" /\ item.evidence[14] = FALSE
               /\ item.evidence[15] = "protected" /\ item.evidence[16] = FALSE)
           /\ (((item.evidence[10] = TRUE /\ item.evidence[14] = TRUE)
                \/ (item.evidence[12] = TRUE /\ item.evidence[16] = TRUE))
               => item.classification = "unpriced" /\ item.savings = 0)

ProviderMissingClustersHaveNoClaim ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.empty_ecs_capacity_provider"
        /\ item.evidence[4] = Missing
        => item.classification = "not-assessed" /\ item.savings = 0

ProviderNeverPriced ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.empty_ecs_capacity_provider"
        => item.subject = "ecs-provider" /\ item.classification # "priced" /\ item.savings = 0
           /\ item.evidence[1] = "scope"
           /\ item.evidence[2] \in BOOLEAN
           /\ item.evidence[3] = "cluster-count"
           /\ item.evidence[5] = "running-tasks"
           /\ item.evidence[7] = "referenced"
           /\ item.evidence[8] \in (BOOLEAN \cup {Missing})
           /\ (item.classification = "unpriced" => item.evidence[2] = TRUE
               /\ item.evidence[4] > 0 /\ item.evidence[6] = 0
               /\ item.evidence[8] = FALSE)
           /\ (item.evidence[2] = FALSE => item.classification = "not-assessed")
           /\ (item.evidence[4] = Missing => item.classification = "not-assessed")

ConsumerMatchesPublic == published = current /\ Deduplicate(submitted) = current

UniqueConsumerSubjects ==
    \A i, j \in 1..Len(published) :
        i < j => published[i].check # published[j].check
                 \/ published[i].subject # published[j].subject

MissingScopeHasNoClaim ==
    (ecr_scope = FALSE =>
        \A item \in SeqToSet(published) :
            item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
            => item.classification = "not-assessed" /\ item.savings = 0)
    /\ (provider_scope = FALSE =>
        \A item \in SeqToSet(published) :
            item.check = "wcontainers07.empty_ecs_capacity_provider"
            => item.classification = "not-assessed" /\ item.savings = 0)

HappyWitness ==
    stage = "done" /\ Len(history) = 1
    /\ history[1][1] = "valid"
    /\ history[1][2][1].check = "wcontainers07.unreferenced_ecr_layer_bytes"
    /\ history[1][2][1].classification = "not-assessed"
    /\ history[1][2][1].savings = 0
    /\ history[1][2][2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ history[1][2][2].classification = "unpriced"
    /\ published = history[1][2]
FailureWitness ==
    stage = "rejected" /\ Len(history) = 2
    /\ history[1][1] = "valid" /\ history[2][1] = "rejected"
    /\ history[1][2][1].classification = "not-assessed"
    /\ history[2][2][1].classification = "not-assessed"
    /\ history[2][2][1].savings = 0
    /\ history[2][2][2].classification = "not-assessed"
    /\ history[2][2][2].savings = 0
    /\ history[2][2][2].evidence[4] = Missing
    /\ published = current /\ published = history[2][2]
RecoveryWitness ==
    stage = "done" /\ Len(history) = 3
    /\ history[1][1] = "valid" /\ history[2][1] = "rejected"
    /\ history[3][1] = "recovered"
    /\ history[1][2][1].classification = "not-assessed"
    /\ history[2][2][1].classification = "not-assessed"
    /\ history[2][2][1].savings = 0
    /\ history[2][2][2].evidence[4] = Missing
    /\ history[2][2][2].classification = "not-assessed"
    /\ history[2][2][2].savings = 0
    /\ history[3][2][1].classification = "not-assessed"
    /\ history[3][2][1].savings = 0
    /\ history[3][2][2].classification = "unpriced"
    /\ history[3][2][2].evidence[4] = 1
    /\ published = history[3][2]
EdgeEventually == <>EdgeWitness
MissingScopeEventually == <>MissingScopeWitness
ScopeRecoveryEventually == <>ScopeRecoveryWitness
FailureEventually == <>FailureWitness
RecoveryEventually == <>RecoveryWitness
HappyEventually == <>HappyWitness
EdgeWitness ==
    stage = "done" /\ Len(history) = 1
    /\ history[1][1] = "edge"
    /\ Len(history[1][3]) = 4
    /\ history[1][3][1].subject = "ecr-repository-exact"
    /\ history[1][3][2].subject = "ecr-repository-below"
    /\ history[1][3][1].check = history[1][3][2].check
    /\ history[1][3][1].evidence[18] = Threshold
    /\ history[1][3][1].evidence[6] = Missing
    /\ history[1][3][2].evidence[6] = Missing
    /\ history[1][3][1].evidence[20] = "priced"
    /\ history[1][3][2].evidence[20] = "below-threshold"
    /\ history[1][3][1].classification = "not-assessed"
    /\ history[1][3][1].savings = 0
    /\ history[1][3][2].classification = "not-assessed"
    /\ history[1][3][2].savings = 0
    /\ history[1][3][1].evidence[19] = "threshold-helper"
    /\ history[1][3][1].evidence[20] = "priced"
    /\ history[1][3][2].evidence[19] = "threshold-helper"
    /\ history[1][3][2].evidence[20] = "below-threshold"
    /\ history[1][3][3].subject = "ecs-provider"
    /\ history[1][3][3].classification = "unpriced"
    /\ history[1][3][3].savings = 0
    /\ history[1][3][4] = history[1][3][1]
    /\ Len(history[1][2]) = 3
    /\ history[1][2][1] = history[1][3][1]
    /\ history[1][2][2] = history[1][3][2]
    /\ history[1][2][3] = history[1][3][3]
    /\ history[1][2][1].subject # history[1][2][2].subject
    /\ history[1][2][1].check = history[1][2][2].check
    /\ history[1][2][3].check = "wcontainers07.empty_ecs_capacity_provider"

MissingScopeWitness ==
    stage = "missing-scope" /\ Len(history) = 1
    /\ history[1][1] = "edge-missing"
    /\ Len(published) = 2
    /\ published[1].check = "wcontainers07.unreferenced_ecr_layer_bytes"
    /\ published[1].subject = "ecr-repository"
    /\ published[1].classification = EcrClass(FALSE, 20 * GiB, 3, TRUE, TRUE,
                                               FALSE, FALSE, TRUE, TRUE)
    /\ published[1].classification = "not-assessed" /\ published[1].savings = 0
    /\ published[2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ published[2].subject = "ecs-provider"
    /\ published[2].classification = ProviderClass(FALSE, 1, 0, FALSE)
    /\ published[2].classification = "not-assessed" /\ published[2].savings = 0
    /\ Cardinality(SeqToSet(submitted)) = 2
    /\ \A item \in SeqToSet(submitted) : item.evidence[2] = FALSE

ScopeRecoveryWitness ==
    stage = "done" /\ Len(history) = 2
    /\ history[1][1] = "edge-missing"
    /\ history[2][1] = "recovered"
    /\ \A item \in SeqToSet(history[1][3]) :
          item.classification = "not-assessed" /\ item.savings = 0
    /\ history[2][2][1].check = "wcontainers07.unreferenced_ecr_layer_bytes"
    /\ history[2][2][1].classification = EcrClass(TRUE, 20 * GiB, Missing, TRUE, TRUE,
                                                  FALSE, FALSE, TRUE, TRUE)
    /\ history[2][2][1].classification = "not-assessed"
    /\ history[2][2][1].savings = EcrSavings(20 * GiB, Missing,
                                              history[2][2][1].classification)
    /\ history[2][2][2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ history[2][2][2].classification = ProviderClass(TRUE, 1, 0, FALSE)
    /\ history[2][2][2].classification = "unpriced"
    /\ history[2][2][2].savings = 0
    /\ history[1][3][1].check = "wcontainers07.unreferenced_ecr_layer_bytes"
    /\ history[1][3][2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ history[1][3][1].subject = "ecr-repository"
    /\ history[1][3][2].subject = "ecs-provider"
    /\ history[2][2][1].subject = history[1][3][1].subject
    /\ history[2][2][2].subject = history[1][3][2].subject

====
