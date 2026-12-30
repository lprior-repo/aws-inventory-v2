---- MODULE AssessmentAib10 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "recovery", "edge", "empty", "partial", "duplicate",
             "signed", "currency", "missing-source", "zero", "linkage", "excess",
             "source-types", "invalid-source", "linkage-usage", "linkage-resource",
             "missing-resource-source", "missing-resource-target", "missing-resource",
             "consumer-capacity", "exact-capacity", "linkage-evidence"}
ASSUME Scenario \in Scenarios

VARIABLES phase, call, request, fresh, visible, consumed, history, capacity
vars == <<phase, call, request, fresh, visible, consumed, history, capacity>>

UsageKinds == {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"}
DiscountKinds == {"Discount", "EdpDiscount", "PrivateRateDiscount",
                  "BundledDiscount", "SavingsPlanNegation", "Credit"}
NoResource == "none"

Row(kind, units, currency, rowNumber, payer, account, regionValue, serviceValue,
    usageValue, periodValue, resource) ==
    [kind |-> kind, units |-> units, currency |-> currency,
     row_number |-> rowNumber, payer |-> payer, account |-> account,
     region |-> regionValue, service |-> serviceValue, usage |-> usageValue,
     period |-> periodValue, resource |-> resource,
     usage_start |-> "2026-10-03T00:00:00Z", usage_end |-> "2026-10-03T01:00:00Z",
     usage_amount |-> 1]

Base(kind, units, rowNumber, resource) ==
    Row(kind, units, "USD", rowNumber, "payer-A", "usage-A", "us-east-1",
        "AmazonEC2", "BoxUsage:m7.large", "2026-10", resource)

Request(rows, discount) == [rows |-> rows, discount |-> discount]
SuccessRequest ==
    LET usage == Base("Usage", 100, 11, "i-1")
        discount == Base("Discount", -10, 10, "i-1")
    IN Request(<<usage, discount>>, discount)
FailureRequest ==
    LET usage == Base("Usage", 100, 21, "i-other")
        discount == Base("Discount", -10, 20, "i-1")
    IN Request(<<usage, discount>>, discount)
RecoveryRequest ==
    LET usage == Base("Usage", 100, 31, "i-1")
        discount == Base("Discount", -10, 30, "i-1")
    IN Request(<<usage, discount>>, discount)
EdgeRequest ==
    LET first == Base("Usage", 30, 41, "i-1")
        second == Base("Usage", 30, 42, "i-1")
        discount == Base("Discount", -40, 40, "i-1")
    IN Request(<<first, second, discount>>, discount)
ExcessRequest ==
    LET usage == Base("Usage", 100, 51, "i-1")
        discount == Base("Discount", -120, 50, "i-1")
    IN Request(<<usage, discount>>, discount)
EmptyRequest ==
    LET discount == Base("Discount", -10, 60, "i-1")
    IN Request(<<discount>>, discount)
PartialRequest ==
    LET usage == Base("Usage", 100, 71, "i-1")
        discount == Base("Discount", -120, 70, "i-1")
    IN Request(<<discount, usage>>, discount)
DuplicateRequest ==
    LET first == Base("Usage", 100, 81, "i-1")
        second == Base("Usage", 100, 81, "i-1")
        discount == Base("Discount", -10, 82, "i-1")
    IN Request(<<first, second, discount>>, discount)
SignedRequest ==
    LET usage == Base("Usage", 125, 91, "i-1")
        credit == Base("Credit", 200, 90, "i-1")
    IN Request(<<usage, credit>>, credit)
ZeroRequest ==
    LET usage == Base("Usage", 100, 101, "i-1")
        discount == Base("Discount", 0, 100, "i-1")
    IN Request(<<usage, discount>>, discount)
CurrencyRequest ==
    LET usage == Row("Usage", 100, "EUR", 111, "payer-A", "usage-A",
                     "us-east-1", "AmazonEC2", "BoxUsage:m7.large", "2026-10", "i-1")
        discount == Base("Discount", -10, 110, "i-1")
    IN Request(<<usage, discount>>, discount)
MissingSourceRequest ==
    LET usage == Base("Usage", 100, 121, "i-1")
        discount == Base("Discount", -10, 120, "i-1")
    IN Request(<<usage>>, discount)
InvalidSourceRequest ==
    LET usage == Base("Usage", 100, 131, "i-1")
    IN Request(<<usage>>, usage)
LinkageRequest ==
    LET source == Base("Discount", -10, 140, "i-1")
        payer == Row("Usage", 10, "USD", 141, "payer-B", "usage-A", "us-east-1",
                     "AmazonEC2", "BoxUsage:m7.large", "2026-10", "i-1")
        account == Row("Usage", 10, "USD", 142, "payer-A", "usage-B", "us-east-1",
                       "AmazonEC2", "BoxUsage:m7.large", "2026-10", "i-1")
        regionValue == Row("Usage", 10, "USD", 143, "payer-A", "usage-A", "eu-west-1",
                           "AmazonEC2", "BoxUsage:m7.large", "2026-10", "i-1")
        serviceValue == Row("Usage", 10, "USD", 144, "payer-A", "usage-A", "us-east-1",
                            "AmazonS3", "BoxUsage:m7.large", "2026-10", "i-1")
        usageValue == Row("Usage", 10, "USD", 145, "payer-A", "usage-A", "us-east-1",
                          "AmazonEC2", "BoxUsage:m6.large", "2026-10", "i-1")
        periodValue == Row("Usage", 10, "USD", 146, "payer-A", "usage-A", "us-east-1",
                           "AmazonEC2", "BoxUsage:m7.large", "2026-11", "i-1")
        resourceValue == Row("Usage", 10, "USD", 147, "payer-A", "usage-A", "us-east-1",
                             "AmazonEC2", "BoxUsage:m7.large", "2026-10", "i-other")
    IN Request(<<payer, account, regionValue, serviceValue, usageValue,
               periodValue, resourceValue, source>>, source)
LinkageUsageRequest ==
    LET source == Base("Discount", -10, 150, "i-1")
        usage == Row("Usage", 10, "USD", 151, "payer-A", "usage-A", "us-east-1",
                     "AmazonEC2", "BoxUsage:m6.large", "2026-10", "i-1")
    IN Request(<<usage, source>>, source)
LinkageResourceRequest ==
    LET source == Base("Discount", -10, 160, "i-1")
        usage == Row("Usage", 10, "USD", 161, "payer-A", "usage-A", "us-east-1",
                     "AmazonEC2", "BoxUsage:m7.large", "2026-10", "i-other")
    IN Request(<<usage, source>>, source)
MissingResourceSourceRequest ==
    LET source == Base("Discount", -10, 170, NoResource)
        usage == Base("Usage", 100, 171, "i-1")
    IN Request(<<usage, source>>, source)
MissingResourceTargetRequest ==
    LET source == Base("Discount", -10, 172, "i-1")
        usage == Base("Usage", 100, 173, NoResource)
    IN Request(<<usage, source>>, source)
MissingResourceRequest ==
    LET source == Base("Discount", -10, 174, NoResource)
        usage == Base("Usage", 100, 175, NoResource)
    IN Request(<<usage, source>>, source)
SupportedSourceTypes == <<"Discount", "EdpDiscount", "PrivateRateDiscount",
                         "BundledDiscount", "SavingsPlanNegation", "Credit">>
SourceTypeAmount(kind) == IF kind = "Credit" THEN 2 ELSE -2
SourceTypeRequest(kind) ==
    LET source == Base(kind, SourceTypeAmount(kind), 180, "i-1")
        usage == Base("Usage", 10, 181, "i-1")
    IN Request(<<source, usage>>, source)
ConsumerCapacityRequest(i) ==
    LET amounts == <<-75, -75, -20>>
        source == Base("Discount", amounts[i], 190 + i, "i-1")
        usage == Base("Usage", 100, 194, "i-1")
    IN Request(<<source, usage>>, source)
ExactCapacityRequest ==
    LET source == Base("Discount", -100, 195, "i-exact")
        usage == Base("Usage", 100, 196, "i-exact")
    IN Request(<<source, usage>>, source)

LinkageEvidenceRequest(i) ==
    IF i = 1 THEN
        LET source == [Base("Discount", -10, 200, "i-evidence") EXCEPT
                           !.usage_start = "2026-10-03T01:00:00Z",
                           !.usage_end = "2026-10-03T02:00:00Z"]
            earlier == Base("Usage", 100, 201, "i-evidence")
            matching == [Base("Usage", 100, 202, "i-evidence") EXCEPT
                             !.usage_start = "2026-10-03T01:00:00Z",
                             !.usage_end = "2026-10-03T02:00:00Z"]
        IN Request(<<earlier, source, matching>>, source)
    ELSE IF i = 2 THEN
        LET source == [Base("Discount", -10, 203, "i-evidence") EXCEPT
                           !.usage_start = "2026-10-03T01:00:00Z",
                           !.usage_end = "2026-10-03T02:00:00Z"]
            usage == [Base("Usage", 100, 204, "i-evidence") EXCEPT
                          !.usage_start = "2026-10-03T01:00:00Z",
                          !.usage_end = "2026-10-03T02:00:00Z",
                          !.usage_amount = 0]
        IN Request(<<source, usage>>, source)
    ELSE
        LET source == [Base("Discount", -10, 205, "i-evidence") EXCEPT
                           !.usage_start = "2026-10-03T01:00:00Z",
                           !.usage_end = "2026-10-03T02:00:00Z"]
            usage == [Base("Usage", 100, 206, "i-evidence") EXCEPT
                          !.usage_start = "2026-10-03T01:00:00Z",
                          !.usage_end = "2026-10-03T02:00:00Z"]
        IN Request(<<usage, source>>, source)

CallLimit ==
    IF Scenario = "happy" THEN 2
    ELSE IF Scenario = "source-types" THEN Len(SupportedSourceTypes)
    ELSE IF Scenario \in {"failure", "recovery", "partial", "missing-source", "duplicate",
                           "consumer-capacity", "linkage-evidence"} THEN 3
    ELSE 1

RequestAt(i) ==
    IF Scenario = "happy" THEN SuccessRequest
    ELSE IF Scenario = "failure" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN FailureRequest ELSE RecoveryRequest
    ELSE IF Scenario = "recovery" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN FailureRequest ELSE RecoveryRequest
    ELSE IF Scenario = "source-types" THEN SourceTypeRequest(SupportedSourceTypes[i])
    ELSE IF Scenario = "consumer-capacity" THEN ConsumerCapacityRequest(i)
    ELSE IF Scenario = "linkage-evidence" THEN LinkageEvidenceRequest(i)
    ELSE IF Scenario = "exact-capacity" THEN ExactCapacityRequest
    ELSE IF Scenario = "partial" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN PartialRequest ELSE RecoveryRequest
    ELSE IF Scenario = "missing-source" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN MissingSourceRequest ELSE RecoveryRequest
    ELSE IF Scenario = "duplicate" THEN
        IF i = 1 THEN SuccessRequest
        ELSE IF i = 2 THEN DuplicateRequest ELSE RecoveryRequest
    ELSE IF Scenario = "edge" THEN EdgeRequest
    ELSE IF Scenario = "excess" THEN ExcessRequest
    ELSE IF Scenario = "empty" THEN EmptyRequest
    ELSE IF Scenario = "signed" THEN SignedRequest
    ELSE IF Scenario = "zero" THEN ZeroRequest
    ELSE IF Scenario = "currency" THEN CurrencyRequest
    ELSE IF Scenario = "linkage" THEN LinkageRequest
    ELSE IF Scenario = "linkage-usage" THEN LinkageUsageRequest
    ELSE IF Scenario = "linkage-resource" THEN LinkageResourceRequest
    ELSE IF Scenario = "missing-resource" THEN MissingResourceRequest
    ELSE IF Scenario = "missing-resource-source" THEN MissingResourceSourceRequest
    ELSE IF Scenario = "missing-resource-target" THEN MissingResourceTargetRequest
    ELSE IF Scenario = "invalid-source" THEN InvalidSourceRequest
    ELSE SuccessRequest

LinkageDimensionsIndependent(requestValue) ==
    LET source == requestValue.discount
        rows == requestValue.rows
        dimension(line, index) ==
            CASE index = 1 -> line.payer
              [] index = 2 -> line.account
              [] index = 3 -> line.region
              [] index = 4 -> line.service
              [] index = 5 -> line.usage
              [] index = 6 -> line.period
              [] index = 7 -> line.resource
    IN /\ Len(rows) = 8
       /\ \A i \in 1..7 :
            /\ dimension(rows[i], i) # dimension(source, i)
            /\ \A j \in 1..7 :
                  j # i => dimension(rows[i], j) = dimension(source, j)

SameLinkage(source, target) ==
    /\ source.payer = target.payer
    /\ source.account = target.account
    /\ source.region = target.region
    /\ source.service = target.service
    /\ source.usage = target.usage
    /\ source.period = target.period
    /\ source.usage_start = target.usage_start
    /\ source.usage_end = target.usage_end
    /\ source.resource # NoResource
    /\ source.resource = target.resource

HasSource(requestValue) ==
    \E i \in 1..Len(requestValue.rows) : requestValue.rows[i] = requestValue.discount
UniqueRows(requestValue) ==
    \A i, j \in 1..Len(requestValue.rows) :
        i # j => requestValue.rows[i].row_number # requestValue.rows[j].row_number
HasPositiveLinkedUsage(requestValue) ==
    \E i \in 1..Len(requestValue.rows) :
        /\ requestValue.rows[i].kind \in UsageKinds
        /\ requestValue.rows[i].units > 0
        /\ requestValue.rows[i].usage_amount > 0
        /\ SameLinkage(requestValue.discount, requestValue.rows[i])
HasCurrencyMismatch(requestValue) ==
    \E i \in 1..Len(requestValue.rows) :
        /\ requestValue.rows[i].kind \in UsageKinds
        /\ requestValue.rows[i].units > 0
        /\ requestValue.rows[i].usage_amount > 0
        /\ SameLinkage(requestValue.discount, requestValue.rows[i])
        /\ requestValue.rows[i].currency # requestValue.discount.currency

Allocation(rowNumber, units) == [row_number |-> rowNumber, amount |-> units]
RECURSIVE AllocateRows(_, _, _, _, _)
AllocateRows(discount, rows, index, remaining, available) ==
    IF index > Len(rows) THEN [allocations |-> <<>>, remainder |-> remaining]
    ELSE
        LET currentUsageLine == rows[index]
            eligible == currentUsageLine.kind \in UsageKinds
                         /\ currentUsageLine.usage_amount > 0
            linked == SameLinkage(discount, currentUsageLine)
            targetCapacity ==
                IF Scenario = "consumer-capacity" THEN
                    IF available < currentUsageLine.units THEN available ELSE currentUsageLine.units
                ELSE currentUsageLine.units
            allocated ==
                IF linked /\ eligible /\ targetCapacity > 0 THEN
                    IF remaining < 0 THEN
                        IF remaining >= -targetCapacity THEN remaining ELSE -targetCapacity
                    ELSE IF remaining < targetCapacity THEN remaining ELSE targetCapacity
                ELSE 0
            nextAvailable == available - (IF allocated < 0 THEN -allocated ELSE allocated)
            laterRows == AllocateRows(discount, rows, index + 1, remaining - allocated, nextAvailable)
            allocations == IF allocated = 0 THEN laterRows.allocations
                            ELSE <<Allocation(currentUsageLine.row_number, allocated)>> \o laterRows.allocations
        IN [allocations |-> allocations,
            remainder |-> laterRows.remainder]

Result(statusValue, reasonValue, sourceNumber, allocationsValue, unallocatedValue, totalValue) ==
    [status |-> statusValue, reason |-> reasonValue, source_row_number |-> sourceNumber,
     allocations |-> allocationsValue, unallocated |-> unallocatedValue,
     totalDiscount |-> totalValue, scope |-> "provided-rows-only",
     exportCompleteness |-> "unknown"]
NoResult == Result("none", "none", 0, <<>>, 0, 0)
ErrorResult(reasonValue, requestValue, remainder) ==
    Result("error", reasonValue, requestValue.discount.row_number, <<>>, remainder,
           requestValue.discount.units)
UnallocatedResult(requestValue, remainder, reasonValue) ==
    Result("unallocated", reasonValue, requestValue.discount.row_number, <<>>, remainder,
           requestValue.discount.units)

ChargeGroupResult(requestValue, available) ==
    LET pass == AllocateRows(requestValue.discount, requestValue.rows, 1,
                             requestValue.discount.units, available)
    IN IF ~HasPositiveLinkedUsage(requestValue) THEN
           ErrorResult("no-eligible-target", requestValue, pass.remainder)
       ELSE IF Scenario = "consumer-capacity" /\ available = 0 THEN
           UnallocatedResult(requestValue, pass.remainder, "no-remaining-eligible-capacity")
       ELSE
           Result("allocated", "none", requestValue.discount.row_number,
                  pass.allocations, pass.remainder, requestValue.discount.units)

EvaluateWithCapacity(requestValue, available) ==
    IF requestValue.discount.kind \notin DiscountKinds THEN
        ErrorResult("invalid-source-category", requestValue, requestValue.discount.units)
    ELSE IF ~UniqueRows(requestValue) THEN
        ErrorResult("duplicate-row-number", requestValue, requestValue.discount.units)
    ELSE IF ~HasSource(requestValue) THEN
        ErrorResult("missing-source-row", requestValue, requestValue.discount.units)
    ELSE IF HasCurrencyMismatch(requestValue) THEN
        ErrorResult("currency-mismatch", requestValue, requestValue.discount.units)
    ELSE
        ChargeGroupResult(requestValue, available)
Evaluate(requestValue) == EvaluateWithCapacity(requestValue, 100)
EvaluateAt(requestValue, available) == EvaluateWithCapacity(requestValue, available)

Requests == {NoResult} \cup {RequestAt(i) : i \in 1..CallLimit}
Results == {NoResult} \cup
    {EvaluateAt(RequestAt(i), available) :
        i \in 1..CallLimit, available \in 0..100}
InitialCapacity == 100
CapacityBefore(i) ==
    IF Scenario # "consumer-capacity" THEN 100
    ELSE IF i = 1 THEN 100
    ELSE IF i = 2 THEN 25
    ELSE 0
Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ request = NoResult
    /\ fresh = NoResult
    /\ visible = NoResult
    /\ consumed = NoResult
    /\ history = <<>>
    /\ capacity = InitialCapacity
Calculate ==
    /\ phase = "ready"
    /\ request' = RequestAt(call)
    /\ fresh' = EvaluateAt(RequestAt(call), capacity)
    /\ phase' = "calculated"
    /\ UNCHANGED <<call, visible, consumed, history, capacity>>
Publish ==
    /\ phase = "calculated"
    /\ visible' = fresh
    /\ phase' = "published"
    /\ UNCHANGED <<call, request, fresh, consumed, history, capacity>>
Consume ==
    /\ phase = "published"
    /\ history' = Append(history, visible)
    /\ IF call < CallLimit THEN
        /\ phase' = "ready"
        /\ call' = call + 1
        /\ request' = NoResult
        /\ fresh' = NoResult
        /\ visible' = NoResult
        /\ consumed' = NoResult
        /\ capacity' =
            IF Scenario = "consumer-capacity"
            THEN capacity - (IF visible.totalDiscount - visible.unallocated < 0
                THEN visible.unallocated - visible.totalDiscount
                ELSE visible.totalDiscount - visible.unallocated)
            ELSE capacity
       ELSE
        /\ phase' = "done"
        /\ call' = call
        /\ request' = request
        /\ fresh' = fresh
        /\ visible' = visible
        /\ consumed' = visible
        /\ capacity' = capacity

Next == Calculate \/ Publish \/ Consume \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "calculated", "published", "done"}
    /\ call \in 1..CallLimit
    /\ request \in Requests
    /\ fresh \in Results
    /\ visible \in Results
    /\ consumed \in Results
    /\ history \in {sequence \in Seq(Results) : Len(sequence) <= CallLimit}
    /\ capacity \in 0..100
