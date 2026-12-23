---- MODULE AssessmentWother04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwother04"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"idle-workspace", "unused-directory"}
WorkspaceStates == {"stopped", "running", "unknown"}
DirectoryStates == {"active", "deleted", "unknown"}
Scopes == {"directory-scope", "unknown"}
Editions == {"microsoft-ad", "simple-ad", "missing-edition"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Remediations == {"stop-workspace", "delete-directory", "none"}
MissingRate == -1
InvalidRate == -2
MissingDays == -1
InvalidDays == -2
MissingDeps == -1
InvalidDeps == -2
MissingPeriod == -1
ModelIntegerLimit == 10000
ModelU64Limit == 1000000000
RepresentableI128(value) == value >= -ModelIntegerLimit /\ value <= ModelIntegerLimit
RateDomain == {MissingRate, InvalidRate, 0, 1, 2, 25, 40, 1000, 1500, 10000, ModelIntegerLimit}
DaysDomain == {MissingDays, InvalidDays} \cup 0..60
DepsDomain == {MissingDeps, InvalidDeps} \cup 0..3

IdleThreshold == 30
NoSavings == 0

Evidence(ws, dir, days, deps, locked, scope) ==
    [ws_state |-> ws, dir_state |-> dir, days |-> days,
     deps |-> deps, locked |-> locked, scope |-> scope,
     pricing_scope |-> "account-region-period", identity_ref |-> "evidence-ref", period |-> 1, as_of |-> 120,
     edition |-> "microsoft-ad"]

Rates(hours, hourly, fee) ==
    [hours |-> hours, hourly |-> hourly, fee |-> fee,
     edition |-> "microsoft-ad",
     pricing_evidence |-> [present |-> TRUE,
        identity_ref |-> "evidence-ref", period |-> 1,
        scope |-> "account-region-period", workspace_quantity |-> hours,
        workspace_rate |-> hourly, directory_count |-> 1,
        directory_rate |-> fee, directory_edition |-> "missing-edition"],
     quote_resolved |-> TRUE, source_sha |-> "sha256:published-index",
     source_date |-> 110, effective_date |-> 100, currency |-> "USD",
     hourly_unit |-> "bundle-hour",         fee_unit |-> "directory-month",
        hourly_service |-> "workspaces", fee_service |-> "directory-service",
        quantity_scope |-> "account-region-period", price_scope |-> "account-region-period",
        quote_period |-> 1, quote_as_of |-> 120]
FullRates == Rates(40, 25, MissingRate)
NoPricingEvidenceRates == [FullRates EXCEPT !.pricing_evidence.present = FALSE]
UnresolvedRates == [FullRates EXCEPT !.quote_resolved = FALSE]
DirectoryUnresolvedRates == [FullRates EXCEPT !.fee = MissingRate,
    !.quote_resolved = FALSE, !.pricing_evidence.present = FALSE]
WrongCurrencyRates == [FullRates EXCEPT !.currency = "EUR"]
StaleRates == [FullRates EXCEPT !.source_date = 80]
StaleEffectiveRates == [FullRates EXCEPT !.effective_date = 80]
FutureSourceRates == [FullRates EXCEPT !.source_date = 130]
MissingQuoteSourceDateRates == [FullRates EXCEPT !.source_date = MissingDays]
WrongUnitRates == [FullRates EXCEPT !.hourly_unit = "directory-month"]
WrongServiceRates == [FullRates EXCEPT !.hourly_service = "directory-service"]
WrongQuantityScopeRates == [FullRates EXCEPT !.quantity_scope = "another-scope"]
WrongQuotePeriodRates == [FullRates EXCEPT !.quote_period = 2]
WrongQuoteAsOfRates == [FullRates EXCEPT !.quote_as_of = 119]
WrongFeeUnitRates == [FullRates EXCEPT !.fee_unit = "bundle-hour"]
WrongScopeRates == [FullRates EXCEPT !.price_scope = "another-scope"]
MissingSourceRates == [FullRates EXCEPT !.source_sha = ""]
WrongAccountScopeRates == [FullRates EXCEPT !.price_scope = "other-account-region"]
PublishableRates == Rates(40, 25, MissingRate)
NoHoursRates == Rates(MissingRate, 25, 1500)
NoFeeRates == Rates(40, 25, MissingRate)
MismatchedEditionRates == [Rates(40, 25, 1500) EXCEPT !.edition = "simple-ad"]
NegativeHourRateRates == Rates(40, InvalidRate, 1500)
NegativeFeeRates == Rates(40, 25, InvalidRate)

Input(check, evidence, rates) ==
    [check |-> check,
     kind |-> IF check = "idle-workspace" THEN "workspace" ELSE "directory",
     identity |-> TRUE, period |-> 1,
     evidence |-> evidence, rates |-> rates]

UnresolvedQuoteInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), UnresolvedRates)
WrongCurrencyInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongCurrencyRates)
StaleQuoteInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), StaleRates)
StaleEffectiveQuoteInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), StaleEffectiveRates)
FutureSourceQuoteInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FutureSourceRates)
WrongUnitInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongUnitRates)
WrongServiceInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongServiceRates)
WrongQuantityScopeInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongQuantityScopeRates)
WrongQuotePeriodInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongQuotePeriodRates)
WrongQuoteAsOfInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongQuoteAsOfRates)
WrongFeeUnitInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongFeeUnitRates)
MissingQuoteSourceDateInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), MissingQuoteSourceDateRates)
MissingPricingEvidenceInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), NoPricingEvidenceRates)
MissingPriceScopeInput ==
    [Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FullRates)
        EXCEPT !.evidence.pricing_scope = "unknown"]
