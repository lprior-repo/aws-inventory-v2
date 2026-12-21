---- MODULE AssessmentWother08 ----
EXTENDS Naturals, Integers, FiniteSets, Sequences

\* ID-specific bounded transition for the wother08 expired-sandbox-stack slice.
\* Subjects are sandbox stacks with proven evidence: environment tag, collapsed
\* stack state, age in days, retention protection, and a current monthly cost
\* in cents only when derived from an eligible dated offer and monthly usage.
\*
\* Lookback: expiry_days = 90; threshold: min_savings_cents = 1000.
\* Quote bridge: source date and assessment date are at most 31 days apart;
\* the selected AWS region/service/SKU/term scope rate is already effective and
\* USD; stack and member-resource identities, account/region, and service must
\* match; its rate unit must match proven monthly usage.
\* Amounts publish as cents only when the price-times-usage product is exact.
\* An absent quote is distinct from an observed quote with missing quantity or
\* from malformed, stale, wrong-currency, or wrong-unit data.
\*
\* Witness 1 (ReachedPriced): a deployed expired unprotected stack with proven
\*   cost >= 1000 emits exactly the cleanup ID with a priced component.
\* Witness 2 (ReachedRetained): a deployed expired protected stack emits the
\*   retained ID and cleanup guidance is blocked.
\* Witness 3 (ReachedNotAssessed): removing a required field (status, age) or
\*   an active stack leaves the subject with no savings and no finding.
\*
\* Invalid age or amount are non-success outcomes, never savings and never a
\* negative: not_assessed_invalid_age / not_assessed_invalid_cost.

Subjects == {"s1", "s2", "s3"}
States == {"create_complete", "update_complete", "rollback_complete",
           "create_failed", "update_failed", "in_progress", "deleted"}
EnvTags == {"sandbox", "production", "unobserved"}
\* Ages include a negative proven age (invalid evidence); "unobserved" means
\* the observation interval (LastUpdateTime) was lost.
Ages == {-9999, -1, 0, 89, 90, 120}
Protections == {"protected", "unprotected", "unobserved"}
\* Costs include a negative proven cost (invalid evidence); "unobserved" means
\* the proven cost was not resolved.
Costs == {-9999, -500, 0, 999, 1000, 2500}
Currencies == {"USD", "EUR", "unobserved"}
PriceDates == {-1, 0, 1, 31, 32, 60}
UsageIntervals == {"full_month", "partial", "missing"}
UsageEndTiming == {"past_or_assessment", "future"}
PriceUnits == {"Requests", "Hours", "FixedFee", "unobserved"}
UsageUnits == {"Requests", "Hours", "FixedFee", "unobserved"}
PriceRates == {1, 100, "unobserved"}  \* millionths of USD per unit
MonthlyQuantities == {0, 25_000_000, "unobserved"}

Unobserved == "unobserved"
AgeMissing == -9999
CostMissing == -9999
ProtectionMissing == "unobserved"
\* Terminal, stable states an expired sandbox stack can sit in. An unobserved
\* status is never terminal: unknown is never treated as expired.
Terminal(s) ==
  s \in {"create_complete", "update_complete", "rollback_complete",
         "create_failed", "update_failed"}
AgeObserved(x) == x # AgeMissing
CostObserved(x) == x # CostMissing
QuoteDateValid(ev) == ev.sourceAge \in {0, 31, 32, 60} /\ ev.quoteAge \in {0, 31, 32, 60} /\ ev.effectiveAge \in {-1, 0, 1, 31, 32, 60} /\ ev.sourceAge >= 0 /\ ev.quoteAge >= 0
CurrentQuoteDateValid(ev) == QuoteDateValid(ev) /\ 0 <= ev.quoteAge - ev.sourceAge <= 31
IDs == {"wother08.sandbox_stack_expired_cleanup",
        "wother08.sandbox_stack_expired_retained"}
PolicyRows == <<
  [id |-> "wother08.sandbox_stack_expired_cleanup", expiryDays |-> 90, thresholdCents |-> 1000],
  [id |-> "wother08.sandbox_stack_expired_retained", expiryDays |-> 90, thresholdCents |-> 1000]