CurrentCallContract ==
    /\ (phase \in {"calculated", "published"} =>
          /\ request = RequestAt(call)
          /\ fresh = EvaluateAt(request, capacity))
    /\ (phase = "ready" => request = NoResult /\ fresh = NoResult)
    /\ (phase \in {"ready", "calculated"} =>
          visible = NoResult /\ consumed = NoResult)
    /\ (phase = "published" => visible = EvaluateAt(RequestAt(call), capacity) /\ consumed = NoResult)
    /\ (phase = "done" => consumed = visible /\ Len(history) = CallLimit)
    /\ (phase = "ready" => Len(history) < CallLimit)

RECURSIVE SumAllocations(_, _)
SumAllocations(allocationsValue, count) ==
    IF count = 0 THEN 0
    ELSE SumAllocations(allocationsValue, count - 1) + allocationsValue[count].amount
SignedConservation(result) ==
    result.status = "allocated" =>
        SumAllocations(result.allocations, Len(result.allocations)) + result.unallocated
            = result.totalDiscount
ExactCapacityInvariant ==
    Scenario = "exact-capacity" =>
        /\ Evaluate(ExactCapacityRequest).status = "allocated"
        /\ Evaluate(ExactCapacityRequest).allocations = <<Allocation(196, -100)>>
        /\ Evaluate(ExactCapacityRequest).unallocated = 0
        /\ 100 + Evaluate(ExactCapacityRequest).allocations[1].amount = 0

