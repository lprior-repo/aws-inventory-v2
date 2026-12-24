---------------- MODULE AssessmentAiwother05 ----------------
EXTENDS Integers, Sequences

MISSING == -9999
Threshold == 100
DmsOffer == [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR",
    service |-> "AWSDatabaseMigrationService", term |-> "OnDemand", tier |-> 0,
    currency |-> "USD", unit |-> "hour", region |-> "us-east-1", rateDate |-> "2026-01-01",
    rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256",
    rateMicrosPerHour |-> 100]
DmsQueryDay(in) == IF in.subject = "query-after-snapshot" \/ in.subject = "recovered-after-adverse" THEN 20261221 ELSE 20261220
DmsQueryDate(in) == IF in.subject = "query-after-snapshot" \/ in.subject = "recovered-after-adverse" THEN "2026-12-21" ELSE "2026-12-20"
DmsQuoteFields(in) == in.sku = DmsOffer.sku /\ in.dimension = DmsOffer.dimension /\
    in.queryDay >= in.rateDay /\ in.region = in.subjectRegion /\
    in.service = DmsOffer.service /\ in.region = in.offerRegion /\
    in.currency = DmsOffer.currency /\ in.unit = DmsOffer.unit /\
    in.term = DmsOffer.term /\ in.tier = DmsOffer.tier /\ in.rateDate = DmsOffer.rateDate /\
    in.sourceDate = DmsOffer.sourceDate /\ in.sourceSha256 = DmsOffer.sourceSha256 /\
    in.rateUnit = DmsOffer.rateMicrosPerHour
DmsQuantityHours == 24
PipelineQuoteSupported == FALSE
DmsLookback == 30
PipeLookback == 90

PipelineNoQuoteFields == [sku |-> "none", dimension |-> "none",
    service |-> "AWSCodePipeline", currency |-> "USD", unit |-> "pipeline-month",
    region |-> "us-east-1", rateDate |-> "2026-01-01", rateDay |-> 20260101,
    sourceDate |-> "2026-12-01", sourceSha256 |-> "none"]

DmsInput(subject, dependents, days, qty, rateUnit, quoteValid, fields, protection) ==
    [check |-> "dms", subject |-> subject, kind |-> "dms", dependents |-> dependents,
     execs |-> MISSING, days |-> days, qty |-> qty, rateCheck |-> "dms",
     rateUnit |-> rateUnit, quoteValid |-> quoteValid, sku |-> fields.sku,
     dimension |-> fields.dimension, service |-> fields.service, currency |-> fields.currency,
     unit |-> fields.unit, region |-> fields.region, offerRegion |-> fields.region,
     rateDate |-> fields.rateDate, term |-> "OnDemand", tier |-> 0,
     sourceDate |-> fields.sourceDate,
     sourceSha256 |-> fields.sourceSha256,
     subjectRegion |-> IF subject = "wrong-subject-region" THEN "us-east-1" ELSE fields.region,
     queryDate |-> DmsQueryDate([subject |-> subject]),
     queryDay |-> DmsQueryDay([subject |-> subject]),
     rateDay |-> fields.rateDay, protection |-> protection]
PipelineInput(subject, executions, days, kind) ==
    [check |-> "pipe", subject |-> subject, kind |-> kind, dependents |-> MISSING,
     execs |-> executions, days |-> days, qty |-> 1, rateCheck |-> "pipe",
     rateUnit |-> MISSING, quoteValid |-> FALSE,
     sku |-> PipelineNoQuoteFields.sku, dimension |-> PipelineNoQuoteFields.dimension,
     service |-> PipelineNoQuoteFields.service, currency |-> PipelineNoQuoteFields.currency,
     unit |-> PipelineNoQuoteFields.unit, region |-> PipelineNoQuoteFields.region,
     rateDate |-> PipelineNoQuoteFields.rateDate, rateDay |-> PipelineNoQuoteFields.rateDay,
     sourceDate |-> PipelineNoQuoteFields.sourceDate,
     sourceSha256 |-> "none", protection |-> "none"]

