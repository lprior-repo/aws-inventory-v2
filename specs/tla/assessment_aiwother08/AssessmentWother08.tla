---- MODULE AssessmentWother08 ----
EXTENDS Naturals, Integers, FiniteSets, Sequences


Subjects == {"s1", "s2", "s3"}
States == {"create_complete", "update_complete", "rollback_complete",
           "update_rollback_complete", "create_failed", "rollback_failed",
           "update_failed", "in_progress", "deleted"}
EnvTags == {"sandbox", "production", "unobserved"}
Ages == {-9999, -1, 0, 89, 90, 120}
Protections == {"protected", "unprotected", "unobserved"}
Costs == {-9999, -500, 0, 999, 1000, 2500}
Currencies == {"USD", "EUR", "unobserved"}
PriceDates == {-1, 0, 1, 31, 32, 60}
UsageIntervals == {"full_month", "partial", "missing"}
UsageEndTiming == {"past_or_assessment", "future"}
PriceUnits == {"Requests", "Hours", "FixedFee", "unobserved"}
UsageUnits == {"Requests", "Hours", "FixedFee", "unobserved"}
PriceRates == {1, 100, "unobserved"}
QuantityMissing == -9999
MonthlyQuantities == {QuantityMissing, 0, 9990, 10000, 10010, 25000}

Unobserved == "unobserved"
AgeMissing == -9999
CostMissing == -9999
ProtectionMissing == "unobserved"
Terminal(s) ==
  s \in {"create_complete", "update_complete", "rollback_complete",
         "update_rollback_complete", "create_failed", "rollback_failed", "update_failed"}
AgeObserved(x) == x # AgeMissing
CostObserved(x) == x # CostMissing
QuoteDateValid(ev) == ev.sourceAge \in {0, 1, 31, 32, 60} /\ ev.quoteAge \in {0, 1, 31, 32, 60} /\ ev.effectiveAge \in {-1, 0, 1, 31, 32, 60} /\ ev.sourceAge >= 0 /\ ev.quoteAge >= 0
CurrentQuoteDateValid(ev) == QuoteDateValid(ev) /\ ((0 <= ev.quoteAge - ev.sourceAge) /\ (ev.quoteAge - ev.sourceAge <= 31))
IDs == {"wother08.sandbox_stack_expired_cleanup",
        "wother08.sandbox_stack_expired_retained"}
PolicyRows == <<
  [id |-> "wother08.sandbox_stack_expired_cleanup", expiryDays |-> 90, thresholdCents |-> 1000],
  [id |-> "wother08.sandbox_stack_expired_retained", expiryDays |-> 90, thresholdCents |-> 1000]
>>
TableIds == {PolicyRows[i].id : i \in 1..Len(PolicyRows)}
PolicyFor(id) == CHOOSE row \in {PolicyRows[i] : i \in 1..Len(PolicyRows)} : row.id = id
PolicyBound(id) ==
  (id \in IDs) =>
    /\ PolicyFor(id).expiryDays = 90
    /\ PolicyFor(id).thresholdCents = 1000
PolicyRowsStable == \A id \in IDs : PolicyBound(id)
QuoteValid(ev) ==
    IF ev.quoteAvailable /\ ev.quoteCurrency = "USD" /\ CurrentQuoteDateValid(ev)
      /\ ev.effectiveAge >= 0 /\ ev.awsScopeMatches
      /\ ev.stackIdentityMatches /\ ev.resourceIdentityMatches /\ ev.termMatches
      /\ ev.priceUnit \in {"Requests", "Hours"}
      /\ ev.priceUnit = ev.usageUnit
      /\ ev.usagePeriod = "Monthly"
      /\ ev.usageInterval = "full_month"
      /\ ev.usageEndTiming = "past_or_assessment"
      /\ ev.priceRate \in {1, 100} /\ ev.monthlyQuantity \in {9990, 10000, 10010, 25000}
  THEN CurrentQuoteDateValid(ev)
       /\ (ev.priceRate * ev.monthlyQuantity) = (ev.cost * 10)
  ELSE FALSE