ConsumerCapacityInvariant ==
    Scenario = "consumer-capacity" /\ phase = "done" =>
        /\ Len(history) = 3
        /\ history[1].allocations = <<Allocation(194, -75)>>
        /\ history[1].unallocated = 0
        /\ history[2].allocations = <<Allocation(194, -25)>>
        /\ history[2].unallocated = -50
        /\ history[3].status = "unallocated"
        /\ history[3].allocations = <<>>
        /\ history[3].unallocated = -20
        /\ history[3].totalDiscount = -20

LinkageEvidenceInvariant ==
    Scenario = "linkage-evidence" /\ phase = "done" =>
        /\ Len(history) = 3
        /\ history[1].allocations = <<Allocation(202, -10)>>
        /\ history[1].unallocated = 0
        /\ history[2].status = "error"
        /\ history[2].reason = "no-eligible-target"
        /\ history[2].allocations = <<>>
        /\ history[2].unallocated = -10
        /\ history[3].allocations = <<Allocation(206, -10)>>
        /\ history[3].unallocated = 0

CurrencyMismatchInvariant ==
    Scenario = "currency" =>
        /\ Evaluate(CurrencyRequest).status = "error"
        /\ Evaluate(CurrencyRequest).reason = "currency-mismatch"
ExcessDiscountInvariant ==
    Scenario = "excess" =>
        /\ Evaluate(ExcessRequest).allocations = <<Allocation(51, -100)>>
        /\ Evaluate(ExcessRequest).unallocated = -20
        /\ SumAllocations(Evaluate(ExcessRequest).allocations, 1)
            + Evaluate(ExcessRequest).unallocated = -120
