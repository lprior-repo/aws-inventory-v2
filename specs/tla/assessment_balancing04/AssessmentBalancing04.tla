---- MODULE AssessmentBalancing04 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "failure-adjacent", "interval-buckets", "edge", "missing", "conflict", "scope-provenance-kind",
    "identity-nomatch-forward", "identity-nomatch-reverse",
    "identity-unknown-forward", "identity-unknown-reverse", "identity-conflict-request"}
ASSUME Scenario \in Scenarios

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

OrphanID == "orphaned-classic-balancer"
OffhoursID == "nonproduction-off-hours-lb"
IDs == {OrphanID, OffhoursID}
NoAmount == -1
NoAuthority == "catalog-unavailable"
CallerMintedRate == "caller-rate-unverified"
OrphanLookback == 14
OffhoursLookback == 30
OffhoursThreshold == 10

Interval(present, complete, elapsed, buckets) ==
    [present |-> present, complete |-> complete, elapsed |-> elapsed, buckets |-> buckets]
ExpectedBuckets(id) == IF id = OrphanID THEN 14 * 24 ELSE 30 * 8
ExpectedLookback(id) == IF id = OrphanID THEN OrphanLookback ELSE OffhoursLookback
ExpectedSource(id) == IF id = OrphanID THEN "classic+cw" ELSE "alb+cw"
ExpectedKind(id) == IF id = OrphanID THEN "classic" ELSE "application"

IntervalReason(input) ==
    IF ~input.interval.present THEN "missing-interval"
    ELSE IF ~input.interval.complete THEN "incomplete-interval"
    ELSE IF input.interval.elapsed # ExpectedLookback(input.id)
         \/ input.interval.buckets # ExpectedBuckets(input.id) THEN "wrong-lookback"
    ELSE "none"

