---- MODULE AssessmentWnetwork03 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "negative-tunnel-recovery"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwnetwork03"
ConsumerID == "aws-inventory-v2-aitsavings"
TgwID == "wnetwork03.empty_transit_gateway"
VpnID == "wnetwork03.vpn_sustained_idle"
SeqToSet(sequence) == {sequence[index] : index \in DOMAIN sequence}
IDs == {TgwID, VpnID}
Missing == -1
NoValue == "missing"
NoScope == [account |-> -1, region |-> -1]
NoSeries == [i \in 1..30 |-> [day |-> i - 1, tunnels_up |-> -1, traffic_bytes |-> -1, present |-> FALSE]]
\* Time values are in seconds (Rust uses milliseconds) so 30 days fits TLC's 32-bit integers.
Day == 86400
VpnThreshold == 0
Scope == [account |-> 42, region |-> 7]
OtherScope == [account |-> 42, region |-> 8]
BillingSource == "Billing-Hours-Ledger"
BillingProvenance == "AWS-Billing"
BillingUnit == "hours"
RateYear == 2026
RateMonth == 12
RateDay == 19
Usd == "USD"
Eur == "EUR"

Lookback(id) == 30 * Day
Threshold(id) == IF id = TgwID THEN 0 ELSE VpnThreshold
ExpectedKind(id) == IF id = TgwID THEN "AWS::EC2::TransitGateway" ELSE "AWS::EC2::VPNConnection"
ExpectedSource(id) == IF id = TgwID THEN "EC2-attachments" ELSE "CloudWatch-VPN"
ExpectedUnit(id) == IF id = TgwID THEN "attachments" ELSE "bytes"
ExpectedProvenance(id) == IF id = TgwID THEN "AWS-EC2-API" ELSE "AWS-CloudWatch"

VpnSeries(total) ==
    [i \in 1..30 |->
        [day |-> i - 1, tunnels_up |-> 2,
         traffic_bytes |-> IF i = 1 THEN total ELSE 0, present |-> TRUE]]
ActiveSeries == [VpnSeries(0) EXCEPT ![14].tunnels_up = 1]
NegativeTunnelSeries == [VpnSeries(0) EXCEPT ![7].tunnels_up = -1]
MissingSeries == [VpnSeries(0) EXCEPT ![7].present = FALSE]
ReorderedSeries == [VpnSeries(0) EXCEPT ![7].day = 8]
NegativeSeries == [VpnSeries(0) EXCEPT ![1].traffic_bytes = -1]
SeriesDomain == {
    NoSeries, VpnSeries(VpnThreshold - 1), VpnSeries(VpnThreshold),
    VpnSeries(VpnThreshold + 1), VpnSeries(0), ActiveSeries,
    MissingSeries, ReorderedSeries, NegativeSeries, NegativeTunnelSeries
}

RECURSIVE SeriesTotal(_)
SeriesTotal(series) ==
    IF Len(series) = 0 THEN 0
    ELSE SeriesTotal(Tail(series)) + Head(series).traffic_bytes
CompleteSeries(series) ==
    /\ DOMAIN series = 1..30
    /\ \A i \in 1..30 : series[i].present /\ series[i].day = i - 1
SeriesValuesValid(series) ==
    \A i \in 1..30 : series[i].traffic_bytes >= 0
SeriesTunnelCountsValid(series) ==
    \A i \in 1..30 : series[i].tunnels_up >= 0
InvalidSignal(input) ==
    input.id = VpnID
    /\ (~SeriesValuesValid(input.series) \/ ~SeriesTunnelCountsValid(input.series))
SeriesAnyUp(series) ==
    \A i \in 1..30 : series[i].tunnels_up = 2