Classify(ev, id) ==
  IF ev.env = Unobserved THEN "not_assessed_missing_environment_tag"
  ELSE IF ev.env # "sandbox" THEN "not_eligible_wrong_environment"
  ELSE IF ev.status = Unobserved THEN "not_assessed_missing_status"
  ELSE IF ~Terminal(ev.status) THEN "not_eligible_active"
  ELSE IF ev.age = AgeMissing THEN "not_assessed_missing_age"
  ELSE IF ev.age < 0 THEN "not_assessed_invalid_age"
  ELSE IF ev.age < PolicyFor(id).expiryDays THEN "not_eligible_young"
  ELSE IF ev.protected = Unobserved THEN "not_assessed_missing_protection"
  ELSE IF id = "wother08.sandbox_stack_expired_retained" THEN
    IF ev.protected = "protected" THEN "retained" ELSE "not_eligible"
  ELSE IF ev.protected = "protected" THEN "not_eligible"
  ELSE IF ~ev.quoteAvailable THEN "not_assessed_quote_unavailable"
  ELSE IF ev.quoteCurrency # "USD" THEN "not_assessed_wrong_currency"
  ELSE IF ~CurrentQuoteDateValid(ev) \/ ev.effectiveAge < 0 THEN "not_assessed_stale_quote"
  ELSE IF ~ev.awsScopeMatches THEN "not_assessed_wrong_scope"
  ELSE IF ~ev.stackIdentityMatches \/ ~ev.resourceIdentityMatches THEN "not_assessed_wrong_scope"
  ELSE IF ~ev.termMatches THEN "not_assessed_invalid_quote"
  ELSE IF ~ev.dimensionMatches THEN "not_assessed_wrong_scope"
  ELSE IF ev.usagePeriod # "Monthly" THEN "not_assessed_invalid_quote"
  ELSE IF ev.usageInterval = "missing" THEN "not_assessed_missing_usage_interval"
  ELSE IF ev.usageInterval # "full_month" THEN "not_assessed_invalid_usage_period"
  ELSE IF ev.usageEndTiming = "future" THEN "not_assessed_invalid_usage_period"
  ELSE IF ev.priceUnit # ev.usageUnit THEN "not_assessed_invalid_unit"
  ELSE IF ev.monthlyQuantity = QuantityMissing THEN "not_assessed_missing_usage_interval"
  ELSE IF ev.cost = CostMissing THEN "unpriced_missing_cost"
  ELSE IF ev.cost < 0 THEN "not_assessed_invalid_cost"
  ELSE IF ~QuoteValid(ev) THEN "not_assessed_invalid_quote"
  ELSE IF ev.cost >= PolicyFor(id).thresholdCents THEN "priced"
  ELSE "below_threshold"

EmitsAssessment(outcome) ==
  outcome \notin {"not_eligible", "not_eligible_active", "not_eligible_young",
                  "not_eligible_wrong_environment"}

AssessedFor(ev) ==
  {[id |-> id, outcome |-> Classify(ev, id)] : id \in TableIds}

CanonicalEvidence == [s \in Subjects |-> [env |-> "sandbox", status |-> "update_complete",
                                      age |-> 120, protected |-> "unprotected", cost |-> 2500,
                                      quoteAvailable |-> TRUE, quoteCurrency |-> "USD", sourceAge |-> 0, quoteAge |-> 1, effectiveAge |-> 1,
                                      awsScopeMatches |-> TRUE,
                                      stackIdentityMatches |-> TRUE,
                                      resourceIdentityMatches |-> TRUE,
                                      termMatches |-> TRUE,
                                      dimensionMatches |-> TRUE, usagePeriod |-> "Monthly",
                                      usageInterval |-> "full_month",
                                      usageEndTiming |-> "past_or_assessment",
                                      priceUnit |-> "Requests", usageUnit |-> "Requests", priceRate |-> 1,
                                      monthlyQuantity |-> 25000]]
DirtySubjects(currentEvidence) ==
  {s \in Subjects : currentEvidence[s] # CanonicalEvidence[s]}

VARIABLES evidence, assessed, published, phase, adverseSeen, recovered,
          periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected
vars == <<evidence, assessed, published, phase, adverseSeen, recovered,
          periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

Init ==
  /\ phase = "assess"
  /\ evidence = CanonicalEvidence
  /\ assessed = [s \in Subjects |-> {}]
  /\ published = [s \in Subjects |-> {}]
  /\ adverseSeen = FALSE
  /\ recovered = FALSE
  /\ periodRejected = FALSE
  /\ periodRecovered = FALSE
  /\ periodSubject = "none"
  /\ recoverySubject = "none"
  /\ recoveryDirtySubjects = {}
  /\ wrongRecoveryRejected = FALSE

Assess ==
  /\ phase \in {"assess", "dirty", "recovered"}
  /\ phase' = "done"
  /\ periodRejected' = periodRejected
  /\ periodRecovered' = periodRecovered
  /\ periodSubject' = periodSubject
  /\ evidence' = evidence
  /\ LET newAssessed == [s \in Subjects |->
        {a \in AssessedFor(evidence[s]) : EmitsAssessment(a.outcome)}]
      newPublished == [s \in Subjects |->
        {aa.id : aa \in {a \in newAssessed[s] : a.outcome \in {"priced", "retained"}}}]
     IN /\ assessed' = newAssessed
        /\ published' = newPublished
  /\ UNCHANGED <<adverseSeen, recovered, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

LoseObservation(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].status = Unobserved]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

