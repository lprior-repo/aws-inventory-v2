---- MODULE AssessmentWContainers07 ----
EXTENDS Integers, Sequences, FiniteSets
SeqToSet(seq) == { seq[i] : i \in 1..Len(seq) }

CONSTANT Scenario
Scenarios == {"happy", "failure", "duplicate", "missing-scope", "missing-observation", "near-miss", "scheduled-exclusion", "standby-exclusion"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers07"
ConsumerID == "aws-inventory-v2-aitsavings"
EcrCheck == "containers.unreferenced_ecr_layer_bytes"
ProviderCheck == "containers.empty_ecs_capacity_provider"
Checks == {EcrCheck, ProviderCheck}

VARIABLES stage, history, current, published, submitted
vars == <<stage, history, current, published, submitted>>

EcrClass(scope, complete, bytes, referenced) ==
    IF ~scope \/ ~complete THEN "not-assessed"
    ELSE IF bytes > 0 /\ ~referenced THEN "finding"
    ELSE "not-eligible"

ProviderClass(scope, complete, observationComplete, instances, services, days, scheduled, standby) ==
    IF ~scope \/ ~complete \/ ~observationComplete THEN "not-assessed"
    ELSE IF scheduled \/ standby THEN "not-eligible"
    ELSE IF instances = 0 /\ services = 0 /\ days >= 30 THEN "finding"
    ELSE "not-eligible"

Ecr(scope, complete, bytes, referenced) ==
    [check |-> EcrCheck, subject |-> "ecr-repository",
     classification |-> EcrClass(scope, complete, bytes, referenced), savings |-> "unpriced",
     evidence |-> [scope |-> scope, complete |-> complete, bytes |-> bytes, referenced |-> referenced]]

Provider(scope, complete, observationComplete, instances, services, scheduled, standby) ==
    [check |-> ProviderCheck, subject |-> "ecs-provider",
     classification |-> ProviderClass(scope, complete, observationComplete, instances, services,
                                          30, scheduled, standby), savings |-> "unpriced",
     evidence |-> [scope |-> scope, complete |-> complete, observation_complete |-> observationComplete,
                    instances |-> instances, services |-> services, days |-> 30,
                    scheduled |-> scheduled, standby |-> standby]]

Batch(ecrScope, ecrComplete, ecrBytes, ecrReferenced,
      providerScope, providerComplete, providerObservationComplete,
      providerInstances, providerServices, scheduled, standby, duplicate) ==
    LET e == Ecr(ecrScope, ecrComplete, ecrBytes, ecrReferenced)
        p == Provider(providerScope, providerComplete, providerObservationComplete,
                      providerInstances, providerServices, scheduled, standby)
    IN IF duplicate THEN <<e, e, p>> ELSE <<e, p>>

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

Assess ==
    /\ stage = "start"
    /\ LET            failure == Scenario = "failure"
           missingScope == Scenario = "missing-scope"
           missingObservation == Scenario = "missing-observation"
           duplicate == Scenario = "duplicate"
           nearMiss == Scenario = "near-miss"
           scheduledExclusion == Scenario = "scheduled-exclusion"
           standbyExclusion == Scenario = "standby-exclusion"
           batch == Batch(~missingScope, ~failure,
                          128, nearMiss,
                          ~missingScope, ~failure, ~missingObservation /\ ~failure,
                          IF nearMiss THEN 1 ELSE 0, 0,
                          scheduledExclusion, standbyExclusion, duplicate)
           accepted == Deduplicate(batch)
       IN /\ submitted' = batch
          /\ current' = accepted
          /\ published' = accepted
          /\ history' = Append(history, [kind |-> IF Scenario = "failure" THEN "incomplete" ELSE "assessed",
                                           submitted |-> batch, output |-> accepted])
          /\ stage' = IF Scenario = "failure" THEN "provisional" ELSE "done"

Recover ==
    /\ Scenario = "failure"
    /\ stage = "provisional"
    /\ LET batch == Batch(TRUE, TRUE, 128, FALSE,
                          TRUE, TRUE, TRUE, 0, 0, FALSE, FALSE, FALSE)
           accepted == Deduplicate(batch)
       IN /\ submitted' = batch
          /\ current' = accepted
          /\ published' = accepted
          /\ history' = Append(history, [kind |-> "recovered", submitted |-> batch, output |-> accepted])
          /\ stage' = "done"
    /\ UNCHANGED <<>>

Next == Assess \/ Recover
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

ResultOK(item) ==
    /\ item.check \in Checks
    /\ item.subject \in STRING
    /\ item.savings = "unpriced"
    /\ IF item.check = EcrCheck
          THEN item.subject = "ecr-repository"
               /\ item.classification = EcrClass(item.evidence.scope, item.evidence.complete,
                                                   item.evidence.bytes, item.evidence.referenced)
          ELSE item.subject = "ecs-provider"
               /\ item.classification = ProviderClass(item.evidence.scope, item.evidence.complete, item.evidence.observation_complete,
                     item.evidence.instances, item.evidence.services, item.evidence.days,
                     item.evidence.scheduled, item.evidence.standby)

