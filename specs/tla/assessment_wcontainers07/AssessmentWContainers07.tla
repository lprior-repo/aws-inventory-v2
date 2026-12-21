---- MODULE AssessmentWContainers07 ----
EXTENDS Integers, Sequences, FiniteSets
SeqToSet(seq) == { seq[i] : i \in 1..Len(seq) }

CONSTANT Scenario
Scenarios == {"happy", "failure", "unpriced-boundary", "missing-scope", "missing-lookback"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers07"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"wcontainers07.empty_ecs_capacity_provider", "wcontainers07.unreferenced_ecr_layer_bytes"}
Missing == -1
MissingBoolean == "missing-boolean"
ObservedFalse == "observed-false"
BooleanObservations == {MissingBoolean, ObservedFalse}
GiB == 1
UnverifiedThreshold == 30
UnverifiedRateForBoundary == 3
LookbackDays == 30

VARIABLES stage, history, current, published, submitted, ecr_scope, provider_scope,
          ecr_gib, rate, age_days, retained, protected,
          retention_observed, protection_observed, clusters, running_tasks,
          provider_referenced

vars == <<stage, history, current, published, submitted, ecr_scope, provider_scope,
          ecr_gib, rate, age_days, retained, protected,
          retention_observed, protection_observed, clusters, running_tasks,
          provider_referenced>>

Classifications == {"priced", "below-threshold", "unpriced", "not-assessed", "not-eligible"}

EcrClass(scope, gibibytes, r, observed, age, ret, prot,
         retentionObserved, protectionObserved) ==
    IF ~scope THEN "not-assessed"
    ELSE IF retentionObserved /\ ret THEN "unpriced"
    ELSE IF protectionObserved /\ prot THEN "unpriced"
    ELSE IF ~retentionObserved THEN "not-assessed"
    ELSE IF ~protectionObserved THEN "not-assessed"
    ELSE IF gibibytes = Missing THEN "not-assessed"
    ELSE IF age = Missing THEN "not-assessed"
    ELSE IF gibibytes < 0 \/ age < 0 THEN "not-assessed"
    ELSE IF gibibytes = 0 \/ age < LookbackDays THEN "not-eligible"
    ELSE IF ~observed \/ r = Missing THEN "not-assessed"
    ELSE "not-assessed"

ProviderClass(scope, c, t, referenced) ==
    IF ~scope \/ c = Missing \/ t = Missing \/ referenced = MissingBoolean
    THEN "not-assessed"
    ELSE IF c < 0 \/ t < 0 THEN "not-assessed"
    ELSE IF c > 0 /\ t = 0 /\ referenced = ObservedFalse THEN "unpriced"
    ELSE "not-eligible"

EcrSavings(gibibytes, r, cls) == 0
ProviderSavings(cls) == 0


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
    /\ ecr_gib = 16 * GiB
    /\ rate = IF Scenario = "missing-lookback" THEN 3 ELSE Missing
    /\ age_days = IF Scenario = "missing-lookback" THEN Missing ELSE LookbackDays
    /\ retained = FALSE
    /\ protected = FALSE
    /\ retention_observed = TRUE
    /\ protection_observed = TRUE
    /\ clusters = 1
    /\ running_tasks = 0
    /\ provider_referenced = ObservedFalse

PublishHappy ==
    /\ Scenario \in {"happy", "missing-lookback"}
    /\ stage = "start"
    /\ LET ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository",
                        EcrClass(ecr_scope, ecr_gib, rate, TRUE,
                                 age_days, retained, protected, retention_observed, protection_observed),
                        EcrSavings(ecr_gib, rate,
                                   EcrClass(ecr_scope, ecr_gib, rate, TRUE,
                                            age_days, retained, protected, retention_observed, protection_observed)),
                        <<"scope", ecr_scope, "gibibytes", ecr_gib, "rate", rate,
                          "lookback-days", LookbackDays, "unreferenced-age-days", age_days,
                          "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", UnverifiedThreshold>>)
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
            /\ history' = Append(history, <<IF Scenario = "missing-lookback" THEN "missing-lookback" ELSE "valid", current', current'>>)
            /\ stage' = "done"
    /\ UNCHANGED <<ecr_scope, provider_scope, ecr_gib, rate, age_days,
                   retained, protected, retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