DropInterval(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].age = AgeMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

DropUsageInterval(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageInterval = "missing"]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetPartialUsageInterval(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageInterval = "partial"]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetMissingPrice(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetAbsentQuote(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].quoteAvailable = FALSE]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>
SetFutureMonthlyUsage(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageInterval = "full_month",
                                      ![s].usageEndTiming = "future"]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

LoseCost(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongCurrency(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].quoteCurrency = "EUR", ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetStaleQuote(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].sourceAge = 0, ![s].quoteAge = 60, ![s].effectiveAge = 1, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetFutureEffectiveDate(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].sourceAge = 0, ![s].quoteAge = 1, ![s].effectiveAge = -1, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongScope(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].awsScopeMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongStackIdentity(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].stackIdentityMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongResourceIdentity(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].resourceIdentityMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongDimension(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].dimensionMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongUsagePeriod(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usagePeriod = "Annual", ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongTerm(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].termMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetWrongUsageUnit(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageUnit = "Hours", ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

LoseQuote(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].quoteAvailable = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetNegativeAge(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].age = - 1]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetNegativeCost(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].cost = - 500,
                                    ![s].quoteAvailable = TRUE,
                                    ![s].quoteCurrency = "USD",
                                    ![s].sourceAge = 0,
                                    ![s].quoteAge = 1,
                                    ![s].effectiveAge = 1,
                                    ![s].awsScopeMatches = TRUE,
                                    ![s].stackIdentityMatches = TRUE,
                                    ![s].resourceIdentityMatches = TRUE,
                                    ![s].termMatches = TRUE,
                                    ![s].dimensionMatches = TRUE,
                                    ![s].usagePeriod = "Monthly",
                                    ![s].usageInterval = "full_month",
                                    ![s].usageEndTiming = "past_or_assessment",
                                    ![s].priceUnit = "Requests",
                                    ![s].usageUnit = "Requests",
                                    ![s].priceRate = 1,
                                    ![s].monthlyQuantity = 25000]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetActive(s) ==
  /\ phase = "assess"
  /\ phase' = "dirty"
  /\ evidence' = [evidence EXCEPT ![s].status = "in_progress"]
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

SetProduction(s) ==
  /\ phase = "assess"
  /\ phase' = "dirty"
  /\ evidence' = [evidence EXCEPT ![s].env = "production"]
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

LoseProtection(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].protected = Unobserved]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

LoseEnvironment(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].env = Unobserved]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

RejectPublishedUsagePeriod(s) ==
  /\ phase = "done"
  /\ "wother08.sandbox_stack_expired_cleanup" \in published[s]
  /\ evidence[s].usageInterval = "full_month"
  /\ LET rejectedEvidence == [evidence EXCEPT ![s].usageInterval = "partial"]
     rejectedAssessed == {a \in AssessedFor(rejectedEvidence[s]) : EmitsAssessment(a.outcome)}
     rejectedPublished == {aa.id : aa \in {a \in rejectedAssessed : a.outcome \in {"priced", "retained"}}}
     IN /\ evidence' = rejectedEvidence
        /\ assessed' = [assessed EXCEPT ![s] = rejectedAssessed]
        /\ published' = [published EXCEPT ![s] = rejectedPublished]
  /\ phase' = "done"
  /\ periodRejected' = TRUE
  /\ periodRecovered' = FALSE
  /\ periodSubject' = s
  /\ UNCHANGED <<adverseSeen, recovered, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

RecoverPublishedUsagePeriod ==
  /\ periodRejected
  /\ phase = "done"
  /\ LET s == periodSubject
     recoveredEvidence == [evidence EXCEPT ![s].usageInterval = "full_month"]
     recoveredAssessed == {a \in AssessedFor(recoveredEvidence[s]) : EmitsAssessment(a.outcome)}
     recoveredPublished == {aa.id : aa \in {a \in recoveredAssessed : a.outcome \in {"priced", "retained"}}}
     IN /\ evidence' = recoveredEvidence
        /\ assessed' = [assessed EXCEPT ![s] = recoveredAssessed]
        /\ published' = [published EXCEPT ![s] = recoveredPublished]
  /\ phase' = "done"
  /\ periodRecovered' = TRUE
  /\ UNCHANGED <<adverseSeen, recovered, periodRejected, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>