>>
TableIds == {PolicyRows[i].id : i \in 1..Len(PolicyRows)}
PolicyFor(id) == CHOOSE row \in Range(PolicyRows) : row.id = id
PolicyBound(id) ==
  (id \in IDs) =>
    LET row == PolicyFor(id)
    IN /\ row.id = id
       /\ row.expiryDays = 90
       /\ row.thresholdCents = 1000
PolicyRowsStable == \A id \in IDs : PolicyBound(id)
QuoteValid(ev) ==
  IF ev.quoteCurrency = "USD" /\ QuoteDateValid(ev)
      /\ ev.effectiveAge >= 0 /\ ev.awsScopeMatches
      /\ ev.stackIdentityMatches /\ ev.resourceIdentityMatches /\ ev.termMatches
      /\ ev.priceUnit \in {"Requests", "Hours"}
      /\ ev.priceUnit = ev.usageUnit
      /\ ev.usagePeriod = "Monthly"
      /\ ev.usageInterval = "full_month"
      /\ ev.usageEndTiming = "past_or_assessment"
      /\ ev.priceRate \in {1, 100} /\ ev.monthlyQuantity \in {25_000_000}
  THEN CurrentQuoteDateValid(ev)
       /\ (ev.priceRate * ev.monthlyQuantity) % 10000 = 0
       /\ ev.priceRate * ev.monthlyQuantity \div 10000 = ev.cost
  ELSE FALSE

\* Pure per-ID classification, mirroring the cargo/verus core.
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
  ELSE IF ev.quoteCurrency = Unobserved THEN "not_assessed_quote_unavailable"
  ELSE IF ev.quoteCurrency # "USD" THEN "not_assessed_wrong_currency"
  ELSE IF ev.effectiveAge = "unobserved" THEN "not_assessed_stale_quote"
  ELSE IF ~CurrentQuoteDateValid(ev) \/ ev.effectiveAge < 0 THEN "not_assessed_stale_quote"
  ELSE IF ~ev.awsScopeMatches THEN "not_assessed_wrong_scope"
  ELSE IF ~ev.stackIdentityMatches \/ ~ev.resourceIdentityMatches THEN "not_assessed_wrong_scope"
  ELSE IF ~ev.termMatches THEN "not_assessed_invalid_quote"
  ELSE IF ~ev.dimensionMatches THEN "not_assessed_invalid_quote"
  ELSE IF ev.usagePeriod # "Monthly" THEN "not_assessed_invalid_quote"
  ELSE IF ev.usageInterval = "missing" THEN "not_assessed_missing_usage_interval"
  ELSE IF ev.usageInterval # "full_month" THEN "not_assessed_invalid_usage_period"
  ELSE IF ev.usageEndTiming = "future" THEN "not_assessed_invalid_usage_period"
  ELSE IF ev.priceUnit # ev.usageUnit THEN "not_assessed_invalid_unit"
  ELSE IF ev.monthlyQuantity = Unobserved THEN "unpriced_missing_cost"
  ELSE IF ev.cost = CostMissing THEN "unpriced_missing_cost"
  ELSE IF ev.cost < 0 THEN "not_assessed_invalid_cost"
  ELSE IF ~QuoteValid(ev) THEN "not_assessed_invalid_quote"
  ELSE IF ev.cost >= PolicyFor(id).thresholdCents THEN "priced"
  ELSE "below_threshold"

\* Production assess_table omits every NotEligible variant, not only the
\* plain per-ID mismatch. Unknown and unpriced outcomes remain assessed.
EmitsAssessment(outcome) ==
  outcome \notin {"not_eligible", "not_eligible_active", "not_eligible_young",
                  "not_eligible_wrong_environment"}

AssessedFor(ev) ==
  {[id |-> id, outcome |-> Classify(ev, id)] : id \in TableIds}

VARIABLES evidence, assessed, published, phase, adverseSeen, recovered,
          periodRejected, periodRecovered, periodSubject
vars == <<evidence, assessed, published, phase, adverseSeen, recovered,
          periodRejected, periodRecovered, periodSubject>>