SignedCreditInvariant ==
    Scenario = "signed" =>
        /\ Evaluate(SignedRequest).allocations = <<Allocation(91, 125)>>
        /\ Evaluate(SignedRequest).unallocated = 75
ZeroDiscountInvariant ==
    Scenario = "zero" =>
        /\ Evaluate(ZeroRequest).status = "allocated"
        /\ Evaluate(ZeroRequest).allocations = <<>>
        /\ Evaluate(ZeroRequest).unallocated = 0
LinkageSensitivityInvariant ==
    Scenario = "linkage" =>
        /\ LinkageDimensionsIndependent(LinkageRequest)
        /\ Evaluate(LinkageRequest).status = "error"
        /\ Evaluate(LinkageRequest).reason = "no-eligible-target"

LinkageUsageMismatchInvariant ==
    Scenario = "linkage-usage" =>
        /\ Evaluate(LinkageUsageRequest).reason = "no-eligible-target"
        /\ Evaluate(LinkageUsageRequest).unallocated = LinkageUsageRequest.discount.units

LinkageResourceMismatchInvariant ==
    Scenario = "linkage-resource" =>
        /\ Evaluate(LinkageResourceRequest).reason = "no-eligible-target"
        /\ Evaluate(LinkageResourceRequest).unallocated = LinkageResourceRequest.discount.units