TgwInput ==
    [id |-> TgwID, subject |-> 101, kind |-> "AWS::EC2::TransitGateway",
     source |-> "EC2-attachments", unit |-> "attachments",
     start_ms |-> 1, end_ms |-> 2592001,
     subject_scope |-> Scope, dependency_scope |-> Scope,
     provenance |-> "AWS-EC2-API", attachments |-> 0, routes |-> 0, bytes |-> 0,
     series |-> NoSeries,
     protection |-> "unprotected", quantity |-> 10, quantity_scope |-> Scope,
     quantity_policy |-> TgwID, quantity_subject |-> 101,
     quantity_start_ms |-> 1, quantity_end_ms |-> 2592001,
     quantity_source |-> BillingSource, quantity_provenance |-> BillingProvenance,
     rate |-> 50, currency |-> Usd, rate_scope |-> Scope, rate_source |-> BillingSource,
     rate_provenance |-> BillingProvenance, rate_unit |-> BillingUnit,
     rate_year |-> RateYear, rate_month |-> RateMonth, rate_day |-> RateDay]

VpnInput ==
    [id |-> VpnID, subject |-> 202, kind |-> "AWS::EC2::VPNConnection",
     source |-> "CloudWatch-VPN", unit |-> "bytes",
     start_ms |-> 1, end_ms |-> 2592001,
     subject_scope |-> Scope, dependency_scope |-> Scope,
     provenance |-> "AWS-CloudWatch", attachments |-> Missing, routes |-> Missing,
     bytes |-> Missing, series |-> VpnSeries(VpnThreshold), protection |-> "unprotected",
     quantity |-> 5, quantity_scope |-> Scope,
     quantity_policy |-> VpnID, quantity_subject |-> 202,
     quantity_start_ms |-> 1, quantity_end_ms |-> 2592001,
     quantity_source |-> BillingSource, quantity_provenance |-> BillingProvenance,
     rate |-> 50, currency |-> Usd, rate_scope |-> Scope, rate_source |-> BillingSource,
     rate_provenance |-> BillingProvenance, rate_unit |-> BillingUnit,
     rate_year |-> RateYear, rate_month |-> RateMonth, rate_day |-> RateDay]

TgwNoInterval == [TgwInput EXCEPT !.end_ms = Missing]
TgwNoScope == [TgwInput EXCEPT !.dependency_scope = NoScope]
TgwActive == [TgwInput EXCEPT !.attachments = 1]
TgwActiveRoute == [TgwInput EXCEPT !.routes = 1]
TgwActiveBytes == [TgwInput EXCEPT !.bytes = 1]
TgwMissingRoutes == [TgwInput EXCEPT !.routes = Missing]
TgwMissingBytes == [TgwInput EXCEPT !.bytes = Missing]
TgwNegativeBytes == [TgwInput EXCEPT !.bytes = -1]
TgwNoRate == [TgwInput EXCEPT !.rate = Missing]
TgwProtected == [TgwInput EXCEPT !.protection = "protected"]
TgwRetention == [TgwInput EXCEPT !.protection = "retention-locked"]
TgwZero == [TgwInput EXCEPT !.rate = 0]
TgwWrongScope == [TgwInput EXCEPT !.dependency_scope = OtherScope]
TgwWrongQuantitySubject == [TgwInput EXCEPT !.quantity_subject = 999]
TgwWrongQuantityPeriod == [TgwInput EXCEPT !.quantity_end_ms = 2592000]
TgwWrongQuantityPolicy == [TgwInput EXCEPT !.quantity_policy = VpnID]
VpnNoInterval == [VpnInput EXCEPT !.end_ms = Missing]
VpnLongInterval == [VpnInput EXCEPT !.end_ms = 2592002]
VpnAbove == [VpnInput EXCEPT !.series = VpnSeries(VpnThreshold + 1)]
VpnBelow == [VpnInput EXCEPT !.series = VpnSeries(VpnThreshold - 1)]
VpnActive == [VpnInput EXCEPT !.series = ActiveSeries]
VpnIncomplete == [VpnInput EXCEPT !.series = MissingSeries]
VpnReordered == [VpnInput EXCEPT !.series = ReorderedSeries]
VpnNegative == [VpnInput EXCEPT !.series = NegativeSeries]
VpnNegativeTunnelCount == [VpnInput EXCEPT !.series = NegativeTunnelSeries]
VpnNegativeTunnelRecovery == <<VpnInput, VpnNegativeTunnelCount, VpnInput>>
VpnNoRate == [VpnInput EXCEPT !.rate = Missing]
VpnWrongRateProvenance == [VpnInput EXCEPT !.rate_provenance = "AWS-CloudWatch"]
TgwWrongCurrency == [TgwInput EXCEPT !.currency = Eur]
TgwWrongRateUnit == [TgwInput EXCEPT !.rate_unit = "bytes"]
VpnWrongRateDate == [VpnInput EXCEPT !.rate_year = 2025]
TgwInexactRate == [TgwInput EXCEPT !.rate = 1, !.quantity = 1]