IntervalBoundQuoteReason(input) ==
    IF input.quote = "priced" /\
       (IntervalReason(input) # "none" \/ input.price_hours # input.interval.buckets)
    THEN "invalid-price-interval"
    ELSE "none"

Input(id, subject, evidence, interval, requests, offhours_requests, targets, environment, source, kind, provenance, dependency, offhours, active, protection, retention, price_hours, quote, amount) ==
    [id |-> id, subject |-> subject, evidence |-> evidence, interval |-> interval,
     requests |-> requests, off_hours_total_requests_across_hourly_buckets_scaled_1e10 |-> offhours_requests,
     targets |-> targets, environment |-> environment, source |-> source,
     kind |-> kind, provenance |-> provenance, dependency |-> dependency,
     offhours |-> offhours, active |-> active, protection |-> protection,
     retention |-> retention, price_hours |-> price_hours, quote |-> quote,
     amount |-> amount]

OrphanValid == Input(OrphanID, "classic-a", "evidence-a",
    Interval(TRUE, TRUE, OrphanLookback, 14 * 24), 0, 0, 0, "nonproduction",
    "classic+cw", "classic", "classic+cw", "complete", "yes", FALSE, "none", "none", 2, CallerMintedRate, NoAmount)
OrphanDuplicate == OrphanValid
OrphanMissingInterval == Input(OrphanID, "classic-missing", "evidence-missing",
    Interval(FALSE, FALSE, 0, 0), 0, 0, 0, "nonproduction",
    "classic+cw", "classic", "classic+cw", "complete", "yes", FALSE, "none", "none", 2, NoAuthority, NoAmount)
OffhoursValid == Input(OffhoursID, "app-a", "evidence-b",
    Interval(TRUE, TRUE, OffhoursLookback, 30 * 8), 5, 5 * (30 * 8), 2, "nonproduction",
    "alb+cw", "application", "lb+cw", "complete", "yes", FALSE, "none", "none", 2, CallerMintedRate, NoAmount)
OffhoursOtherRequests == [OffhoursValid EXCEPT !.requests = 6]
OffhoursActive == Input(OffhoursID, "app-a", "evidence-b",
    Interval(TRUE, TRUE, OffhoursLookback, 30 * 8), 5, 5 * (30 * 8), 2, "nonproduction",
    "alb+cw", "application", "lb+cw", "complete", "yes", TRUE, "none", "none", 2, NoAuthority, NoAmount)
OffhoursActiveDistinct == [OffhoursActive EXCEPT !.subject = "app-active", !.evidence = "evidence-active"]
OffhoursWrongBuckets == [OffhoursValid EXCEPT !.subject = "app-wrong-buckets",
    !.evidence = "evidence-wrong-buckets", !.interval.buckets = 30 * 8 - 1]
OffhoursWrongPriceHours == [OffhoursValid EXCEPT
    !.quote = "priced", !.price_hours = 30 * 8 - 1]
OffhoursWrongBucketsPriced == [OffhoursWrongBuckets EXCEPT
    !.quote = "priced", !.price_hours = 30 * 8 - 1]
OffhoursOverallAboveOffhoursLow == [OffhoursValid EXCEPT
    !.subject = "app-overall-above", !.evidence = "evidence-overall-above",
    !.requests = OffhoursThreshold + 1,
    !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = OffhoursThreshold * ExpectedBuckets(OffhoursID)]
OffhoursAggregateAbove == [OffhoursValid EXCEPT
    !.subject = "app-aggregate-above", !.evidence = "evidence-aggregate-above",
    !.requests = 1000, !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = 1000 * ExpectedBuckets(OffhoursID)]
OffhoursBucketAboveShortInterval == [OffhoursValid EXCEPT
    !.subject = "app-bucket-above", !.evidence = "evidence-bucket-above",
    !.interval.buckets = 30 * 8 - 1,
    !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = (OffhoursThreshold + 1) * (30 * 8 - 1)]
SameIdentityUnknown == [OffhoursValid EXCEPT !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = -1]
OffhoursExact == [OffhoursValid EXCEPT !.subject = "app-exact", !.evidence = "evidence-exact",
    !.requests = OffhoursThreshold, !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = OffhoursThreshold * ExpectedBuckets(OffhoursID)]
OffhoursBelow == [OffhoursValid EXCEPT !.subject = "app-below", !.evidence = "evidence-below",
    !.requests = OffhoursThreshold - 1, !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = (OffhoursThreshold - 1) * ExpectedBuckets(OffhoursID)]
OffhoursAbove == [OffhoursValid EXCEPT !.subject = "app-above", !.evidence = "evidence-above",
    !.requests = OffhoursThreshold + 1, !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = (OffhoursThreshold + 1) * ExpectedBuckets(OffhoursID)]
OffhoursProtected == [OffhoursValid EXCEPT !.subject = "app-protected",
    !.evidence = "evidence-protected", !.protection = "enabled"]
OffhoursRetained == [OffhoursValid EXCEPT !.subject = "app-retained",
    !.evidence = "evidence-retained", !.retention = "enabled"]
OffhoursMissingOffhours == [OffhoursValid EXCEPT !.subject = "app-missing-offhours",
    !.evidence = "evidence-missing-offhours", !.offhours = "unknown"]
OffhoursMissingRequests == [OffhoursValid EXCEPT !.subject = "app-missing-requests",
    !.evidence = "evidence-missing-requests", !.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = -1]
OrphanUnknownSource == [OrphanValid EXCEPT !.subject = "classic-unknown-source",
    !.evidence = "evidence-unknown-source", !.source = "unknown"]
OffhoursUnknownSource == [OffhoursValid EXCEPT !.subject = "app-unknown-source",
    !.evidence = "evidence-unknown-source", !.source = "unknown"]
OrphanMissingDependency == [OrphanValid EXCEPT !.subject = "classic-missing-dependency",
    !.evidence = "evidence-missing-dependency", !.dependency = "unknown"]
OrphanPartialDependency == [OrphanValid EXCEPT !.subject = "classic-partial-dependency",
    !.evidence = "evidence-partial-dependency", !.dependency = "partial"]
OffhoursMissingDependency == [OffhoursValid EXCEPT !.subject = "app-missing-dependency",
    !.evidence = "evidence-missing-dependency", !.dependency = "unknown"]
OffhoursPartialDependency == [OffhoursValid EXCEPT !.subject = "app-partial-dependency",
    !.evidence = "evidence-partial-dependency", !.dependency = "partial"]
OrphanWrongProvenance == [OrphanValid EXCEPT !.subject = "classic-wrong-provenance",
    !.evidence = "evidence-wrong-provenance", !.provenance = "lb+cw"]
OffhoursWrongProvenance == [OffhoursValid EXCEPT !.subject = "app-wrong-provenance",
    !.evidence = "evidence-wrong-provenance", !.provenance = "classic+cw"]
OrphanWrongKind == [OrphanValid EXCEPT !.subject = "classic-wrong-kind",
    !.evidence = "evidence-wrong-kind", !.kind = "application"]
OffhoursWrongKind == [OffhoursValid EXCEPT !.subject = "app-wrong-kind",
    !.evidence = "evidence-wrong-kind", !.kind = "classic"]
OrphanActive == [OrphanValid EXCEPT !.subject = "classic-active",
    !.evidence = "evidence-active", !.active = TRUE]
OrphanMissingKind == [OrphanValid EXCEPT !.subject = "classic-missing-kind",
    !.evidence = "evidence-missing-kind", !.kind = "unknown"]
OffhoursMissingKind == [OffhoursValid EXCEPT !.subject = "app-missing-kind",
    !.evidence = "evidence-missing-kind", !.kind = "unknown"]
OrphanMissingProvenance == [OrphanValid EXCEPT !.subject = "classic-missing-provenance",
    !.evidence = "evidence-missing-provenance", !.provenance = "unknown"]
OffhoursMissingProvenance == [OffhoursValid EXCEPT !.subject = "app-missing-provenance",
    !.evidence = "evidence-missing-provenance", !.provenance = "unknown"]
CrossOrphan == [OrphanValid EXCEPT !.subject = "shared", !.evidence = "shared-evidence"]
CrossOffhours == [OffhoursValid EXCEPT !.subject = "shared-other", !.evidence = "shared-evidence"]

AllInputs == {OrphanValid, OrphanMissingInterval, OffhoursValid, OffhoursActive,
    OffhoursExact, OffhoursBelow, OffhoursAbove, OffhoursProtected, OffhoursRetained,
    OffhoursMissingOffhours, OffhoursMissingRequests, OffhoursActiveDistinct,
    OffhoursWrongBuckets, OffhoursWrongPriceHours, OffhoursWrongBucketsPriced,
    OffhoursOverallAboveOffhoursLow, OffhoursAggregateAbove, OffhoursBucketAboveShortInterval,
    OrphanUnknownSource,
    OffhoursUnknownSource, CrossOrphan, CrossOffhours, SameIdentityUnknown,
    OffhoursOtherRequests, OrphanMissingDependency, OrphanPartialDependency, OffhoursMissingDependency,
    OffhoursPartialDependency, OrphanWrongProvenance, OffhoursWrongProvenance,
    OrphanWrongKind, OffhoursWrongKind, OrphanMissingKind, OffhoursMissingKind, OrphanMissingProvenance, OffhoursMissingProvenance,
    OrphanActive}

Calls ==
    CASE Scenario = "happy" -> <<OrphanValid, OrphanDuplicate, OffhoursValid>>
      [] Scenario = "failure" -> <<OrphanValid, OrphanMissingInterval, OffhoursActive>>
      [] Scenario = "failure-adjacent" -> <<OffhoursValid, OffhoursActiveDistinct>>
      [] Scenario = "interval-buckets" -> <<OffhoursValid, OffhoursWrongBuckets>>
      [] Scenario = "edge" -> <<OffhoursExact, OffhoursBelow, OffhoursAbove, OffhoursProtected, OffhoursRetained>>
      [] Scenario = "missing" -> <<OffhoursMissingOffhours, OffhoursMissingRequests,
           OrphanUnknownSource, OffhoursUnknownSource>>
      [] Scenario = "scope-provenance-kind" -> <<OrphanMissingDependency, OrphanPartialDependency,
           OffhoursMissingDependency, OffhoursPartialDependency, OrphanWrongProvenance,
           OffhoursWrongProvenance,            OrphanWrongKind, OffhoursWrongKind, OrphanMissingProvenance, OffhoursMissingProvenance,
           OrphanMissingKind, OffhoursMissingKind, OrphanActive>>
      [] Scenario = "conflict" -> <<CrossOrphan, CrossOffhours>>
      [] Scenario = "identity-nomatch-forward" -> <<OffhoursValid, OffhoursActive>>
      [] Scenario = "identity-nomatch-reverse" -> <<OffhoursActive, OffhoursValid>>
      [] Scenario = "identity-unknown-forward" -> <<OffhoursValid, SameIdentityUnknown>>
      [] Scenario = "identity-unknown-reverse" -> <<SameIdentityUnknown, OffhoursValid>>
      [] Scenario = "identity-conflict-request" -> <<OffhoursValid, OffhoursOtherRequests>>
CallLimit == Len(Calls)

RequiredUnknown(input) ==
    IF input.subject = "" THEN "missing-subject"
    ELSE IF input.evidence = "" THEN "missing-evidence"
    ELSE IF input.source = "unknown" THEN "missing-source"
    ELSE IF input.kind = "unknown" THEN "missing-kind"
    ELSE IF input.provenance = "unknown" THEN "missing-provenance"
    ELSE IF input.provenance # (IF input.id = OrphanID THEN "classic+cw" ELSE "lb+cw") THEN "conflicting-provenance"
    ELSE IF input.dependency = "unknown" THEN "missing-dependency-scope"
    ELSE IF input.dependency = "partial" THEN "incomplete-dependency-scope"
    ELSE IF IntervalReason(input) = "missing-interval" THEN "missing-interval"
    ELSE IF IntervalReason(input) = "incomplete-interval" THEN "incomplete-interval"
    ELSE IF input.requests < 0 THEN "missing-or-invalid-requests"
    ELSE IF input.id = OffhoursID /\ input.offhours = "unknown" THEN "missing-off-hours"
    ELSE IF input.id = OffhoursID /\ input.off_hours_total_requests_across_hourly_buckets_scaled_1e10 < 0 THEN "missing-off-hours-requests"
    ELSE IF input.protection = "unknown" THEN "unknown-protection"
    ELSE IF input.retention = "unknown" THEN "unknown-retention"
    ELSE "none"

NoMatchReason(input) ==
    IF input.source # (IF input.id = OrphanID THEN "classic+cw" ELSE "alb+cw") THEN "wrong-source"
    ELSE IF input.kind # (IF input.id = OrphanID THEN "classic" ELSE "application")
         /\ ~(input.id = OffhoursID /\ input.kind = "network") THEN "wrong-kind"
    ELSE IF IntervalReason(input) = "wrong-lookback" THEN "wrong-lookback"
    ELSE IF input.id = OffhoursID /\ input.environment # "nonproduction" THEN "wrong-environment"
    ELSE IF input.active THEN "active-counterexample"
    ELSE IF input.id = OrphanID /\ input.targets > 0 THEN "active-targets"
    ELSE IF input.id = OrphanID /\ input.requests > 0 THEN "above-threshold"
    ELSE IF input.id = OffhoursID /\ input.offhours = "no" THEN "not-off-hours"
    ELSE IF input.id = OffhoursID /\ input.off_hours_total_requests_across_hourly_buckets_scaled_1e10 > OffhoursThreshold * input.interval.buckets THEN "above-threshold"
    ELSE "none"

Signal(input) ==
    IF RequiredUnknown(input) # "none" THEN "unknown"
    ELSE IF NoMatchReason(input) # "none" THEN "no-match"
    ELSE IF input.protection = "enabled" \/ input.retention = "enabled" THEN "blocked"
    ELSE IF input.quote = "missing" \/ input.quote = "unknown" THEN "unknown"
    ELSE IF IntervalBoundQuoteReason(input) # "none" THEN "unknown"
    ELSE "match"

Decision(input) ==
    IF Signal(input) = "unknown" THEN "unknown"
    ELSE IF Signal(input) = "no-match" THEN "no-match"
    ELSE IF Signal(input) = "blocked" THEN "blocked"
    ELSE IF input.price_hours = -1 THEN "unknown"
    ELSE IF input.price_hours < -1 THEN "unknown"
    ELSE IF input.quote = "unpriced" THEN "unpriced"
    ELSE IF input.quote = NoAuthority \/ input.quote = CallerMintedRate THEN "unpriced"
    ELSE IF IntervalBoundQuoteReason(input) # "none" THEN "unknown"
    ELSE IF input.amount < 0 THEN "unknown"
    ELSE "priced"

IdentityConflict(input) ==
    Scenario \in {"identity-nomatch-forward", "identity-nomatch-reverse", "identity-unknown-forward", "identity-unknown-reverse", "identity-conflict-request"} /\
    input.id \in IDs /\
    input.subject # "" /\
    \E index \in 1..Len(Calls) :
        Calls[index].id = input.id /\
        Calls[index].subject = input.subject /\
        (Calls[index] # input \/ Scenario = "identity-conflict-request")


SharedEvidenceConflict(input) ==
    input.subject # "" /\ input.evidence # "" /\
    \E index \in 1..Len(Calls) :
        Calls[index].evidence = input.evidence /\
        (Calls[index].id # input.id \/ Calls[index].subject # input.subject \/
         Scenario = "identity-conflict-request" /\
         Calls[index].requests # input.requests)

Outcome(input) ==
    IF IdentityConflict(input) THEN "unknown"
    ELSE IF SharedEvidenceConflict(input) THEN "unknown"
    ELSE IF Decision(input) \notin {"priced", "unpriced", "blocked"} THEN Decision(input)
    ELSE Decision(input)

Remediation(input) ==
    IF Outcome(input) = "priced" \/ Outcome(input) = "unpriced"
    THEN IF input.id = OrphanID THEN "confirm-ownership-then-remove"
         ELSE "confirm-schedule-then-stop"
    ELSE "none"

Result(input) ==
    [id |-> input.id, subject |-> input.subject, evidence |-> input.evidence,
     decision |-> Outcome(input), amount |-> IF Outcome(input) = "priced" THEN input.amount ELSE NoAmount,
     price_reason |-> IF Outcome(input) = "unpriced" THEN "rate-not-resolved" ELSE "none",
     item |-> Outcome(input) \in {"priced", "unpriced", "blocked"},
     remediation |-> Remediation(input), input |-> input]

NoResult == [id |-> "", subject |-> "", evidence |-> "", decision |-> "none",
    amount |-> NoAmount, price_reason |-> "none", item |-> FALSE, remediation |-> "none", input |-> OrphanValid]

PublicSafetyResult(result) == result.decision # "none" => result
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = NoAmount

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN LET grouped == \E index \in 1..Len(history) :
            history[index].input = Calls[call] \/
            (Calls[call].subject # "" /\
             history[index].input.id = Calls[call].id /\
             history[index].input.subject = Calls[call].subject)
          IN LET nextHistory == IF grouped THEN history ELSE Append(history, result)
             IN /\ public_result' = result
                /\ consumer_result' = result
                /\ history' = nextHistory
                /\ publication' = IF result.decision = "priced" THEN result.amount ELSE NoAmount
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication = NoAmount

CallerMintedRateDoesNotPublish ==
    /\ NoAuthority = "catalog-unavailable"
    /\ OrphanValid.quote = CallerMintedRate
    /\ OffhoursValid.quote = CallerMintedRate
    /\ Decision(OrphanValid) = "unpriced"
    /\ Decision(OffhoursValid) = "unpriced"
    /\ Result(OrphanValid).amount = NoAmount
    /\ Result(OffhoursValid).amount = NoAmount
    /\ Result(OrphanValid).price_reason = "rate-not-resolved"
    /\ Result(OffhoursValid).price_reason = "rate-not-resolved"

NoCallerRateSavings ==
    /\ \A input \in AllInputs : input.quote = CallerMintedRate =>
        /\ Decision(input) = "unpriced"
        /\ Result(input).amount = NoAmount
    /\ CallerMintedRateDoesNotPublish
    /\ publication = NoAmount

StablePolicyTable ==
    /\ OrphanID # OffhoursID
    /\ OrphanLookback = 14
    /\ OffhoursLookback = 30
    /\ OffhoursThreshold = 10
    /\ (public_result = NoResult \/ public_result.id \in IDs)

UnpricedHasNoSavings ==
    /\ \A input \in AllInputs :
        Result(input).decision = "unpriced" =>
            /\ Result(input).amount = NoAmount
    /\ (public_result.decision = "unpriced" =>
        /\ publication = NoAmount
        /\ public_result.amount = NoAmount
        /\ public_result.price_reason = "rate-not-resolved"
        /\ public_result.item)

UnknownAndNoMatchHaveNoSavings ==
    /\ (public_result.decision = "none" =>
        /\ public_result.amount = NoAmount
        /\ ~public_result.item
        /\ public_result.remediation = "none")
    /\ (public_result.decision = "none" => public_result = NoResult)
    /\ (public_result.decision = "none" =>
        /\ consumer_result.decision = "none"
        /\ publication = NoAmount)
    /\ ((IF phase = "done" THEN call ELSE call - 1) = 0 => public_result = NoResult)
    /\ ((IF phase = "done" THEN call ELSE call - 1) > 0 =>
        public_result = Result(Calls[IF phase = "done" THEN call ELSE call - 1]))
    /\ \A input \in AllInputs :
        Result(input).decision \in {"unknown", "no-match"} =>
            /\ Result(input).amount = NoAmount
            /\ ~Result(input).item
            /\ Result(input).remediation = "none"
    /\ \A input \in AllInputs : (input.active /\ ~IdentityConflict(input)) =>
        /\ Result(input).decision = "no-match"
        /\ Result(input).amount = NoAmount
        /\ ~Result(input).item
    /\ (public_result.decision \in {"unknown", "no-match"} => publication = NoAmount)
    /\ (public_result.decision = "no-match" /\ public_result.input.active =>
        /\ ~IdentityConflict(public_result.input)
        /\ public_result.amount = NoAmount
        /\ ~public_result.item)

ValidQuoteIntervalRequiresExactBuckets ==
    /\ IntervalReason(OffhoursValid) = "none"
    /\ Decision(OffhoursWrongPriceHours) = "unknown"
    /\ Result(OffhoursWrongPriceHours).decision = "unknown"
    /\ Result(OffhoursWrongPriceHours).amount = NoAmount
    /\ ~Result(OffhoursWrongPriceHours).item
    /\ Result(OffhoursWrongPriceHours).remediation = "none"

BoundQuoteMatchesInterval ==
    /\ \A input \in AllInputs : input.quote = "priced" =>
        IntervalBoundQuoteReason(input) = "none"
    /\ Decision(OffhoursWrongPriceHours) = "unknown"
    /\ Result(OffhoursWrongPriceHours).decision = "unknown"
    /\ Result(OffhoursWrongPriceHours).amount = NoAmount
    /\ ~Result(OffhoursWrongPriceHours).item
    /\ Result(OffhoursWrongPriceHours).remediation = "none"
    /\ Decision(OffhoursWrongBucketsPriced) = "no-match"
    /\ Result(OffhoursWrongBucketsPriced).decision = "no-match"
    /\ Result(OffhoursWrongBucketsPriced).amount = NoAmount
    /\ ~Result(OffhoursWrongBucketsPriced).item
    /\ Result(OffhoursWrongBucketsPriced).remediation = "none"
    /\ Decision(OffhoursWrongBuckets) = "no-match"
    /\ Result(OffhoursWrongBuckets).decision = "no-match"
    /\ Result(OffhoursWrongBuckets).amount = NoAmount
    /\ ~Result(OffhoursWrongBuckets).item
    /\ Result(OffhoursWrongBuckets).remediation = "none"
    /\ Outcome(OffhoursActive) = "no-match"
    /\ Outcome(SameIdentityUnknown) = "unknown"
    /\ Outcome(OffhoursValid) = "unknown"

CallerRateAuthorityBoundary ==
    \A input \in AllInputs :
        input.quote = CallerMintedRate =>
            /\ Decision(input) = "unpriced"
            /\ Result(input).decision = "unpriced"
            /\ Result(input).amount = NoAmount

PricedRequiresProvenQuantity ==
    /\ \A input \in AllInputs :
        Result(input).decision = "priced" =>
            /\ input.quote = "priced"
            /\ input.price_hours >= 0
            /\ Result(input).amount = input.amount
            /\ Result(input).amount >= 0
    /\ (public_result.decision = "priced" =>
        /\ public_result.amount = public_result.input.amount
        /\ public_result.input.price_hours >= 0)
    /\ (public_result.decision = "unpriced" => public_result.amount = NoAmount)
    /\ (public_result.decision \in {"unknown", "no-match"} =>
        /\ public_result.amount = NoAmount
        /\ ~public_result.item
        /\ public_result.remediation = "none")

OffhoursMetricIsBound ==
    /\ Decision(OffhoursAggregateAbove) = "no-match"
    /\ Result(OffhoursAggregateAbove).decision = "no-match"
    /\ Decision(OffhoursBucketAboveShortInterval) = "no-match"
    /\ Result(OffhoursBucketAboveShortInterval).decision = "no-match"
    /\ OffhoursOverallAboveOffhoursLow.requests > OffhoursThreshold
    /\ OffhoursAggregateAbove.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = 1000 * ExpectedBuckets(OffhoursID)
    /\ OffhoursAggregateAbove.off_hours_total_requests_across_hourly_buckets_scaled_1e10 > OffhoursThreshold * ExpectedBuckets(OffhoursID)
    /\ OffhoursBucketAboveShortInterval.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = (OffhoursThreshold + 1) * (30 * 8 - 1)
    /\ OffhoursBucketAboveShortInterval.off_hours_total_requests_across_hourly_buckets_scaled_1e10 > OffhoursThreshold * OffhoursBucketAboveShortInterval.interval.buckets
    /\ OffhoursValid.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = 5 * ExpectedBuckets(OffhoursID)
    /\ OffhoursValid.off_hours_total_requests_across_hourly_buckets_scaled_1e10 <= OffhoursThreshold * OffhoursValid.interval.buckets
    /\ Decision(OffhoursWrongBuckets) = "no-match"
    /\ Result(OffhoursWrongBuckets).decision = "no-match"
    /\ OffhoursOverallAboveOffhoursLow.off_hours_total_requests_across_hourly_buckets_scaled_1e10 <= OffhoursThreshold * ExpectedBuckets(OffhoursID)
    /\ Decision(OffhoursOverallAboveOffhoursLow) = "unpriced"
    /\ Result(OffhoursOverallAboveOffhoursLow).decision = "unpriced"
    /\ Result(OffhoursOverallAboveOffhoursLow).amount = NoAmount
    /\ Result(OffhoursOverallAboveOffhoursLow).price_reason = "rate-not-resolved"
    /\ IntervalReason(OffhoursWrongBuckets) = "wrong-lookback"
    /\ NoMatchReason(OffhoursWrongBuckets) = "wrong-lookback"
    /\ Decision(OffhoursWrongBuckets) = "no-match"
    /\ Result(OffhoursWrongBuckets).amount = NoAmount
    /\ Result(OffhoursWrongBuckets).decision = "no-match"
    /\ ~Result(OffhoursWrongBuckets).item
    /\ (public_result.input = OffhoursWrongBuckets =>
        /\ public_result.decision = "no-match"
        /\ public_result.amount = NoAmount
        /\ ~public_result.item)

ThresholdEitherSide ==
    /\ Result(OffhoursBelow).decision = "unpriced"
    /\ Result(OffhoursExact).decision = "unpriced"
    /\ Result(OffhoursExact).input.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = OffhoursThreshold * ExpectedBuckets(OffhoursID)
    /\ Result(OffhoursAbove).decision = "no-match"
    /\ Result(OffhoursAbove).amount = NoAmount
    /\ (public_result.input = OffhoursExact =>
        /\ public_result.decision = "unpriced"
        /\ public_result.input.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = OffhoursThreshold * ExpectedBuckets(OffhoursID))
    /\ (public_result.input = OffhoursBelow => public_result.decision = "unpriced")
    /\ (public_result.input = OffhoursAbove =>
        /\ public_result.decision = "no-match"
        /\ public_result.amount = NoAmount)

ProtectionBlocksCleanup ==
    /\ Result(OffhoursProtected).decision = "blocked"
    /\ Result(OffhoursProtected).amount = NoAmount
    /\ Result(OffhoursProtected).remediation = "none"
    /\ (public_result.input = OffhoursProtected =>
        /\ public_result.decision = "blocked"
        /\ public_result.amount = NoAmount
        /\ public_result.remediation = "none")

RetentionBlocksCleanup ==
    /\ Result(OffhoursRetained).decision = "blocked"
    /\ Result(OffhoursRetained).amount = NoAmount
    /\ Result(OffhoursRetained).remediation = "none"
    /\ (public_result.input = OffhoursRetained =>
        /\ public_result.decision = "blocked"
        /\ public_result.amount = NoAmount
        /\ public_result.remediation = "none")

MissingEvidenceIsUnknown ==
    /\ \A input \in {OffhoursMissingOffhours, OffhoursMissingRequests,
         OrphanUnknownSource, OffhoursUnknownSource,
         OrphanMissingDependency, OrphanPartialDependency,
         OffhoursMissingDependency, OffhoursPartialDependency} :
        /\ Result(input).decision = "unknown"
        /\ Result(input).amount = NoAmount
        /\ ~Result(input).item
    /\ (public_result.input \in {OffhoursMissingOffhours, OffhoursMissingRequests,
         OrphanUnknownSource, OffhoursUnknownSource,
         OrphanMissingDependency, OrphanPartialDependency,
         OffhoursMissingDependency, OffhoursPartialDependency} =>
        /\ public_result.decision = "unknown"
        /\ public_result.amount = NoAmount
        /\ ~public_result.item)

WrongProvenanceAndKindRejected ==
    /\ \A input \in {OrphanWrongProvenance, OffhoursWrongProvenance,
         OrphanWrongKind, OffhoursWrongKind} :
        /\ Result(input).decision = "unknown" \/ Result(input).decision = "no-match"
        /\ Result(input).amount = NoAmount
        /\ ~Result(input).item
    /\ (public_result.input \in {OrphanWrongProvenance, OffhoursWrongProvenance,
         OrphanWrongKind, OffhoursWrongKind} =>
        /\ public_result.decision = "unknown" \/ public_result.decision = "no-match"
        /\ public_result.amount = NoAmount
        /\ ~public_result.item)

MissingProvenanceAndKindAreUnknown ==
    /\ \A input \in {OrphanMissingProvenance, OffhoursMissingProvenance,
         OrphanMissingKind, OffhoursMissingKind} :
        /\ Result(input).decision = "unknown"
        /\ Result(input).amount = NoAmount
        /\ ~Result(input).item
    /\ (public_result.input \in {OrphanMissingProvenance, OffhoursMissingProvenance,
         OrphanMissingKind, OffhoursMissingKind} =>
        /\ public_result.decision = "unknown"
        /\ public_result.amount = NoAmount
        /\ ~public_result.item)

SharedEvidenceConflictHasNoSavings ==
    /\ Decision(CrossOrphan) = "unpriced"
    /\ Decision(CrossOffhours) = "unpriced"
    /\ (Scenario = "conflict" =>
        \A input \in {CrossOrphan, CrossOffhours} :
            /\ Result(input).decision = "unknown"
            /\ Result(input).amount = NoAmount
            /\ ~Result(input).item
            /\ Result(input).remediation = "none")
    /\ (Scenario = "conflict" /\ public_result.input \in {CrossOrphan, CrossOffhours} =>
        /\ public_result.decision = "unknown"
        /\ public_result.amount = NoAmount
        /\ ~public_result.item
        /\ public_result.remediation = "none")

IdentityScenarios == {"identity-nomatch-forward", "identity-nomatch-reverse",
    "identity-unknown-forward", "identity-unknown-reverse", "identity-conflict-request"}
IdentityPolicyStable ==
    /\ Decision(OffhoursValid) = "unpriced"
    /\ Decision(OffhoursActive) = "no-match"
    /\ Decision(SameIdentityUnknown) = "unknown"


IdentityConflictHasNoSavings ==
    /\ Decision(OffhoursValid) = "unpriced"
    /\ Decision(OffhoursActive) = "no-match"
    /\ Decision(SameIdentityUnknown) = "unknown"
    /\ (Scenario \in IdentityScenarios =>
        /\ Outcome(OffhoursValid) = "unknown"
        /\ Outcome(SameIdentityUnknown) = "unknown"
        /\ Result(OffhoursValid).decision = "unknown"
        /\ Result(OffhoursValid).amount = NoAmount
        /\ ~Result(OffhoursValid).item
        /\ Result(OffhoursValid).remediation = "none"
        /\ Result(SameIdentityUnknown).decision = "unknown"
        /\ Result(SameIdentityUnknown).amount = NoAmount
        /\ ~Result(SameIdentityUnknown).item
        /\ Result(SameIdentityUnknown).remediation = "none")

IdentityConflictRejectsWholeIdentityGroup ==
    /\ Outcome(OffhoursActive) = IF Scenario \in {"identity-nomatch-forward", "identity-nomatch-reverse"} THEN "unknown" ELSE "no-match"
    /\ Outcome(SameIdentityUnknown) = IF Scenario \in {"identity-unknown-forward", "identity-unknown-reverse"} THEN "unknown" ELSE Decision(SameIdentityUnknown)
    /\ Outcome(OffhoursValid) = IF Scenario \in IdentityScenarios THEN "unknown" ELSE "unpriced"

IdentityConflictRequestSafety ==
    /\ (Scenario = "identity-conflict-request" =>
        /\ OffhoursValid.id = OffhoursOtherRequests.id
        /\ OffhoursValid.subject = OffhoursOtherRequests.subject
        /\ OffhoursValid.requests # OffhoursOtherRequests.requests
        /\ Decision(OffhoursOtherRequests) = "unpriced"
        /\ Outcome(OffhoursValid) = "unknown"
        /\ Outcome(OffhoursOtherRequests) = "unknown"
        /\ Result(OffhoursValid).amount = NoAmount
        /\ ~Result(OffhoursValid).item
        /\ Result(OffhoursOtherRequests).amount = NoAmount
        /\ ~Result(OffhoursOtherRequests).item
        /\ (public_result.input \in {OffhoursValid, OffhoursOtherRequests} =>
            /\ public_result.decision = "unknown"
            /\ public_result.amount = NoAmount
            /\ ~public_result.item))


IdentityConflictRequestWitness ==
    /\ Scenario = "identity-conflict-request"
    /\ OffhoursValid.id = OffhoursOtherRequests.id
    /\ OffhoursValid.subject = OffhoursOtherRequests.subject
    /\ OffhoursValid.requests # OffhoursOtherRequests.requests
    /\ Outcome(OffhoursValid) = "unknown"
    /\ Outcome(OffhoursOtherRequests) = "unknown"
    /\ Result(OffhoursValid).decision = "unknown"
    /\ Result(OffhoursValid).amount = NoAmount
    /\ ~Result(OffhoursValid).item
    /\ Result(OffhoursOtherRequests).decision = "unknown"
    /\ Result(OffhoursOtherRequests).amount = NoAmount
    /\ ~Result(OffhoursOtherRequests).item
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1].input.id = OffhoursValid.id
    /\ history[1].input.subject = OffhoursValid.subject
    /\ history[1].input.decision = "unknown"
    /\ history[1].amount = NoAmount
    /\ ~history[1].item
    /\ call = 2
    /\ Len(Calls) = 2
    /\ public_result.input = OffhoursOtherRequests
    /\ consumer_result = public_result
    /\ public_result.decision = "unknown"
    /\ public_result.amount = NoAmount
    /\ ~public_result.item
    /\ UniquePricedTotal(history) = 0
    /\ AllCallPricedTotal = 0
    /\ publication = NoAmount

HistoryMatchesCalls ==
    /\ Len(history) <= (IF phase = "done" THEN call ELSE call - 1)
    /\ ((IF phase = "done" THEN call ELSE call - 1) = 0 => /\ Len(history) = 0
                             /\ public_result = NoResult)
    /\ ((IF phase = "done" THEN call ELSE call - 1) > 0 =>
         /\ public_result = Result(Calls[IF phase = "done" THEN call ELSE call - 1])
         /\ consumer_result = public_result)
    /\ \A index \in 1..Len(history) :
         \E callIndex \in 1..(IF phase = "done" THEN call ELSE call - 1) : history[index] = Result(Calls[callIndex])
    /\ \A first \in 1..Len(history), second \in 1..Len(history) :
         first # second => history[first].input # history[second].input

ConsumerBoundaryMatchesPublic == consumer_result = public_result

NoStaleUnpricedItemAfterRejectedAssessment ==
    /\ NoAuthority = "catalog-unavailable"
    /\ CallerMintedRate = "caller-rate-unverified"
    /\ \A input \in AllInputs : Result(input).decision # "priced"
    /\ publication = NoAmount
    /\ (public_result.decision \in {"unknown", "no-match"} =>
        /\ ~public_result.item
        /\ public_result.amount = NoAmount
        /\ public_result.remediation = "none")
    /\ (Scenario = "edge" /\ public_result.input = OffhoursAbove =>
        /\ public_result.decision = "no-match"
        /\ ~public_result.item
        /\ public_result.amount = NoAmount
        /\ public_result.remediation = "none"
        /\ \E index \in 1..Len(history) :
            history[index].decision = "unpriced" /\ history[index].item)
    /\ (Scenario = "edge" => publication = NoAmount)

RECURSIVE SeenBefore(_, _, _, _)
SeenBefore(results, id, subject, current) ==
    IF current = 0 THEN FALSE
    ELSE IF results[current].item /\ results[current].id = id /\ results[current].subject = subject
         THEN TRUE
         ELSE SeenBefore(results, id, subject, current - 1)

RECURSIVE UniquePricedTotalFrom(_, _)
UniquePricedTotalFrom(results, index) ==
    IF index = 0 THEN 0
    ELSE LET result == results[index]
         IN (IF result.decision = "priced" /\
                   ~SeenBefore(results, result.id, result.subject, index - 1)
             THEN result.amount ELSE 0) + UniquePricedTotalFrom(results, index - 1)

UniquePricedTotal(results) == UniquePricedTotalFrom(results, Len(results))

RECURSIVE AllPricedTotalFrom(_, _)
AllPricedTotalFrom(results, index) ==
    IF index = 0 THEN 0
    ELSE (IF results[index].decision = "priced" THEN results[index].amount ELSE 0)
         + AllPricedTotalFrom(results, index - 1)

RECURSIVE AllCallPricedTotalFrom(_)
AllCallPricedTotalFrom(index) ==
    IF index = 0 THEN 0
    ELSE (IF Result(Calls[index]).decision = "priced"
          THEN Result(Calls[index]).amount ELSE 0) + AllCallPricedTotalFrom(index - 1)

AllCallPricedTotal == AllCallPricedTotalFrom(Len(Calls))


OneItemPerSubjectAndID ==
    /\ \A first \in 1..Len(history), second \in 1..Len(history) :
         first # second =>
            ~(history[first].item /\ history[second].item /\
              history[first].id = history[second].id /\
              history[first].subject = history[second].subject)


IntervalBucketsRequireExactLookback ==
    /\ Decision(OffhoursValid) = "unpriced"
    /\ Decision(OffhoursWrongBuckets) = "no-match"
    /\ Result(OffhoursWrongBuckets).decision = "no-match"
    /\ Result(OffhoursWrongBuckets).amount = NoAmount
    /\ ~Result(OffhoursWrongBuckets).item
    /\ Result(OffhoursWrongBuckets).remediation = "none"

IntervalBucketsWitness ==
    /\ Scenario = "interval-buckets"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].input = OffhoursValid
    /\ history[1].decision = "unpriced"
    /\ history[1].amount = NoAmount
    /\ history[1].price_reason = "rate-not-resolved"
    /\ history[2].input = OffhoursWrongBuckets
    /\ history[2].decision = "no-match"
    /\ history[2].amount = NoAmount
    /\ ~history[2].item
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = NoAmount

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].id = OrphanID
    /\ history[1].decision = "unpriced"
    /\ history[1].amount = NoAmount
    /\ history[1].price_reason = "rate-not-resolved"
    /\ history[2].id = OffhoursID
    /\ history[2].decision = "unpriced"
    /\ history[2].amount = NoAmount
    /\ history[2].price_reason = "rate-not-resolved"
    /\ UniquePricedTotal(history) = 0
    /\ AllPricedTotalFrom(history, Len(history)) = 0
    /\ AllCallPricedTotal = 0
    /\ consumer_result = history[2]
    /\ publication = NoAmount