SignedAmountsAdmitted(result) ==
    /\ (IF result.totalDiscount < 0
        THEN result.totalDiscount <= result.unallocated /\ result.unallocated <= 0
        ELSE 0 <= result.unallocated /\ result.unallocated <= result.totalDiscount)
    /\ \A i \in 1..Len(result.allocations) :
        IF result.totalDiscount < 0
        THEN /\ result.totalDiscount <= result.allocations[i].amount
             /\ result.allocations[i].amount < 0
        ELSE /\ 0 < result.allocations[i].amount
             /\ result.allocations[i].amount <= result.totalDiscount

ResultConforms(result, requestValue) ==
    /\ result.scope = "provided-rows-only"
    /\ result.exportCompleteness = "unknown"
    /\ IF result.status = "error" THEN
          IF result.reason = "no-eligible-target" THEN
              /\ ~HasPositiveLinkedUsage(requestValue)
              /\ result.allocations = <<>>
              /\ result.unallocated = requestValue.discount.units
              /\ result.totalDiscount = requestValue.discount.units
          ELSE
              /\ result.reason \in {"invalid-source-category", "duplicate-row-number",
                                    "missing-source-row", "currency-mismatch"}
              /\ result.source_row_number = requestValue.discount.row_number
              /\ result.allocations = <<>>
              /\ result.unallocated = requestValue.discount.units
              /\ result.totalDiscount = requestValue.discount.units
       ELSE IF result.status = "unallocated" THEN
          /\ Scenario = "consumer-capacity"
          /\ HasPositiveLinkedUsage(requestValue)
          /\ result.reason = "no-remaining-eligible-capacity"
          /\ result.allocations = <<>>
          /\ result.unallocated = requestValue.discount.units
          /\ result.totalDiscount = requestValue.discount.units
       ELSE IF result.status = "allocated" THEN
          /\ requestValue.discount.kind \in DiscountKinds
          /\ HasPositiveLinkedUsage(requestValue)
          /\ result.totalDiscount = requestValue.discount.units
          /\ SignedConservation(result)
          /\ SignedAmountsAdmitted(result)
          /\ \A i \in 1..Len(result.allocations) :
                \E j \in 1..Len(requestValue.rows) :
                    /\ result.allocations[i].row_number = requestValue.rows[j].row_number
                    /\ requestValue.rows[j].kind \in UsageKinds
                    /\ requestValue.rows[j].units > 0
                    /\ requestValue.rows[j].usage_amount > 0
                    /\ SameLinkage(requestValue.discount, requestValue.rows[j])
                    /\ IF result.totalDiscount < 0
                         THEN -result.allocations[i].amount <= requestValue.rows[j].units
                         ELSE result.allocations[i].amount <= requestValue.rows[j].units
       ELSE result.status = "none"