AllInputs == {
    TgwInput, TgwNoInterval, TgwNoScope, TgwActive, TgwActiveRoute, TgwActiveBytes,
    TgwMissingRoutes, TgwMissingBytes, TgwNegativeBytes, TgwNoRate, TgwProtected,
    TgwRetention, TgwZero, TgwWrongScope, TgwWrongQuantitySubject, TgwWrongQuantityPeriod, TgwWrongQuantityPolicy,
    VpnInput, VpnNoInterval, VpnLongInterval,
    VpnAbove, VpnBelow, VpnActive, VpnIncomplete, VpnReordered, VpnNegative, VpnNegativeTunnelCount,
    VpnNoRate, VpnWrongRateProvenance, TgwWrongCurrency, TgwWrongRateUnit,
    VpnWrongRateDate, TgwInexactRate
}

Complete(input) ==
    /\ input.subject # Missing
    /\ input.kind # NoValue
    /\ input.source # NoValue
    /\ input.unit # NoValue
    /\ input.start_ms # Missing
    /\ input.end_ms # Missing
    /\ input.subject_scope # NoScope
    /\ input.dependency_scope # NoScope
    /\ input.provenance # NoValue
    /\ input.protection # NoValue
    /\ IF input.id = TgwID
       THEN input.attachments # Missing /\ input.routes # Missing /\ input.bytes # Missing
       ELSE input.series # NoSeries

Decision(input) ==
    IF ~Complete(input) THEN "unknown"
    ELSE IF input.kind # ExpectedKind(input.id) THEN "no-match"
    ELSE IF input.source # ExpectedSource(input.id)
              \/ input.unit # ExpectedUnit(input.id)
              \/ input.subject_scope # input.dependency_scope
              \/ input.provenance # ExpectedProvenance(input.id)
         THEN "unknown"
    ELSE IF input.end_ms - input.start_ms <= 0
              \/ input.end_ms - input.start_ms < Lookback(input.id)
         THEN "unknown"
    ELSE IF input.id = VpnID /\ input.end_ms - input.start_ms # Lookback(input.id)
         THEN "unknown"
    ELSE IF input.id = VpnID /\ ~CompleteSeries(input.series)
         THEN "unknown"
    ELSE IF input.id = TgwID
         THEN IF input.bytes < 0 THEN "unknown"
              ELSE IF input.attachments > 0 \/ input.routes > 0 \/ input.bytes > 0
                   THEN "no-match"
                   ELSE "match"
    ELSE IF ~SeriesValuesValid(input.series) \/ ~SeriesTunnelCountsValid(input.series) THEN "unknown"
    ELSE IF ~SeriesAnyUp(input.series) THEN "no-match"
    ELSE IF SeriesTotal(input.series) # Threshold(input.id)
         THEN "no-match"
         ELSE "match"

NoEvidence ==
    [source |-> NoValue, unit |-> NoValue, start_ms |-> Missing,
     end_ms |-> Missing, scope |-> NoValue, provenance |-> NoValue,
     protection |-> NoValue, attachments |-> Missing, routes |-> Missing,
     bytes |-> Missing, series |-> NoSeries]

