---------------- MODULE AssessmentAiwother05 ----------------
EXTENDS Integers, Sequences

Inputs == <<
    [check |-> "dms", subject |-> "negative-scope", kind |-> "dms", dependents |-> -1, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "exact-activity", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 30, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "priced-dms", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "wrong-region", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-west-2", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "pipe", subject |-> "pipe-stale", kind |-> "pipe", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "pipe", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "PIPE-SKU", dimension |-> "PIPE-MONTH", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> FALSE, protection |-> "none"],
    [check |-> "pipe", subject |-> "stale-pipeline-missing-history", kind |-> "pipe", dependents |-> -1, execs |-> -9999, days |-> 400, qty |-> 1, rateCheck |-> "pipe", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "PIPE-SKU", dimension |-> "PIPE-MONTH", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "missing", unique |-> FALSE, protection |-> "none"],
    [check |-> "dms", subject |-> "wrong-service", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "wrong-currency", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "EUR", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "stale-offer", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "missing", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "retention-held", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "retention"],
    [check |-> "dms", subject |-> "below-cost", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 0, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "wrong-rate-id", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "pipe", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "pipe", subject |-> "stale-pipeline-unpriced", kind |-> "pipe", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "pipe", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "PIPE-SKU", dimension |-> "PIPE-MONTH", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "missing", unique |-> FALSE, protection |-> "none"],
    [check |-> "pipe", subject |-> "wrong-pipeline-kind", kind |-> "dms", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "pipe", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "PIPE-SKU", dimension |-> "PIPE-MONTH", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "missing", unique |-> FALSE, protection |-> "none"],
    [check |-> "pipe", subject |-> "wrong-pipeline-rate-id", kind |-> "pipe", dependents |-> -1, execs |-> 0, days |-> 400, qty |-> 1, rateCheck |-> "dms", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "PIPE-SKU", dimension |-> "PIPE-MONTH", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> FALSE, protection |-> "none"],
    [check |-> "dms", subject |-> "missing-scope", kind |-> "dms", dependents |-> -9999, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "pipe", subject |-> "missing-history-scope", kind |-> "pipe", dependents |-> -1, execs |-> -9999, days |-> 400, qty |-> 1, rateCheck |-> "pipe", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "PIPE-SKU", dimension |-> "PIPE-MONTH", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "missing", unique |-> FALSE, protection |-> "none"],
    [check |-> "dms", subject |-> "missing-activity", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> -9999, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "pipe", subject |-> "active", kind |-> "pipe", dependents |-> -1, execs |-> 1, days |-> 400, qty |-> 1, rateCheck |-> "pipe", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSCodePipeline", region |-> "us-east-1", sku |-> "PIPE-SKU", dimension |-> "PIPE-MONTH", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "missing", unique |-> FALSE, protection |-> "none"],
    [check |-> "dms", subject |-> "below-boundary", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 9, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "exact-boundary", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 10, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "duplicate-offer", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> FALSE, protection |-> "none"],
    [check |-> "dms", subject |-> "wrong-unit", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "pipeline-month", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "priced-dms-final", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"]
>>

DuplicateBatch == <<
    [check |-> "dms", subject |-> "duplicate-conflict", kind |-> "dms", dependents |-> 0, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"],
    [check |-> "dms", subject |-> "duplicate-conflict", kind |-> "dms", dependents |-> 1, execs |-> -1, days |-> 400, qty |-> 24, rateCheck |-> "dms", currency |-> "USD", unit |-> "Hrs", service |-> "AWSDatabaseMigrationService", region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", term |-> "OnDemand", effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01", unique |-> TRUE, protection |-> "none"]
>>

VARIABLES phase, cursor, current, result, outputReason, outputSavings, outputCheck, outputSubject,
    sawValid, sawDmsPriced, sawMissingScope, sawMissingObservation, sawBlocked,
    duplicateFirst, batchError, batchCandidate, batchPublication
vars == <<phase, cursor, current, result, outputReason, outputSavings, outputCheck, outputSubject,
    sawValid, sawDmsPriced, sawMissingScope, sawMissingObservation, sawBlocked,
    duplicateFirst, batchError, batchCandidate, batchPublication
>>

Threshold == 1000
DmsLookback == 30
PipeLookback == 90

MISSING == -9999
DmsOffer == [service |-> "AWSDatabaseMigrationService",
    region |-> "us-east-1", sku |-> "DMS-SKU", dimension |-> "DMS-HOUR",
    term |-> "OnDemand", currency |-> "USD", unit |-> "Hrs",
    effectiveDate |-> "2026-01-01", sourceDate |-> "2026-12-01",
    unique |-> TRUE, scaledUsd |-> 1000000]
MicrosPerScaledUsd == 10000
IndexedDmsRateMicros == DmsOffer.scaledUsd \div MicrosPerScaledUsd
Scope(in) == IF in.check = "dms" THEN in.dependents ELSE in.execs
Lookback(in) == IF in.check = "dms" THEN DmsLookback ELSE PipeLookback

OfferAvailable(in) ==
    in.check = "dms"
    /\ in.currency = DmsOffer.currency
    /\ in.unit = DmsOffer.unit
    /\ in.service = DmsOffer.service
    /\ in.region = DmsOffer.region
    /\ in.sku = DmsOffer.sku
    /\ in.dimension = DmsOffer.dimension
    /\ in.term = DmsOffer.term
    /\ in.effectiveDate = DmsOffer.effectiveDate
    /\ in.sourceDate = DmsOffer.sourceDate
    /\ in.unique = DmsOffer.unique

RateJoined(in) == in.rateCheck = in.check /\ OfferAvailable(in)
QuoteValid(in) == in.check = "dms" /\ in.rateCheck = in.check /\ OfferAvailable(in)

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
    ELSE IF ~QuoteValid(in) \/ ~RateJoined(in) THEN "missing-rate"
    ELSE IF in.qty * IndexedDmsRateMicros >= Threshold THEN "priced"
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
    /\ duplicateFirst = DuplicateBatch[1]
    /\ batchError = FALSE
    /\ batchCandidate = [tag |-> "none", check |-> "none", subject |-> "none", savings |-> 0]
    /\ batchPublication = "unstarted"

Savings(in) == IF Outcome(in) = "priced" THEN in.qty * IndexedDmsRateMicros ELSE 0

CheckOutput(in) == IF Outcome(in) = "priced" THEN in.check ELSE "none"
SubjectOutput(in) == IF Outcome(in) = "priced" THEN in.subject ELSE "none"

DuplicateFirst ==
    /\ phase = "done"
    /\ batchPublication = "unstarted"
    /\ duplicateFirst' = DuplicateBatch[1]
    /\ result' = "none"
    /\ outputReason' = "none"
    /\ outputSavings' = 0
    /\ outputCheck' = "none"
    /\ outputSubject' = "none"
    /\ batchPublication' = "collecting"
    /\ batchCandidate' = IF Outcome(DuplicateBatch[1]) = "priced"
        THEN [tag |-> "priced", check |-> DuplicateBatch[1].check,
              subject |-> DuplicateBatch[1].subject,
              savings |-> Savings(DuplicateBatch[1])]
        ELSE [tag |-> "none", check |-> "none", subject |-> "none", savings |-> 0]
    /\ phase' = "duplicate-second"
    /\ UNCHANGED <<cursor, current, sawValid, sawDmsPriced, sawMissingScope,
        sawMissingObservation, sawBlocked, batchError>>

DuplicateConflict ==
    /\ phase = "duplicate-second"
    /\ DuplicateBatch[2].check = duplicateFirst.check
    /\ DuplicateBatch[2].subject = duplicateFirst.subject
    /\ DuplicateBatch[2] # duplicateFirst
    /\ current' = DuplicateBatch[2]
    /\ result' = "conflicting-duplicate"
    /\ outputReason' = "conflicting-duplicate"
    /\ outputSavings' = 0
    /\ outputCheck' = "none"
    /\ outputSubject' = "none"
    /\ batchError' = TRUE
    /\ batchCandidate' = [tag |-> "none", check |-> "none", subject |-> "none", savings |-> 0]
    /\ batchPublication' = "rejected"
    /\ phase' = "done"
    /\ UNCHANGED <<cursor, sawValid, sawDmsPriced, sawMissingScope,
        sawMissingObservation, sawBlocked, duplicateFirst>>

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
    /\ UNCHANGED <<duplicateFirst, batchError, batchCandidate, batchPublication>>

Next == Evaluate \/ DuplicateFirst \/ DuplicateConflict \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"load", "duplicate-first", "duplicate-second", "done"}
    /\ cursor \in 1..(Len(Inputs) + 1)
    /\ current \in {Inputs[i] : i \in 1..Len(Inputs)} \cup {DuplicateBatch[i] : i \in 1..Len(DuplicateBatch)}
    /\ result \in {"none", "priced", "below-threshold", "blocked", "not-eligible",
                   "invalid-quantity", "missing-rate", "missing-scope", "missing-observation",
                   "conflicting-duplicate"}
    /\ (outputReason = result \/ (result = "none" /\ outputReason = "none"))
    /\ outputSavings \in 0..(24 * IndexedDmsRateMicros)
    /\ outputCheck \in {"none", "dms", "pipe"}
    /\ outputSubject \in {"none"} \cup {Inputs[i].subject : i \in 1..Len(Inputs)} \cup {DuplicateBatch[i].subject : i \in 1..Len(DuplicateBatch)}
    /\ duplicateFirst \in {DuplicateBatch[i] : i \in 1..Len(DuplicateBatch)}
    /\ batchError \in BOOLEAN
    /\ batchCandidate.tag \in {"none", "priced"}
    /\ batchCandidate.check \in {"none", "dms"}
    /\ batchCandidate.subject \in {"none", "duplicate-conflict"}
    /\ batchCandidate.savings \in {0, 24 * IndexedDmsRateMicros}
    /\ (batchCandidate.tag = "none" => batchCandidate.check = "none" /\ batchCandidate.subject = "none" /\ batchCandidate.savings = 0)
    /\ (batchCandidate.tag = "priced" => batchCandidate.check = "dms" /\ batchCandidate.subject = "duplicate-conflict" /\ batchCandidate.savings = 24 * IndexedDmsRateMicros)
    /\ batchPublication \in {"unstarted", "collecting", "rejected"}
    /\ sawValid \in BOOLEAN
    /\ sawDmsPriced \in BOOLEAN
    /\ sawMissingScope \in BOOLEAN
    /\ sawMissingObservation \in BOOLEAN
    /\ sawBlocked \in BOOLEAN
    /\ \A i \in 1..Len(Inputs):
        Inputs[i].check \in {"dms", "pipe"}
        /\ Inputs[i].rateCheck \in {"dms", "pipe"}
        /\ Inputs[i].effectiveDate \in {"2026-01-01", "missing"}
        /\ Inputs[i].unique \in BOOLEAN
        /\ Inputs[i].kind \in {"dms", "pipe"}
        /\ Inputs[i].days \in {MISSING} \cup 0..400
        /\ Inputs[i].qty \in 0..24
        /\ Inputs[i].currency \in {"USD", "EUR"}
        /\ Inputs[i].unit \in {"Hrs", "pipeline-month"}
        /\ Inputs[i].service \in {"AWSDatabaseMigrationService", "AWSCodePipeline"}
        /\ Inputs[i].sourceDate \in {"2026-12-01", "missing"}
        /\ Inputs[i].dependents \in {MISSING} \cup -1..1
        /\ Inputs[i].execs \in {MISSING} \cup -1..1
        /\ Inputs[i].protection \in {"none", "retention"}
        /\ Inputs[i].region \in {"us-east-1", "us-west-2"}
        /\ Inputs[i].sku \in {"DMS-SKU", "PIPE-SKU"}
        /\ Inputs[i].dimension \in {"DMS-HOUR", "PIPE-MONTH"}
        /\ Inputs[i].term = "OnDemand"

NoClaimUnlessPriced == outputSavings # 0 => result = "priced"

CandidateRemainsUnpublished == batchPublication = "collecting" => batchCandidate = [tag |-> "priced", check |-> "dms", subject |-> "duplicate-conflict", savings |-> 24 * IndexedDmsRateMicros] /\ outputSavings = 0 /\ outputCheck = "none" /\ outputSubject = "none"
DuplicateRowsConflict == DuplicateBatch[1].check = DuplicateBatch[2].check /\ DuplicateBatch[1].subject = DuplicateBatch[2].subject /\ DuplicateBatch[1] # DuplicateBatch[2]
InputsHaveUniqueIdentity == \A i, j \in 1..Len(Inputs): i # j => Inputs[i].check # Inputs[j].check \/ Inputs[i].subject # Inputs[j].subject
DuplicateConflictNoPublication == batchError => result = "conflicting-duplicate" /\ batchPublication = "rejected" /\ batchCandidate = [tag |-> "none", check |-> "none", subject |-> "none", savings |-> 0] /\ outputReason = "conflicting-duplicate" /\ outputSavings = 0 /\ outputCheck = "none" /\ outputSubject = "none"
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