FailureAdjacentWitness ==
    /\ Scenario = "failure-adjacent"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].input = OffhoursValid
    /\ history[1].decision = "unpriced"
    /\ history[1].price_reason = "rate-not-resolved"
    /\ history[2].input = OffhoursActiveDistinct
    /\ history[2].decision = "no-match"
    /\ history[2].amount = NoAmount
    /\ ~history[2].item
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = NoAmount

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].decision = "unpriced"
    /\ history[2].decision = "unknown"
    /\ history[2].amount = NoAmount
    /\ history[3].decision = "no-match"
    /\ history[3].input.active
    /\ history[3].amount = NoAmount
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = NoAmount

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ history[1].decision = "unpriced"
    /\ history[2].decision = "unpriced"
    /\ history[3].decision = "no-match"
    /\ history[4].decision = "blocked"
    /\ history[4].remediation = "none"
    /\ history[5].decision = "blocked"
    /\ history[5].remediation = "none"
    /\ consumer_result = history[5]
    /\ publication = NoAmount

ScopeProvenanceKindWitness ==
    /\ Scenario = "scope-provenance-kind"
    /\ phase = "done"
    /\ Len(history) = 13
    /\ \A index \in 1..13 : history[index].decision = "unknown" \/ history[index].decision = "no-match"
    /\ \A index \in 1..13 : history[index].amount = NoAmount /\ ~history[index].item
    /\ history[13].input = OrphanActive
    /\ history[13].decision = "no-match"
    /\ history[13].input.active
    /\ publication = NoAmount