Evidence(input) ==
    IF Decision(input) # "match" THEN NoEvidence
    ELSE [source |-> input.source, unit |-> input.unit,
          start_ms |-> input.start_ms, end_ms |-> input.end_ms,
          scope |-> input.dependency_scope, provenance |-> input.provenance,
          protection |-> input.protection, attachments |-> input.attachments,
          routes |-> input.routes, bytes |-> input.bytes, series |-> input.series]

PriceScale == 10
DerivedAmount(input) == (input.rate * input.quantity) \div PriceScale
QuantityProven(input) ==
    /\ input.quantity >= 0
    /\ input.quantity_policy = input.id
    /\ input.quantity_subject = input.subject
    /\ input.quantity_start_ms = input.start_ms
    /\ input.quantity_end_ms = input.end_ms
    /\ input.quantity_scope = input.dependency_scope
    /\ input.quantity_source = BillingSource
    /\ input.quantity_provenance = BillingProvenance
RateProven(input) ==
    /\ input.rate >= 0
    /\ input.rate_scope = input.quantity_scope
    /\ input.rate_source = BillingSource
    /\ input.rate_provenance = BillingProvenance
    /\ input.rate_unit = BillingUnit
    /\ input.rate_year = RateYear
    /\ input.rate_month = RateMonth
    /\ input.rate_day = RateDay
PriceArithmeticValid(input) ==
    /\ DerivedAmount(input) >= 0
    /\ (input.rate * input.quantity) % PriceScale = 0
ValidPrice(input) ==
    /\ QuantityProven(input)
    /\ RateProven(input)
    /\ PriceArithmeticValid(input)

PriceReason(input) ==
    IF Decision(input) # "match"
        \/ input.protection # "unprotected" THEN NoValue
    ELSE IF input.quantity = Missing THEN "quantity-unavailable"
    ELSE IF input.rate = Missing THEN "rate-unavailable"
    ELSE IF ~QuantityProven(input) THEN "quantity-not-proven"
    ELSE IF ~RateProven(input) THEN "rate-not-proven"
    ELSE IF ~PriceArithmeticValid(input) THEN "pricing-rejected"
    ELSE NoValue

Savings(input) ==
    IF Decision(input) = "unknown" THEN [status |-> "not-assessed", amount |-> Missing, currency |-> NoValue]
    ELSE IF Decision(input) = "no-match" THEN [status |-> "no-match", amount |-> Missing, currency |-> NoValue]
    ELSE IF input.protection = "protected" THEN [status |-> "blocked-protected", amount |-> Missing, currency |-> NoValue]
    ELSE IF input.protection = "retention-locked" THEN [status |-> "blocked-retention", amount |-> Missing, currency |-> NoValue]
    ELSE IF input.rate = Missing \/ input.quantity = Missing THEN [status |-> "unpriced", reason |-> PriceReason(input), amount |-> Missing, currency |-> NoValue]
    ELSE IF ValidPrice(input) THEN [status |-> "priced", amount |-> DerivedAmount(input), currency |-> input.currency]
    ELSE [status |-> "unpriced", reason |-> PriceReason(input), amount |-> Missing, currency |-> NoValue]

Remediation(input) ==
    IF Decision(input) = "unknown" THEN "not-assessed"
    ELSE IF Decision(input) = "no-match" THEN "no-match"
    ELSE IF input.protection = "protected" THEN "blocked-protected"
    ELSE IF input.protection = "retention-locked" THEN "blocked-retention"
    ELSE "review-cleanup"

Result(input) ==
    [id |-> input.id, subject |-> input.subject, decision |-> Decision(input),
     evidence |-> Evidence(input), savings |-> Savings(input),
     pricing_reason |-> PriceReason(input), remediation |-> Remediation(input), input |-> input]