MissingPricingDateInput ==
    [Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FullRates)
        EXCEPT !.evidence.as_of = MissingDays]
WrongPriceScopeInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongScopeRates)
MissingSourceInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), MissingSourceRates)
WrongAccountScopeInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), WrongAccountScopeRates)
IdlePricedInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FullRates)
PublishableInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), PublishableRates)
PublishableExactWindowInput ==
    [PublishableInput EXCEPT !.evidence.days = IdleThreshold]
DirectoryMissingEditionOfferInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 45, 0, FALSE, "directory-scope"), FullRates)
DirectoryPricedInput ==
    [Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), Rates(40, 25, 1500))
        EXCEPT !.evidence.edition = "simple-ad",
               !.rates.edition = "simple-ad",
               !.rates.pricing_evidence.directory_edition = "simple-ad"]
DirectoryAfterPricedWorkspaceInput ==
    [Input("unused-directory",
          Evidence("stopped", "active", 45, 0, FALSE, "directory-scope"), DirectoryUnresolvedRates)
        EXCEPT !.evidence.edition = "simple-ad",
               !.rates.edition = "simple-ad",
               !.rates.pricing_evidence.directory_edition = "simple-ad"]
DirectoryNoQuoteInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), NoFeeRates)
DirectoryMissingPricingEvidenceInput ==
    [Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), NoPricingEvidenceRates)
        EXCEPT !.evidence.edition = "microsoft-ad",
        !.rates.pricing_evidence.directory_edition = "missing-edition"]
DirectoryMissingScopeInput ==
    [DirectoryAfterPricedWorkspaceInput EXCEPT !.evidence.scope = "unknown"]
DirectoryActiveDependencyInput ==
    [DirectoryAfterPricedWorkspaceInput EXCEPT !.evidence.deps = 1]
DirectoryMissingDependencyInput ==
    [DirectoryAfterPricedWorkspaceInput EXCEPT !.evidence.deps = MissingDeps]
DirectoryBelowWindowInput ==
    [Input("unused-directory",
          Evidence("stopped", "active", 29, 0, FALSE, "directory-scope"), Rates(40, 25, 1500))
        EXCEPT !.evidence.edition = "simple-ad",
               !.rates.edition = "simple-ad",
               !.rates.pricing_evidence.directory_edition = "simple-ad"]
DirectoryExactWindowInput ==
    [DirectoryBelowWindowInput EXCEPT !.evidence.days = 30]
DirectoryRetentionLockedInput ==
    [DirectoryBelowWindowInput EXCEPT !.evidence.days = 60, !.evidence.locked = TRUE]
DirectoryMismatchedEditionInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 45, 0, FALSE, "directory-scope"),
          MismatchedEditionRates)
DirectoryMissingEditionInput ==
    [Input("unused-directory",
          Evidence("stopped", "active", 45, 0, FALSE, "directory-scope"), FullRates)
        EXCEPT !.evidence.edition = "missing-edition"]
RunningWorkspaceInput ==
    Input("idle-workspace",
          Evidence("running", "active", 60, 0, FALSE, "directory-scope"), FullRates)
ActiveDependencyInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, 2, FALSE, "directory-scope"), FullRates)
MissingObservationInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", MissingDays, 0, FALSE, "directory-scope"), FullRates)
MissingObservationInputDirectory ==
    Input("unused-directory",
          Evidence("stopped", "active", MissingDays, 0, FALSE, "directory-scope"), FullRates)
MissingScopeInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "unknown"), FullRates)
MissingDependenciesInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, MissingDeps, FALSE, "directory-scope"), FullRates)
BelowWindowInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 29, 0, FALSE, "directory-scope"), FullRates)
ExactWindowInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 30, 0, FALSE, "directory-scope"), FullRates)
RetentionLockedInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, TRUE, "directory-scope"), FullRates)
NoHoursInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), NoHoursRates)
NoFeeInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), NoFeeRates)
ZeroFeeInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"),
          Rates(40, 25, 0))
NegativeRateInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"),
          NegativeHourRateRates)
LargePricedInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"),
          Rates(10000, 1000, 1500))
OverflowInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"),
          Rates(ModelIntegerLimit, 2, 1500))
NegativeFeeInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"),
          NegativeFeeRates)
UnknownStateInput ==
    Input("idle-workspace",
          Evidence("unknown", "active", 60, 0, FALSE, "directory-scope"), FullRates)
DeletedDirectoryInput ==
    Input("unused-directory",
          Evidence("stopped", "deleted", 60, 0, FALSE, "directory-scope"), FullRates)
NegativeDaysInput ==
    Input("idle-workspace",
          Evidence("stopped", "active", InvalidDays, 0, FALSE, "directory-scope"), FullRates)
NegativeDepsInput ==
    Input("unused-directory",
          Evidence("stopped", "active", 60, InvalidDeps, FALSE, "directory-scope"), FullRates)
MismatchedKindInput ==
    [Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FullRates)
        EXCEPT !.kind = "directory"]
MissingIdentityInput ==
    [Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FullRates)
        EXCEPT !.identity = FALSE]
MissingPeriodInput ==
    [Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FullRates)
        EXCEPT !.period = MissingPeriod]
ZeroPeriodInput ==
    [Input("idle-workspace",
          Evidence("stopped", "active", 60, 0, FALSE, "directory-scope"), FullRates)
        EXCEPT !.period = 0]
AllInputs == {
    MissingPriceScopeInput, MissingPricingDateInput, MissingQuoteSourceDateInput,
    MissingPricingEvidenceInput,
    IdlePricedInput, DirectoryAfterPricedWorkspaceInput,     DirectoryNoQuoteInput, DirectoryMissingPricingEvidenceInput,
    DirectoryMissingScopeInput, DirectoryActiveDependencyInput, DirectoryMissingDependencyInput,
    PublishableInput, PublishableExactWindowInput,
    DirectoryMissingEditionOfferInput, DirectoryPricedInput,
    UnresolvedQuoteInput, WrongCurrencyInput, StaleQuoteInput,
    WrongUnitInput, WrongServiceInput, WrongQuantityScopeInput, WrongQuotePeriodInput, WrongFeeUnitInput, WrongQuoteAsOfInput,
    StaleEffectiveQuoteInput, FutureSourceQuoteInput,
    WrongPriceScopeInput, MissingSourceInput, WrongAccountScopeInput, RunningWorkspaceInput,
    ActiveDependencyInput, MissingObservationInput, MissingDependenciesInput, MissingScopeInput,
    BelowWindowInput, ExactWindowInput, DirectoryBelowWindowInput, DirectoryExactWindowInput,
    RetentionLockedInput, DirectoryRetentionLockedInput, NoHoursInput, NoFeeInput, ZeroFeeInput,
    LargePricedInput, OverflowInput,
    DirectoryMismatchedEditionInput, DirectoryMissingEditionInput,
    NegativeRateInput, NegativeFeeInput,
    UnknownStateInput, DeletedDirectoryInput, MissingObservationInputDirectory, NegativeDaysInput,
    MismatchedKindInput, MissingIdentityInput, MissingPeriodInput, ZeroPeriodInput, NegativeDepsInput
}

QuoteValid(input) ==
    /\ input.rates.quote_resolved
    /\ input.rates.source_sha # ""
    /\ input.rates.source_date >= 0
    /\ input.rates.effective_date >= 0
    /\ input.evidence.identity_ref # ""
    /\ input.evidence.as_of >= 0
    /\ input.evidence.period # MissingPeriod
    /\ input.rates.quantity_scope = input.evidence.pricing_scope
    /\ input.rates.quote_period = input.evidence.period
    /\ input.rates.quote_as_of = input.evidence.as_of
    /\ input.rates.currency = "USD"
    /\ input.evidence.as_of >= input.rates.source_date
    /\ input.evidence.as_of - input.rates.source_date <= 30
    /\ input.evidence.as_of >= input.rates.effective_date
    /\ input.evidence.as_of - input.rates.effective_date <= 30
    /\ input.rates.price_scope = input.evidence.pricing_scope
    /\ IF input.check = "idle-workspace"
       THEN input.rates.hourly_unit = "bundle-hour"
            /\ input.rates.hourly_service = "workspaces"
       ELSE input.rates.fee_unit = "directory-month"
            /\ input.rates.fee_service = "directory-service"
            /\ input.rates.pricing_evidence.directory_edition = input.evidence.edition
            /\ input.rates.pricing_evidence.present