Init ==
  /\ phase = "assess"
  /\ evidence = [s \in Subjects |-> [env |-> "sandbox", status |-> "update_complete",
                                      age |-> 120, protected |-> "unprotected", cost |-> 2500,
                                      quoteCurrency |-> "USD", sourceAge |-> 0, quoteAge |-> 1, effectiveAge |-> 1,
                                      awsScopeMatches |-> TRUE,
                                      stackIdentityMatches |-> TRUE,
                                      resourceIdentityMatches |-> TRUE,
                                      termMatches |-> TRUE,
                                      dimensionMatches |-> TRUE, usagePeriod |-> "Monthly",
                                      usageInterval |-> "full_month",
                                      usageEndTiming |-> "past_or_assessment",
                                      priceUnit |-> "Requests", usageUnit |-> "Requests", priceRate |-> 1,
                                      monthlyQuantity |-> 25_000_000]]
  /\ assessed = [s \in Subjects |-> {}]
  /\ published = [s \in Subjects |-> {}]
  /\ adverseSeen = FALSE
  /\ recovered = FALSE
  /\ periodRejected = FALSE
  /\ periodRecovered = FALSE
  /\ periodSubject = "none"

\* assessed carries exact per-ID outcomes, including explicit unpriced and
\* unknown reasons; it never carries a savings amount, and unknown is never
\* reported as zero. Not-eligible rows are not assessments.
\* published records only priced/retained IDs from assessed outcomes.
Assess ==
  /\ phase \in {"assess", "dirty"}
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
  /\ UNCHANGED <<adverseSeen, recovered>>

\* Adverse: remove a required field (the status observation) for one subject.
LoseObservation(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].status = Unobserved]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

\* Adverse: drop the observation interval (LastUpdateTime) for one subject.
DropInterval(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].age = AgeMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

DropUsageInterval(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageInterval = "missing"]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetPartialUsageInterval(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageInterval = "partial"]
  /\ phase' = "dirty"
SetFutureMonthlyUsage(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageInterval = "full_month",
                                      ![s].usageEndTiming = "future"]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>
SetFutureMonthlyUsage(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageInterval = "full_month",
                                      ![s].usageEndTiming = "future"]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

\* Adverse: the proven cost is not resolved for one subject.
LoseCost(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongCurrency(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].quoteCurrency = "EUR", ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetStaleQuote(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].sourceAge = 0, ![s].quoteAge = 60, ![s].effectiveAge = 1, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetFutureEffectiveDate(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].sourceAge = 0, ![s].quoteAge = 1, ![s].effectiveAge = -1, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongScope(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].awsScopeMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongStackIdentity(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].stackIdentityMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongResourceIdentity(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].resourceIdentityMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongDimension(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].dimensionMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongUsagePeriod(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usagePeriod = "Annual", ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongTerm(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].termMatches = FALSE, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

SetWrongUsageUnit(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].usageUnit = "Hours", ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

LoseQuote(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].quoteCurrency = Unobserved, ![s].cost = CostMissing]
  /\ phase' = "dirty"
  /\ adverseSeen' = TRUE
  /\ UNCHANGED <<assessed, published, recovered, periodRejected, periodRecovered, periodSubject>>

\* Invalid evidence: a negative proven age is non-success, never a match.
SetNegativeAge(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].age = - 1]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject>>

\* Invalid evidence: a negative proven cost is non-success, never savings.
SetNegativeCost(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].cost = - 500]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject>>

SetActive(s) ==
  /\ phase = "assess"
  /\ phase' = "dirty"
  /\ evidence' = [evidence EXCEPT ![s].status = "in_progress"]
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject>>

SetProduction(s) ==
  /\ phase = "assess"
  /\ phase' = "dirty"
  /\ evidence' = [evidence EXCEPT ![s].env = "production"]
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject>>

LoseProtection(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].protected = Unobserved]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject>>

LoseEnvironment(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].env = Unobserved]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject>>

\* Recovery: after an adverse loss, the observation returns; a fresh assess
\* must republish exactly the correct result, never a stale priced one.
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
  /\ UNCHANGED <<adverseSeen, recovered>>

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
  /\ UNCHANGED <<adverseSeen, recovered, periodRejected, periodSubject>>