SignedResultNegativeControls ==
    /\ ~ResultConforms(Result("allocated", "none", 10, <<Allocation(11, 1)>>, -11, -10),
                       SuccessRequest)
    /\ ~ResultConforms(Result("allocated", "none", 10, <<Allocation(11, -20)>>, 10, -10),
                       SuccessRequest)
    /\ ~ResultConforms(Result("allocated", "none", 90, <<Allocation(91, -1)>>, 201, 200),
                       SignedRequest)
    /\ ~ResultConforms(Result("allocated", "none", 100, <<Allocation(101, 1)>>, -1, 0),
                       ZeroRequest)
    /\ ResultConforms(Evaluate(SuccessRequest), SuccessRequest)
    /\ ResultConforms(Evaluate(SignedRequest), SignedRequest)
    /\ ResultConforms(Evaluate(ZeroRequest), ZeroRequest)

HistoryContract ==
    \A i \in 1..Len(history) :
        /\ history[i] = EvaluateAt(RequestAt(i), CapacityBefore(i))
        /\ ResultConforms(history[i], RequestAt(i))

ResultConservation(result) ==
    SumAllocations(result.allocations, Len(result.allocations)) + result.unallocated
        = result.totalDiscount

AccountingInvariant ==
    \A i \in 1..Len(history) : ResultConservation(history[i])

