---- MODULE AssessmentAir09 ----
EXTENDS Naturals, FiniteSets, Sequences

AmountAtLimit == "7777777777777777777777777777777777777777777777777777777777777777"
Amounts == {"12.50", "8.00", "99.99", "0", "", AmountAtLimit}
AmountLengths == {0, 1, 2, 4, 5, 64}
Currencies == {"USD", "EUR"}
Periods == {"monthly", "quarterly"}
ResourceKeys == {
    [account |-> "123456789012", region |-> "us-east-1", kind |-> "AWS::EC2::Instance", id |-> "i-0abc1234"],
    [account |-> "999999999999", region |-> "us-east-1", kind |-> "AWS::EC2::Instance", id |-> "i-0abc1234"],
    [account |-> "123456789012", region |-> "us-west-2", kind |-> "AWS::EC2::Instance", id |-> "i-0abc1234"]
}
Phases == {"ready", "projected", "adverse", "recovered", "rejected"}
EvidenceStates == {"bound", "unbound"}
EvidenceOccurrences == {1, 2}
AmountOrigins == {"recommendation", "none"}

Header == "account,amount,currency,period,coverage"
HeaderBytes == Len(Header) + 2
MaxOutputBytes == 1048576
RowBytes(account, amount, currency, period, coverage) ==
    Len(account) + Len(amount) + Len(currency) + Len(period) + Len(coverage) + 6

MAX_AMOUNT_BYTES == 64
AmountLengthValid(amount) == Len(amount) > 0 /\ Len(amount) <= MAX_AMOUNT_BYTES
AmountValueValid(amount) == amount = "" \/ AmountLengthValid(amount)
OptionalAmountValid(amount) == AmountValueValid(amount)
CurrencyLengthValid(currency) == Len(currency) = 3
CurrencyUppercase(currency) == currency \in {"USD", "EUR"}
CoverageValue == {"known", "unknown"}

VARIABLES recommendationAmount, currency, period, consent, findingCost, evidence, evidenceOccurrences,
    viewResource, safeResource, redactAccount, csvAccount, amount, amountOrigin, coverage, phase, csvBytes
vars == <<recommendationAmount, currency, period, consent, findingCost, evidence, evidenceOccurrences,
    viewResource, safeResource, redactAccount, csvAccount, amount, amountOrigin, coverage, phase, csvBytes>>

Init ==
    /\ recommendationAmount \in Amounts
    /\ currency \in Currencies
    /\ period \in Periods
    /\ consent \in BOOLEAN
    /\ findingCost \in Amounts
    /\ evidence \in EvidenceStates
    /\ evidenceOccurrences \in EvidenceOccurrences
    /\ viewResource \in ResourceKeys
    /\ safeResource \in ResourceKeys
    /\ redactAccount \in BOOLEAN
    /\ csvAccount = ""
    /\ amount = ""
    /\ amountOrigin = "none"
    /\ coverage = "unknown"
    /\ phase = "ready"
    /\ csvBytes = HeaderBytes
    /\ OptionalAmountValid(recommendationAmount)
    /\ CurrencyLengthValid(currency)
    /\ CurrencyUppercase(currency)
    /\ coverage \in CoverageValue

Project ==
    /\ phase = "ready"
    /\ evidence = "bound"
    /\ evidenceOccurrences = 1
    /\ viewResource = safeResource
    /\ csvAccount' = IF redactAccount THEN "" ELSE viewResource.account
    /\ phase' = "projected"
    /\ amount' = IF consent /\ recommendationAmount # ""
        THEN recommendationAmount ELSE ""
    /\ amountOrigin' = IF consent /\ recommendationAmount # ""
        THEN "recommendation" ELSE "none"
    /\ coverage' = IF consent /\ recommendationAmount # ""
        THEN "known" ELSE "unknown"
    /\ OptionalAmountValid(amount')
    /\ CurrencyLengthValid(currency)
    /\ CurrencyUppercase(currency)
    /\ csvBytes' = HeaderBytes + RowBytes(csvAccount', amount', currency, period, coverage')
    /\ UNCHANGED <<recommendationAmount, currency, period, consent, findingCost, evidence,
        evidenceOccurrences, viewResource, safeResource, redactAccount>>