AcceptBeforeFailure ==
    /\ Scenario = "failure"
    /\ stage = "start"
    /\ LET ecrClass == EcrClass(ecr_scope, ecr_gib, rate, rate # Missing, age_days, retained, protected, retention_observed, protection_observed)
           providerClass == ProviderClass(provider_scope, clusters, running_tasks,
                                          provider_referenced)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository", ecrClass,
                        EcrSavings(ecr_gib, rate, ecrClass),
                        <<"scope", ecr_scope, "gibibytes", ecr_gib, "rate", rate,
                          "lookback-days", LookbackDays, "unreferenced-age-days", age_days,
                          "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", UnverifiedThreshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider", providerClass,
                              ProviderSavings(providerClass),
                              <<"scope", provider_scope, "cluster-count", clusters,
                                "running-tasks", running_tasks, "referenced", provider_referenced>>)
        IN /\ current' = <<ecr, provider>>
           /\ submitted' = current'
           /\ published' = current'
           /\ history' = Append(history, <<"valid", current', current'>>)
           /\ stage' = "valid"
    /\ UNCHANGED <<ecr_scope, provider_scope, ecr_gib, rate, age_days,
                   retained, protected, retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

RejectMissingClusters ==
    /\ Scenario = "failure"
    /\ stage = "valid"
    /\ ecr_scope' = TRUE
    /\ provider_scope' = TRUE
    /\ clusters' = Missing
    /\ LET ecrClass == EcrClass(ecr_scope', ecr_gib, rate, TRUE, age_days, retained, protected, retention_observed, protection_observed)
           providerClass == ProviderClass(provider_scope', clusters', running_tasks,
                                          provider_referenced)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository", ecrClass,
                        EcrSavings(ecr_gib, rate, ecrClass),
                        <<"scope", ecr_scope', "gibibytes", ecr_gib, "rate", rate,
                          "lookback-days", LookbackDays, "unreferenced-age-days", age_days,
                          "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", UnverifiedThreshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider", providerClass,
                              ProviderSavings(providerClass),
                              <<"scope", provider_scope', "cluster-count", clusters',
                                "running-tasks", running_tasks, "referenced", provider_referenced>>)
        IN /\ current' = <<ecr, provider>>
           /\ submitted' = current'
           /\ published' = current'
           /\ history' = Append(history, <<"rejected", current', current'>>)
           /\ stage' = "rejected"
    /\ UNCHANGED <<ecr_gib, rate, age_days, retained, protected,
                   retention_observed, protection_observed, running_tasks,
                   provider_referenced>>

RecoverScope ==
    /\ Scenario = "failure"
    /\ stage = "rejected"
    /\ ecr_scope' = TRUE
    /\ provider_scope' = TRUE
    /\ clusters' = 1
    /\ LET ecrClass == EcrClass(ecr_scope', ecr_gib, rate, TRUE, age_days, retained, protected, retention_observed, protection_observed)
           providerClass == ProviderClass(provider_scope', clusters', running_tasks,
                                          provider_referenced)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository", ecrClass,
                        EcrSavings(ecr_gib, rate, ecrClass),
                        <<"scope", ecr_scope', "gibibytes", ecr_gib, "rate", rate,
                          "lookback-days", LookbackDays, "unreferenced-age-days", age_days,
                          "retention-observed", retention_observed,
                           "protection-observed", protection_observed, "retained", retained,
                            "protected", protected, "threshold", UnverifiedThreshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider", providerClass,
                              ProviderSavings(providerClass),
                              <<"scope", provider_scope', "cluster-count", clusters',
                                "running-tasks", running_tasks, "referenced", provider_referenced>>)
        IN /\ current' = <<ecr, provider>>
           /\ submitted' = current'
           /\ published' = current'
           /\ history' = Append(history, <<"recovered", current', current'>>)
           /\ stage' = "done"
    /\ UNCHANGED <<ecr_gib, rate, age_days, retained, protected,
                   retention_observed, protection_observed, running_tasks,
                   provider_referenced>>