Recover(s) ==
  /\ phase \in {"dirty", "recovering", "rejected"}
  /\ s \in DirtySubjects(evidence)
  /\ LET restoredEvidence == [evidence EXCEPT ![s] = CanonicalEvidence[s]]
     IN /\ evidence' = restoredEvidence
        /\ phase' = IF DirtySubjects(restoredEvidence) = {} THEN "recovered" ELSE "recovering"
  /\ recovered' = TRUE
  /\ recoverySubject' = s
  /\ recoveryDirtySubjects' = DirtySubjects(evidence)
  /\ UNCHANGED <<assessed, published, adverseSeen, periodRejected, periodRecovered, periodSubject, wrongRecoveryRejected>>

RejectWrongRecovery(s) ==
  /\ phase \in {"dirty", "recovering", "rejected"}
  /\ DirtySubjects(evidence) # {}
  /\ s \in Subjects \ DirtySubjects(evidence)
  /\ phase' = "rejected"
  /\ wrongRecoveryRejected' = TRUE
  /\ UNCHANGED <<evidence, assessed, published, adverseSeen, recovered,
                  periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects>>

Next ==
  Assess
  \/ (\E s \in Subjects :
        LoseObservation(s) \/ DropInterval(s) \/ DropUsageInterval(s) \/ SetPartialUsageInterval(s) \/ SetMissingPrice(s) \/ SetAbsentQuote(s) \/ LoseCost(s)
        \/ SetWrongCurrency(s) \/ SetStaleQuote(s) \/ SetFutureEffectiveDate(s)
        \/ SetWrongScope(s) \/ SetWrongStackIdentity(s) \/ SetWrongResourceIdentity(s)
        \/ SetWrongTerm(s) \/ SetWrongDimension(s) \/ SetWrongUsagePeriod(s)
        \/ SetWrongUsageUnit(s) \/ SetFutureMonthlyUsage(s) \/ LoseQuote(s)
        \/ SetNegativeAge(s) \/ SetNegativeCost(s)
        \/ SetProduction(s) \/ SetActive(s) \/ LoseEnvironment(s) \/ LoseProtection(s))
  \/ (\E s \in Subjects : Recover(s))
  \/ (\E s \in Subjects : RejectWrongRecovery(s))
  \/ (\E s \in Subjects : RejectPublishedUsagePeriod(s))
  \/ RecoverPublishedUsagePeriod
  \/ (phase = "done" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

SetProtected(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].protected = "protected"]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject, recoverySubject, recoveryDirtySubjects, wrongRecoveryRejected>>
NextWithProtect == Next \/ (\E s \in Subjects : SetProtected(s))
SpecProtected == Init /\ [][NextWithProtect]_vars

OutcomeValues == {"priced", "retained", "below_threshold", "unpriced_missing_cost",
                  "not_assessed_missing_status", "not_assessed_missing_age",
                  "not_assessed_missing_protection", "not_assessed_invalid_age",
                  "not_assessed_invalid_cost", "not_assessed_invalid_quote", "not_assessed_invalid_unit",
                  "not_assessed_missing_usage_interval", "not_assessed_invalid_usage_period",
                  "not_assessed_wrong_scope",
                  "not_assessed_quote_unavailable", "not_assessed_wrong_currency",
                  "not_assessed_stale_quote",
                  "not_assessed_missing_environment_tag",
                  "not_eligible", "not_eligible_active", "not_eligible_young",
                  "not_eligible_wrong_environment"}

TypeOK ==
  /\ PolicyRowsStable
  /\ TableIds = IDs
  /\ Len(PolicyRows) = 2
  /\ PolicyRows[1].expiryDays = 90
  /\ PolicyRows[1].thresholdCents = 1000
  /\ PolicyRows[1].id = "wother08.sandbox_stack_expired_cleanup"
  /\ PolicyRows[2].expiryDays = 90
  /\ PolicyRows[2].thresholdCents = 1000
  /\ PolicyRows[2].id = "wother08.sandbox_stack_expired_retained"
  /\ phase \in {"assess", "dirty", "recovering", "recovered", "rejected", "done"}
  /\ adverseSeen \in BOOLEAN
  /\ recovered \in BOOLEAN
  /\ recoverySubject \in Subjects \cup {"none"}
  /\ recoveryDirtySubjects \subseteq Subjects
  /\ wrongRecoveryRejected \in BOOLEAN
  /\ periodRejected \in BOOLEAN
  /\ periodRecovered \in BOOLEAN
  /\ periodSubject \in Subjects \cup {"none"}
  /\ \A s \in Subjects :
       evidence[s].env \in EnvTags
       /\ evidence[s].status \in States \cup {Unobserved}
       /\ evidence[s].age \in Ages
       /\ evidence[s].protected \in Protections
       /\ evidence[s].cost \in Costs
       /\ evidence[s].quoteAvailable \in BOOLEAN
       /\ evidence[s].quoteCurrency \in Currencies
       /\ evidence[s].awsScopeMatches \in BOOLEAN
       /\ evidence[s].stackIdentityMatches \in BOOLEAN
       /\ evidence[s].resourceIdentityMatches \in BOOLEAN
       /\ evidence[s].termMatches \in BOOLEAN
       /\ evidence[s].dimensionMatches \in BOOLEAN
       /\ evidence[s].usagePeriod \in {"Monthly", "Annual"}
       /\ evidence[s].usageInterval \in UsageIntervals
       /\ evidence[s].usageEndTiming \in UsageEndTiming
       /\ evidence[s].usageUnit \in UsageUnits
       /\ evidence[s].monthlyQuantity \in MonthlyQuantities
       /\ evidence[s].sourceAge \in PriceDates
       /\ evidence[s].quoteAge \in PriceDates
       /\ evidence[s].effectiveAge \in PriceDates
       /\ evidence[s].priceUnit \in PriceUnits
       /\ evidence[s].priceRate \in PriceRates
       /\ assessed[s] \subseteq {[id |-> id, outcome |-> o] : id \in IDs, o \in OutcomeValues}
       /\ published[s] \subseteq IDs