Recover(s) ==
  /\ adverseSeen
  /\ phase = "dirty"
  /\ evidence' = [evidence EXCEPT ![s] = [@ EXCEPT !.env = "sandbox",
      !.status = "update_complete", !.age = 120, !.protected = "unprotected",
      !.cost = 2500, !.quoteCurrency = "USD", !.sourceAge = 0,
      !.quoteAge = 1, !.effectiveAge = 1, !.awsScopeMatches = TRUE,
      !.stackIdentityMatches = TRUE, !.resourceIdentityMatches = TRUE,
      !.termMatches = TRUE, !.dimensionMatches = TRUE, !.usagePeriod = "Monthly",
      !.usageInterval = "full_month", !.usageEndTiming = "past_or_assessment",
      !.priceUnit = "Requests", !.usageUnit = "Requests", !.priceRate = 1,
      !.monthlyQuantity = 25_000_000]]
  /\ phase' = "assess"
  /\ recovered' = TRUE
  /\ UNCHANGED <<assessed, published, adverseSeen, periodRejected, periodRecovered, periodSubject>>

Next ==
  Assess
  \/ (\E s \in Subjects :
        LoseObservation(s) \/ DropInterval(s) \/ DropUsageInterval(s) \/ SetPartialUsageInterval(s) \/ LoseCost(s)
        \/ SetWrongCurrency(s) \/ SetStaleQuote(s) \/ SetFutureEffectiveDate(s)
        \/ SetWrongScope(s) \/ SetWrongStackIdentity(s) \/ SetWrongResourceIdentity(s)
        \/ SetWrongTerm(s) \/ SetWrongDimension(s) \/ SetWrongUsagePeriod(s)
        \/ SetWrongUsageUnit(s) \/ SetFutureMonthlyUsage(s) \/ LoseQuote(s)
        \/ SetNegativeAge(s) \/ SetNegativeCost(s)
        \/ SetProduction(s) \/ SetActive(s) \/ LoseEnvironment(s) \/ LoseProtection(s))
  \/ (\E s \in Subjects : Recover(s))
  \/ (\E s \in Subjects : RejectPublishedUsagePeriod(s))
  \/ RecoverPublishedUsagePeriod
  \/ (phase = "done" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

\* The protection observation is only varied under SpecProtected so the
\* retained witness is reachable; safety is checked under both specs.
SetProtected(s) ==
  /\ phase = "assess"
  /\ evidence' = [evidence EXCEPT ![s].protected = "protected"]
  /\ phase' = "dirty"
  /\ UNCHANGED <<assessed, published, adverseSeen, recovered, periodRejected, periodRecovered, periodSubject>>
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
  /\ phase \in {"assess", "dirty", "done"}
  /\ adverseSeen \in BOOLEAN
  /\ recovered \in BOOLEAN
  /\ periodRejected \in BOOLEAN
  /\ periodRecovered \in BOOLEAN
  /\ periodSubject \in Subjects \cup {"none"}
  /\ \A s \in Subjects :
       evidence[s].env \in EnvTags
       /\ evidence[s].status \in States \cup {Unobserved}
       /\ evidence[s].age \in Ages
       /\ evidence[s].protected \in Protections
       /\ evidence[s].cost \in Costs
       /\ evidence[s].quoteCurrency \in Currencies
       /\ evidence[s].awsScopeMatches \in BOOLEAN
       /\ evidence[s].termMatches \in BOOLEAN
       /\ evidence[s].dimensionMatches \in BOOLEAN
       /\ evidence[s].usagePeriod \in {"Monthly", "Annual"}
       /\ evidence[s].usageInterval \in UsageIntervals
       /\ evidence[s].usageEndTiming \in UsageEndTiming
       /\ evidence[s].sourceAge \in PriceDates
       /\ evidence[s].quoteAge \in PriceDates
       /\ evidence[s].effectiveAge \in PriceDates
       /\ evidence[s].priceUnit \in PriceUnits
       /\ evidence[s].usageUnit \in UsageUnits
       /\ evidence[s].priceRate \in PriceRates
       /\ evidence[s].monthlyQuantity \in MonthlyQuantities
       /\ assessed[s] \subseteq {[id |-> id, outcome |-> o] : id \in IDs, o \in OutcomeValues}
       /\ published[s] \subseteq IDs

\* Exactly the pure-core result: assessed and published are the per-ID
\* classification of the current evidence, with NotEligible rows omitted.
VerifiedOnly ==
  PolicyRowsStable
  /\ (phase = "done") =>
    (\A s \in Subjects :
      assessed[s] = {a \in AssessedFor(evidence[s]) : EmitsAssessment(a.outcome)}
      /\ published[s] = {a.id : a \in {aa \in assessed[s] :
                           aa.outcome \in {"priced", "retained"}}})

\* Registered safety: a published cleanup ID requires a fully proven expired
\* unprotected sandbox stack with a proven positive cost at or above the
\* threshold, and a resolved current exact-scope USD rate for proven monthly
\* usage. Unknown and invalid evidence never publish.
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

\* A published retained ID requires a proven protected expired terminal stack.
NoRetainedWithoutProtection ==
  \A s \in Subjects :
    ("wother08.sandbox_stack_expired_retained" \in published[s]) =>
      (evidence[s].env = "sandbox"
       /\ Terminal(evidence[s].status)
       /\ AgeObserved(evidence[s].age) /\ evidence[s].age >= 90
       /\ evidence[s].protected = "protected")

\* One opportunity per subject and ID: at most one published ID per subject,
\* and no subject ever publishes both IDs.
OneOpportunityPerSubjectAndId ==
  \A s \in Subjects :
    Cardinality(published[s]) <= 1
    /\ ~({"wother08.sandbox_stack_expired_cleanup",
          "wother08.sandbox_stack_expired_retained"} \subseteq published[s])

\* Invalid age or amount are non-success: they never publish, and they carry
\* the explicit not_assessed reason, never a zero or a negative savings.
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
     /\ evidence[subject5].cost = - 500) =>
      (assessed[subject5] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                             outcome |-> "not_assessed_invalid_cost"]}
       /\ published[subject5] = {})