NoEligibleTargetVisibleInvariant ==
    \A i \in 1..CallLimit :
        LET result == Evaluate(RequestAt(i))
        IN result.reason = "no-eligible-target" =>
            /\ result.status = "error"
            /\ result.allocations = <<>>
            /\ result.unallocated = RequestAt(i).discount.units
            /\ result.totalDiscount = RequestAt(i).discount.units

ProvidedRowsScopeNotCompletenessInvariant ==
    \A i \in 1..CallLimit, available \in 0..100 :
        LET result == EvaluateAt(RequestAt(i), available)
        IN /\ result.scope = "provided-rows-only"
           /\ result.exportCompleteness = "unknown"

ReachedHappy ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].status = "allocated"
    /\ history[1].allocations = <<Allocation(11, -10)>>
    /\ history[1].unallocated = 0
    /\ SuccessRequest.rows[1].units + history[1].allocations[1].amount = 90

ReachedFailure ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].status = "allocated"
    /\ history[1].allocations = <<Allocation(11, -10)>>
    /\ history[1].unallocated = 0
    /\ history[2].status = "error"
    /\ history[2].reason = "no-eligible-target"
    /\ history[2].allocations = <<>>
    /\ history[2].unallocated = -10
    /\ history[3].status = "allocated"
    /\ visible = history[3]
    /\ consumed = history[3]

ReachedRecovery ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].status = "allocated"
    /\ history[2].status = "error"
    /\ history[2].reason = "no-eligible-target"
    /\ history[2].allocations = <<>>
    /\ history[2].unallocated = -10
    /\ history[3].status = "allocated"
    /\ history[3].allocations = <<Allocation(31, -10)>>
    /\ history[3].unallocated = 0
    /\ visible = history[3]
    /\ consumed = history[3]

ReachedEdge ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1].allocations = <<Allocation(41, -30), Allocation(42, -10)>>
    /\ history[1].unallocated = 0
ReachedExcess ==
    /\ Scenario = "excess"
    /\ phase = "done"
    /\ history = <<Evaluate(ExcessRequest)>>
    /\ history[1].allocations = <<Allocation(51, -100)>>
    /\ history[1].unallocated = -20
    /\ history[1].totalDiscount = -120
    /\ SumAllocations(history[1].allocations, 1) + history[1].unallocated = -120
ReachedEmpty ==
    /\ Scenario = "empty"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history = <<Evaluate(EmptyRequest)>>
    /\ history[1].status = "error"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].allocations = <<>>
    /\ history[1].unallocated = -10
    /\ history[1].totalDiscount = -10
ReachedPartial ==
    /\ Scenario = "partial"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].status = "allocated"
    /\ history[2].status = "allocated"
    /\ history[2].allocations = <<Allocation(71, -100)>>
    /\ history[2].exportCompleteness = "unknown"
    /\ history[2].scope = "provided-rows-only"
    /\ history[2].unallocated = -20
    /\ history[2].totalDiscount = -120
    /\ SumAllocations(history[2].allocations, 1) + history[2].unallocated = -120
ReachedDuplicate ==
    /\ Scenario = "duplicate"
    /\ phase = "done"
    /\ history[2].status = "error"
    /\ history[2].reason = "duplicate-row-number"
ReachedSigned ==
    /\ Scenario = "signed"
    /\ phase = "done"
    /\ history[1].status = "allocated"
    /\ history[1].allocations = <<Allocation(91, 125)>>
    /\ history[1].unallocated = 75
ReachedCurrency ==
    /\ Scenario = "currency"
    /\ phase = "done"
    /\ history[1].status = "error"
    /\ history[1].reason = "currency-mismatch"
ReachedMissingSource ==
    /\ Scenario = "missing-source"
    /\ phase = "done"
    /\ history[2].status = "error"
    /\ history[2].reason = "missing-source-row"