WithholdRecommendation ==
    /\ phase = "projected"
    /\ phase' = "adverse"
    /\ recommendationAmount' = ""
    /\ csvAccount' = csvAccount
    /\ amount' = ""
    /\ amountOrigin' = "none"
    /\ coverage' = "unknown"
    /\ OptionalAmountValid(amount')
    /\ CurrencyLengthValid(currency)
    /\ CurrencyUppercase(currency)
    /\ csvBytes' = HeaderBytes + RowBytes(csvAccount', amount', currency, period, coverage')
    /\ UNCHANGED <<currency, period, consent, findingCost, evidence,
        evidenceOccurrences, viewResource, safeResource, redactAccount>>

WithholdConsent ==
    /\ phase = "projected"
    /\ phase' = "adverse"
    /\ consent' = FALSE
    /\ recommendationAmount' = recommendationAmount
    /\ csvAccount' = csvAccount
    /\ amount' = ""
    /\ amountOrigin' = "none"
    /\ coverage' = "unknown"
    /\ recommendationAmount' = recommendationAmount
    /\ OptionalAmountValid(amount')
    /\ CurrencyLengthValid(currency)
    /\ CurrencyUppercase(currency)
    /\ csvBytes' = HeaderBytes + RowBytes(csvAccount', amount', currency, period, coverage')
    /\ UNCHANGED <<currency, period, findingCost, evidence, evidenceOccurrences,
        viewResource, safeResource, redactAccount>>

Recover ==
    /\ phase = "adverse"
    /\ phase' = "recovered"
    /\ recommendationAmount' = "8.00"
    /\ consent' = TRUE
    /\ csvAccount' = csvAccount
    /\ amount' = "8.00"
    /\ amountOrigin' = "recommendation"
    /\ coverage' = "known"
    /\ OptionalAmountValid(amount')
    /\ CurrencyLengthValid(currency)
    /\ CurrencyUppercase(currency)
    /\ csvBytes' = HeaderBytes + RowBytes(csvAccount', amount', currency, period, coverage')
    /\ UNCHANGED <<currency, period, findingCost, evidence, evidenceOccurrences,
        viewResource, safeResource, redactAccount>>