BatchOK(batch) == \A i \in 1..Len(batch) : ResultOK(batch[i])
HistoryOK == \A i \in 1..Len(history) : BatchOK(history[i].submitted) /\ BatchOK(history[i].output)

TypeOK ==
    /\ stage \in {"start", "provisional", "done"}
    /\ Len(history) >= 0
    /\ BatchOK(current)
    /\ BatchOK(published)
    /\ BatchOK(submitted)
    /\ HistoryOK

OnlyKnownChecks == \A item \in SeqToSet(published) : item.check \in Checks
NoSavingsClaims == \A item \in SeqToSet(published) : item.savings = "unpriced"
ConsumerMatchesPublic == published = current /\ Deduplicate(submitted) = current
UniqueConsumerSubjects ==
    \A i, j \in 1..Len(published) : i < j =>
        published[i].check # published[j].check \/ published[i].subject # published[j].subject

HappyWitness ==
    /\ Scenario = "happy" /\ stage = "done" /\ Len(history) = 1
    /\ history[1].output[1].classification = "finding"
    /\ history[1].output[2].classification = "finding"
    /\ history[1].output[1].savings = "unpriced" /\ history[1].output[2].savings = "unpriced"

FailureWitness ==
    /\ Scenario = "failure" /\ stage = "done" /\ Len(history) = 2
    /\ history[1].output[1].classification = "not-assessed"
    /\ history[1].output[2].classification = "not-assessed"
    /\ history[1].output[1].evidence.complete = FALSE
    /\ history[1].output[2].evidence.observation_complete = FALSE

RecoveryWitness ==
    /\ Scenario = "failure" /\ stage = "done" /\ Len(history) = 2
    /\ history[1].output[1].classification = "not-assessed"
    /\ history[1].output[2].classification = "not-assessed"
    /\ history[2].kind = "recovered"
    /\ history[2].output[1].classification = "finding"
    /\ history[2].output[2].classification = "finding"

DuplicateWitness ==
    /\ Scenario = "duplicate" /\ stage = "done" /\ Len(submitted) = 3
    /\ submitted[1] = submitted[2]
    /\ Len(published) = 2 /\ Cardinality(SeqToSet(published)) = 2
    /\ published[1].check = EcrCheck /\ published[2].check = ProviderCheck

MissingScopeWitness ==
    /\ Scenario = "missing-scope" /\ stage = "done" /\ Len(published) = 2
    /\ published[1].classification = "not-assessed"
    /\ published[2].classification = "not-assessed"

MissingObservationWitness ==
    /\ Scenario = "missing-observation" /\ stage = "done" /\ Len(published) = 2
    /\ published[1].classification = "finding"
    /\ published[2].classification = "not-assessed"
    /\ published[2].evidence.observation_complete = FALSE

NearMissWitness ==
    /\ Scenario = "near-miss" /\ stage = "done" /\ Len(published) = 2
    /\ published[1].classification = "not-eligible"
    /\ published[2].classification = "not-eligible"

ScheduledExclusionWitness ==
    /\ Scenario = "scheduled-exclusion" /\ stage = "done" /\ Len(published) = 2
    /\ published[1].classification = "finding"
    /\ published[2].classification = "not-eligible"
    /\ published[2].evidence.scheduled = TRUE

StandbyExclusionWitness ==
    /\ Scenario = "standby-exclusion" /\ stage = "done" /\ Len(published) = 2
    /\ published[1].classification = "finding"
    /\ published[2].classification = "not-eligible"
    /\ published[2].evidence.standby = TRUE

HappyEventually == <>HappyWitness
FailureEventually == <>FailureWitness
RecoveryEventually == <>RecoveryWitness
DuplicateEventually == <>DuplicateWitness
MissingScopeEventually == <>MissingScopeWitness
MissingObservationEventually == <>MissingObservationWitness
NearMissEventually == <>NearMissWitness
ScheduledExclusionEventually == <>ScheduledExclusionWitness
StandbyExclusionEventually == <>StandbyExclusionWitness

NotReachedHappyWitness == ~HappyWitness
NotReachedFailureWitness == ~FailureWitness
NotReachedRecoveryWitness == ~RecoveryWitness
NotReachedDuplicateWitness == ~DuplicateWitness
NotReachedMissingScopeWitness == ~MissingScopeWitness
NotReachedMissingObservationWitness == ~MissingObservationWitness
NotReachedNearMissWitness == ~NearMissWitness
NotReachedScheduledExclusionWitness == ~ScheduledExclusionWitness
NotReachedStandbyExclusionWitness == ~StandbyExclusionWitness
====