NoResult ==
    [id |-> NoValue, subject |-> Missing, decision |-> "none",
     evidence |-> NoEvidence, savings |-> [status |-> "none", amount |-> Missing, currency |-> NoValue],
     pricing_reason |-> NoValue, remediation |-> "none", input |-> TgwInput]

Calls ==
    CASE Scenario = "happy" -> <<TgwInput, TgwInput, VpnInput>>
      [] Scenario = "failure" -> <<TgwInput, TgwNoInterval, TgwNoScope, TgwActive, TgwInput, VpnInput, VpnNoInterval, VpnActive, VpnInput,
                                    TgwActiveRoute, TgwActiveBytes, TgwMissingRoutes, TgwMissingBytes, TgwNegativeBytes>>
       [] Scenario = "edge" -> <<VpnAbove, VpnInput, TgwNoRate, TgwProtected, TgwZero,
                                  TgwWrongCurrency, TgwInexactRate, TgwWrongRateUnit,
                                  VpnWrongRateDate, TgwInput>>
       [] Scenario = "negative-tunnel-recovery" -> VpnNegativeTunnelRecovery

VpnExact == VpnInput
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

RECURSIVE Upsert(_, _)
Upsert(items, result) ==
    IF Len(items) = 0 THEN <<result>>
    ELSE IF items[1].id = result.id /\ items[1].subject = result.subject
         THEN <<result>> \o Tail(items)
         ELSE <<items[1]>> \o Upsert(Tail(items), result)
ConsumerOutput(items) ==
    SelectSeq(items, LAMBDA finding: finding.id = TgwID)
      \o SelectSeq(items, LAMBDA finding: finding.id = VpnID)
ConsumerFinding(input) ==
    [id |-> input.id, subject |-> input.subject, decision |-> Decision(input),
     evidence |-> Evidence(input), savings |-> Savings(input),
     pricing_reason |-> PriceReason(input), remediation |-> Remediation(input), input |-> input]
ConsumerCurrentFinding(items, input) ==
    CHOOSE finding \in SeqToSet(items) : finding.id = input.id /\ finding.subject = input.subject

VARIABLES phase, call, public_result, consumer_result, history, consumer_items, publication
vars == <<phase, call, public_result, consumer_result, history, consumer_items, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = <<>>
    /\ history = <<>>
    /\ consumer_items = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           result == Result(input)
           consumer_finding == ConsumerFinding(input)
           consumer_items_next == Upsert(consumer_items, consumer_finding)
           consumer_output == ConsumerOutput(consumer_items_next)
           current_finding == ConsumerCurrentFinding(consumer_items_next, input)
       IN           /\ public_result' = result
          /\ history' = Append(history, result)
          /\ consumer_items' = consumer_items_next
          /\ consumer_result' = consumer_output
          /\ publication' = IF current_finding.savings.status = "priced"
                            THEN <<DerivedAmount(input)>> ELSE <<>>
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
    /\ Calls \in Seq(AllInputs)
    /\ public_result \in ResultDomain
    /\ consumer_result \in Seq(ResultDomain)
    /\ Len(consumer_result) <= 2
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ consumer_items \in Seq(ResultDomain)
    /\ Len(consumer_items) <= Len(history)
    /\ publication \in {<<n>> : n \in 0..1000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.id \in IDs
         /\ input.subject \in {Missing, 101, 202}
         /\ input.start_ms \in {Missing, 1}
         /\ input.end_ms \in {Missing, 2592001, 2592002}
         /\ input.quantity \in {Missing, 1, 5, 10}
         /\ input.rate \in {Missing, 0, 1, 50}
         /\ input.currency \in {Usd, Eur}
         /\ input.rate_unit \in {BillingUnit, "bytes"}
         /\ input.rate_year \in {RateYear, 2025}
         /\ input.rate_month = RateMonth
         /\ input.rate_day = RateDay
         /\ input.attachments \in {Missing, 0, 1}
         /\ input.routes \in {Missing, 0, 1}
         /\ input.bytes \in {Missing, -1, 0, 1}
         /\ input.series \in SeriesDomain

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) > 0 => consumer_result = ConsumerOutput(consumer_items))
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Len(history) > 0 => \E i \in 1..Len(consumer_result) : consumer_result[i] = public_result)
    /\ (Len(history) > 0 => \E i \in 1..Len(consumer_items) : consumer_items[i] = public_result)
    /\ (Len(consumer_result) = 0 <=> Len(consumer_items) = 0)
    /\ \A i \in 1..Len(consumer_result) : consumer_result[i] \in ResultDomain
    /\ (Scenario = "happy" /\ phase = "done" =>
          consumer_result = <<ConsumerFinding(TgwInput), ConsumerFinding(VpnInput)>>)