VerifiedOnly ==
  PolicyRowsStable
  /\ (phase = "done") =>
    (\A s \in Subjects :
      assessed[s] = {a \in AssessedFor(evidence[s]) : EmitsAssessment(a.outcome)}
      /\ published[s] = {a.id : a \in {aa \in assessed[s] :
                           aa.outcome \in {"priced", "retained"}}})

UsageScopeIsExact ==
  \A s \in Subjects :
    ("wother08.sandbox_stack_expired_cleanup" \in published[s]) =>
      (evidence[s].usagePeriod = "Monthly"
       /\ evidence[s].usageInterval = "full_month"
       /\ evidence[s].priceUnit = evidence[s].usageUnit
       /\ QuoteValid(evidence[s]))

NoSavingsWithoutPricedEvidence ==
  \A s \in Subjects :
    ("wother08.sandbox_stack_expired_cleanup" \in published[s]) =>
      (evidence[s].env = "sandbox"
       /\ Terminal(evidence[s].status)
       /\ AgeObserved(evidence[s].age) /\ evidence[s].age >= 90
       /\ evidence[s].protected = "unprotected"
       /\ CostObserved(evidence[s].cost) /\ evidence[s].cost >= 1000
       /\ QuoteValid(evidence[s]))

NoRetainedWithoutProtection ==
  \A s \in Subjects :
    ("wother08.sandbox_stack_expired_retained" \in published[s]) =>
      (evidence[s].env = "sandbox"
       /\ Terminal(evidence[s].status)
       /\ AgeObserved(evidence[s].age) /\ evidence[s].age >= 90
       /\ evidence[s].protected = "protected")

OneOpportunityPerSubjectAndId ==
  \A s \in Subjects :
    Cardinality(published[s]) <= 1
    /\ ~({"wother08.sandbox_stack_expired_cleanup",
          "wother08.sandbox_stack_expired_retained"} \subseteq published[s])

InvalidAmountIsNotSuccess ==
  /\ \A subject4 \in Subjects :
    (phase = "done" /\ evidence[subject4].env = "sandbox"
     /\ Terminal(evidence[subject4].status) /\ evidence[subject4].age = - 1
     /\ evidence[subject4].protected = "unprotected") =>
      (assessed[subject4] = {[id |-> id, outcome |-> "not_assessed_invalid_age"] : id \in IDs}
       /\ published[subject4] = {})
  /\ \A subject5 \in Subjects :
    (phase = "done" /\ evidence[subject5].env = "sandbox"
     /\ Terminal(evidence[subject5].status) /\ evidence[subject5].age >= 90
     /\ evidence[subject5].protected = "unprotected"
     /\ evidence[subject5].cost = - 500
     /\ evidence[subject5].quoteAvailable
     /\ evidence[subject5].quoteCurrency = "USD"
     /\ evidence[subject5].sourceAge = 0
     /\ evidence[subject5].quoteAge = 1
     /\ evidence[subject5].effectiveAge >= 0
     /\ evidence[subject5].awsScopeMatches
     /\ evidence[subject5].stackIdentityMatches
     /\ evidence[subject5].resourceIdentityMatches
     /\ evidence[subject5].termMatches
     /\ evidence[subject5].dimensionMatches
     /\ evidence[subject5].usagePeriod = "Monthly"
     /\ evidence[subject5].usageInterval = "full_month"
     /\ evidence[subject5].usageEndTiming = "past_or_assessment"
     /\ evidence[subject5].priceUnit \in {"Requests", "Hours"}
     /\ evidence[subject5].priceUnit = evidence[subject5].usageUnit
     /\ evidence[subject5].monthlyQuantity = 25000
     /\ evidence[subject5].priceRate = 1) =>
       (assessed[subject5] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                              outcome |-> "not_assessed_invalid_cost"]}
        /\ published[subject5] = {})