ReachUnpricedBoundary ==
    /\ Scenario = "unpriced-boundary"
    /\ stage = "start"
    /\ LET tenGiBClass == EcrClass(TRUE, 10 * GiB, Missing, TRUE, LookbackDays, FALSE, FALSE, TRUE, TRUE)
           nineGiBClass == EcrClass(TRUE, 9 * GiB, Missing, TRUE, LookbackDays, FALSE, FALSE, TRUE, TRUE)
           providerClass == ProviderClass(TRUE, 1, 0, ObservedFalse)
           tenGiB == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository-10gib",
                           tenGiBClass, EcrSavings(10 * GiB, Missing, tenGiBClass),
                           <<"scope", TRUE, "gibibytes", 10 * GiB, "rate", Missing,
                             "lookback-days", LookbackDays, "unreferenced-age-days", LookbackDays,
                             "retention-observed", TRUE,
                             "protection-observed", TRUE, "retained", FALSE,
                             "protected", FALSE, "threshold", UnverifiedThreshold>>)
           nineGiB == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository-9gib",
                           nineGiBClass, EcrSavings(9 * GiB, Missing, nineGiBClass),
                           <<"scope", TRUE, "gibibytes", 9 * GiB, "rate", Missing,
                             "lookback-days", LookbackDays, "unreferenced-age-days", LookbackDays,
                             "retention-observed", TRUE,
                             "protection-observed", TRUE, "retained", FALSE,
                             "protected", FALSE, "threshold", UnverifiedThreshold>>)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider",
                              providerClass, ProviderSavings(providerClass),
                              <<"scope", TRUE, "cluster-count", 1, "running-tasks", 0,
                                "referenced", ObservedFalse>>)
           submittedBatch == <<tenGiB, nineGiB, provider, tenGiB>>
           consumerBatch == Deduplicate(submittedBatch)
        IN /\ submitted' = submittedBatch
           /\ current' = consumerBatch
           /\ published' = consumerBatch
           /\ history' = Append(history, <<"unpriced-quote-unavailable", current', submitted'>>)
           /\ stage' = "done"
    /\ UNCHANGED <<ecr_scope, provider_scope, ecr_gib, rate, age_days,
                   retained, protected, retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

Terminal == stage = "done" /\ UNCHANGED vars


ReachMissingScope ==
    /\ Scenario = "missing-scope"
    /\ stage = "start"
    /\ LET ecrClass == EcrClass(FALSE, 20 * GiB, 3, TRUE, LookbackDays,
                                FALSE, FALSE, TRUE, TRUE)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository",
                        ecrClass, EcrSavings(20 * GiB, 3, ecrClass),
                        <<"scope", FALSE, "gibibytes", 20 * GiB, "rate", 3,
                          "lookback-days", LookbackDays, "unreferenced-age-days", age_days,
                             "retention-observed", TRUE,
                          "protection-observed", TRUE, "retained", FALSE,
                          "protected", FALSE, "threshold", UnverifiedThreshold>>)
           providerClass == ProviderClass(FALSE, 1, 0, ObservedFalse)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider",
                              providerClass, ProviderSavings(providerClass),
                              <<"scope", FALSE, "cluster-count", 1,
                                "running-tasks", 0, "referenced", ObservedFalse>>)
           adverseBatch == <<ecr, provider>>
        IN /\ ecr_scope' = FALSE
           /\ provider_scope' = FALSE
           /\ submitted' = adverseBatch
           /\ current' = Deduplicate(adverseBatch)
           /\ published' = current'
           /\ history' = Append(history, <<"edge-missing", current', submitted'>>)
           /\ stage' = "missing-scope"
    /\ UNCHANGED <<ecr_gib, rate, age_days, retained, protected,
                   retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

RecoverMissingScope ==
    /\ Scenario = "missing-scope"
    /\ stage = "missing-scope"
    /\ LET ecrClass == EcrClass(TRUE, 20 * GiB, Missing, TRUE, LookbackDays,
                                FALSE, FALSE, TRUE, TRUE)
           ecr == Result("wcontainers07.unreferenced_ecr_layer_bytes", "ecr-repository",
                        ecrClass, EcrSavings(20 * GiB, Missing, ecrClass),
                        <<"scope", TRUE, "gibibytes", 20 * GiB, "rate", Missing,
                          "lookback-days", LookbackDays, "unreferenced-age-days", age_days,
                             "retention-observed", TRUE,
                          "protection-observed", TRUE, "retained", FALSE,
                          "protected", FALSE, "threshold", UnverifiedThreshold>>)
           providerClass == ProviderClass(TRUE, 1, 0, ObservedFalse)
           provider == Result("wcontainers07.empty_ecs_capacity_provider", "ecs-provider",
                              providerClass, ProviderSavings(providerClass),
                              <<"scope", TRUE, "cluster-count", 1,
                                "running-tasks", 0, "referenced", ObservedFalse>>)
           recoveredBatch == <<ecr, provider>>
        IN /\ ecr_scope' = TRUE
           /\ provider_scope' = TRUE
           /\ submitted' = recoveredBatch
           /\ current' = Deduplicate(recoveredBatch)
           /\ published' = current'
           /\ history' = Append(history, <<"recovered", current', submitted'>>)
           /\ stage' = "done"
    /\ UNCHANGED <<ecr_gib, rate, age_days, retained, protected,
                   retention_observed, protection_observed, clusters,
                   running_tasks, provider_referenced>>