\* An adverse loss of a required field or the observation interval leaves the
\* subject unknown with no savings and no finding — never a stale success.
MissingScopeIsUnknown ==
  /\ \A subject1 \in Subjects :
    (phase = "done" /\ evidence[subject1].status = Unobserved) =>
      (assessed[subject1] = {[id |-> id, outcome |-> "not_assessed_missing_status"] : id \in IDs}
       /\ published[subject1] = {})
  /\ \A subject2 \in Subjects :
    (phase = "done" /\ evidence[subject2].age = AgeMissing) =>
      (assessed[subject2] = {[id |-> id, outcome |-> "not_assessed_missing_age"] : id \in IDs}
       /\ published[subject2] = {})
  /\ \A subject3 \in Subjects :
    (phase = "done" /\ evidence[subject3].env = Unobserved) =>
      (assessed[subject3] = {[id |-> id, outcome |-> "not_assessed_missing_environment_tag"] : id \in IDs}
       /\ published[subject3] = {})

\* Recovery reachability is honest: after an adverse loss, recovery followed
\* by a fresh assess republishes the correct classification per subject; a
\* subject whose observation has not actually returned stays unknown with no
\* published ID and no stale priced result.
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

\* ---- Witnesses (expect-violation cfgs: TLC reports their violation) ----

\* Witness 1: the deployed priced subject emits only the cleanup ID.
ReachedPriced ==
  /\ phase = "done"
  /\ published["s1"] = {"wother08.sandbox_stack_expired_cleanup"}
  /\ assessed["s1"] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                        outcome |-> "priced"]}
NotReachedPriced == ~ReachedPriced

\* Witness 2: a protected subject emits the retained ID, cleanup blocked.
ReachedRetained ==
  /\ phase = "done"
  /\ published["s1"] = {"wother08.sandbox_stack_expired_retained"}
  /\ assessed["s1"] = {[id |-> "wother08.sandbox_stack_expired_retained",
                        outcome |-> "retained"]}
NotReachedRetained == ~ReachedRetained