OneItemPerSubjectAndID ==
    \A i, j \in 1..Len(consumer_items) :
        i # j => consumer_items[i].id # consumer_items[j].id
                  \/ consumer_items[i].subject # consumer_items[j].subject

NoUnverifiedPublication ==
    /\ Len(publication) <= 1
    /\ (public_result.savings.status = "unpriced"
          => public_result.savings.reason = public_result.pricing_reason)
    /\ (public_result.savings.status = "unpriced" /\ public_result.input.rate = Missing
          => public_result.savings.reason = "rate-unavailable")
    /\ (public_result.savings.status = "unpriced" /\ public_result.input.rate # Missing
          /\ public_result.input.quantity # Missing /\ public_result.decision = "match"
          /\ public_result.input.protection = "unprotected"
          => public_result.savings.reason \in {"quantity-not-proven", "rate-not-proven", "pricing-rejected"})
    /\ (public_result.savings.status = "priced" => public_result.savings.currency = public_result.input.currency)
    /\ public_result.savings.status = "priced"
       => publication = <<DerivedAmount(public_result.input)>>
    /\ public_result.savings.status # "priced" => publication = <<>>
    /\ public_result.decision = "unknown" => public_result.savings.amount = Missing
    /\ public_result.decision = "no-match" => public_result.savings.amount = Missing
    /\ phase = "ready" /\ call = 1 => publication = <<>>

IsolationAndAdverseControls ==
    /\ Result(TgwInput).id = TgwID
    /\ Result(VpnInput).id = VpnID
    /\ Result(TgwInput).decision = "match"
    /\ Result(VpnInput).decision = "match"
    /\ Result(TgwInput).evidence.source = "EC2-attachments"
    /\ Result(VpnInput).evidence.source = "CloudWatch-VPN"
    /\ Result(TgwNoInterval).decision = "unknown"
    /\ Result(TgwNoInterval).savings.status = "not-assessed"
    /\ Result(TgwNoScope).decision = "unknown"
    /\ Result(TgwNoScope).savings.status = "not-assessed"
    /\ Result(TgwWrongScope).decision = "unknown"
    /\ Result(TgwActive).decision = "no-match"
    /\ Result(TgwActiveRoute).decision = "no-match"
    /\ Result(TgwActiveBytes).decision = "no-match"
    /\ Result(TgwMissingRoutes).decision = "unknown"
    /\ Result(TgwMissingRoutes).savings.status = "not-assessed"
    /\ Result(TgwMissingBytes).decision = "unknown"
    /\ Result(TgwMissingBytes).savings.status = "not-assessed"
    /\ Result(TgwNegativeBytes).decision = "unknown"
    /\ Result(TgwNegativeBytes).savings.status = "not-assessed"
    /\ Result(TgwNegativeBytes).evidence = NoEvidence
    /\ Result(TgwWrongQuantityPolicy).savings.status = "unpriced"
    /\ Result(TgwWrongQuantityPolicy).pricing_reason = "quantity-not-proven"
    /\ Result(TgwWrongQuantitySubject).savings.status = "unpriced"
    /\ Result(TgwWrongQuantityPeriod).savings.status = "unpriced"
    /\ Result(TgwWrongQuantitySubject).pricing_reason = "quantity-not-proven"
    /\ Result(TgwWrongQuantityPeriod).pricing_reason = "quantity-not-proven"
    /\ Result(VpnNoInterval).decision = "unknown"
    /\ Result(VpnNoInterval).savings.status = "not-assessed"
    /\ Result(VpnLongInterval).decision = "unknown"
    /\ Result(VpnIncomplete).decision = "unknown"
    /\ Result(VpnIncomplete).savings.status = "not-assessed"
    /\ Result(VpnReordered).decision = "unknown"
    /\ Result(VpnNegative).decision = "unknown"
    /\ Result(VpnNegativeTunnelCount).decision = "unknown"
    /\ Result(VpnNegativeTunnelCount).savings.status = "not-assessed"
    /\ Result(VpnNegativeTunnelCount).evidence = NoEvidence
    /\ Result(VpnActive).decision = "no-match"
    /\ Result(VpnAbove).decision = "no-match"