Next == PublishHappy \/ AcceptBeforeFailure \/ RejectMissingClusters \/ RecoverScope
       \/ ReachUnpricedBoundary \/ ReachMissingScope \/ RecoverMissingScope \/ Terminal
Spec ==
    /\ Init
    /\ [][Next]_vars
    /\ WF_vars(Next)


EcrEvidenceOK(e) ==
    /\ Len(e) = 20
    /\ e[1] \in STRING
    /\ e[2] \in BOOLEAN
    /\ e[3] \in STRING
    /\ e[4] \in Int
    /\ e[5] \in STRING
    /\ e[6] \in Int
    /\ e[7] \in STRING
    /\ e[8] \in Int
    /\ e[9] \in STRING
    /\ e[10] \in (Int \cup {Missing})
    /\ e[11] \in STRING
    /\ e[12] \in BOOLEAN
    /\ e[13] \in STRING
    /\ e[14] \in BOOLEAN
    /\ e[15] \in STRING
    /\ e[16] \in BOOLEAN
    /\ e[17] \in STRING
    /\ e[18] \in BOOLEAN
    /\ e[19] \in STRING
    /\ e[20] \in Int

ProviderEvidenceOK(e) ==
    /\ Len(e) = 8
    /\ e[1] \in STRING
    /\ e[2] \in BOOLEAN
    /\ e[3] \in STRING
    /\ e[4] \in Int
    /\ e[5] \in STRING
    /\ e[6] \in Int
    /\ e[7] \in STRING
    /\ e[8] \in BooleanObservations

ResultOK(item) ==
    /\ item.check \in Checks
    /\ item.subject \in STRING
    /\ item.classification \in Classifications
    /\ item.savings \in Int
    /\ IF item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
          THEN item.subject \in {"ecr-repository", "ecr-repository-10gib", "ecr-repository-9gib"}
               /\ item.classification \in {"not-assessed", "not-eligible", "unpriced"}
               /\ EcrEvidenceOK(item.evidence)
          ELSE item.subject = "ecs-provider"
               /\ item.classification \in {"not-assessed", "not-eligible", "unpriced"}
               /\ ProviderEvidenceOK(item.evidence)

BatchOK(batch) ==
    \A i \in 1..Len(batch) : ResultOK(batch[i])

HistoryOK ==
    \A i \in 1..Len(history) :
        /\ Len(history[i]) = 3
        /\ history[i][1] \in {"valid", "rejected", "recovered", "edge-missing", "unpriced-quote-unavailable", "missing-lookback"}
        /\ BatchOK(history[i][2])
        /\ BatchOK(history[i][3])

TypeOK ==
    /\ stage \in {"start", "valid", "rejected", "missing-scope", "missing-lookback", "done"}
    /\ HistoryOK
    /\ BatchOK(current)
    /\ BatchOK(published)
    /\ BatchOK(submitted)
    /\ ecr_scope \in BOOLEAN
    /\ provider_scope \in BOOLEAN
    /\ ecr_gib \in Int
    /\ rate \in Int
    /\ age_days \in (Int \cup {Missing})
    /\ retained \in BOOLEAN
    /\ protected \in BOOLEAN
    /\ retention_observed \in BOOLEAN
    /\ protection_observed \in BOOLEAN
    /\ clusters \in (Int \cup {Missing})
    /\ running_tasks \in Int
    /\ provider_referenced \in BooleanObservations

OnlyKnownChecks ==
    \A item \in SeqToSet(published) : item.check \in Checks