PricingEvidenceValid(input) ==
    /\ input.rates.pricing_evidence.present
    /\ input.rates.pricing_evidence.identity_ref = input.evidence.identity_ref
    /\ input.rates.pricing_evidence.period = input.evidence.period
    /\ input.rates.pricing_evidence.scope = input.evidence.pricing_scope
    /\ IF input.check = "idle-workspace"
       THEN input.rates.pricing_evidence.workspace_quantity = input.rates.hours
            /\ input.rates.pricing_evidence.workspace_rate = input.rates.hourly
       ELSE input.rates.pricing_evidence.directory_count = 1
            /\ input.rates.pricing_evidence.directory_rate = input.rates.fee
            /\ input.rates.pricing_evidence.directory_edition = input.evidence.edition


RatesPresent(input) ==
    /\ CASE input.check = "idle-workspace" -> /\ input.rates.hours # MissingRate
                                               /\ input.rates.hourly # MissingRate
       [] input.check = "unused-directory" -> /\ input.rates.fee # MissingRate
                                               /\ input.evidence.edition # "missing-edition"
                                               /\ input.evidence.edition = input.rates.edition
       [] OTHER -> FALSE
    /\ QuoteValid(input)
    /\ PricingEvidenceValid(input)
    /\ (input.check = "idle-workspace" => input.rates.hours >= 0 /\ input.rates.hourly >= 0)
    /\ (input.check = "unused-directory" => input.rates.fee >= 0)
    /\ (input.check = "unused-directory" => input.evidence.edition = input.rates.edition)

Eligible(input) ==
    /\ input.identity
    /\ input.period # MissingPeriod
    /\ input.kind = IF input.check = "idle-workspace" THEN "workspace" ELSE "directory"
    /\ CASE input.check = "idle-workspace" -> /\ input.evidence.ws_state = "stopped"
                                               /\ input.evidence.days >= 0
                                               /\ RatesPresent(input)
       [] input.check = "unused-directory" -> /\ input.evidence.scope # "unknown"
                                               /\ input.evidence.edition # "missing-edition"
                                               /\ input.evidence.edition = input.rates.edition
                                               /\ input.evidence.dir_state = "active"
                                               /\ input.evidence.days >= 0
                                               /\ input.evidence.deps >= 0
                                               /\ input.evidence.deps = 0
                                               /\ RatesPresent(input)
       [] OTHER -> FALSE

Delta(input) ==
    IF input.check = "idle-workspace"
    THEN input.rates.hours * input.rates.hourly
    ELSE input.rates.fee

Classify(input) ==
    IF ~input.identity \/ input.period = MissingPeriod
    THEN "not-assessed"
    ELSE IF input.kind # (IF input.check = "idle-workspace" THEN "workspace" ELSE "directory")
    THEN "not-eligible"
    ELSE IF input.check = "unused-directory" /\ input.evidence.scope = "unknown"
    THEN "not-assessed"
    ELSE IF input.check = "unused-directory" /\ input.evidence.edition = "missing-edition"
    THEN "not-assessed"
    ELSE IF input.check = "unused-directory" /\ input.evidence.edition # input.rates.edition
    THEN "not-assessed"
    ELSE IF input.check = "idle-workspace" /\ input.evidence.ws_state = "unknown"
    THEN "not-assessed"
    ELSE IF input.check = "unused-directory" /\ input.evidence.dir_state = "unknown"
    THEN "not-assessed"
    ELSE IF input.check = "idle-workspace" /\ input.evidence.days = MissingDays
    THEN "not-assessed"
    ELSE IF input.check = "unused-directory" /\ input.evidence.days = MissingDays
    THEN "not-assessed"
    ELSE IF input.check = "idle-workspace" /\ input.evidence.ws_state = "running"
    THEN "not-eligible"
    ELSE IF input.check = "unused-directory" /\ input.evidence.dir_state = "deleted"
    THEN "not-eligible"
    ELSE IF input.check = "unused-directory" /\ input.evidence.deps > 0
    THEN "not-eligible"
    ELSE IF input.evidence.days < 0
    THEN "not-assessed"
    ELSE IF input.check = "unused-directory" /\ input.evidence.deps < 0
    THEN "not-assessed"
    ELSE IF input.check = "idle-workspace" /\ input.rates.hours = MissingRate
    THEN "not-assessed"
    ELSE IF input.check = "idle-workspace" /\ input.rates.hourly = MissingRate
    THEN "not-assessed"
    ELSE IF input.check = "unused-directory" /\ input.rates.fee = MissingRate
    THEN "not-assessed"
    ELSE IF input.check = "idle-workspace" /\ input.rates.hours < 0
    THEN "not-assessed"
    ELSE IF input.check = "idle-workspace" /\ input.rates.hourly < 0
    THEN "not-assessed"
    ELSE IF ~QuoteValid(input)
    THEN "not-assessed"
    ELSE IF ~PricingEvidenceValid(input)
    THEN "not-assessed"
    ELSE IF input.check = "unused-directory" /\ input.rates.fee < 0
    THEN "not-assessed"
    ELSE IF input.evidence.days < IdleThreshold
    THEN "below-threshold"
    ELSE IF Delta(input) <= 0
    THEN "below-threshold"
    ELSE IF ~RepresentableI128(Delta(input))
    THEN "not-assessed"
    ELSE "priced"