CurrencyAndArithmeticControls ==
    /\ Result(TgwWrongCurrency).savings = [status |-> "priced", amount |-> 50, currency |-> Eur]
    /\ Result(TgwWrongCurrency).pricing_reason = NoValue
    /\ Result(TgwInexactRate).savings = [status |-> "unpriced", reason |-> "pricing-rejected", amount |-> Missing, currency |-> NoValue]
    /\ Result(TgwInexactRate).pricing_reason = "pricing-rejected"

ThresholdProtectionAndPriceControls ==
    /\ Result(VpnBelow).decision = "unknown"
    /\ Result(VpnBelow).savings.status = "not-assessed"
    /\ Result(VpnExact).decision = "match"
    /\ Result(VpnAbove).decision = "no-match"
    /\ Result(TgwProtected).savings.status = "blocked-protected"
    /\ Result(TgwProtected).remediation = "blocked-protected"
    /\ Result(TgwRetention).savings.status = "blocked-retention"
    /\ Result(TgwNoRate).decision = "match"
    /\ Result(TgwNoRate).savings = [status |-> "unpriced", reason |-> "rate-unavailable", amount |-> Missing, currency |-> NoValue]
    /\ Result(TgwNoRate).pricing_reason = "rate-unavailable"
    /\ Result(VpnNoRate).savings = [status |-> "unpriced", reason |-> "rate-unavailable", amount |-> Missing, currency |-> NoValue]
    /\ Result(VpnNoRate).pricing_reason = "rate-unavailable"
    /\ Result(VpnWrongRateProvenance).decision = "match"
    /\ Result(VpnWrongRateProvenance).savings = [status |-> "unpriced", reason |-> "rate-not-proven", amount |-> Missing, currency |-> NoValue]
    /\ Result(VpnWrongRateProvenance).pricing_reason = "rate-not-proven"
    /\ Result(TgwWrongRateUnit).decision = "match"
    /\ Result(TgwWrongRateUnit).savings = [status |-> "unpriced", reason |-> "rate-not-proven", amount |-> Missing, currency |-> NoValue]
    /\ Result(TgwWrongRateUnit).pricing_reason = "rate-not-proven"
    /\ Result(VpnWrongRateDate).decision = "match"
    /\ Result(VpnWrongRateDate).savings = [status |-> "unpriced", reason |-> "rate-not-proven", amount |-> Missing, currency |-> NoValue]
    /\ Result(VpnWrongRateDate).pricing_reason = "rate-not-proven"
    /\ Result(TgwZero).savings = [status |-> "priced", amount |-> 0, currency |-> Usd]
    /\ Result(TgwInput).savings = [status |-> "priced", amount |-> 50, currency |-> Usd]
    /\ Result(VpnInput).savings = [status |-> "priced", amount |-> 25, currency |-> Usd]