ReachedLinkage ==
    /\ Scenario = "linkage"
    /\ LinkageDimensionsIndependent(LinkageRequest)
    /\ phase = "done"
    /\ history[1].status = "error"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].unallocated = -10
ReachedLinkageUsage ==
    /\ Scenario = "linkage-usage"
    /\ phase = "done"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].unallocated = -10
ReachedLinkageResource ==
    /\ Scenario = "linkage-resource"
    /\ phase = "done"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].unallocated = -10
ReachedMissingResourceSource ==
    /\ Scenario = "missing-resource-source"
    /\ phase = "done"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].unallocated = -10
ReachedMissingResourceTarget ==
    /\ Scenario = "missing-resource-target"
    /\ phase = "done"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].unallocated = -10
ReachedMissingResource ==
    /\ Scenario = "missing-resource"
    /\ phase = "done"
    /\ history[1].reason = "no-eligible-target"
    /\ history[1].unallocated = -10

ReachedSourceTypes ==
    /\ Scenario = "source-types"
    /\ phase = "done"
    /\ Len(history) = Len(SupportedSourceTypes)
    /\ \A i \in 1..Len(history) :
          /\ history[i].status = "allocated"
          /\ history[i].source_row_number = 180
          /\ history[i].totalDiscount = SourceTypeAmount(SupportedSourceTypes[i])
          /\ SumAllocations(history[i].allocations,
                            Len(history[i].allocations))
               + history[i].unallocated = history[i].totalDiscount
ReachedZero ==
    /\ Scenario = "zero"
    /\ phase = "done"
    /\ history[1].status = "allocated"
    /\ history[1].allocations = <<>>
    /\ history[1].unallocated = 0
ReachedExactCapacity ==
    /\ Scenario = "exact-capacity"
    /\ phase = "done"
    /\ history[1].status = "allocated"
    /\ history[1].allocations = <<Allocation(196, -100)>>
    /\ history[1].unallocated = 0
    /\ 100 + history[1].allocations[1].amount = 0
ReachedInvalidSource ==
    /\ Scenario = "invalid-source"
    /\ phase = "done"
    /\ history[1].status = "error"
    /\ history[1].reason = "invalid-source-category"
ReachedConsumerCapacity ==
    /\ Scenario = "consumer-capacity"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].allocations = <<Allocation(194, -75)>>
    /\ history[1].unallocated = 0
    /\ history[2].allocations = <<Allocation(194, -25)>>
    /\ history[2].unallocated = -50
    /\ history[3].status = "unallocated"
    /\ history[3].allocations = <<>>
    /\ history[3].unallocated = -20
    /\ history[3].totalDiscount = -20
ReachedLinkageEvidence ==
    /\ Scenario = "linkage-evidence"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].status = "allocated"
    /\ history[1].allocations = <<Allocation(202, -10)>>
    /\ history[1].unallocated = 0
    /\ history[2].status = "error"
    /\ history[2].reason = "no-eligible-target"
    /\ history[2].allocations = <<>>
    /\ history[2].unallocated = -10
    /\ history[3].status = "allocated"
    /\ history[3].allocations = <<Allocation(206, -10)>>
    /\ history[3].unallocated = 0

Safety ==
    /\ TypeOK
    /\ CurrentCallContract
    /\ HistoryContract
    /\ AccountingInvariant
    /\ SignedResultNegativeControls
    /\ ConsumerCapacityInvariant
    /\ LinkageEvidenceInvariant
    /\ ProvidedRowsScopeNotCompletenessInvariant
    /\ NoEligibleTargetVisibleInvariant

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedRecovery == ~ReachedRecovery
NotReachedEdge == ~ReachedEdge
NotReachedExcess == ~ReachedExcess
NotReachedEmpty == ~ReachedEmpty
NotReachedPartial == ~ReachedPartial
NotReachedDuplicate == ~ReachedDuplicate
NotReachedSigned == ~ReachedSigned
NotReachedCurrency == ~ReachedCurrency
NotReachedMissingSource == ~ReachedMissingSource
NotReachedLinkage == ~ReachedLinkage
NotReachedLinkageUsage == ~ReachedLinkageUsage
NotReachedLinkageResource == ~ReachedLinkageResource
NotReachedMissingResource == ~ReachedMissingResource
NotReachedMissingResourceSource == ~ReachedMissingResourceSource
NotReachedMissingResourceTarget == ~ReachedMissingResourceTarget
NotReachedSourceTypes == ~ReachedSourceTypes
NotReachedZero == ~ReachedZero
NotReachedInvalidSource == ~ReachedInvalidSource
NotReachedConsumerCapacity == ~ReachedConsumerCapacity
NotReachedLinkageEvidence == ~ReachedLinkageEvidence
NotReachedExactCapacity == ~ReachedExactCapacity
====