PricedSavings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE NoSavings

PricedRemediation(input) ==
    IF Classify(input) = "priced"
    THEN IF input.evidence.locked
         THEN "none"
         ELSE IF input.check = "idle-workspace" THEN "stop-workspace" ELSE "delete-directory"
    ELSE "none"

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     remediation |-> PricedRemediation(input),
     input |-> input]

PublicationAllowed(result) ==
    /\ result.classification = "priced"
    /\ result.savings > 0
    /\ result.savings <= ModelU64Limit

PublishedSavings(result) ==
    IF PublicationAllowed(result) THEN <<result.savings>> ELSE <<>>

NoResult ==
    [classification |-> "not-eligible",
     savings |-> NoSavings,
     remediation |-> "none",
     input |-> Input("idle-workspace",
                     Evidence("unknown", "unknown", MissingDays, MissingDeps, FALSE, "unknown"),
                     Rates(MissingRate, MissingRate, MissingRate))]

Calls ==
    CASE Scenario = "happy" -> <<PublishableInput, PublishableInput>>
      [] Scenario = "failure" ->
           <<IdlePricedInput, NoHoursInput, RunningWorkspaceInput,
             DirectoryPricedInput, DirectoryMissingDependencyInput>>
      [] Scenario = "edge" -> <<PublishableExactWindowInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication, publication_history
vars == <<phase, call, public_result, consumer_result, history, publication, publication_history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ history' = Append(history, result)
    /\ phase' = "consume"
    /\ call' = call
    /\ UNCHANGED <<consumer_result, publication, publication_history>>

Consume ==
    /\ phase = "consume"
    /\ call \in 1..CallLimit
    /\ LET result == Result(public_result.input)
       IN /\ consumer_result' = result
          /\ publication' = PublishedSavings(result)
          /\ publication_history' = Append(publication_history, PublishedSavings(result))
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call
    /\ UNCHANGED <<public_result, history>>

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Consume \/ Terminal
Spec == Init /\ [][Next]_vars


EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.kind \in {"workspace", "directory"}
         /\ input.identity \in {TRUE, FALSE}
         /\ input.period \in {MissingPeriod, 0, 1}
         /\ input.evidence.ws_state \in WorkspaceStates
         /\ input.evidence.dir_state \in DirectoryStates
         /\ input.evidence.days \in DaysDomain
         /\ input.evidence.deps \in DepsDomain
         /\ input.evidence.scope \in Scopes
         /\ input.evidence.pricing_scope \in {"unknown", "account-region-period", "another-scope", "other-account-region"}
         /\ input.evidence.identity_ref \in {"", "evidence-ref"}
         /\ input.evidence.as_of \in {MissingDays, 100, 119, 120}
         /\ input.evidence.edition \in Editions
         /\ input.evidence.locked \in {TRUE, FALSE}
         /\ input.rates.hours \in RateDomain
         /\ input.rates.hourly \in RateDomain
         /\ input.rates.fee \in RateDomain
         /\ input.rates.edition \in Editions
         /\ input.rates.quote_resolved \in {TRUE, FALSE}
         /\ input.rates.source_sha \in {"", "sha256:published-index"}
         /\ input.rates.source_date \in {MissingDays, 80, 100, 110, 130}
         /\ input.rates.effective_date \in {80, 100}
         /\ input.rates.quote_period \in {1, 2}
         /\ input.rates.quote_as_of \in {119, 120}
         /\ input.rates.hourly_service \in {"workspaces", "directory-service"}
         /\ input.rates.fee_service \in {"directory-service"}
         /\ input.rates.pricing_evidence.workspace_quantity \in RateDomain
         /\ input.rates.pricing_evidence.workspace_rate \in RateDomain
         /\ input.rates.pricing_evidence.directory_count \in RateDomain
         /\ input.rates.pricing_evidence.directory_rate \in RateDomain
         /\ input.rates.currency \in {"USD", "EUR"}
         /\ input.rates.hourly_unit \in {"bundle-hour", "directory-month"}
         /\ input.rates.fee_unit \in {"directory-month", "bundle-hour"}
         /\ input.rates.pricing_evidence.present \in {TRUE, FALSE}
         /\ input.rates.pricing_evidence.identity_ref \in {"evidence-ref"}
         /\ input.rates.pricing_evidence.period \in {1, 2}
         /\ input.rates.pricing_evidence.scope \in {"account-region-period", "another-scope"}
         /\ input.rates.pricing_evidence.directory_edition \in Editions
         /\ input.rates.quantity_scope \in {"account-region-period", "another-scope"}
         /\ input.rates.price_scope \in {"account-region-period", "another-scope", "other-account-region"}

