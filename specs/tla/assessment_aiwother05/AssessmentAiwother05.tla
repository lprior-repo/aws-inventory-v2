---------------- MODULE AssessmentAiwother05 ----------------
EXTENDS Integers, Sequences

Inputs == <<
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 100, quoteValid |-> TRUE, currency |-> "USD", unit |-> "hour", region |-> "us-east-1", sourceDate |-> "2026-12-01", protection |-> "none"],
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> 1, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 12, quoteValid |-> TRUE, currency |-> "USD", unit |-> "hour", region |-> "us-east-1", sourceDate |-> "2026-12-01", protection |-> "none"],
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> -1, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 12, quoteValid |-> TRUE, currency |-> "USD", unit |-> "hour", region |-> "us-east-1", sourceDate |-> "2026-12-01", protection |-> "none"],
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 30, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 12, quoteValid |-> TRUE, currency |-> "USD", unit |-> "hour", region |-> "us-east-1", sourceDate |-> "2026-12-01", protection |-> "none"],
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 0, quoteValid |-> TRUE, currency |-> "USD", unit |-> "hour", region |-> "us-east-1", sourceDate |-> "2026-12-01", protection |-> "none"],
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 12, protection |-> "retention"],
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 8, rateCheck |-> "dms", rateUnit |-> 12, protection |-> "none"],
    [check |-> "dms", subject |-> "S", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "pipe", rateUnit |-> 100, quoteValid |-> TRUE, currency |-> "USD", unit |-> "hour", region |-> "us-east-1", sourceDate |-> "2026-12-01", protection |-> "none"],
    [check |-> "pipe", subject |-> "S", kind |-> "pipe", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "pipe", rateUnit |-> -9999, quoteValid |-> FALSE, currency |-> "USD", unit |-> "pipeline-month", region |-> "us-east-1", sourceDate |-> "missing", protection |-> "none"],
    [check |-> "pipe", subject |-> "S", kind |-> "dms", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "pipe", rateUnit |-> -9999, quoteValid |-> FALSE, currency |-> "USD", unit |-> "pipeline-month", region |-> "us-east-1", sourceDate |-> "missing", protection |-> "none"],
    [check |-> "pipe", subject |-> "S", kind |-> "pipe", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "dms", rateUnit |-> 12, protection |-> "none"],
    [check |-> "dms", subject |-> "missing-scope", kind |-> "dms", dependents |-> -9999, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 12, protection |-> "none"],
    [check |-> "pipe", subject |-> "missing-history", kind |-> "pipe", dependents |-> -1, execs |-> -9999, days |-> 400, qty |-> 1, rateCheck |-> "pipe", rateUnit |-> -9999, quoteValid |-> FALSE, currency |-> "USD", unit |-> "pipeline-month", region |-> "us-east-1", sourceDate |-> "missing", protection |-> "none"],
    [check |-> "dms", subject |-> "missing-activity", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> -9999, qty |-> 24, rateCheck |-> "dms", rateUnit |-> 12, protection |-> "none"],
    [check |-> "pipe", subject |-> "active", kind |-> "pipe", dependents |-> -1, execs |-> 1, days |-> 400, qty |-> 1, rateCheck |-> "pipe", rateUnit |-> -9999, quoteValid |-> FALSE, currency |-> "USD", unit |-> "pipeline-month", region |-> "us-east-1", sourceDate |-> "missing", protection |-> "none"],
    [check |-> "pipe", subject |-> "below-boundary", kind |-> "pipe", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "pipe", rateUnit |-> -9999, quoteValid |-> FALSE, currency |-> "USD", unit |-> "pipeline-month", region |-> "us-east-1", sourceDate |-> "missing", protection |-> "none"]
>>

VARIABLES phase, cursor, current, result, outputReason, outputSavings, outputCheck, outputSubject,
    sawValid, sawDmsPriced, sawMissingScope, sawMissingObservation, sawBlocked
vars == <<phase, cursor, current, result, outputReason, outputSavings, outputCheck, outputSubject,
    sawValid, sawDmsPriced, sawMissingScope, sawMissingObservation, sawBlocked>>

Threshold == 100
DmsLookback == 30
PipeLookback == 90

MISSING == -9999
Scope(in) == IF in.check = "dms" THEN in.dependents ELSE in.execs
Lookback(in) == IF in.check = "dms" THEN DmsLookback ELSE PipeLookback
RateJoined(in) == in.rateCheck = in.check /\ in.rateUnit # MISSING
QuoteValid(in) == in.check = "dms" /\ in.quoteValid /\ in.currency = "USD" /\ in.unit = "hour" /\ in.region = "us-east-1" /\ in.sourceDate # MISSING

ScopeMissing(in) == Scope(in) = MISSING
ActivityMissing(in) == in.days = MISSING