RejectBinding ==
    /\ phase = "ready"
    /\ (evidence = "unbound" \/ evidenceOccurrences # 1 \/ viewResource # safeResource)
    /\ phase' = "rejected"
    /\ UNCHANGED <<recommendationAmount, currency, period, consent, findingCost,
        evidence, evidenceOccurrences, viewResource, safeResource, redactAccount, csvAccount,
        amount, amountOrigin, coverage, csvBytes>>

TerminalStutter ==
    /\ phase \in {"recovered", "rejected"}
    /\ UNCHANGED vars

Next == Project \/ WithholdRecommendation \/ WithholdConsent \/ Recover
    \/ RejectBinding \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ recommendationAmount \in Amounts
    /\ OptionalAmountValid(recommendationAmount)
    /\ currency \in Currencies
    /\ CurrencyLengthValid(currency)
    /\ CurrencyUppercase(currency)
    /\ period \in Periods
    /\ consent \in BOOLEAN
    /\ findingCost \in Amounts
    /\ evidence \in EvidenceStates
    /\ evidenceOccurrences \in EvidenceOccurrences
    /\ viewResource \in ResourceKeys
    /\ safeResource \in ResourceKeys
    /\ redactAccount \in BOOLEAN
    /\ csvAccount \in {"", "123456789012", "999999999999"}
    /\ amount \in Amounts
    /\ amountOrigin \in AmountOrigins
    /\ coverage \in {"known", "unknown"}
    /\ phase \in Phases
    /\ csvBytes \in HeaderBytes..MaxOutputBytes

RecommendationIsSoleAmountSource ==
    /\ (amountOrigin = "recommendation" => amount = recommendationAmount)
    /\ (amountOrigin = "none" => amount = "")
    /\ (phase \in {"projected", "adverse", "recovered"} =>
        amount = IF consent /\ recommendationAmount # ""
            THEN recommendationAmount ELSE "")
    /\ (phase \in {"projected", "adverse", "recovered"} =>
        amountOrigin = IF consent /\ recommendationAmount # ""
            THEN "recommendation" ELSE "none")

ConsentAndRecommendationOnly ==
    /\ (amount # "" => consent /\ recommendationAmount = amount)
    /\ (coverage = "known" => consent /\ recommendationAmount = amount /\ amount # "")
    /\ (coverage = "unknown" => amount = "")

FullResourceIdentityBoundProjection ==
    phase \in {"projected", "adverse", "recovered"} => viewResource = safeResource

RedactedAccountIsBlank == redactAccount => csvAccount = ""
VisibleAccountMatchesBoundResource ==
    phase \in {"projected", "adverse", "recovered"} /\ ~redactAccount
        => csvAccount = viewResource.account

NoFindingCostSubstitution ==
    phase \in {"projected", "adverse", "recovered"} =>
        amount = IF consent /\ recommendationAmount # ""
            THEN recommendationAmount ELSE ""

RejectBindingPreservesRejectionReason ==
    phase = "rejected" => evidence = "unbound" \/ evidenceOccurrences # 1
        \/ viewResource # safeResource

NoUnknownAsZero == (coverage = "unknown" => amount = "")
NoNumericZeroForUnknown == (coverage = "unknown" => amount # "0")
NoUnconsentedAmount == (amount # "" => consent)
NoUnboundedAmount == OptionalAmountValid(recommendationAmount) /\ AmountValueValid(amount)
AmountLengthsWithinLimit == \A candidate \in Amounts :
    Len(candidate) \in AmountLengths /\ Len(candidate) <= MAX_AMOUNT_BYTES
ValidCurrency == CurrencyLengthValid(currency) /\ CurrencyUppercase(currency)
BoundedCsv == csvBytes \in HeaderBytes..MaxOutputBytes
ValidOutputHasSingleLine == csvBytes = HeaderBytes \/
    csvBytes = HeaderBytes + RowBytes(csvAccount, amount, currency, period, coverage)

HappyWitness == phase = "projected" /\ amount = "12.50" /\ coverage = "known"
WithheldWitness == phase = "adverse" /\ consent
    /\ recommendationAmount = "" /\ amount = "" /\ coverage = "unknown"
AmountLimitWitness == phase = "projected" /\ recommendationAmount = AmountAtLimit
    /\ amount = AmountAtLimit /\ AmountLengthValid(amount)
CurrencyBoundaryWitness == phase = "projected" /\ currency = "EUR"
RecoveryWitness == phase = "recovered" /\ amount = "8.00" /\ coverage = "known"
CostConsentWithheldWitness == phase = "adverse" /\ consent = FALSE
    /\ amount = "" /\ coverage = "unknown"
NotReachedHappy == ~HappyWitness
NotReachedWithheld == ~WithheldWitness
NotReachedAmountLimit == ~AmountLimitWitness
NotReachedCurrencyBoundary == ~CurrencyBoundaryWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedCostConsentWithheld == ~CostConsentWithheldWitness
MismatchedAccountRejectedWitness == phase = "rejected"
    /\ viewResource.account # safeResource.account
NotReachedMismatchedAccountRejected == ~MismatchedAccountRejectedWitness
MismatchedResourceRejectedWitness == phase = "rejected" /\ viewResource # safeResource
NotReachedMismatchedResourceRejected == ~MismatchedResourceRejectedWitness
DuplicateFindingRejectedWitness == phase = "rejected" /\ evidenceOccurrences = 2
NotReachedDuplicateFindingRejected == ~DuplicateFindingRejectedWitness
RedactedAccountBlankWitness == phase = "projected" /\ redactAccount /\ csvAccount = ""
NotReachedRedactedAccountBlank == ~RedactedAccountBlankWitness
====