TypeOK ==
    /\ EvidenceTypes
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "consume", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<>>} \cup {<<result.savings>> : result \in ResultDomain}
    /\ publication_history \in Seq({<<>>} \cup {<<result.savings>> : result \in ResultDomain})
    /\ Len(publication_history) <= CallLimit
    /\ \A result \in ResultDomain :
          result.savings = NoSavings
          \/ (result.savings > 0 /\ RepresentableI128(result.savings))

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        Eligible(input) => Classify(input) # "not-eligible"
    /\ Classify(RunningWorkspaceInput) = "not-eligible"
    /\ Classify(ActiveDependencyInput) = "not-eligible"
    /\ Classify(DeletedDirectoryInput) = "not-eligible"
    /\ Classify(IdlePricedInput) = "priced"
    /\ Classify(DirectoryPricedInput) = "priced"
    /\ PricedSavings(DirectoryPricedInput) = 1500
    /\ PricedRemediation(DirectoryPricedInput) = "delete-directory"
    /\ Classify(DirectoryMissingEditionOfferInput) = "not-assessed"
    /\ Classify(DirectoryMismatchedEditionInput) = "not-assessed"
    /\ Classify(DirectoryMissingEditionInput) = "not-assessed"
    /\ Classify(DirectoryNoQuoteInput) = "not-assessed"
    /\ Classify(DirectoryMissingPricingEvidenceInput) = "not-assessed"
    /\ PricedSavings(DirectoryMissingPricingEvidenceInput) = NoSavings
    /\ Classify(DirectoryMissingScopeInput) = "not-assessed"
    /\ Classify(DirectoryActiveDependencyInput) = "not-eligible"
    /\ Classify(DirectoryAfterPricedWorkspaceInput) = "not-assessed"
    /\ Classify(UnknownStateInput) = "not-assessed"
    /\ Classify(MismatchedKindInput) = "not-eligible"
    /\ Classify(MissingIdentityInput) = "not-assessed"
    /\ Classify(MissingPeriodInput) = "not-assessed"
    /\ Classify(ZeroPeriodInput) = "priced"

PriceAuthorityRejectsUnprovenQuotes ==
    /\ Classify(WrongServiceInput) = "not-assessed"
    /\ Classify(WrongQuantityScopeInput) = "not-assessed"
    /\ Classify(WrongQuotePeriodInput) = "not-assessed"
    /\ Classify(WrongQuoteAsOfInput) = "not-assessed"
    /\ Classify(WrongFeeUnitInput) = "not-assessed"
    /\ Classify(MissingPriceScopeInput) = "not-assessed"
    /\ Classify(MissingPricingDateInput) = "not-assessed"
    /\ Classify(MissingQuoteSourceDateInput) = "not-assessed"
    /\ Classify(MissingPricingEvidenceInput) = "not-assessed"
    /\ PricedSavings(MissingPricingEvidenceInput) = NoSavings
    /\ Classify(UnresolvedQuoteInput) = "not-assessed"
    /\ Classify(WrongCurrencyInput) = "not-assessed"
    /\ Classify(StaleQuoteInput) = "not-assessed"
    /\ Classify(StaleEffectiveQuoteInput) = "not-assessed"
    /\ Classify(FutureSourceQuoteInput) = "not-assessed"
    /\ Classify(WrongUnitInput) = "not-assessed"
    /\ Classify(WrongPriceScopeInput) = "not-assessed"
    /\ Classify(MissingSourceInput) = "not-assessed"
    /\ Classify(WrongAccountScopeInput) = "not-assessed"
    /\ Classify(IdlePricedInput) = "priced"