MissingScopeIsUnknown ==
  /\ \A subject1 \in Subjects :
    (phase = "done" /\ evidence[subject1].env = "sandbox"
     /\ evidence[subject1].status = Unobserved) =>
      (assessed[subject1] = {[id |-> id, outcome |-> "not_assessed_missing_status"] : id \in IDs}
       /\ published[subject1] = {})
  /\ \A subject2 \in Subjects :
    (phase = "done" /\ evidence[subject2].env = "sandbox"
     /\ Terminal(evidence[subject2].status) /\ evidence[subject2].age = AgeMissing) =>
      (assessed[subject2] = {[id |-> id, outcome |-> "not_assessed_missing_age"] : id \in IDs}
       /\ published[subject2] = {})
  /\ \A subject3 \in Subjects :
    (phase = "done" /\ evidence[subject3].env = Unobserved) =>
      (assessed[subject3] = {[id |-> id, outcome |-> "not_assessed_missing_environment_tag"] : id \in IDs}
       /\ published[subject3] = {})
  /\ \A subject4 \in Subjects :
    (phase = "done" /\ evidence[subject4].env = "sandbox"
     /\ evidence[subject4].status = "update_complete"
     /\ evidence[subject4].age = AgeMissing) =>
      (assessed[subject4] = {[id |-> id, outcome |-> "not_assessed_missing_age"] : id \in IDs}
       /\ published[subject4] = {})

RecoveryTargetsDirtySubject ==
  recovered => recoverySubject \in recoveryDirtySubjects

RecoveryPhaseMatchesEvidence ==
  /\ (phase = "recovering" => DirtySubjects(evidence) # {})
  /\ (phase = "recovered" => DirtySubjects(evidence) = {})
  /\ (phase = "rejected" => DirtySubjects(evidence) # {})

ReachedWrongRecoveryRejected == phase = "rejected"
NotReachedWrongRecoveryRejected == ~ReachedWrongRecoveryRejected

RecoveryPublishesFreshResult ==
  /\ recovered /\ phase = "done" =>
    \A s \in Subjects :
      published[s] \in {{}, { "wother08.sandbox_stack_expired_cleanup" },
                          { "wother08.sandbox_stack_expired_retained" }}
      /\ (published[s] = { "wother08.sandbox_stack_expired_cleanup" } =>
             (evidence[s].env = "sandbox"
              /\ Terminal(evidence[s].status)
              /\ evidence[s].protected = "unprotected" /\ CostObserved(evidence[s].cost)
              /\ evidence[s].cost >= 1000 /\ AgeObserved(evidence[s].age)
              /\ evidence[s].age >= 90 /\ QuoteValid(evidence[s])))
      /\ (published[s] = { "wother08.sandbox_stack_expired_retained" } =>
            (evidence[s].env = "sandbox"
             /\ Terminal(evidence[s].status)
             /\ evidence[s].protected = "protected"
             /\ AgeObserved(evidence[s].age) /\ evidence[s].age >= 90))
      /\ (published[s] = {} =>
            (MissingScopeIsUnknown /\
             InvalidAmountIsNotSuccess))


ReachedPriced ==
  /\ phase = "done"
  /\ published["s1"] = {"wother08.sandbox_stack_expired_cleanup"}
  /\ assessed["s1"] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                        outcome |-> "priced"]}
NotReachedPriced == ~ReachedPriced

ReachedRetained ==
  /\ phase = "done"
  /\ published["s1"] = {"wother08.sandbox_stack_expired_retained"}
  /\ assessed["s1"] = {[id |-> "wother08.sandbox_stack_expired_retained",
                        outcome |-> "retained"]}
NotReachedRetained == ~ReachedRetained

ReachedNotAssessed ==
  /\ phase = "done"
  /\ evidence["s2"].status = Unobserved
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_missing_status"] : id \in IDs}
  /\ Cardinality(assessed["s2"]) = 2
  /\ published["s2"] = {}
NotReachedNotAssessed == ~ReachedNotAssessed

ReachedEdge ==
  /\ phase = "done"
  /\ \A s \in Subjects : published[s] = {}
NotReachedEdge == ~ReachedEdge