Inputs == <<
    DmsInput("priced", 0, 400, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("dependent", 1, 400, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("negative-scope", -1, 400, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("active-dms", 0, 30, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("zero-quantity", 0, 400, 0, 100, TRUE, DmsOffer, "none"),
    DmsInput("retention", 0, 400, 24, 100, TRUE, DmsOffer, "retention"),
    DmsInput("missing-price", 0, 400, 24, MISSING, FALSE,
        [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "USD", unit |-> "hour", region |-> "us-west-2", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("wrong-currency", 0, 400, 24, 100, FALSE,
        [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "EUR", unit |-> "hour", region |-> "us-east-1", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("wrong-unit", 0, 400, 24, 100, FALSE,
        [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "USD", unit |-> "pipeline-month", region |-> "us-east-1", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("missing-scope", MISSING, 400, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("missing-activity", 0, MISSING, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("wrong-service", 0, 400, 24, 100, FALSE,
        [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSCodePipeline",
         currency |-> "USD", unit |-> "hour", region |-> "us-east-1", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("wrong-source-date", 0, 400, 24, 100, FALSE,
        [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "USD", unit |-> "hour", region |-> "us-east-1", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-11-30", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("wrong-effective-date", 0, 400, 24, 100, FALSE,
        [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "USD", unit |-> "hour", region |-> "us-east-1", rateDate |-> "2026-12-21",
         rateDay |-> 20261221, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("wrong-subject-region", 0, 400, 24, 100, TRUE,
        [sku |-> "DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "USD", unit |-> "hour", region |-> "us-west-2", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("query-after-snapshot", 0, 400, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("recovered-after-adverse", 0, 400, 24, 100, TRUE, DmsOffer, "none"),
    DmsInput("wrong-sku", 0, 400, 24, 100, FALSE,
        [sku |-> "OTHER-DMS-SKU", dimension |-> "DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "USD", unit |-> "hour", region |-> "us-east-1", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    DmsInput("wrong-dimension", 0, 400, 24, 100, FALSE,
        [sku |-> "DMS-SKU", dimension |-> "OTHER-DMS-HOUR", service |-> "AWSDatabaseMigrationService",
         currency |-> "USD", unit |-> "hour", region |-> "us-east-1", rateDate |-> "2026-01-01",
         rateDay |-> 20260101, sourceDate |-> "2026-12-01", sourceSha256 |-> "fixture-source-sha256"], "none"),
    PipelineInput("pipeline-stale", 0, 400, "pipe"),
    PipelineInput("pipeline-active", 1, 400, "pipe"),
    PipelineInput("wrong-kind", 0, 400, "dms")
>>

VARIABLES phase, cursor, current, result, outputReason, outputSavings, outputCheck, outputSubject,
    sawValid, sawDmsPriced, sawPipelineUnpriced, sawMissingScope, sawMissingObservation, sawBlocked,
    sawRecovery, sawEffectiveDateRejected
vars == <<phase, cursor, current, result, outputReason, outputSavings, outputCheck, outputSubject,
    sawValid, sawDmsPriced, sawPipelineUnpriced, sawMissingScope, sawMissingObservation, sawBlocked,
    sawRecovery, sawEffectiveDateRejected>>

Scope(in) == IF in.check = "dms" THEN in.dependents ELSE in.execs
Lookback(in) == IF in.check = "dms" THEN DmsLookback ELSE PipeLookback
RateJoined(in) == in.rateCheck = in.check /\ in.rateUnit # MISSING
QuoteValid(in) == IF in.check = "dms" THEN in.quoteValid /\ DmsQuoteFields(in) ELSE FALSE
PricedAmount(amount, threshold) == amount > 0 /\ amount >= threshold

MissingRateReason(in) ==
    IF in.check = "pipe" THEN ~PipelineQuoteSupported
    ELSE ~QuoteValid(in) \/ ~RateJoined(in)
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
    ELSE IF in.days < 0 THEN "invalid-quantity"
    ELSE IF in.days <= Lookback(in) THEN "not-eligible"
    ELSE IF in.qty < 0 THEN "invalid-quantity"
    ELSE IF MissingRateReason(in) THEN "missing-rate"
    ELSE IF in.rateUnit < 0 THEN "invalid-rate"
    ELSE IF PricedAmount(in.qty * in.rateUnit, Threshold) THEN "priced"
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
    /\ sawPipelineUnpriced = FALSE
    /\ sawMissingScope = FALSE
    /\ sawMissingObservation = FALSE
    /\ sawBlocked = FALSE
    /\ sawRecovery = FALSE
    /\ sawEffectiveDateRejected = FALSE

Savings(in) == IF Outcome(in) = "priced" THEN in.qty * in.rateUnit ELSE 0
ZeroCostMakesNoClaim ==
    \A i \in 1..Len(Inputs) :
        (Inputs[i].qty = 0 \/ Inputs[i].rateUnit = 0) =>
            Outcome(Inputs[i]) # "priced" /\ Savings(Inputs[i]) = 0
    /\ ~PricedAmount(0, 0)
DmsPricedWitness ==
    LET input == Inputs[1]
    IN DmsQuoteFields(input) /\ input.quoteValid /\ RateJoined(input) /\
       input.rateUnit = DmsOffer.rateMicrosPerHour /\ input.qty = DmsQuantityHours /\
       Outcome(input) = "priced" /\ Savings(input) = 2400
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
    /\ sawPipelineUnpriced' = IF result' = "missing-rate" /\ Inputs[cursor].check = "pipe" THEN TRUE ELSE sawPipelineUnpriced
    /\ sawMissingScope' = IF result' = "missing-scope" THEN TRUE ELSE sawMissingScope
    /\ sawMissingObservation' = IF result' = "missing-observation" THEN TRUE ELSE sawMissingObservation
    /\ sawBlocked' = IF result' = "blocked" THEN TRUE ELSE sawBlocked
    /\ sawRecovery' = IF result' = "priced" /\ Inputs[cursor].subject = "recovered-after-adverse" THEN TRUE ELSE sawRecovery
    /\ sawEffectiveDateRejected' = IF result' = "missing-rate" /\ Inputs[cursor].subject = "wrong-effective-date" THEN TRUE ELSE sawEffectiveDateRejected
    /\ phase' = IF cursor = Len(Inputs) THEN "done" ELSE "load"
    /\ cursor' = cursor + 1

Next == Evaluate \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"load", "done"}
    /\ cursor \in 1..(Len(Inputs) + 1)
    /\ current \in {Inputs[i] : i \in 1..Len(Inputs)}
    /\ result \in {"none", "priced", "below-threshold", "blocked", "not-eligible",
                   "invalid-quantity", "invalid-rate", "missing-rate", "missing-scope", "missing-observation"}
    /\ (outputReason = result \/ (result = "none" /\ outputReason = "none"))
    /\ outputSavings \in {0, 2400}
    /\ outputCheck \in {"none", "dms"}
    /\ outputSubject \in {"none", "priced", "dependent", "negative-scope", "active-dms",
        "zero-quantity", "retention", "missing-price", "wrong-currency", "wrong-unit",
        "missing-scope", "missing-activity", "wrong-service", "wrong-source-date",
        "pipeline-stale", "pipeline-active", "wrong-kind", "wrong-effective-date",
        "wrong-subject-region", "query-after-snapshot", "recovered-after-adverse",
        "wrong-sku", "wrong-dimension"}
    /\ sawValid \in BOOLEAN
    /\ sawDmsPriced \in BOOLEAN
    /\ sawPipelineUnpriced \in BOOLEAN
    /\ sawMissingScope \in BOOLEAN
    /\ sawMissingObservation \in BOOLEAN
    /\ sawBlocked \in BOOLEAN
    /\ sawRecovery \in BOOLEAN
    /\ sawEffectiveDateRejected \in BOOLEAN

NoClaimUnlessPriced == outputSavings # 0 => result = "priced" /\ outputSavings > 0
PricedMeetsThreshold == result = "priced" =>
    outputSavings >= Threshold /\ current.check = "dms" /\ current.quoteValid /\ DmsQuoteFields(current)
OnlyIdAndSubjectWhenPriced == result = "priced" => outputCheck = current.check /\ outputSubject = current.subject
NoPublishedIdentityWhenUnpriced == result # "priced" => outputCheck = "none" /\ outputSubject = "none"
NoSavingsWhenUnknown ==
    result \in {"blocked", "not-eligible", "invalid-quantity", "missing-rate",
                 "missing-scope", "missing-observation"} => outputSavings = 0
WrongKindNoSavings == result = "not-eligible" => outputSavings = 0
ProtectionNoSavings == result = "blocked" => outputSavings = 0
FailureAfterSuccess == sawValid /\ result # "none" /\ result # "priced" => outputSavings = 0 /\ outputCheck = "none" /\ outputSubject = "none"
Terminal == phase = "done" => cursor = Len(Inputs) + 1
NotReachedHappy == ~(sawDmsPriced /\ sawPipelineUnpriced)
NotReachedFailure == ~(sawMissingScope /\ sawMissingObservation)
NotReachedEdge == ~sawBlocked
RecoveryReachedAfterAdverse == sawDmsPriced /\ sawMissingScope /\ sawEffectiveDateRejected /\ sawRecovery

DmsWitnessIsIndexed == DmsPricedWitness
PipelineNeverQuoted == PipelineQuoteSupported = FALSE
UnpricedRateCannotJoin == ~RateJoined(Inputs[7])
AdverseRegionMismatchRejected == ~DmsQuoteFields(Inputs[7])
AdverseCurrencyMismatchRejected == ~DmsQuoteFields(Inputs[8])
AdverseUnitMismatchRejected == ~DmsQuoteFields(Inputs[9])
AdverseServiceMismatchRejected == ~DmsQuoteFields(Inputs[12]) /\ Outcome(Inputs[12]) = "missing-rate"
AdverseSourceDateMismatchRejected == ~DmsQuoteFields(Inputs[13]) /\ Outcome(Inputs[13]) = "missing-rate"
AdverseEffectiveDateMismatchRejected == ~DmsQuoteFields(Inputs[14]) /\ Outcome(Inputs[14]) = "missing-rate"
AdverseSubjectRegionMismatchRejected == ~DmsQuoteFields(Inputs[15]) /\ Outcome(Inputs[15]) = "missing-rate"
QueryAfterSnapshotRemainsRateEligible == Inputs[16].queryDate = "2026-12-21" /\
    Inputs[16].queryDay > 20261201 /\ Inputs[16].queryDay >= Inputs[16].rateDay /\
    Inputs[16].sourceDate = DmsOffer.sourceDate /\ DmsQuoteFields(Inputs[16]) /\
    Outcome(Inputs[16]) = "priced"
AdverseThenQueryDateRecovery == Inputs[14].subject = "wrong-effective-date" /\
    Outcome(Inputs[14]) = "missing-rate" /\ Inputs[17].subject = "recovered-after-adverse" /\
    Inputs[17].queryDate = "2026-12-21" /\ Inputs[17].queryDay > 20261201 /\
    Inputs[17].sourceDate = DmsOffer.sourceDate /\ DmsQuoteFields(Inputs[17]) /\
    Outcome(Inputs[17]) = "priced"
AdverseSkuMismatchRejected == ~DmsQuoteFields(Inputs[18]) /\ Outcome(Inputs[18]) = "missing-rate"
AdverseDimensionMismatchRejected == ~DmsQuoteFields(Inputs[19]) /\ Outcome(Inputs[19]) = "missing-rate"

====
\* Parent module list ends in trailing blank line: mirrors sibling aio16 module.