MissingWitness ==
    /\ Scenario = "missing"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ \A index \in 1..4 : history[index].decision = "unknown"
    /\ UniquePricedTotal(history) = 0
    /\ AllCallPricedTotal = 0
    /\ publication = NoAmount

ConflictWitness ==
    /\ Scenario = "conflict"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].decision = "unknown"
    /\ history[2].decision = "unknown"
    /\ UniquePricedTotal(history) = 0
    /\ AllCallPricedTotal = 0
    /\ consumer_result = history[2]
    /\ publication = NoAmount

NotReachedHappy == ~HappyWitness
NotReachedFailureAdjacent == ~FailureAdjacentWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedMissing == ~MissingWitness
NotReachedScopeProvenanceKind == ~ScopeProvenanceKindWitness
NotReachedConflict == ~ConflictWitness
NotReachedIdentityNoMatchForward == ~IdentityNoMatchForwardWitness
NotReachedIdentityNoMatchReverse == ~IdentityNoMatchReverseWitness
NotReachedIdentityUnknownForward == ~IdentityUnknownForwardWitness
NotReachedIdentityUnknownReverse == ~IdentityUnknownReverseWitness

IdentityWitness(first, second) ==
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1].input = first
    /\ history[1].decision = "unknown"
    /\ history[1].amount = NoAmount
    /\ ~history[1].item
    /\ consumer_result.input = second
    /\ consumer_result.decision = "unknown"
    /\ consumer_result.amount = NoAmount
    /\ ~consumer_result.item
    /\ consumer_result.remediation = "none"
    /\ UniquePricedTotal(history) = 0
    /\ AllCallPricedTotal = 0
    /\ publication = NoAmount

IdentityNoMatchForwardWitness ==
    /\ Scenario = "identity-nomatch-forward"
    /\ IdentityWitness(OffhoursValid, OffhoursActive)

IdentityNoMatchReverseWitness ==
    /\ Scenario = "identity-nomatch-reverse"
    /\ IdentityWitness(OffhoursActive, OffhoursValid)

IdentityUnknownForwardWitness ==
    /\ Scenario = "identity-unknown-forward"
    /\ IdentityWitness(OffhoursValid, SameIdentityUnknown)

IdentityUnknownReverseWitness ==
    /\ Scenario = "identity-unknown-reverse"
    /\ IdentityWitness(SameIdentityUnknown, OffhoursValid)

IdentityConflictRequestTraceWitness ==
    /\ Scenario = "identity-conflict-request"
    /\ IdentityConflictRequestWitness
NotReachedIdentityConflictRequest == ~IdentityConflictRequestTraceWitness
