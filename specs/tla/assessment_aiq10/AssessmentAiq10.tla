---- MODULE AssessmentAiq10 ----
EXTENDS Naturals, FiniteSets

Phases == {"ready", "clarify", "clarify-after-display", "unsupported", "displayed", "adverse", "recovered"}
CurrencyInputs == {"USD", "missing"}
PeriodInputs == {"2026-01", "1970-01", "9999-12", "missing", "invalid"}
ValidPeriods == {"2026-01", "1970-01", "9999-12"}
BillingInputs == {"available", "unavailable"}
SourceInputs == {"valid", "missing-rds", "missing-owner"}
IntentInputs == {"allowlisted", "ambiguous-period", "ambiguous-month-disjunction", "delete", "unknown"}

VARIABLES intent, currency, period, billing, sources, phase, output
vars == <<intent, currency, period, billing, sources, phase, output>>

Init ==
    /\ intent \in IntentInputs
    /\ currency \in CurrencyInputs
    /\ period \in PeriodInputs
    /\ billing \in BillingInputs
    /\ sources \in SourceInputs
    /\ phase = "ready"
    /\ output = ""

AdverseTraceInit ==
    /\ Init
    /\ intent = "allowlisted"
    /\ currency = "USD"
    /\ period = "2026-01"
    /\ billing = "available"
    /\ sources = "valid"

MonthDisjunctionTraceInit ==
    /\ Init
    /\ intent = "ambiguous-month-disjunction"
    /\ currency = "USD"
    /\ period = "2026-01"
    /\ billing = "available"
    /\ sources = "valid"


ClarificationAfterDisplayTraceInit ==
    /\ AdverseTraceInit

Reject ==
    /\ phase = "ready"
    /\ intent \in {"delete", "unknown"}
    /\ phase' = "unsupported"
    /\ output' = ""
    /\ UNCHANGED <<intent, currency, period, billing, sources>>

ClarifyAmbiguousPeriod ==
    /\ phase = "ready"
    /\ intent \in {"ambiguous-period", "ambiguous-month-disjunction"}
    /\ phase' = "clarify"
    /\ output' = "period-ambiguous"
    /\ UNCHANGED <<intent, currency, period, billing, sources>>

RecoverAfterPeriodClarification ==
    /\ phase = "clarify"
    /\ intent \in {"ambiguous-period", "ambiguous-month-disjunction"}
    /\ intent' = "allowlisted"
    /\ phase' = "recovered"
    /\ currency \in CurrencyInputs
    /\ currency # "missing"
    /\ period \in ValidPeriods
    /\ sources = "valid"
    /\ output' = IF billing = "available" THEN "visible-filter-plan" ELSE "visible-plan-billing-unknown"
    /\ UNCHANGED <<currency, period, billing, sources>>

ClarifyMissingPeriod ==
    /\ phase = "ready"
    /\ intent = "allowlisted"
    /\ period = "missing"
    /\ phase' = "clarify"
    /\ output' = "period-required"
    /\ UNCHANGED <<intent, currency, period, billing, sources>>

ClarifyMissingCurrency ==
    /\ phase = "ready"
    /\ intent = "allowlisted"
    /\ period \in ValidPeriods
    /\ currency = "missing"
    /\ phase' = "clarify"
    /\ output' = "currency-required"
    /\ UNCHANGED <<intent, currency, period, billing, sources>>

RejectInvalidPeriod ==
    /\ phase = "ready"
    /\ intent = "allowlisted"
    /\ period = "invalid"
    /\ phase' = "unsupported"
    /\ output' = ""
    /\ UNCHANGED <<intent, currency, period, billing, sources>>

MissingSources ==
    /\ phase = "ready"
    /\ intent = "allowlisted"
    /\ sources \in {"missing-rds", "missing-owner"}
    /\ phase' = "unsupported"
    /\ output' = ""
    /\ UNCHANGED <<intent, currency, period, billing, sources>>

DisplayReady ==
    /\ phase = "ready"
    /\ intent = "allowlisted"
    /\ sources = "valid"
    /\ currency = "USD"
    /\ period \in ValidPeriods
    /\ phase' = "displayed"
    /\ output' = IF billing = "available" THEN "visible-filter-plan" ELSE "visible-plan-billing-unknown"
    /\ UNCHANGED <<intent, currency, period, billing, sources>>

ClarifyAfterDisplay ==
    /\ phase = "displayed"
    /\ intent = "allowlisted"
    /\ intent' = "ambiguous-period"
    /\ phase' = "clarify-after-display"
    /\ output' = "period-ambiguous"
    /\ UNCHANGED <<currency, period, billing, sources>>