Outcome(in) ==
    IF in.kind # in.check THEN "not-eligible"
    ELSE IF in.protection # "none" THEN "blocked"
    ELSE IF ScopeMissing(in) /\ in.check = "dms" THEN "missing-scope"
    ELSE IF ScopeMissing(in) THEN "missing-observation"
    ELSE IF Scope(in) < 0 THEN "invalid-quantity"
    ELSE IF Scope(in) # 0 THEN "not-eligible"
    ELSE IF ActivityMissing(in) THEN "missing-observation"
    ELSE IF ~ActivityMissing(in) /\ in.days < 0 THEN "invalid-quantity"
    ELSE IF ~ActivityMissing(in) /\ in.days <= Lookback(in) THEN "not-eligible"
    ELSE IF in.qty < 0 THEN "invalid-quantity"
    ELSE IF ~QuoteValid(in) \/ ~RateJoined(in) \/ in.rateUnit < 0 THEN "missing-rate"
    ELSE IF in.qty * in.rateUnit >= Threshold THEN "priced"
    ELSE "below-threshold"

Init ==
    /\ phase = "load"
    /\ cursor = 1
    /\ current = Inputs[1]
    /\ result = "none"
    /\ outputReason = "none"
    /\ outputSavings = 0
    /\ outputCheck = "none"
    /\ outputSubject = "none"
    /\ sawValid = FALSE
    /\ sawDmsPriced = FALSE
    /\ sawMissingScope = FALSE
    /\ sawMissingObservation = FALSE
    /\ sawBlocked = FALSE

Savings(in) == IF Outcome(in) = "priced" THEN in.qty * in.rateUnit ELSE 0

CheckOutput(in) == IF Outcome(in) = "priced" THEN in.check ELSE "none"
SubjectOutput(in) == IF Outcome(in) = "priced" THEN in.subject ELSE "none"

Evaluate ==
    /\ phase = "load"
    /\ current' = Inputs[cursor]
    /\ result' = Outcome(current')
    /\ outputReason' = result'
    /\ outputSavings' = Savings(current')
    /\ outputCheck' = CheckOutput(current')
    /\ outputSubject' = SubjectOutput(current')
    /\ sawValid' = IF result' = "priced" THEN TRUE ELSE sawValid
    /\ sawDmsPriced' = IF result' = "priced" /\ Inputs[cursor].check = "dms" THEN TRUE ELSE sawDmsPriced
    /\ sawMissingScope' = IF result' = "missing-scope" THEN TRUE ELSE sawMissingScope
    /\ sawMissingObservation' = IF result' = "missing-observation" THEN TRUE ELSE sawMissingObservation
    /\ sawBlocked' = IF result' = "blocked" THEN TRUE ELSE sawBlocked
    /\ phase' = IF cursor = Len(Inputs) THEN "done" ELSE "load"
    /\ cursor' = cursor + 1

Next == Evaluate \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"load", "done"}
    /\ cursor \in 1..(Len(Inputs) + 1)
    /\ current \in {Inputs[i] : i \in 1..Len(Inputs)}
    /\ result \in {"none", "priced", "below-threshold", "blocked", "not-eligible",
                   "invalid-quantity", "missing-rate", "missing-scope", "missing-observation"}
    /\ (outputReason = result \/ (result = "none" /\ outputReason = "none"))
    /\ outputSavings \in {0, 2400, 288, 96}
    /\ outputCheck \in {"none", "dms", "pipe"}
    /\ outputSubject \in {"none", "S", "missing-scope", "missing-history", "missing-activity", "active", "below-boundary", "exact-boundary"}
    /\ sawValid \in BOOLEAN
    /\ sawDmsPriced \in BOOLEAN
    /\ sawMissingScope \in BOOLEAN
    /\ sawMissingObservation \in BOOLEAN
    /\ sawBlocked \in BOOLEAN

NoClaimUnlessPriced == outputSavings # 0 => result = "priced"
PricedMeetsThreshold == result = "priced" => outputSavings >= Threshold /\ current.check = "dms"
OnlyIdAndSubjectWhenPriced == result = "priced" => outputCheck = current.check /\ outputSubject = current.subject
NoPublishedIdentityWhenUnpriced == result # "priced" => outputCheck = "none" /\ outputSubject = "none"
NoSavingsWhenUnknown ==
    result \in {"blocked", "not-eligible", "invalid-quantity", "missing-rate",
                 "missing-scope", "missing-observation"} =>
    outputSavings = 0
WrongKindNoSavings == result = "not-eligible" => outputSavings = 0
ProtectionNoSavings == result = "blocked" => outputSavings = 0
FailureAfterSuccess == sawValid /\ result # "none" /\ result # "priced" => outputSavings = 0 /\ outputCheck = "none" /\ outputSubject = "none"
Terminal == phase = "done" => cursor = Len(Inputs) + 1
NotReachedHappy == ~sawDmsPriced
NoPipelinePricingClaim == \A i \in 1..Len(Inputs): Inputs[i].check = "pipe" => Outcome(Inputs[i]) # "priced"
NotReachedFailure == ~(sawMissingScope /\ sawMissingObservation)
NotReachedEdge == ~sawBlocked

====
\* Parent module list ends in trailing blank line: mirrors sibling aio16 module.