UnpricedOutcome(s) ==
  /\ phase = "done"
  /\ evidence[s].cost = CostMissing
  /\ evidence[s].monthlyQuantity = 25000
  /\ evidence[s].quoteCurrency = "USD"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ evidence[s].usageInterval = "full_month"
  /\ evidence[s].usageEndTiming = "past_or_assessment"
  /\ evidence[s].quoteAvailable = TRUE
  /\ evidence[s].awsScopeMatches
  /\ evidence[s].stackIdentityMatches
  /\ evidence[s].resourceIdentityMatches
  /\ evidence[s].termMatches
  /\ evidence[s].dimensionMatches
  /\ evidence[s].usagePeriod = "Monthly"
  /\ evidence[s].priceUnit = evidence[s].usageUnit
  /\ evidence[s].monthlyQuantity # QuantityMissing
  /\ evidence[s].cost = CostMissing
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "unpriced_missing_cost"]}
  /\ Cardinality(assessed[s]) = 1
  /\ published[s] = {}
ReachedUnpriced == \E s \in Subjects : UnpricedOutcome(s)
NotReachedUnpriced == ~ReachedUnpriced

ExcludedNotEligible(s) ==
  /\ phase = "done"
  /\ Classify(evidence[s], "wother08.sandbox_stack_expired_cleanup")
       \in {"not_eligible_wrong_environment", "not_eligible_active",
            "not_eligible_young"}
  /\ assessed[s] = {}
  /\ published[s] = {}
ReachedExcludedNotEligible == \E s \in Subjects : ExcludedNotEligible(s)
NotReachedExcludedNotEligible == ~ReachedExcludedNotEligible