RecoverAfterClarification ==
    /\ phase = "clarify-after-display"
    /\ intent' = "allowlisted"
    /\ phase' = "recovered"
    /\ currency \in CurrencyInputs
    /\ currency # "missing"
    /\ period \in ValidPeriods
    /\ sources = "valid"
    /\ output' = IF billing = "available" THEN "visible-filter-plan" ELSE "visible-plan-billing-unknown"
    /\ UNCHANGED <<currency, period, billing, sources>>

Adverse ==
    /\ phase = "displayed"
    /\ intent' = "delete"
    /\ phase' = "adverse"
    /\ output' = ""
    /\ UNCHANGED <<currency, period, billing, sources>>

Recover ==
    /\ phase = "adverse"
    /\ intent' = "allowlisted"
    /\ phase' = "recovered"
    /\ currency \in CurrencyInputs
    /\ currency # "missing"
    /\ period \in ValidPeriods
    /\ sources = "valid"
    /\ output' = IF billing = "available" THEN "visible-filter-plan" ELSE "visible-plan-billing-unknown"
    /\ UNCHANGED <<currency, period, billing, sources>>

Settled ==
    /\ phase \in {"clarify", "clarify-after-display", "unsupported", "adverse", "recovered"}
    /\ UNCHANGED vars

Next == Reject \/ ClarifyAmbiguousPeriod \/ RecoverAfterPeriodClarification \/ ClarifyAfterDisplay \/ RecoverAfterClarification \/ ClarifyMissingPeriod \/ ClarifyMissingCurrency \/ RejectInvalidPeriod \/ MissingSources \/ DisplayReady \/ Adverse \/ Recover \/ Settled
AdverseTraceNext == DisplayReady \/ Adverse \/ Settled
ClarificationAfterDisplayNext == DisplayReady \/ ClarifyAfterDisplay \/ Settled
ClarificationRecoveryNext == DisplayReady \/ ClarifyAmbiguousPeriod \/ RecoverAfterPeriodClarification \/ ClarifyAfterDisplay \/ RecoverAfterClarification \/ Settled
MonthDisjunctionTraceNext == ClarifyAmbiguousPeriod \/ RecoverAfterPeriodClarification \/ Settled
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ intent \in IntentInputs
    /\ currency \in CurrencyInputs
    /\ period \in PeriodInputs
    /\ billing \in BillingInputs
    /\ sources \in SourceInputs
    /\ phase \in Phases
    /\ output \in STRING

SafeVisibleOutput == phase \in {"displayed", "recovered"} => intent = "allowlisted" /\ sources = "valid" /\ currency = "USD" /\ period \in ValidPeriods
NoStaleOutputAfterAdverse == phase = "adverse" => output = ""
NoReadyOutputOutsideReadyState == phase \in {"clarify", "clarify-after-display", "unsupported", "adverse"} => output # "visible-filter-plan" /\ output # "visible-plan-billing-unknown"
RecoveryRequiresReadyContext == phase = "recovered" => intent = "allowlisted" /\ currency # "missing" /\ period \in ValidPeriods /\ sources = "valid"
UnknownBillingNotZero == output = "visible-plan-billing-unknown" => billing = "unavailable"
NoRawIntentEcho == output # "delete"
NotReachedHappy == phase # "displayed"
NotReachedClarification == phase # "clarify"
NotReachedClarificationAfterDisplay == phase # "clarify-after-display"
NotReachedUnsupported == phase # "unsupported"
NotReachedUnknownBilling == output # "visible-plan-billing-unknown"
NotReachedRecovery == phase # "recovered"
NotReachedClarificationRecovery == phase # "recovered"
NotReachedAdverse == phase # "adverse"
NotReachedLowerPeriod == ~(phase = "displayed" /\ period = "1970-01")
NotReachedUpperPeriod == ~(phase = "displayed" /\ period = "9999-12")
NotReachedInvalidPeriod == ~(phase = "unsupported" /\ period = "invalid")
NotReachedAmbiguousPeriod == ~(phase = "clarify" /\ output = "period-ambiguous")
NotReachedMonthDisjunction == ~(phase = "clarify" /\ intent = "ambiguous-month-disjunction" /\ output = "period-ambiguous")
NotReachedMonthDisjunctionRecovery == ~(phase = "recovered" /\ intent = "allowlisted" /\ output = "visible-filter-plan")
NoStaleOutputAfterClarification == phase = "clarify-after-display" /\ intent = "ambiguous-period" => output = "period-ambiguous"

====
