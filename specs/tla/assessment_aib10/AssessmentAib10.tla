---- MODULE AssessmentAib10 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario

Scenarios == {"happy", "failure", "edge", "empty", "partial", "duplicate",
             "signed", "currency", "missing-source", "zero", "linkage", "excess",
             "source-types", "invalid-source"}
ASSUME Scenario \in Scenarios

VARIABLES phase, call, request, fresh, visible, consumed, history
vars == <<phase, call, request, fresh, visible, consumed, history>>

UsageLineTypes == {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"}
DiscountSourceTypes == {"Discount", "EdpDiscount", "PrivateRateDiscount",
                        "BundledDiscount", "SavingsPlanNegation", "Credit"}

NormalizedEvidence(payer, account, regionValue, serviceValue, usage, periodValue, resource) ==
    [payer_account |-> payer,
     usage_account |-> account,
     region |-> regionValue,
     service |-> serviceValue,
     usage |-> usage,
     period |-> periodValue,
     resource_id |-> resource]

Normalized(usage, resource) ==
    NormalizedEvidence("payer-A", "usage-A", "us-east-1", "AmazonEC2",
                       usage, "2026-10", resource)

CurLineWithNormalized(kind, units, currency, rowNumber, normalized) ==
    [lineItemType |-> kind,
     amount |-> [scaled_units |-> units, currency |-> currency],
     normalized |-> normalized,
     row_number |-> rowNumber]

CurLine(kind, units, currency, rowNumber, usage, resource) ==
    CurLineWithNormalized(kind, units, currency, rowNumber,
                          Normalized(usage, resource))

UsageRow(kind, units, rowNumber, usage, resource) ==
    CurLine(kind, units, "USD", rowNumber, usage, resource)

UsageRowInCurrency(kind, units, currency, rowNumber, usage, resource) ==
    CurLine(kind, units, currency, rowNumber, usage, resource)

UsageRowWithNormalized(kind, units, rowNumber, normalized) ==
    CurLineWithNormalized(kind, units, "USD", rowNumber, normalized)

DiscountRow(units, rowNumber, usage) ==
    CurLine("Discount", units, "USD", rowNumber, usage, "i-0123")

CreditRow(units, rowNumber, usage) ==
    CurLine("Credit", units, "USD", rowNumber, usage, "i-0123")

DiscountSourceRow(kind, units, rowNumber, usage) ==
    CurLine(kind, units, "USD", rowNumber, usage, "i-0123")

NoLine == CurLine("none", 0, "none", 0, "none", "none")
NoRequestBase == [expected_row_count |-> 0, rows |-> <<>>, discount |-> NoLine]
NoResult == [status |-> "none", reason |-> "none", allocations |-> <<>>,
             unallocated |-> 0, totalDiscount |-> 0]

ChargeGroupKey(line) ==
    <<line.normalized.payer_account,
      line.normalized.usage_account,
      line.normalized.region,
      line.normalized.service,
      line.normalized.usage,
      line.normalized.period,
      line.normalized.resource_id,
      line.amount.currency>>

Allocation(rowNumber, units, group) ==
    [row_number |-> rowNumber, amount |-> units, group |-> group]

SuccessRequest ==
    [expected_row_count |-> 3,
     rows |-> <<UsageRow("Usage", 2, 11, "BoxUsage:m5.large", "i-0123"),
               UsageRow("DiscountedUsage", 3, 12, "BoxUsage:m5.large", "i-0123"),
               DiscountRow(-5, 20, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-5, 20, "BoxUsage:m5.large")]

RecoveryRequest ==
    [expected_row_count |-> 3,
     rows |-> <<UsageRow("Usage", 2, 11, "BoxUsage:m5.large", "i-0123"),
               UsageRow("DiscountedUsage", 3, 12, "BoxUsage:m5.large", "i-0123"),
               DiscountRow(-4, 21, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-4, 21, "BoxUsage:m5.large")]

FailureRequest ==
    [expected_row_count |-> 2,
     rows |-> <<UsageRow("Usage", 7, 31, "BoxUsage:m6.large", "i-0123"),
               DiscountRow(-4, 30, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-4, 30, "BoxUsage:m5.large")]

EdgeRequest ==
    [expected_row_count |-> 3,
     rows |-> <<UsageRow("Usage", 3, 42, "BoxUsage:m5.large", "i-0123"),
               UsageRow("Usage", 2, 41, "BoxUsage:m5.large", "i-0123"),
               DiscountRow(-4, 40, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-4, 40, "BoxUsage:m5.large")]

ExcessRequest ==
    [expected_row_count |-> 2,
     rows |-> <<UsageRow("Usage", 10, 131, "BoxUsage:m5.large", "i-0123"),
               DiscountRow(-15, 130, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-15, 130, "BoxUsage:m5.large")]

EmptyRequest ==
    [expected_row_count |-> 1,
     rows |-> <<DiscountRow(-4, 50, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-4, 50, "BoxUsage:m5.large")]

PartialRequest ==
    [expected_row_count |-> 3,
     rows |-> <<DiscountRow(-15, 60, "BoxUsage:m5.large"),
               UsageRow("Usage", 10, 61, "BoxUsage:m5.large", "i-0123"),
               UsageRow("Usage", 2, 62, "BoxUsage:m5.large", "i-0123")>>,
     discount |-> DiscountRow(-15, 60, "BoxUsage:m5.large")]

SubstitutedRequest ==
    [expected_row_count |-> 3,
     rows |-> <<UsageRow("Usage", 200, 11, "BoxUsage:m5.large", "i-0123"),
               UsageRow("DiscountedUsage", 300, 12, "BoxUsage:m5.large", "i-0123"),
               DiscountRow(-5, 20, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-5, 20, "BoxUsage:m5.large")]

DuplicateRequest ==
    [expected_row_count |-> 3,
     rows |-> <<UsageRow("Usage", 2, 71, "BoxUsage:m5.large", "i-0123"),
               UsageRow("Usage", 3, 71, "BoxUsage:m5.large", "i-0123"),
               DiscountRow(-4, 70, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-4, 70, "BoxUsage:m5.large")]

SignedRequest ==
    [expected_row_count |-> 3,
     rows |-> <<UsageRow("Usage", 2, 81, "BoxUsage:m5.large", "i-0123"),
               UsageRow("DiscountedUsage", 3, 82, "BoxUsage:m5.large", "i-0123"),
               CreditRow(5, 80, "BoxUsage:m5.large")>>,
     discount |-> CreditRow(5, 80, "BoxUsage:m5.large")]

SupportedSourceTypes == <<"Discount", "EdpDiscount", "PrivateRateDiscount",
                         "BundledDiscount", "SavingsPlanNegation", "Credit">>

SourceTypeAmount(kind) == IF kind = "Credit" THEN 1 ELSE -1

SourceTypeRequest(kind) ==
    [expected_row_count |-> 2,
     rows |-> <<DiscountSourceRow(kind, SourceTypeAmount(kind), 200,
                                  "BoxUsage:m5.large"),
               UsageRow("Usage", 2, 201, "BoxUsage:m5.large", "i-0123")>>,
     discount |-> DiscountSourceRow(kind, SourceTypeAmount(kind), 200,
                                    "BoxUsage:m5.large")]

InvalidSourceRequest ==
    [expected_row_count |-> 2,
     rows |-> <<UsageRow("Usage", -1, 220, "BoxUsage:m5.large", "i-0123"),
               UsageRow("Usage", 2, 221, "BoxUsage:m5.large", "i-0123")>>,
     discount |-> UsageRow("Usage", -1, 220, "BoxUsage:m5.large", "i-0123")]

CurrencyRequest ==
    [expected_row_count |-> 2,
     rows |-> <<UsageRowInCurrency("Usage", 3, "EUR", 91,
                                  "BoxUsage:m5.large", "i-0123"),
               DiscountRow(-4, 90, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-4, 90, "BoxUsage:m5.large")]

MissingSourceRequest ==
    [expected_row_count |-> 2,
     rows |-> <<UsageRow("Usage", 2, 101, "BoxUsage:m5.large", "i-0123"),
               UsageRow("DiscountedUsage", 3, 102, "BoxUsage:m5.large", "i-0123")>>,
     discount |-> DiscountRow(-4, 100, "BoxUsage:m5.large")]

ZeroRequest ==
    [expected_row_count |-> 2,
     rows |-> <<UsageRow("Usage", 2, 111, "BoxUsage:m5.large", "i-0123"),
               DiscountRow(0, 110, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(0, 110, "BoxUsage:m5.large")]

LinkageRequest ==
    [expected_row_count |-> 8,
     rows |-> <<UsageRowWithNormalized(
                   "Usage", 1, 121,
                   NormalizedEvidence("payer-B", "usage-A", "us-east-1",
                                      "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                      "i-0123")),
               UsageRowWithNormalized(
                   "Usage", 1, 122,
                   NormalizedEvidence("payer-A", "usage-B", "us-east-1",
                                      "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                      "i-0123")),
               UsageRowWithNormalized(
                   "Usage", 1, 123,
                   NormalizedEvidence("payer-A", "usage-A", "eu-west-1",
                                      "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                      "i-0123")),
               UsageRowWithNormalized(
                   "Usage", 1, 124,
                   NormalizedEvidence("payer-A", "usage-A", "us-east-1",
                                      "AmazonS3", "BoxUsage:m5.large", "2026-10",
                                      "i-0123")),
               UsageRowWithNormalized(
                   "Usage", 1, 125,
                   NormalizedEvidence("payer-A", "usage-A", "us-east-1",
                                      "AmazonEC2", "BoxUsage:m5.large", "2026-11",
                                      "i-0123")),
               UsageRowWithNormalized(
                   "Usage", 1, 126,
                   NormalizedEvidence("payer-A", "usage-A", "us-east-1",
                                      "AmazonEC2", "BoxUsage:m6.large", "2026-10",
                                      "i-0123")),
               UsageRowWithNormalized(
                   "Usage", 1, 127,
                   NormalizedEvidence("payer-A", "usage-A", "us-east-1",
                                      "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                      "i-9999")),
               DiscountRow(-1, 120, "BoxUsage:m5.large")>>,
     discount |-> DiscountRow(-1, 120, "BoxUsage:m5.large")]

CallLimit ==
    IF Scenario = "happy" THEN 2
    ELSE IF Scenario = "source-types" THEN Len(SupportedSourceTypes)
    ELSE IF Scenario = "invalid-source" THEN 1
    ELSE IF Scenario = "partial" THEN 5
    ELSE IF Scenario \in {"edge", "empty", "signed", "currency", "zero", "linkage", "excess"} THEN 1
    ELSE 3

BaseRequestAt(i) ==
    IF Scenario = "source-types" THEN SourceTypeRequest(SupportedSourceTypes[i])
    ELSE IF Scenario = "invalid-source" THEN InvalidSourceRequest
    ELSE IF Scenario = "happy" THEN SuccessRequest
    ELSE IF Scenario = "excess" THEN ExcessRequest
    ELSE IF Scenario = "edge" THEN EdgeRequest
    ELSE IF Scenario = "empty" THEN EmptyRequest
    ELSE IF Scenario = "signed" THEN SignedRequest
    ELSE IF Scenario = "currency" THEN CurrencyRequest
    ELSE IF Scenario = "failure" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN FailureRequest ELSE RecoveryRequest
    ELSE IF Scenario = "partial" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN PartialRequest
        ELSE IF i = 3 THEN SubstitutedRequest
        ELSE IF i = 4 THEN SuccessRequest ELSE RecoveryRequest
    ELSE IF Scenario = "missing-source" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN MissingSourceRequest ELSE RecoveryRequest
    ELSE IF Scenario = "duplicate" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN DuplicateRequest ELSE RecoveryRequest
    ELSE IF Scenario = "zero" THEN ZeroRequest
    ELSE IF Scenario = "linkage" THEN LinkageRequest
    ELSE SuccessRequest

ContentDigest(content) == [row_count |-> Len(content), exact_content |-> content]

RequestWithEvidence(requestValue, mode, manifestRows) ==
    [expected_row_count |-> requestValue.expected_row_count,
     rows |-> requestValue.rows,
     discount |-> requestValue.discount,
     evidence |-> [mode |-> mode,
                   manifest |-> [provenance |-> IF mode \in {"partial-rows", "none"}
                                                   THEN "none"
                                                   ELSE "validated-manifest",
                                row_count |-> Len(manifestRows),
                                content_digest |-> ContentDigest(manifestRows)],
                   captured_digest |-> ContentDigest(requestValue.rows),
                   exact_content_match |-> requestValue.rows = manifestRows]]

NoRequest == RequestWithEvidence(NoRequestBase, "none", <<>>)

ManifestEvidenceValid(requestValue) ==
    /\ requestValue.evidence.manifest.provenance = "validated-manifest"
    /\ requestValue.evidence.manifest.row_count = requestValue.expected_row_count
    /\ requestValue.evidence.manifest.content_digest
         = requestValue.evidence.captured_digest
    /\ requestValue.evidence.exact_content_match
    /\ requestValue.rows = requestValue.evidence.manifest.content_digest.exact_content
    /\ Len(requestValue.rows) = requestValue.expected_row_count
ManifestRowCountMismatchEvidence(requestValue) ==
    /\ requestValue.evidence.mode # "partial-rows"
    /\ ~ManifestEvidenceValid(requestValue)
    /\ (Len(requestValue.rows) # requestValue.expected_row_count
        \/ requestValue.evidence.manifest.row_count
             # requestValue.expected_row_count)

ManifestContentMismatchEvidence(requestValue) ==
    /\ requestValue.evidence.mode # "partial-rows"
    /\ ~ManifestEvidenceValid(requestValue)
    /\ Len(requestValue.rows) = requestValue.expected_row_count
    /\ requestValue.evidence.manifest.row_count
         = requestValue.expected_row_count

RequestAt(i) ==
    LET requestValue == BaseRequestAt(i)
    IN IF Scenario = "partial" /\ i = 2 THEN
           RequestWithEvidence(requestValue, "partial-rows", requestValue.rows)
       ELSE IF Scenario = "partial" /\ i = 3 THEN
           RequestWithEvidence(requestValue, "manifest-submission", SuccessRequest.rows)
       ELSE IF Scenario = "partial" /\ i = 4 THEN
           RequestWithEvidence(requestValue, "partial-rows", SuccessRequest.rows)
       ELSE
           RequestWithEvidence(requestValue, "validated-export", requestValue.rows)

Requests == {RequestAt(i) : i \in 1..CallLimit}

PositiveLinkage(source, target) ==
    /\ source.normalized.payer_account = target.normalized.payer_account
    /\ source.normalized.usage_account = target.normalized.usage_account
    /\ source.normalized.region = target.normalized.region
    /\ source.normalized.service = target.normalized.service
    /\ source.normalized.usage = target.normalized.usage
    /\ source.normalized.period = target.normalized.period
    /\ source.normalized.resource_id # "none"
    /\ target.normalized.resource_id # "none"
    /\ source.normalized.resource_id = target.normalized.resource_id

UniqueRows(requestValue) ==
    \A i, j \in 1..Len(requestValue.rows) :
        i # j => requestValue.rows[i].row_number # requestValue.rows[j].row_number

ContainsDiscountSource(requestValue) ==
    \E i \in 1..Len(requestValue.rows) :
        requestValue.rows[i] = requestValue.discount

HasCurrencyMismatch(requestValue) ==
    \E i \in 1..Len(requestValue.rows) :
        /\ requestValue.rows[i].lineItemType \in UsageLineTypes
        /\ PositiveLinkage(requestValue.discount, requestValue.rows[i])
        /\ requestValue.rows[i].amount.currency # requestValue.discount.amount.currency

HasPositiveLinkedUsage(requestValue) ==
    \E i \in 1..Len(requestValue.rows) :
        /\ requestValue.rows[i].lineItemType \in UsageLineTypes
        /\ requestValue.rows[i].amount.scaled_units > 0
        /\ PositiveLinkage(requestValue.discount, requestValue.rows[i])

CompleteValidEvidence(requestValue) ==
    /\ ManifestEvidenceValid(requestValue)
    /\ Len(requestValue.rows) = requestValue.expected_row_count
    /\ UniqueRows(requestValue)
    /\ ContainsDiscountSource(requestValue)
    /\ ~HasCurrencyMismatch(requestValue)
    /\ requestValue.discount.lineItemType \in DiscountSourceTypes

NoEligibleTargetApplies(requestValue) ==
    /\ CompleteValidEvidence(requestValue)
    /\ ~HasPositiveLinkedUsage(requestValue)


RECURSIVE SortedRows(_)
SortedRows(rows) ==
    IF Len(rows) <= 1 THEN rows
    ELSE
        LET smallest == CHOOSE i \in 1..Len(rows) :
                           \A j \in 1..Len(rows) :
                               rows[i].row_number <= rows[j].row_number
        IN <<rows[smallest]>> \o
           SortedRows(SubSeq(rows, 1, smallest - 1) \o
                      SubSeq(rows, smallest + 1, Len(rows)))

RECURSIVE AllocationPass(_, _, _, _, _)
AllocationPass(discount, rows, index, remaining, allocations) ==
    IF index > Len(rows) THEN
        [allocations |-> allocations, remainder |-> remaining]
    ELSE
        LET usageLine == rows[index]
            capacity == usageLine.amount.scaled_units
            linked == PositiveLinkage(discount, usageLine)
            eligible == usageLine.lineItemType \in UsageLineTypes
            allocated ==
                IF linked /\ eligible /\ capacity > 0 THEN
                    IF remaining < 0 THEN
                        IF remaining >= -capacity THEN remaining ELSE -capacity
                    ELSE IF remaining < capacity THEN remaining ELSE capacity
                ELSE 0
        IN IF allocated = 0 THEN
               AllocationPass(discount, rows, index + 1, remaining, allocations)
           ELSE
               AllocationPass(
                   discount,
                   rows,
                   index + 1,
                   remaining - allocated,
                   Append(allocations,
                       Allocation(usageLine.row_number, allocated, ChargeGroupKey(usageLine)))
               )

PartialError(requestValue) ==
    LET pass ==
            IF ContainsDiscountSource(requestValue) THEN
                AllocationPass(requestValue.discount,
                               SortedRows(requestValue.rows),
                               1,
                               requestValue.discount.amount.scaled_units,
                               <<>>)
            ELSE
                [allocations |-> <<>>,
                 remainder |-> requestValue.discount.amount.scaled_units]
    IN [status |-> "error",
        reason |-> "partial",
        allocation |-> [source_row_number |-> requestValue.discount.row_number,
                        allocations |-> pass.allocations,
                        unallocated_remainder |-> pass.remainder]]
MissingSourceError(requestValue) ==
    [status |-> "error",
     reason |-> "partial-missing-source",
     allocation |-> [source_row_number |-> requestValue.discount.row_number,
                     allocations |-> <<>>,
                     unallocated_remainder |-> requestValue.discount.amount.scaled_units]]
InvalidSourceError(requestValue) ==
    [status |-> "error",
     reason |-> "invalid-source-category",
     row_number |-> requestValue.discount.row_number]
DuplicateError ==
    [status |-> "error", reason |-> "duplicate-row-number"]
CurrencyMismatchError ==
    [status |-> "error", reason |-> "currency-mismatch"]

ManifestContentMismatchResult ==
    [status |-> "error", reason |-> "manifest-content-mismatch"]

ManifestMismatchError(requestValue) ==
    [status |-> "error",
     reason |-> IF Len(requestValue.rows) # requestValue.expected_row_count
                    \/ requestValue.evidence.manifest.row_count
                         # requestValue.expected_row_count
                 THEN "manifest-row-count-mismatch"
                 ELSE "manifest-content-mismatch"]

NoEligibleTargetError(requestValue) ==
    [status |-> "error",
     reason |-> "no-eligible-target",
     allocation |-> [source_row_number |-> requestValue.discount.row_number,
                     allocations |-> <<>>,
                     unallocated_remainder |-> requestValue.discount.amount.scaled_units]]


EvaluateRows(requestValue, partialEvidence) ==
    IF requestValue.discount.lineItemType \notin DiscountSourceTypes
       THEN InvalidSourceError(requestValue)
    ELSE IF ~UniqueRows(requestValue) THEN DuplicateError
    ELSE IF ~ContainsDiscountSource(requestValue) THEN MissingSourceError(requestValue)
    ELSE IF HasCurrencyMismatch(requestValue) THEN CurrencyMismatchError
    ELSE IF partialEvidence THEN PartialError(requestValue)
    ELSE IF ~HasPositiveLinkedUsage(requestValue) THEN
        NoEligibleTargetError(requestValue)
    ELSE
        LET pass == AllocationPass(
                        requestValue.discount,
                        SortedRows(requestValue.rows),
                        1,
                        requestValue.discount.amount.scaled_units,
                        <<>>)
        IN [status |-> "allocated",
            reason |-> "none",
            allocations |-> pass.allocations,
            unallocated |-> pass.remainder,
            totalDiscount |-> requestValue.discount.amount.scaled_units]

Evaluate(requestValue) ==
    IF requestValue.evidence.mode = "partial-rows" THEN
        EvaluateRows(requestValue, TRUE)
    ELSE IF ~ManifestEvidenceValid(requestValue) THEN
        ManifestMismatchError(requestValue)
    ELSE
        EvaluateRows(requestValue, FALSE)


SuccessResult ==
    [status |-> "allocated", reason |-> "none",
     allocations |-> <<Allocation(11, -2, <<"payer-A", "usage-A", "us-east-1",
                                            "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                            "i-0123", "USD">>),
                       Allocation(12, -3, <<"payer-A", "usage-A", "us-east-1",
                                            "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                            "i-0123", "USD">>)>>,
     unallocated |-> 0, totalDiscount |-> -5]

RecoveryResult ==
    [status |-> "allocated", reason |-> "none",
     allocations |-> <<Allocation(11, -2, <<"payer-A", "usage-A", "us-east-1",
                                            "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                            "i-0123", "USD">>),
                       Allocation(12, -2, <<"payer-A", "usage-A", "us-east-1",
                                            "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                            "i-0123", "USD">>)>>,
     unallocated |-> 0, totalDiscount |-> -4]

FailureResult == NoEligibleTargetError(FailureRequest)

EdgeResult ==
    [status |-> "allocated", reason |-> "none",
     allocations |-> <<Allocation(41, -2, <<"payer-A", "usage-A", "us-east-1",
                                            "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                            "i-0123", "USD">>),
                       Allocation(42, -2, <<"payer-A", "usage-A", "us-east-1",
                                            "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                            "i-0123", "USD">>)>>,
     unallocated |-> 0, totalDiscount |-> -4]

ExcessResult ==
    [status |-> "allocated", reason |-> "none",
     allocations |-> <<Allocation(131, -10, <<"payer-A", "usage-A", "us-east-1",
                                             "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                             "i-0123", "USD">>)>>,
     unallocated |-> -5, totalDiscount |-> -15]

EmptyResult == NoEligibleTargetError(EmptyRequest)

ZeroResult ==
    [status |-> "allocated", reason |-> "none", allocations |-> <<>>,
     unallocated |-> 0, totalDiscount |-> 0]

LinkageMismatchResult == NoEligibleTargetError(LinkageRequest)

SourceTypeResult(kind) ==
    [status |-> "allocated", reason |-> "none",
     allocations |-> <<Allocation(201, SourceTypeAmount(kind),
                                   <<"payer-A", "usage-A", "us-east-1",
                                     "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                     "i-0123", "USD">>)>>,
     unallocated |-> 0, totalDiscount |-> SourceTypeAmount(kind)]

SignedResult ==
    [status |-> "allocated", reason |-> "none",
     allocations |-> <<Allocation(81, 2, <<"payer-A", "usage-A", "us-east-1",
                                       "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                       "i-0123", "USD">>),
                       Allocation(82, 3, <<"payer-A", "usage-A", "us-east-1",
                                       "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                       "i-0123", "USD">>)>>,
     unallocated |-> 0, totalDiscount |-> 5]

Results == {NoResult, SuccessResult, RecoveryResult, FailureResult,
            EdgeResult, ExcessResult, EmptyResult, SignedResult, ZeroResult,
            LinkageMismatchResult, InvalidSourceError(InvalidSourceRequest),
            PartialError(PartialRequest), PartialError(SuccessRequest),
            ManifestContentMismatchResult,
            MissingSourceError(MissingSourceRequest), DuplicateError,
            CurrencyMismatchError}

         \cup {SourceTypeResult(SupportedSourceTypes[i]) :
                   i \in 1..Len(SupportedSourceTypes)}

ExpectedAt(i) ==
    IF Scenario = "source-types" THEN
        SourceTypeResult(SupportedSourceTypes[i])
    ELSE IF Scenario = "invalid-source" THEN InvalidSourceError(InvalidSourceRequest)
    ELSE IF Scenario = "happy" THEN SuccessResult
    ELSE IF Scenario = "excess" THEN ExcessResult
    ELSE IF Scenario = "edge" THEN EdgeResult
    ELSE IF Scenario = "empty" THEN EmptyResult
    ELSE IF Scenario = "signed" THEN SignedResult
    ELSE IF Scenario = "currency" THEN CurrencyMismatchError
    ELSE IF Scenario = "failure" THEN
        IF i = 1 THEN SuccessResult
        ELSE IF i = 2 THEN FailureResult ELSE RecoveryResult
    ELSE IF Scenario = "partial" THEN
        IF i = 1 THEN SuccessResult
        ELSE IF i = 2 THEN PartialError(PartialRequest)
        ELSE IF i = 3 THEN ManifestContentMismatchResult
        ELSE IF i = 4 THEN PartialError(SuccessRequest) ELSE RecoveryResult

    ELSE IF Scenario = "missing-source" THEN
        IF i = 1 THEN SuccessResult
        ELSE IF i = 2 THEN MissingSourceError(MissingSourceRequest) ELSE RecoveryResult
    ELSE IF Scenario = "duplicate" THEN
        IF i = 1 THEN SuccessResult
        ELSE IF i = 2 THEN DuplicateError ELSE RecoveryResult
    ELSE IF Scenario = "zero" THEN ZeroResult
    ELSE IF Scenario = "linkage" THEN LinkageMismatchResult
    ELSE SuccessResult

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ request = NoRequest
    /\ fresh = NoResult
    /\ visible = NoResult
    /\ consumed = NoResult
    /\ history = <<>>

Calculate ==
    /\ phase = "ready"
    /\ request' = RequestAt(call)
    /\ fresh' = Evaluate(RequestAt(call))
    /\ phase' = "calculated"
    /\ UNCHANGED <<call, visible, consumed, history>>

Publish ==
    /\ phase = "calculated"
    /\ visible' = fresh
    /\ phase' = "published"
    /\ UNCHANGED <<call, request, fresh, consumed, history>>

Consume ==
    /\ phase = "published"
    /\ history' = Append(history, visible)
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
            /\ request' = NoRequest
            /\ fresh' = NoResult
            /\ visible' = NoResult
            /\ consumed' = NoResult
       ELSE /\ phase' = "done"
            /\ consumed' = visible
            /\ UNCHANGED <<call, request, fresh, visible>>

Next == Calculate \/ Publish \/ Consume \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "calculated", "published", "done"}
    /\ call \in 1..CallLimit
    /\ request \in {NoRequest} \cup Requests
    /\ fresh \in Results
    /\ visible \in Results
    /\ consumed \in Results
    /\ history \in {s \in Seq(Results) : Len(s) <= CallLimit}

CurrentCallContract ==
    /\ (phase \in {"calculated", "published", "done"} =>
          /\ request = RequestAt(call)
          /\ Evaluate(request) = fresh
          /\ fresh = ExpectedAt(call))
    /\ (phase \in {"ready", "calculated"} =>
          visible = NoResult /\ consumed = NoResult)
    /\ (phase = "published" => visible = ExpectedAt(call) /\ consumed = NoResult)
    /\ (phase = "done" => visible = ExpectedAt(call) /\ consumed = ExpectedAt(call))

RECURSIVE SumAmounts(_, _)

SumAmounts(sequence, count) ==
    IF count = 0 THEN 0
    ELSE SumAmounts(sequence, count - 1) + sequence[count].amount

ConservesSignedDiscount(result) ==
    result.status \in {"allocated", "unallocated"} =>
        SumAmounts(result.allocations, Len(result.allocations)) + result.unallocated
            = result.totalDiscount

AllocationConforms(result, requestValue) ==
    IF result.status = "error" THEN
        \/ result.reason \in {"partial", "partial-missing-source",
                              "invalid-source-category", "duplicate-row-number",
                              "currency-mismatch"}
        \/ (result.reason = "manifest-row-count-mismatch"
            /\ ManifestRowCountMismatchEvidence(requestValue))
        \/ (result.reason = "manifest-content-mismatch"
            /\ ManifestContentMismatchEvidence(requestValue))
    ELSE IF result.status = "allocated" THEN
        /\ (Len(result.allocations) > 0
            \/ (result.totalDiscount = 0
                /\ HasPositiveLinkedUsage(requestValue)))
        /\ (result.totalDiscount > 0 => result.unallocated >= 0)
        /\ (result.totalDiscount < 0 => result.unallocated <= 0)
        /\ (result.totalDiscount = 0 => result.unallocated = 0)
        /\ (IF result.totalDiscount >= 0
               THEN SumAmounts(result.allocations, Len(result.allocations))
                        <= result.totalDiscount
               ELSE -SumAmounts(result.allocations, Len(result.allocations))
                        <= -result.totalDiscount)
        /\ \A i \in 1..Len(result.allocations) :
              /\ (result.totalDiscount > 0 => result.allocations[i].amount > 0)
              /\ (result.totalDiscount < 0 => result.allocations[i].amount < 0)
              /\ \E j \in 1..Len(requestValue.rows) :
                    /\ result.allocations[i].row_number = requestValue.rows[j].row_number
                    /\ result.allocations[i].group = ChargeGroupKey(requestValue.rows[j])
                    /\ requestValue.rows[j].lineItemType \in UsageLineTypes
                    /\ requestValue.rows[j].amount.scaled_units > 0
                    /\ PositiveLinkage(requestValue.discount, requestValue.rows[j])
                    /\ IF result.totalDiscount > 0
                          THEN result.allocations[i].amount
                                   <= requestValue.rows[j].amount.scaled_units
                          ELSE -result.allocations[i].amount
                                   <= requestValue.rows[j].amount.scaled_units
        /\ \A i, j \in 1..Len(result.allocations) :
              i # j => result.allocations[i].row_number # result.allocations[j].row_number
    ELSE FALSE

ResultConforms(result, requestValue) ==
    /\ ((result.reason = "none") \/ (result.status = "error"))
    /\ IF result.status \in {"allocated", "unallocated"} THEN
          /\ requestValue.discount.lineItemType \in DiscountSourceTypes
          /\ result.totalDiscount = requestValue.discount.amount.scaled_units
          /\ ConservesSignedDiscount(result)
          /\ AllocationConforms(result, requestValue)
       ELSE
          \/ result.reason \in {"partial", "partial-missing-source",
                                "invalid-source-category", "duplicate-row-number",
                                "currency-mismatch", "no-eligible-target"}
          \/ (result.reason = "manifest-row-count-mismatch"
              /\ ManifestRowCountMismatchEvidence(requestValue))
          \/ (result.reason = "manifest-content-mismatch"
              /\ ManifestContentMismatchEvidence(requestValue))

HistoryContract ==
    \A i \in 1..Len(history) : history[i] = ExpectedAt(i)

FailureIsolation ==
    (Scenario \in {"failure", "duplicate", "missing-source"}
        /\ call = 2
        /\ Len(history) = 1)
        \/ (Scenario = "partial"
            /\ call \in 2..4
            /\ Len(history) = call - 1) =>
            /\ history[1] = SuccessResult
            /\ IF phase = "ready" THEN
                   fresh = NoResult /\ visible = NoResult /\ consumed = NoResult
               ELSE IF phase = "calculated" THEN
                   fresh = ExpectedAt(call) /\ visible = NoResult /\ consumed = NoResult
               ELSE IF phase = "published" THEN
                   visible = ExpectedAt(call) /\ visible # SuccessResult
                       /\ consumed = NoResult
               ELSE FALSE

NoEligibleTargetTypedErrorConforms(result, requestValue) ==
    NoEligibleTargetApplies(requestValue) =>
        /\ result.status = "error"
        /\ result.reason = "no-eligible-target"

PartialEvidencePayloadConforms(result, requestValue) ==
    result.reason \in {"partial", "partial-missing-source"} =>
        /\ result.status = "error"
        /\ result.allocation.source_row_number = requestValue.discount.row_number
        /\ SumAmounts(result.allocation.allocations,
                      Len(result.allocation.allocations))
             + result.allocation.unallocated_remainder
                 = requestValue.discount.amount.scaled_units
        /\ \A i \in 1..Len(result.allocation.allocations) :
              /\ \E j \in 1..Len(requestValue.rows) :
                    /\ result.allocation.allocations[i].row_number
                         = requestValue.rows[j].row_number
                    /\ result.allocation.allocations[i].group
                         = ChargeGroupKey(requestValue.rows[j])
                    /\ requestValue.rows[j].lineItemType \in UsageLineTypes
                    /\ requestValue.rows[j].amount.scaled_units > 0
                    /\ PositiveLinkage(requestValue.discount, requestValue.rows[j])
                    /\ IF requestValue.discount.amount.scaled_units < 0
                          THEN /\ result.allocation.allocations[i].amount < 0
                               /\ -result.allocation.allocations[i].amount
                                    <= requestValue.rows[j].amount.scaled_units
                          ELSE /\ result.allocation.allocations[i].amount > 0
                               /\ result.allocation.allocations[i].amount
                                    <= requestValue.rows[j].amount.scaled_units
        /\ \A i, j \in 1..Len(result.allocation.allocations) :
              i # j => result.allocation.allocations[i].row_number
                           # result.allocation.allocations[j].row_number

NoEligibleTargetPayloadConforms(result, requestValue) ==
    NoEligibleTargetApplies(requestValue) =>
        /\ result.status = "error"
        /\ result.reason = "no-eligible-target"
        /\ result.allocation.source_row_number = requestValue.discount.row_number
        /\ result.allocation.allocations = <<>>
        /\ result.allocation.unallocated_remainder
             = requestValue.discount.amount.scaled_units
        /\ SumAmounts(result.allocation.allocations,
                      Len(result.allocation.allocations))
             + result.allocation.unallocated_remainder
                 = requestValue.discount.amount.scaled_units

NoEligibleTargetTypedErrorInvariant ==
    /\ (fresh # NoResult => NoEligibleTargetTypedErrorConforms(fresh, request))
    /\ (visible # NoResult => NoEligibleTargetTypedErrorConforms(visible, request))
    /\ (consumed # NoResult => NoEligibleTargetTypedErrorConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          NoEligibleTargetTypedErrorConforms(history[i], RequestAt(i))

PartialEvidencePayloadInvariant ==
    /\ (fresh # NoResult => PartialEvidencePayloadConforms(fresh, request))
    /\ (visible # NoResult => PartialEvidencePayloadConforms(visible, request))
    /\ (consumed # NoResult => PartialEvidencePayloadConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          PartialEvidencePayloadConforms(history[i], RequestAt(i))

NoEligibleTargetPayloadInvariant ==
    /\ (fresh # NoResult => NoEligibleTargetPayloadConforms(fresh, request))
    /\ (visible # NoResult => NoEligibleTargetPayloadConforms(visible, request))
    /\ (consumed # NoResult => NoEligibleTargetPayloadConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          NoEligibleTargetPayloadConforms(history[i], RequestAt(i))

ReachedHappy ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ history = <<SuccessResult, SuccessResult>>
    /\ visible = SuccessResult
    /\ consumed = SuccessResult

ReachedFailure ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ history = <<SuccessResult, FailureResult, RecoveryResult>>
    /\ history[2].status = "error"
    /\ history[2].reason = "no-eligible-target"
    /\ history[2].allocation.allocations = <<>>
    /\ history[2].allocation.unallocated_remainder
         = FailureRequest.discount.amount.scaled_units
    /\ consumed = RecoveryResult
ReachedRecovery ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ history[1] = SuccessResult
    /\ history[2] = FailureResult
    /\ history[3] = RecoveryResult
    /\ visible = RecoveryResult
    /\ consumed = RecoveryResult

ReachedEdge ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ history = <<EdgeResult>>
    /\ history[1].totalDiscount
         = SumAmounts(history[1].allocations, Len(history[1].allocations))
             + history[1].unallocated
    /\ EdgeRequest.rows[1].row_number = 42
    /\ EdgeRequest.rows[2].row_number = 41
    /\ history[1].allocations[1].row_number = 41
    /\ history[1].allocations[1].amount = -2
    /\ history[1].allocations[2].row_number = 42
    /\ history[1].allocations[2].amount = -2
    /\ history[1].unallocated = 0

ReachedExcess ==
    /\ Scenario = "excess"
    /\ phase = "done"
    /\ history = <<ExcessResult>>
    /\ history[1].status = "allocated"
    /\ history[1].totalDiscount = -15
    /\ history[1].allocations =
          <<Allocation(131, -10, <<"payer-A", "usage-A", "us-east-1",
                                      "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                      "i-0123", "USD">>)>>
    /\ history[1].unallocated = -5
    /\ SumAmounts(history[1].allocations, Len(history[1].allocations))
          + history[1].unallocated = history[1].totalDiscount

ReachedEmpty ==
    /\ Scenario = "empty"
    /\ phase = "done"
    /\ history = <<EmptyResult>>
    /\ history[1].status = "error"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].allocation.allocations = <<>>
    /\ history[1].allocation.unallocated_remainder
         = EmptyRequest.discount.amount.scaled_units

ReachedPartial ==
    /\ Scenario = "partial"
    /\ phase = "done"
    /\ history = <<SuccessResult, PartialError(PartialRequest),
                   ManifestContentMismatchResult, PartialError(SuccessRequest),
                   RecoveryResult>>
    /\ history[2].status = "error"
    /\ history[2].reason = "partial"
    /\ history[2].allocation.source_row_number = PartialRequest.discount.row_number
    /\ history[2].allocation.allocations =
          <<Allocation(61, -10, <<"payer-A", "usage-A", "us-east-1",
                                   "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                   "i-0123", "USD">>),
            Allocation(62, -2, <<"payer-A", "usage-A", "us-east-1",
                                  "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                  "i-0123", "USD">>)>>
    /\ RequestAt(2).evidence.mode = "partial-rows"
    /\ history[2].allocation.unallocated_remainder = -3
    /\ history[2].allocation.unallocated_remainder < 0
    /\ SumAmounts(history[2].allocation.allocations,
                  Len(history[2].allocation.allocations))
         + history[2].allocation.unallocated_remainder
             = PartialRequest.discount.amount.scaled_units
    /\ history[3].status = "error"
    /\ history[3].reason = "manifest-content-mismatch"
    /\ Len(RequestAt(3).rows) = RequestAt(3).expected_row_count
    /\ RequestAt(3).evidence.mode = "manifest-submission"
    /\ RequestAt(3).evidence.manifest.provenance = "validated-manifest"
    /\ RequestAt(3).evidence.manifest.row_count = RequestAt(3).expected_row_count
    /\ RequestAt(3).evidence.manifest.content_digest
         # RequestAt(3).evidence.captured_digest
    /\ ~RequestAt(3).evidence.exact_content_match
    /\ SubstitutedRequest.rows[1].amount.scaled_units
         # RequestAt(3).evidence.manifest.content_digest.exact_content[1].amount.scaled_units
    /\ history[4].status = "error"
    /\ history[4].reason = "partial"
    /\ RequestAt(4).evidence.mode = "partial-rows"
    /\ RequestAt(4).evidence.manifest.content_digest
         = RequestAt(4).evidence.captured_digest
    /\ RequestAt(4).evidence.exact_content_match

    /\ history[5] = RecoveryResult
    /\ visible = RecoveryResult
    /\ consumed = RecoveryResult

ReachedDuplicate ==
    /\ Scenario = "duplicate"
    /\ phase = "done"
    /\ history = <<SuccessResult, DuplicateError, RecoveryResult>>
    /\ history[2].status = "error"
    /\ history[2].reason = "duplicate-row-number"
    /\ history[3] = RecoveryResult

ReachedInvalidSource ==
    /\ Scenario = "invalid-source"
    /\ phase = "done"
    /\ history = <<InvalidSourceError(InvalidSourceRequest)>>
    /\ InvalidSourceRequest.discount.lineItemType = "Usage"
    /\ HasPositiveLinkedUsage(InvalidSourceRequest)
    /\ ContainsDiscountSource(InvalidSourceRequest)
    /\ history[1].status = "error"
    /\ history[1].reason = "invalid-source-category"
    /\ history[1].row_number = InvalidSourceRequest.discount.row_number

ReachedSourceTypes ==
    /\ Scenario = "source-types"
    /\ phase = "done"
    /\ Len(history) = Len(SupportedSourceTypes)
    /\ \A i \in 1..Len(history) :
          /\ RequestAt(i).discount.lineItemType = SupportedSourceTypes[i]
          /\ RequestAt(i).discount.amount.scaled_units =
                 SourceTypeAmount(SupportedSourceTypes[i])
          /\ SupportedSourceTypes[i] \in DiscountSourceTypes
          /\ ContainsDiscountSource(RequestAt(i))
          /\ HasPositiveLinkedUsage(RequestAt(i))
          /\ history[i] = SourceTypeResult(SupportedSourceTypes[i])
          /\ history[i].status = "allocated"
          /\ history[i].totalDiscount = SourceTypeAmount(SupportedSourceTypes[i])
          /\ Len(history[i].allocations) = 1
          /\ history[i].allocations[1].row_number = 201
          /\ history[i].allocations[1].amount =
                 SourceTypeAmount(SupportedSourceTypes[i])
          /\ history[i].unallocated = 0
          /\ SumAmounts(history[i].allocations, Len(history[i].allocations))
               + history[i].unallocated = history[i].totalDiscount

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedRecovery == ~ReachedRecovery
NotReachedEdge == ~ReachedEdge
NotReachedExcess == ~ReachedExcess
NotReachedEmpty == ~ReachedEmpty
NotReachedPartial == ~ReachedPartial

ReachedZero ==
    /\ Scenario = "zero"
    /\ phase = "done"
    /\ history = <<ZeroResult>>
    /\ HasPositiveLinkedUsage(ZeroRequest)
    /\ history[1].status = "allocated"
    /\ history[1].allocations = <<>>
    /\ history[1].unallocated = 0
    /\ history[1].totalDiscount = 0

LinkageKey(line) ==
    <<line.normalized.payer_account,
      line.normalized.usage_account,
      line.normalized.region,
      line.normalized.service,
      line.normalized.usage,
      line.normalized.period,
      line.normalized.resource_id>>

LinkageMismatchAt(source, target, index) ==
    /\ LinkageKey(source)[index] # LinkageKey(target)[index]
    /\ \A field \in 1..7 :
          field = index \/ LinkageKey(source)[field] = LinkageKey(target)[field]

LinkageFieldIndex(i) == <<1, 2, 3, 4, 6, 5, 7>>[i]

LinkageMismatchesAreIndependent(requestValue) ==
    /\ requestValue = LinkageRequest
    /\ \A i \in 1..7 :
          /\ requestValue.rows[i].lineItemType \in UsageLineTypes
          /\ LinkageMismatchAt(requestValue.discount, requestValue.rows[i],
                               LinkageFieldIndex(i))
          /\ ~PositiveLinkage(requestValue.discount, requestValue.rows[i])

ReachedLinkageSensitivity ==
    /\ Scenario = "linkage"
    /\ phase = "done"
    /\ history = <<LinkageMismatchResult>>
    /\ LinkageMismatchesAreIndependent(LinkageRequest)
    /\ history[1].status = "error"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].allocation.allocations = <<>>
    /\ history[1].allocation.unallocated_remainder
         = LinkageRequest.discount.amount.scaled_units

ReachedLinkageUsageMismatch ==
    /\ Scenario = "linkage"
    /\ phase = "done"
    /\ history = <<LinkageMismatchResult>>
    /\ LinkageMismatchAt(LinkageRequest.discount, LinkageRequest.rows[6], 5)
    /\ LinkageRequest.rows[6].normalized.resource_id
         = LinkageRequest.discount.normalized.resource_id
    /\ history[1].status = "error"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].allocation.allocations = <<>>
    /\ history[1].allocation.unallocated_remainder
         = LinkageRequest.discount.amount.scaled_units

ReachedLinkageResourceMismatch ==
    /\ Scenario = "linkage"
    /\ phase = "done"
    /\ history = <<LinkageMismatchResult>>
    /\ LinkageMismatchAt(LinkageRequest.discount, LinkageRequest.rows[7], 7)
    /\ LinkageRequest.rows[7].normalized.usage
         = LinkageRequest.discount.normalized.usage
    /\ history[1].status = "error"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].allocation.allocations = <<>>
    /\ history[1].allocation.unallocated_remainder
         = LinkageRequest.discount.amount.scaled_units

ReachedSigned ==
    /\ Scenario = "signed"
    /\ phase = "done"
    /\ history = <<SignedResult>>
    /\ history[1].status = "allocated"
    /\ history[1].totalDiscount = 5
    /\ history[1].allocations[1].amount = 2
    /\ history[1].allocations[2].amount = 3
    /\ history[1].unallocated = 0
    /\ SumAmounts(history[1].allocations, Len(history[1].allocations))
         + history[1].unallocated = history[1].totalDiscount

ReachedCurrency ==
    /\ Scenario = "currency"
    /\ phase = "done"
    /\ history = <<CurrencyMismatchError>>
    /\ history[1].status = "error"
    /\ history[1].reason = "currency-mismatch"

ReachedMissingSource ==
    /\ Scenario = "missing-source"
    /\ phase = "done"
    /\ history = <<SuccessResult, MissingSourceError(MissingSourceRequest), RecoveryResult>>
    /\ history[1] = SuccessResult
    /\ ~ContainsDiscountSource(MissingSourceRequest)
    /\ history[2].status = "error"
    /\ history[2].reason = "partial-missing-source"
    /\ history[2].allocation.source_row_number = MissingSourceRequest.discount.row_number
    /\ history[2].allocation.allocations = <<>>
    /\ history[2].allocation.unallocated_remainder
         = MissingSourceRequest.discount.amount.scaled_units
    /\ history[2].allocation.unallocated_remainder < 0
    /\ history[3] = RecoveryResult
    /\ visible = RecoveryResult
    /\ consumed = RecoveryResult

InvalidSourceConforms(result, requestValue) ==
    requestValue.discount.lineItemType \notin DiscountSourceTypes =>
        /\ result.status = "error"
        /\ result.reason = "invalid-source-category"
        /\ result.row_number = requestValue.discount.row_number

InvalidSourceInvariant ==
    /\ (fresh # NoResult => InvalidSourceConforms(fresh, request))
    /\ (visible # NoResult => InvalidSourceConforms(visible, request))
    /\ (consumed # NoResult => InvalidSourceConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          InvalidSourceConforms(history[i], RequestAt(i))

SignedCreditConforms(result, requestValue) ==
    (requestValue.discount.lineItemType = "Credit"
        /\ HasPositiveLinkedUsage(requestValue)
        /\ Len(requestValue.rows) = requestValue.expected_row_count
        /\ UniqueRows(requestValue)
        /\ ContainsDiscountSource(requestValue)
        /\ ~HasCurrencyMismatch(requestValue)) =>
        /\ result.status = "allocated"
        /\ result.totalDiscount > 0
        /\ SumAmounts(result.allocations, Len(result.allocations))
             + result.unallocated = result.totalDiscount
        /\ result.unallocated >= 0
        /\ \A i \in 1..Len(result.allocations) :
              result.allocations[i].amount > 0

LinkageSensitivityConforms(result, requestValue) ==
    (Scenario = "linkage" /\ requestValue = LinkageRequest) =>
        /\ LinkageMismatchesAreIndependent(requestValue)
        /\ result.status = "error"
        /\ result.reason = "no-eligible-target"
        /\ result.allocation.allocations = <<>>
        /\ result.allocation.unallocated_remainder
             = requestValue.discount.amount.scaled_units

LinkageSensitivityInvariant ==
    /\ (fresh # NoResult => LinkageSensitivityConforms(fresh, request))
    /\ (visible # NoResult => LinkageSensitivityConforms(visible, request))
    /\ (consumed # NoResult => LinkageSensitivityConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          LinkageSensitivityConforms(history[i], RequestAt(i))

LinkageUsageMismatchConforms(result, requestValue) ==
    (Scenario = "linkage" /\ requestValue = LinkageRequest) =>
        /\ LinkageMismatchAt(requestValue.discount, requestValue.rows[6], 5)
        /\ requestValue.rows[6].normalized.resource_id
             = requestValue.discount.normalized.resource_id
        /\ result.status = "error"
        /\ result.reason = "no-eligible-target"
        /\ result.allocation.allocations = <<>>
        /\ result.allocation.unallocated_remainder
             = requestValue.discount.amount.scaled_units

LinkageUsageMismatchInvariant ==
    /\ (fresh # NoResult => LinkageUsageMismatchConforms(fresh, request))
    /\ (visible # NoResult => LinkageUsageMismatchConforms(visible, request))
    /\ (consumed # NoResult => LinkageUsageMismatchConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          LinkageUsageMismatchConforms(history[i], RequestAt(i))

LinkageResourceMismatchConforms(result, requestValue) ==
    (Scenario = "linkage" /\ requestValue = LinkageRequest) =>
        /\ LinkageMismatchAt(requestValue.discount, requestValue.rows[7], 7)
        /\ requestValue.rows[7].normalized.usage
             = requestValue.discount.normalized.usage
        /\ result.status = "error"
        /\ result.reason = "no-eligible-target"
        /\ result.allocation.allocations = <<>>
        /\ result.allocation.unallocated_remainder
             = requestValue.discount.amount.scaled_units

LinkageResourceMismatchInvariant ==
    /\ (fresh # NoResult => LinkageResourceMismatchConforms(fresh, request))
    /\ (visible # NoResult => LinkageResourceMismatchConforms(visible, request))
    /\ (consumed # NoResult => LinkageResourceMismatchConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          LinkageResourceMismatchConforms(history[i], RequestAt(i))

ZeroDiscountConforms(result, requestValue) ==
    (Scenario = "zero" /\ requestValue = ZeroRequest) =>
        /\ HasPositiveLinkedUsage(requestValue)
        /\ ContainsDiscountSource(requestValue)
        /\ Len(requestValue.rows) = requestValue.expected_row_count
        /\ UniqueRows(requestValue)
        /\ ~HasCurrencyMismatch(requestValue)
        /\ result.status = "allocated"
        /\ result.allocations = <<>>
        /\ result.unallocated = 0
        /\ result.totalDiscount = 0

ZeroDiscountInvariant ==
    /\ (fresh # NoResult => ZeroDiscountConforms(fresh, request))
    /\ (visible # NoResult => ZeroDiscountConforms(visible, request))
    /\ (consumed # NoResult => ZeroDiscountConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          ZeroDiscountConforms(history[i], RequestAt(i))

AllocationsInRowOrder(result) ==
    \A i, j \in 1..Len(result.allocations) :
        i < j => result.allocations[i].row_number < result.allocations[j].row_number

RowOrderConforms(result, requestValue) ==
    (Scenario = "edge" /\ requestValue = EdgeRequest) =>
        /\ AllocationsInRowOrder(result)
        /\ Len(result.allocations) = 2
        /\ result.allocations[1].row_number = 41
        /\ result.allocations[1].amount = -2
        /\ result.allocations[2].row_number = 42
        /\ result.allocations[2].amount = -2
        /\ result.unallocated = 0
        /\ result.totalDiscount = -4


ExcessDiscountConforms(result, requestValue) ==
    (Scenario = "excess" /\ requestValue = ExcessRequest) =>
        /\ requestValue.discount.amount.scaled_units = -15
        /\ requestValue.rows[1].amount.scaled_units = 10
        /\ result.status = "allocated"
        /\ result.totalDiscount = -15
        /\ result.allocations =
              <<Allocation(131, -10, <<"payer-A", "usage-A", "us-east-1",
                                          "AmazonEC2", "BoxUsage:m5.large", "2026-10",
                                          "i-0123", "USD">>)>>
        /\ result.unallocated = -5
        /\ SumAmounts(result.allocations, Len(result.allocations))
              + result.unallocated = result.totalDiscount

ExcessDiscountInvariant ==
    /\ (fresh # NoResult => ExcessDiscountConforms(fresh, request))
    /\ (visible # NoResult => ExcessDiscountConforms(visible, request))
    /\ (consumed # NoResult => ExcessDiscountConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          ExcessDiscountConforms(history[i], RequestAt(i))

RowOrderInvariant ==
    /\ (fresh # NoResult => RowOrderConforms(fresh, request))
    /\ (visible # NoResult => RowOrderConforms(visible, request))
    /\ (consumed # NoResult => RowOrderConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          RowOrderConforms(history[i], RequestAt(i))

SignedCreditInvariant ==
    /\ (fresh # NoResult => SignedCreditConforms(fresh, request))
    /\ (visible # NoResult => SignedCreditConforms(visible, request))
    /\ (consumed # NoResult => SignedCreditConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          SignedCreditConforms(history[i], RequestAt(i))

CurrencyMismatchConforms(result, requestValue) ==
    (HasCurrencyMismatch(requestValue)
        /\ ContainsDiscountSource(requestValue)
        /\ Len(requestValue.rows) = requestValue.expected_row_count
        /\ UniqueRows(requestValue)) =>
        /\ result.status = "error"
        /\ result.reason = "currency-mismatch"

CurrencyMismatchInvariant ==
    /\ (fresh # NoResult => CurrencyMismatchConforms(fresh, request))
    /\ (visible # NoResult => CurrencyMismatchConforms(visible, request))
    /\ (consumed # NoResult => CurrencyMismatchConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          CurrencyMismatchConforms(history[i], RequestAt(i))

CompleteEvidenceConforms(result, requestValue) ==
    /\ (result.status \in {"allocated", "unallocated"} =>
          ContainsDiscountSource(requestValue))
    /\ (requestValue.evidence.mode # "partial-rows"
        /\ ~ManifestEvidenceValid(requestValue) =>
          result = ManifestMismatchError(requestValue))
    /\ ((Len(requestValue.rows) = requestValue.expected_row_count)
        /\ UniqueRows(requestValue)
        /\ ~ContainsDiscountSource(requestValue) =>
          /\ result.status = "error"
          /\ result.reason = "partial-missing-source")
    /\ (result.status \in {"allocated", "unallocated"} =>
          CompleteValidEvidence(requestValue))

ManifestMismatchConforms(result, requestValue) ==
    (requestValue.evidence.mode # "partial-rows"
        /\ ~ManifestEvidenceValid(requestValue)) =>
        /\ result = ManifestMismatchError(requestValue)
        /\ result.status = "error"
        /\ result.reason \in {"manifest-row-count-mismatch",
                              "manifest-content-mismatch"}

ManifestMismatchInvariant ==
    /\ (fresh # NoResult => ManifestMismatchConforms(fresh, request))
    /\ (visible # NoResult => ManifestMismatchConforms(visible, request))
    /\ (consumed # NoResult => ManifestMismatchConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          ManifestMismatchConforms(history[i], RequestAt(i))

CompleteEvidenceInvariant ==
    /\ (fresh # NoResult => CompleteEvidenceConforms(fresh, request))
    /\ (visible # NoResult => CompleteEvidenceConforms(visible, request))
    /\ (consumed # NoResult => CompleteEvidenceConforms(consumed, request))
    /\ \A i \in 1..Len(history) :
          CompleteEvidenceConforms(history[i], RequestAt(i))

NotReachedDuplicate == ~ReachedDuplicate
Safety ==
    /\ TypeOK
    /\ ZeroDiscountInvariant
    /\ NoEligibleTargetTypedErrorInvariant
    /\ NoEligibleTargetPayloadInvariant
    /\ LinkageSensitivityInvariant
    /\ LinkageUsageMismatchInvariant
    /\ LinkageResourceMismatchInvariant
    /\ ExcessDiscountInvariant
    /\ RowOrderInvariant
    /\ CurrentCallContract
    /\ HistoryContract
    /\ FailureIsolation
    /\ (fresh # NoResult => ResultConforms(fresh, request))
    /\ (visible # NoResult => ResultConforms(visible, request))
    /\ (consumed # NoResult => ResultConforms(consumed, request))
    /\ \A i \in 1..Len(history) : ResultConforms(history[i], RequestAt(i))
    /\ SignedCreditInvariant
    /\ CurrencyMismatchInvariant
    /\ CompleteEvidenceInvariant
    /\ ManifestMismatchInvariant
    /\ PartialEvidencePayloadInvariant
    /\ InvalidSourceInvariant

NotReachedSigned == ~ReachedSigned
NotReachedCurrency == ~ReachedCurrency
NotReachedMissingSource == ~ReachedMissingSource
NotReachedInvalidSource == ~ReachedInvalidSource
NotReachedSourceTypes == ~ReachedSourceTypes
NotReachedZero == ~ReachedZero
NotReachedLinkageSensitivity == ~ReachedLinkageSensitivity
NotReachedLinkageUsageMismatch == ~ReachedLinkageUsageMismatch
NotReachedLinkageResourceMismatch == ~ReachedLinkageResourceMismatch
====