QuoteUnavailable(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ evidence[s].quoteAvailable = FALSE
  /\ evidence[s].quoteCurrency = "USD"
  /\ evidence[s].cost = CostMissing
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_quote_unavailable"]}
  /\ published[s] = {}
ReachedQuoteUnavailable == \E s \in Subjects : QuoteUnavailable(s)
NotReachedQuoteUnavailable == ~ReachedQuoteUnavailable

WrongCurrency(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ evidence[s].quoteCurrency = "EUR"
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_wrong_currency"]}
  /\ published[s] = {}
ReachedWrongCurrency == \E s \in Subjects : WrongCurrency(s)
NotReachedWrongCurrency == ~ReachedWrongCurrency

StaleQuote(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ evidence[s].quoteCurrency = "USD"
  /\ evidence[s].effectiveAge >= 0
  /\ evidence[s].sourceAge >= 0
  /\ evidence[s].quoteAge >= 0
  /\ evidence[s].quoteAge - evidence[s].sourceAge > 31
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_stale_quote"]}
  /\ published[s] = {}
ReachedStaleQuote == \E s \in Subjects : StaleQuote(s)
NotReachedStaleQuote == ~ReachedStaleQuote

FutureEffectiveDate(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ evidence[s].quoteCurrency = "USD"
  /\ evidence[s].effectiveAge = -1
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_stale_quote"]}
  /\ published[s] = {}
ReachedFutureEffectiveDate == \E s \in Subjects : FutureEffectiveDate(s)
NotReachedFutureEffectiveDate == ~ReachedFutureEffectiveDate

WrongScope(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ ~evidence[s].awsScopeMatches
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_wrong_scope"]}
  /\ published[s] = {}
ReachedWrongScope == \E s \in Subjects : WrongScope(s)
NotReachedWrongScope == ~ReachedWrongScope

WrongStackIdentity(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ ~evidence[s].stackIdentityMatches
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_wrong_scope"]}
  /\ published[s] = {}
ReachedWrongStackIdentity == \E s \in Subjects : WrongStackIdentity(s)
NotReachedWrongStackIdentity == ~ReachedWrongStackIdentity

WrongResourceIdentity(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ ~evidence[s].resourceIdentityMatches
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_wrong_scope"]}
  /\ published[s] = {}
ReachedWrongResourceIdentity == \E s \in Subjects : WrongResourceIdentity(s)
NotReachedWrongResourceIdentity == ~ReachedWrongResourceIdentity

WrongTerm(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ ~evidence[s].termMatches
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_invalid_quote"]}
  /\ published[s] = {}
ReachedWrongTerm == \E s \in Subjects : WrongTerm(s)
NotReachedWrongTerm == ~ReachedWrongTerm

WrongUsageUnit(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ evidence[s].priceUnit # evidence[s].usageUnit
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_invalid_unit"]}
  /\ published[s] = {}
ReachedWrongUsageUnit == \E s \in Subjects : WrongUsageUnit(s)
NotReachedWrongUsageUnit == ~ReachedWrongUsageUnit
UsagePeriodMissing(s) ==
  /\ phase = "done"
  /\ evidence[s].usageInterval = "missing"
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_missing_usage_interval"]}
  /\ published[s] = {}
ReachedUsagePeriodMissing == \E s \in Subjects : UsagePeriodMissing(s)
NotReachedUsagePeriodMissing == ~ReachedUsagePeriodMissing

UsagePeriodInvalid(s) ==
  /\ phase = "done"
  /\ (evidence[s].usageInterval = "partial"
      \/ (evidence[s].usageInterval = "full_month" /\ evidence[s].usageEndTiming = "future"))
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_invalid_usage_period"]}
  /\ published[s] = {}
ReachedUsagePeriodInvalid == \E s \in Subjects : UsagePeriodInvalid(s)
NotReachedUsagePeriodInvalid == ~ReachedUsagePeriodInvalid
FutureUsageMonth(s) ==
  /\ phase = "done"
  /\ evidence[s].usageInterval = "full_month"
  /\ evidence[s].usageEndTiming = "future"
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_invalid_usage_period"]}
  /\ published[s] = {}
ReachedFutureUsageMonth == \E s \in Subjects : FutureUsageMonth(s)
NotReachedFutureUsageMonth == ~ReachedFutureUsageMonth

UsagePeriodRecovery ==
  /\ periodRejected /\ periodRecovered
  /\ phase = "done"
  /\ LET s == periodSubject
     IN /\ evidence[s].usageInterval = "full_month"
        /\ published[s] = {"wother08.sandbox_stack_expired_cleanup"}
ReachedUsagePeriodRecovery == UsagePeriodRecovery
NotReachedUsagePeriodRecovery == ~ReachedUsagePeriodRecovery

WrongDimensionInvariant ==
  \A s \in Subjects :
    (phase = "done" /\ evidence[s].env = "sandbox"
     /\ evidence[s].status = "update_complete"
     /\ evidence[s].age >= 90
     /\ evidence[s].protected = "unprotected"
     /\ ~evidence[s].dimensionMatches) =>
      (assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                       outcome |-> "not_assessed_wrong_scope"]}
       /\ published[s] = {})

WrongDimension(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ ~evidence[s].dimensionMatches
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_wrong_scope"]}
  /\ published[s] = {}
ReachedWrongDimension == \E s \in Subjects : WrongDimension(s)
NotReachedWrongDimension == ~ReachedWrongDimension


ReachedInvalidAge ==
  /\ phase = "done"
  /\ evidence["s2"].age = - 1
  /\ evidence["s2"].env = "sandbox"
  /\ evidence["s2"].status = "update_complete"
  /\ evidence["s2"].protected = "unprotected"
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_invalid_age"] : id \in IDs}
  /\ published["s2"] = {}
NotReachedInvalidAge == ~ReachedInvalidAge

ReachedInvalidCost ==
  /\ phase = "done"
  /\ evidence["s2"].cost = - 500
  /\ evidence["s2"].env = "sandbox"
  /\ evidence["s2"].status = "update_complete"
  /\ evidence["s2"].age >= 90
  /\ evidence["s2"].protected = "unprotected"
  /\ evidence["s2"].quoteAvailable
  /\ evidence["s2"].quoteCurrency = "USD"
  /\ evidence["s2"].sourceAge = 0
  /\ evidence["s2"].quoteAge = 1
  /\ evidence["s2"].effectiveAge = 1
  /\ evidence["s2"].awsScopeMatches
  /\ evidence["s2"].stackIdentityMatches
  /\ evidence["s2"].resourceIdentityMatches
  /\ evidence["s2"].termMatches
  /\ evidence["s2"].dimensionMatches
  /\ evidence["s2"].usagePeriod = "Monthly"
  /\ evidence["s2"].usageInterval = "full_month"
  /\ evidence["s2"].usageEndTiming = "past_or_assessment"
  /\ evidence["s2"].priceUnit = evidence["s2"].usageUnit
  /\ evidence["s2"].monthlyQuantity = 25000
  /\ assessed["s2"] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                         outcome |-> "not_assessed_invalid_cost"]}
  /\ published["s2"] = {}
NotReachedInvalidCost == ~ReachedInvalidCost
ReachedMissingProtection ==
  /\ phase = "done"
  /\ evidence["s2"].protected = Unobserved
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_missing_protection"] : id \in IDs}
  /\ published["s2"] = {}
NotReachedMissingProtection == ~ReachedMissingProtection

ReachedMissingInterval ==
  /\ phase = "done"
  /\ evidence["s2"].age = AgeMissing
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_missing_age"] : id \in IDs}
  /\ published["s2"] = {}
NotReachedMissingInterval == ~ReachedMissingInterval

ReachedRecovery ==
  /\ phase = "done"
  /\ recovered
  /\ recoverySubject \in recoveryDirtySubjects
  /\ evidence = CanonicalEvidence
  /\ \E s \in Subjects : published[s] # {}
NotReachedRecovery == ~ReachedRecovery

====