NoUnverifiedPublication ==
    \A item \in SeqToSet(published) :
        (item.classification = "priced" => item.savings > 0)
        /\ (item.classification # "priced" => item.savings = 0)

EcrPricingHasEvidence ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
        => item.subject \in {"ecr-repository", "ecr-repository-10gib", "ecr-repository-9gib"}
           /\ item.classification # "priced" /\ item.savings = 0
           /\ EcrEvidenceOK(item.evidence)

ProtectionAndRetentionBlockClaims ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
        => (item.classification = "priced" =>
            item.evidence[16] = FALSE /\ item.evidence[18] = FALSE)
           /\ (((item.evidence[12] = TRUE /\ item.evidence[16] = TRUE)
                \/ (item.evidence[14] = TRUE /\ item.evidence[18] = TRUE))
               => item.classification = "unpriced" /\ item.savings = 0)

ProviderMissingClustersHaveNoClaim ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.empty_ecs_capacity_provider"
        /\ item.evidence[4] \in {Missing}
        => item.classification = "not-assessed" /\ item.savings = 0

ProviderNeverPriced ==
    \A item \in SeqToSet(published) :
        item.check = "wcontainers07.empty_ecs_capacity_provider"
        => item.subject = "ecs-provider" /\ item.classification # "priced" /\ item.savings = 0
           /\ ProviderEvidenceOK(item.evidence)
           /\ (item.classification = "unpriced" => item.evidence[2] = TRUE
               /\ item.evidence[4] > 0 /\ item.evidence[6] = 0
               /\ item.evidence[8] = ObservedFalse)
           /\ (item.evidence[2] = FALSE => item.classification = "not-assessed")
           /\ (item.evidence[4] = Missing => item.classification = "not-assessed")

ConsumerMatchesPublic == published = current /\ Deduplicate(submitted) = current

UniqueConsumerSubjects ==
    \A i, j \in 1..Len(published) :
        i < j => published[i].check # published[j].check
                 \/ published[i].subject # published[j].subject

MissingLookbackHasNoClaim ==
    (Scenario = "missing-lookback" /\ age_days = Missing
        /\ Len(published) > 0 =>
        Len(published) = 2
        /\ \A item \in SeqToSet(published) :
            item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
            => item.classification = "not-assessed" /\ item.savings = 0
               /\ EcrEvidenceOK(item.evidence)
               /\ item.evidence[10] = Missing)

MissingScopeHasNoClaim ==
    (ecr_scope = FALSE =>
        \A item \in SeqToSet(published) :
            item.check = "wcontainers07.unreferenced_ecr_layer_bytes"
            => item.classification = "not-assessed" /\ item.savings = 0)
    /\ (provider_scope = FALSE =>
        \A item \in SeqToSet(published) :
            item.check = "wcontainers07.empty_ecs_capacity_provider"
            => item.classification = "not-assessed" /\ item.savings = 0)

MissingLookbackWitness ==
    /\ Scenario = "missing-lookback"
    /\ stage = "done"
    /\ Len(history) = 1
    /\ history[1][1] = "missing-lookback"
    /\ history[1][2] = published
    /\ history[1][3] = submitted
    /\ Len(published) = 2
    /\ published[1].check = "wcontainers07.unreferenced_ecr_layer_bytes"
    /\ published[1].subject = "ecr-repository"
    /\ published[1].classification = EcrClass(TRUE, 16 * GiB, 3, TRUE,
                                                 Missing, FALSE, FALSE, TRUE, TRUE)
    /\ published[1].classification = "not-assessed"
    /\ published[1].savings = 0
    /\ published[1].evidence[1] \in STRING /\ published[1].evidence[2] = TRUE
    /\ published[1].evidence[3] \in STRING /\ published[1].evidence[4] = 16 * GiB
    /\ published[1].evidence[5] \in STRING /\ published[1].evidence[6] = 3
    /\ published[1].evidence[7] \in STRING /\ published[1].evidence[8] = LookbackDays
    /\ published[1].evidence[9] \in STRING
    /\ published[1].evidence[10] = Missing
    /\ published[2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ published[2].subject = "ecs-provider"
    /\ published[2].classification = "unpriced"
    /\ published[2].savings = 0

MissingLookbackStateValid == Scenario = "missing-lookback" /\ stage = "done" => MissingLookbackWitness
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
FailureEventually == <>FailureWitness
RecoveryEventually == <>RecoveryWitness
HappyEventually == <>HappyWitness
UnpricedEcrDedupWitness ==
    stage = "done" /\ Len(history) = 1
    /\ history[1][1] = "unpriced-quote-unavailable"
    /\ Len(history[1][3]) = 4
    /\ published[1].evidence[8] = LookbackDays
    /\ history[1][3][1].subject = "ecr-repository-10gib"
    /\ history[1][3][2].subject = "ecr-repository-9gib"
    /\ history[1][3][1].check = history[1][3][2].check
    /\ history[1][3][1].evidence[6] = Missing
    /\ history[1][3][2].evidence[6] = Missing
    /\ history[1][3][1].classification = EcrClass(TRUE, 10 * GiB, Missing, TRUE, LookbackDays,
                                                   FALSE, FALSE, TRUE, TRUE)
    /\ history[1][3][1].savings = 0
    /\ history[1][3][2].classification = EcrClass(TRUE, 9 * GiB, Missing, TRUE, LookbackDays,
                                                   FALSE, FALSE, TRUE, TRUE)
    /\ history[1][3][2].savings = 0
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
    /\ published[1].classification = EcrClass(FALSE, 20 * GiB, 3, TRUE, LookbackDays,
                                               FALSE, FALSE, TRUE, TRUE)
    /\ published[1].classification = "not-assessed" /\ published[1].savings = 0
    /\ published[2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ published[2].subject = "ecs-provider"
    /\ published[2].classification = ProviderClass(FALSE, 1, 0, ObservedFalse)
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
    /\ history[2][2][1].classification = EcrClass(TRUE, 20 * GiB, Missing, TRUE, LookbackDays,
                                                  FALSE, FALSE, TRUE, TRUE)
    /\ history[2][2][1].classification = "not-assessed"
    /\ history[2][2][1].savings = EcrSavings(20 * GiB, Missing,
                                              history[2][2][1].classification)
    /\ history[2][2][2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ history[2][2][2].classification = ProviderClass(TRUE, 1, 0, ObservedFalse)
    /\ history[2][2][2].classification = "unpriced"
    /\ history[2][2][2].savings = 0
    /\ history[1][3][1].check = "wcontainers07.unreferenced_ecr_layer_bytes"
    /\ history[1][3][2].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ history[1][3][1].subject = "ecr-repository"
    /\ history[1][3][2].subject = "ecs-provider"
    /\ history[2][2][1].subject = history[1][3][1].subject
    /\ history[2][2][2].subject = history[1][3][2].subject

EcrUnpricedBoundaryWitness ==
    /\ Scenario = "unpriced-boundary"
    /\ stage = "done"
    /\ UnverifiedRateForBoundary * 10 * GiB >= UnverifiedThreshold
    /\ UnverifiedRateForBoundary * 9 * GiB < UnverifiedThreshold
    /\ Len(submitted) = 4
    /\ submitted[4] = submitted[1]
    /\ Len(published) = 3
    /\ published[1].subject = "ecr-repository-10gib"
    /\ published[1].evidence[4] = 10 * GiB
    /\ published[1].evidence[6] = Missing
    /\ published[1].classification = "not-assessed"
    /\ published[2].subject = "ecr-repository-9gib"
    /\ published[2].evidence[4] = 9 * GiB
    /\ published[2].evidence[6] = Missing
    /\ published[2].classification = "not-assessed"
    /\ published[1].subject # published[2].subject
    /\ published[1].check = published[2].check
    /\ published[1].evidence[6] = Missing
    /\ published[2].evidence[6] = Missing
    /\ published[3].check = "wcontainers07.empty_ecs_capacity_provider"
    /\ published[3].subject = "ecs-provider"
    /\ published[3].classification = "unpriced"
    /\ published[3].savings = 0
    /\ published[1].savings = 0
    /\ published[2].savings = 0
    /\ published[1] = submitted[1]
    /\ published[2] = submitted[2]
    /\ published[3] = submitted[3]

UnpricedEcrDedupEventually == <>UnpricedEcrDedupWitness
MissingScopeEventually == <>MissingScopeWitness
ScopeRecoveryEventually == <>ScopeRecoveryWitness
MissingLookbackEventually == <>MissingLookbackWitness

NotReachedHappyWitness == ~HappyWitness
NotReachedFailureWitness == ~FailureWitness
NotReachedRecoveryWitness == ~RecoveryWitness
NotReachedUnpricedEcrDedupWitness == ~UnpricedEcrDedupWitness
NotReachedEcrUnpricedBoundaryWitness == ~EcrUnpricedBoundaryWitness
NotReachedMissingScopeWitness == ~MissingScopeWitness
NotReachedMissingLookbackWitness == ~MissingLookbackWitness
NotReachedScopeRecoveryWitness == ~ScopeRecoveryWitness


EcrUnpricedBoundarySafety == <>EcrUnpricedBoundaryWitness
====