ThresholdEitherSide ==
    ((Classify(ExactWindowInput) = "priced") <=>
        (ExactWindowInput.evidence.days >= IdleThreshold /\ Delta(ExactWindowInput) > 0))
    /\ ((Classify(BelowWindowInput) = "priced") <=>
        (BelowWindowInput.evidence.days >= IdleThreshold /\ Delta(BelowWindowInput) > 0))
    /\ ((Classify(DirectoryExactWindowInput) = "priced") <=>
        (DirectoryExactWindowInput.evidence.days >= IdleThreshold /\ Delta(DirectoryExactWindowInput) > 0))
    /\ ((Classify(DirectoryBelowWindowInput) = "priced") <=>
        (DirectoryBelowWindowInput.evidence.days >= IdleThreshold /\ Delta(DirectoryBelowWindowInput) > 0))
    /\ Delta(ExactWindowInput) = 1000
    /\ Delta(BelowWindowInput) = 1000
    /\ Delta(DirectoryExactWindowInput) = 1500
    /\ Delta(DirectoryBelowWindowInput) = 1500

MissingEvidenceAndNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = NoSavings


PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Delta(input)

RetentionLocksGuidanceNotPrice ==
    Classify(RetentionLockedInput) = "priced"
    /\ PricedSavings(RetentionLockedInput) = 1000
    /\ PricedRemediation(RetentionLockedInput) = "none"
    /\ PricedRemediation(IdlePricedInput) = "stop-workspace"
    /\ Classify(DirectoryMissingEditionOfferInput) = "not-assessed"
    /\ PricedSavings(DirectoryMissingEditionOfferInput) = NoSavings
    /\ PricedRemediation(DirectoryMissingEditionOfferInput) = "none"

ZeroSavingsNeverPriced ==
    \A input \in AllInputs :
        (Delta(input) <= 0 /\ Classify(input) \in {"priced", "below-threshold"}) =>
            Classify(input) = "below-threshold"
    /\ Classify(ZeroFeeInput) = "below-threshold"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "consume" => Len(history) = call)
    /\ (phase = "done" => Len(history) = call)
    /\ Len(publication_history) = (IF phase = "ready" /\ call = 1 THEN 0 ELSE
          IF phase = "ready" THEN call - 1 ELSE
          IF phase = "consume" THEN call - 1 ELSE call)
    /\ \A i \in 1..Len(publication_history) :
          publication_history[i] = PublishedSavings(Result(Calls[i]))
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (phase = "consume" =>
          consumer_result = IF call = 1 THEN NoResult ELSE Result(Calls[call - 1]))
    /\ (phase \in {"ready", "done"} => consumer_result = public_result)
    /\ (phase = "ready" /\ call = 1 => consumer_result = NoResult)