NegativeTunnelRecoveryWitness ==
    /\ Scenario = "negative-tunnel-recovery"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].id = VpnID
    /\ history[1].decision = "match"
    /\ history[1].savings.status = "priced"
    /\ history[2].id = VpnID
    /\ history[2].decision = "unknown"
    /\ history[2].input.series = NegativeTunnelSeries
    /\ InvalidSignal(history[2].input)
    /\ ~SeriesTunnelCountsValid(history[2].input.series)
    /\ history[2].evidence = NoEvidence
    /\ history[2].savings.status = "not-assessed"
    /\ history[3].id = VpnID
    /\ history[3].decision = "match"
    /\ history[3].savings.status = "priced"
    /\ consumer_result = <<history[3]>>
    /\ publication = <<25>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = history[2]
    /\ history[1].savings = [status |-> "priced", amount |-> 50, currency |-> Usd]
    /\ history[3].id = VpnID
    /\ history[3].savings = [status |-> "priced", amount |-> 25, currency |-> Usd]
    /\ Len(consumer_items) = 2
    /\ consumer_result = <<history[1], history[3]>>
    /\ publication = <<25>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 14
    /\ history[1].savings.status = "priced"
    /\ history[2].decision = "unknown"
    /\ history[2].savings.status = "not-assessed"
    /\ history[3].decision = "unknown"
    /\ history[3].savings.status = "not-assessed"
    /\ history[4].decision = "no-match"
    /\ history[4].savings.status = "no-match"
    /\ history[5].decision = "match"
    /\ history[5].savings = [status |-> "priced", amount |-> 50, currency |-> Usd]
    /\ history[6].id = VpnID
    /\ history[6].savings = [status |-> "priced", amount |-> 25, currency |-> Usd]
    /\ history[7].decision = "unknown"
    /\ history[7].savings.status = "not-assessed"
    /\ history[8].decision = "no-match"
    /\ history[8].savings.status = "no-match"
    /\ history[9].decision = "match"
    /\ history[9].savings = [status |-> "priced", amount |-> 25, currency |-> Usd]
    /\ history[10].decision = "no-match"
    /\ history[11].decision = "no-match"
    /\ history[12].decision = "unknown"
    /\ history[12].savings.status = "not-assessed"
    /\ history[13].decision = "unknown"
    /\ history[13].savings.status = "not-assessed"
    /\ history[14].decision = "unknown"
    /\ history[14].input.bytes = -1
    /\ history[14].evidence = NoEvidence
    /\ history[14].savings.status = "not-assessed"
    /\ consumer_result = <<history[14], history[9]>>
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 10
    /\ history[1].decision = "no-match"
    /\ history[2].decision = "match"
    /\ history[2].input.series = VpnSeries(VpnThreshold)
    /\ history[3].savings.status = "unpriced"
    /\ history[3].pricing_reason = "rate-unavailable"
    /\ history[4].savings.status = "blocked-protected"
    /\ history[5].savings = [status |-> "priced", amount |-> 0, currency |-> Usd]
    /\ history[6].savings = [status |-> "priced", amount |-> 50, currency |-> Eur]
    /\ history[7].savings.status = "unpriced"
    /\ history[7].pricing_reason = "pricing-rejected"
    /\ history[8].savings.status = "unpriced"
    /\ history[8].pricing_reason = "rate-not-proven"
    /\ history[9].savings.status = "unpriced"
    /\ history[9].pricing_reason = "rate-not-proven"
    /\ history[10].savings = [status |-> "priced", amount |-> 50, currency |-> Usd]
    /\ history[10].pricing_reason = NoValue
    /\ consumer_result = <<history[10], history[9]>>
    /\ consumer_result[2].decision = "match"
    /\ consumer_result[2].savings.status = "unpriced"
    /\ consumer_result[2].pricing_reason = "rate-not-proven"
    /\ publication = <<50>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedNegativeTunnelRecovery == ~NegativeTunnelRecoveryWitness
====