\* Witness 3: losing a required observation leaves the subject unpublished
\* (unknown, no savings) — a stale priced result never survives.
ReachedNotAssessed ==
  /\ phase = "done"
  /\ evidence["s2"].status = Unobserved
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_missing_status"] : id \in IDs}
  /\ Cardinality(assessed["s2"]) = 2
  /\ published["s2"] = {}
NotReachedNotAssessed == ~ReachedNotAssessed

\* Edge: no subject publishes anything (all pushed out of scope).
ReachedEdge ==
  /\ phase = "done"
  /\ \A s \in Subjects : published[s] = {}
NotReachedEdge == ~ReachedEdge

\* Unpriced witness: the unpriced classification never publishes a savings ID,
\* so the subject carries an explicit reason with no claim.
UnpricedOutcome(s) ==
  /\ phase = "done"
  /\ evidence[s].cost = CostMissing
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "unpriced_missing_cost"]}
  /\ Cardinality(assessed[s]) = 1
  /\ published[s] = {}
ReachedUnpriced == \E s \in Subjects : UnpricedOutcome(s)
NotReachedUnpriced == ~ReachedUnpriced

\* Excluded counterexamples: every NotEligible variant is omitted from
\* assessed and published.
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
  /\ evidence[s].quoteCurrency = Unobserved
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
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
NotReachedUsagePeriodRecovery == ~UsagePeriodRecovery

WrongDimension(s) ==
  /\ phase = "done"
  /\ evidence[s].env = "sandbox"
  /\ evidence[s].status = "update_complete"
  /\ evidence[s].age >= 90
  /\ evidence[s].protected = "unprotected"
  /\ ~evidence[s].dimensionMatches
  /\ assessed[s] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                     outcome |-> "not_assessed_invalid_quote"]}
  /\ published[s] = {}
ReachedWrongDimension == \E s \in Subjects : WrongDimension(s)
NotReachedWrongDimension == ~ReachedWrongDimension


\* Invalid evidence witness: a negative proven age is explicit non-success.
ReachedInvalidAge ==
  /\ phase = "done"
  /\ evidence["s2"].age = - 1
  /\ evidence["s2"].env = "sandbox"
  /\ evidence["s2"].status = "update_complete"
  /\ evidence["s2"].protected = "unprotected"
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_invalid_age"] : id \in IDs}
  /\ published["s2"] = {}
NotReachedInvalidAge == ~ReachedInvalidAge

\* Invalid amount witness: a negative proven amount is explicit non-success.
ReachedInvalidCost ==
  /\ phase = "done"
  /\ evidence["s2"].cost = - 500
  /\ evidence["s2"].env = "sandbox"
  /\ evidence["s2"].status = "update_complete"
  /\ evidence["s2"].age >= 90
  /\ evidence["s2"].protected = "unprotected"
  /\ assessed["s2"] = {[id |-> "wother08.sandbox_stack_expired_cleanup",
                         outcome |-> "not_assessed_invalid_cost"]}
  /\ published["s2"] = {}
\* Missing protection witness: absent dependency scope is unknown, never
\* negative evidence or priced savings; reachable via LoseProtection.
ReachedMissingProtection ==
  /\ phase = "done"
  /\ evidence["s2"].protected = Unobserved
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_missing_protection"] : id \in IDs}
  /\ published["s2"] = {}
NotReachedMissingProtection == ~ReachedMissingProtection

\* Missing interval witness: absent observation interval is unknown, never
\* negative evidence or priced savings; reachable via DropInterval.
ReachedMissingInterval ==
  /\ phase = "done"
  /\ evidence["s2"].age = AgeMissing
  /\ assessed["s2"] = {[id |-> id, outcome |-> "not_assessed_missing_age"] : id \in IDs}
  /\ published["s2"] = {}
NotReachedMissingInterval == ~ReachedMissingInterval

NotReachedInvalidCost == ~ReachedInvalidCost

\* Recovery witness: adverse then recovery then a fresh assess republishes.
ReachedRecovery ==
  /\ phase = "done"
  /\ recovered
  /\ \E s \in Subjects : published[s] # {}
NotReachedRecovery == ~ReachedRecovery

====