NoUnverifiedPublication ==
    /\ (consumer_result.classification = "not-assessed" => publication = <<>>)
    /\ (consumer_result.savings = NoSavings => publication = <<>>)
    /\ (consumer_result.savings # NoSavings => consumer_result.classification = "priced")
    /\ (consumer_result.classification = "not-eligible" => publication = <<>>)
    /\ (consumer_result.classification = "below-threshold" => publication = <<>>)
    /\ (PublicationAllowed(consumer_result) => publication = <<consumer_result.savings>>)
    /\ (~PublicationAllowed(consumer_result) => publication = <<>>)
    /\ (consumer_result = NoResult => publication = <<>>)
    /\ PublicationAllowed(Result(IdlePricedInput))
    /\ PublishedSavings(Result(IdlePricedInput)) = <<1000>>
    /\ PublicationAllowed(Result(PublishableInput))
    /\ PublishedSavings(Result(PublishableInput)) = <<1000>>
    /\ PublicationAllowed(Result(PublishableExactWindowInput))

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(PublishableInput)
    /\ history[2] = Result(PublishableInput)
    /\ history[1] = history[2]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ history[1].remediation = "stop-workspace"
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<1000>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ Classify(NoHoursInput) = "not-assessed"
    /\ PricedSavings(NoHoursInput) = NoSavings
    /\ Classify(RunningWorkspaceInput) = "not-eligible"
    /\ Classify(DirectoryMissingDependencyInput) = "not-assessed"
    /\ PricedSavings(DirectoryMissingDependencyInput) = NoSavings
    /\ Classify(DirectoryActiveDependencyInput) = "not-eligible"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 5
    /\ history[1] = Result(IdlePricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ history[2] = Result(NoHoursInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = NoSavings
    /\ history[2] # history[1]
    /\ history[3] = Result(RunningWorkspaceInput)
    /\ history[3].classification = "not-eligible"
    /\ history[3].savings = NoSavings
    /\ history[3] # history[2]
    /\ history[4] = Result(DirectoryPricedInput)
    /\ history[4].classification = "priced"
    /\ history[4].savings = 1500
    /\ history[4].remediation = "delete-directory"
    /\ history[5] = Result(DirectoryMissingDependencyInput)
    /\ history[5].classification = "not-assessed"
    /\ history[5].savings = NoSavings
    /\ history[5].remediation = "none"
    /\ history[5] # history[4]
    /\ public_result = history[5]
    /\ consumer_result = history[5]
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = NoSavings
    /\ publication = <<>>
    /\ publication_history = <<PublishedSavings(Result(IdlePricedInput)),
        PublishedSavings(Result(NoHoursInput)),
        PublishedSavings(Result(RunningWorkspaceInput)),
        PublishedSavings(Result(DirectoryPricedInput)),
        PublishedSavings(Result(DirectoryMissingDependencyInput))>>
    /\ publication_history[1] = <<1000>>
    /\ publication_history[2] = <<>>
    /\ publication_history[3] = <<>>
    /\ publication_history[4] = <<1500>>
    /\ publication_history[5] = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(PublishableExactWindowInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ PublishableExactWindowInput.evidence.days = IdleThreshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<1000>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
PeriodPresence ==
    /\ Classify(IdlePricedInput) = "priced"
    /\ Classify(MissingPeriodInput) = "not-assessed"
    /\ Classify(ZeroPeriodInput) = "priced"
    /\ MissingEvidenceAndNoSavings

DirectoryEditionBound ==
    /\ PriceAuthorityRejectsUnprovenQuotes
    /\ Classify(DirectoryPricedInput) = "priced"
    /\ PricedSavings(DirectoryPricedInput) = 1500
    /\ Classify(DirectoryMissingEditionOfferInput) = "not-assessed"
    /\ PricedSavings(DirectoryMissingEditionOfferInput) = NoSavings
    /\ Classify(DirectoryNoQuoteInput) = "not-assessed"
    /\ PricedSavings(DirectoryNoQuoteInput) = NoSavings
    /\ Classify(DirectoryMissingDependencyInput) = "not-assessed"
    /\ PricedSavings(DirectoryMissingDependencyInput) = NoSavings
    /\ Classify(DirectoryMissingScopeInput) = "not-assessed"
    /\ PricedSavings(DirectoryMissingScopeInput) = NoSavings
    /\ Classify(DirectoryActiveDependencyInput) = "not-eligible"
    /\ Classify(DirectoryRetentionLockedInput) = "priced"
    /\ PricedSavings(DirectoryRetentionLockedInput) = 1500
    /\ PricedRemediation(DirectoryRetentionLockedInput) = "none"
    /\ Classify(DirectoryExactWindowInput) = "priced"
    /\ PricedSavings(DirectoryExactWindowInput) = 1500
    /\ DirectoryExactWindowInput.evidence.days = IdleThreshold
    /\ DirectoryExactWindowInput.evidence.deps = 0
    /\ Classify(DirectoryAfterPricedWorkspaceInput) = "not-assessed"
    /\ PricedSavings(DirectoryAfterPricedWorkspaceInput) = NoSavings
    /\ PricedRemediation(DirectoryAfterPricedWorkspaceInput) = "none"
    /\ Classify(DirectoryBelowWindowInput) = "below-threshold"
    /\ PricedSavings(DirectoryBelowWindowInput) = NoSavings

DirectoryWindowEitherSide ==
    /\ Classify(DirectoryMissingEditionOfferInput) = "not-assessed"
    /\ Classify(DirectoryExactWindowInput) = "priced"
    /\ PricedSavings(DirectoryExactWindowInput) = 1500
    /\ PricedSavings(DirectoryMissingEditionOfferInput) = NoSavings
    /\ Classify(DirectoryBelowWindowInput) = "below-threshold"
    /\ PricedSavings(DirectoryBelowWindowInput) = NoSavings
    /\ DirectoryExactWindowInput.evidence.days = IdleThreshold
    /\ DirectoryExactWindowInput.evidence.deps = 0
    /\ DirectoryBelowWindowInput.evidence.days = IdleThreshold - 1
    /\ PricedSavings(DirectoryBelowWindowInput) = NoSavings

OverflowStaysUnpriced ==
    /\ Classify(OverflowInput) = "not-assessed"
    /\ PricedSavings(OverflowInput) = NoSavings


=============================================================================
