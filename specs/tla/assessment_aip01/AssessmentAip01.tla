---------------- MODULE AssessmentAip01 ----------------
EXTENDS Integers, FiniteSets

CONSTANT Mode

VARIABLES phase, operation, left, right, nextLeft, nextRight, total, currencyLeft,
          currencyRight, published, outcome, rejection, hadPriorSuccess, rate, rateDate,
          quantity, rateUnit, quantityUnit, pricedAmount, pricedCurrency, pricedDate, pricedUnit,
          overflowSubmitted

vars == <<phase, operation, left, right, nextLeft, nextRight, total, currencyLeft,
          currencyRight, published, outcome, rejection, hadPriorSuccess, rate, rateDate,
          quantity, rateUnit, quantityUnit, pricedAmount, pricedCurrency, pricedDate, pricedUnit,
          overflowSubmitted>>

callerInputs == <<operation, left, right, nextLeft, nextRight, currencyLeft,
                  currencyRight, rate, rateDate, quantity, rateUnit, quantityUnit>>

observation == <<total, published, outcome, rejection, hadPriorSuccess,
                 pricedAmount, pricedCurrency, pricedDate, pricedUnit, overflowSubmitted>>

Scale == 100
MaxAmount == 32767
MinAmount == -32768
TenthsLeft == 10
TenthsRight == 20
TenthsSum == 30
CreditAmount == -Scale
CreditDelta == 0
CreditAdjacent == -1
OverflowLeft == MaxAmount
OverflowRight == 1
MoneyCases == {CreditAmount, CreditAdjacent, CreditDelta, OverflowRight, 2,
               TenthsLeft, TenthsRight, MaxAmount, MinAmount}
ScaleCases == {1, 2, Scale, 2 * Scale, MaxAmount}
RateCases == ScaleCases \cup {CreditAmount, CreditAdjacent, MinAmount, MaxAmount - 1}
QuantityCases == ScaleCases \cup {0, Scale \div 2, (3 * Scale) \div 2}
AddResults == {s \in {l + r : l \in MoneyCases, r \in MoneyCases} :
               MinAmount <= s /\ s <= MaxAmount}
ExactProducts == {p \in {r * q : r \in RateCases, q \in QuantityCases} :
                  MinAmount <= p \div Scale /\ p \div Scale <= MaxAmount /\ p % Scale = 0}
PriceResults == {p \div Scale : p \in ExactProducts}
Currencies == {"USD", "EUR"}
Units == {"hours", "GBMonth"}
Dates == {"2026-01-31", "2026-02-28"}
Phases == {"input", "priced", "happy", "add_happy", "add_repeated", "failure",
           "currency_failure", "unit_failure", "inexact_failure", "edge", "done"}
Operations == {"add", "price", "ordered_add", "negative_credit"}
Outcomes == {"pending", "priced", "error"}
FailureReasons == [failure |-> "overflow", currency_failure |-> "currency_mismatch",
                   unit_failure |-> "unit_mismatch", inexact_failure |-> "inexact"]
FailurePhases == DOMAIN FailureReasons
Rejections == {FailureReasons[p] : p \in FailurePhases}

PermittedOperations ==
    CASE Mode = "happy" -> {"ordered_add"}
      [] Mode = "failure" -> {"ordered_add"}
      [] Mode = "edge" -> {"negative_credit"}
      [] OTHER -> Operations

AddInRange(lo, ro) == MinAmount <= lo + ro /\ lo + ro <= MaxAmount
SumOverflows(lo, ro) == ~AddInRange(lo, ro)
PriceInRange(lo, ro) == MinAmount <= (lo * ro) \div Scale /\ (lo * ro) \div Scale <= MaxAmount
PriceIsExact(lo, ro) == (lo * ro) % Scale = 0

Init ==
    /\ phase = "input"
    /\ operation \in PermittedOperations
    /\ left \in (CASE operation = "add" -> MoneyCases
                   [] operation = "ordered_add" -> {TenthsLeft}
                   [] operation = "negative_credit" -> {CreditAmount}
                   [] OTHER -> {0})
    /\ right \in (CASE operation = "add" -> MoneyCases
                    [] operation = "ordered_add" -> {TenthsRight}
                    [] operation = "negative_credit" -> {CreditAdjacent, CreditDelta}
                    [] OTHER -> {0})
    /\ nextLeft \in (IF operation # "ordered_add" THEN {0}
                    ELSE IF Mode = "all" THEN {OverflowLeft, MinAmount}
                    ELSE {OverflowLeft})
    /\ nextRight = (IF operation # "ordered_add" THEN 0
                   ELSE IF nextLeft = MinAmount THEN -OverflowRight
                   ELSE OverflowRight)
    /\ currencyLeft \in (IF Mode \in {"happy", "failure", "edge"} THEN {"EUR"} ELSE Currencies)
    /\ currencyRight \in (IF operation = "add" THEN Currencies ELSE {currencyLeft})
    /\ total = 0
    /\ published = FALSE
    /\ outcome = "pending"
    /\ rejection = "none"
    /\ hadPriorSuccess = FALSE
    /\ rate \in (IF operation = "price" THEN RateCases ELSE {Scale})
    /\ rateDate \in (IF operation = "price" THEN Dates ELSE {"2026-01-31"})
    /\ quantity \in (IF operation = "price" THEN QuantityCases ELSE {Scale})
    /\ rateUnit \in (IF operation = "price" THEN Units ELSE {"hours"})
    /\ quantityUnit \in (IF operation = "price" THEN Units ELSE {"hours"})
    /\ pricedAmount = 0
    /\ pricedCurrency = "none"
    /\ pricedDate = "none"
    /\ pricedUnit = "none"
    /\ overflowSubmitted = FALSE

Publish(amount, date) ==
    /\ total' = amount
    /\ published' = TRUE
    /\ outcome' = "priced"
    /\ rejection' = "none"
    /\ pricedAmount' = amount
    /\ overflowSubmitted' = overflowSubmitted
    /\ pricedCurrency' = currencyLeft
    /\ pricedDate' = date
    /\ pricedUnit' = IF operation = "price" THEN rateUnit ELSE "none"

Reject(failurePhase, submitted) ==
    /\ phase' = failurePhase
    /\ total' = 0
    /\ published' = FALSE
    /\ outcome' = "error"
    /\ rejection' = FailureReasons[failurePhase]
    /\ pricedAmount' = 0
    /\ pricedCurrency' = "none"
    /\ pricedDate' = "none"
    /\ pricedUnit' = "none"
    /\ overflowSubmitted' = submitted
    /\ UNCHANGED <<callerInputs, hadPriorSuccess>>

AddMoney ==
    /\ operation = "add"
    /\ phase = "input"
    /\ currencyLeft = currencyRight
    /\ AddInRange(left, right)
    /\ phase' = IF left = TenthsLeft /\ right = TenthsRight
                THEN "add_happy" ELSE "priced"
    /\ Publish(left + right, "none")
    /\ UNCHANGED <<callerInputs, hadPriorSuccess>>

RejectCurrencyMismatch ==
    /\ operation = "add"
    /\ phase = "input"
    /\ currencyLeft # currencyRight
    /\ Reject("currency_failure", FALSE)

RejectAddOverflow ==
    /\ operation = "add"
    /\ phase = "input"
    /\ currencyLeft = currencyRight
    /\ SumOverflows(left, right)
    /\ Reject("failure", FALSE)

PriceQuantity ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit = quantityUnit
    /\ currencyLeft = currencyRight
    /\ PriceInRange(rate, quantity)
    /\ PriceIsExact(rate, quantity)
    /\ phase' = "happy"
    /\ Publish((rate * quantity) \div Scale, rateDate)
    /\ UNCHANGED <<callerInputs, hadPriorSuccess>>

RejectUnitMismatch ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit # quantityUnit
    /\ Reject("unit_failure", FALSE)

RejectInexactPrice ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit = quantityUnit
    /\ ~PriceIsExact(rate, quantity)
    /\ Reject("inexact_failure", FALSE)

RejectPriceOverflow ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit = quantityUnit
    /\ PriceIsExact(rate, quantity)
    /\ ~PriceInRange(rate, quantity)
    /\ Reject("failure", FALSE)

PublishFirstAdd ==
    /\ operation = "ordered_add"
    /\ phase = "input"
    /\ currencyLeft = currencyRight
    /\ AddInRange(left, right)
    /\ phase' = "add_happy"
    /\ Publish(left + right, "none")
    /\ UNCHANGED <<callerInputs, hadPriorSuccess>>

PublishRepeatedAdd ==
    /\ operation = "ordered_add"
    /\ phase = "add_happy"
    /\ published
    /\ outcome = "priced"
    /\ AddInRange(left, right)
    /\ phase' = "add_repeated"
    /\ Publish(left + right, "none")
    /\ hadPriorSuccess' = published /\ total = TenthsSum
    /\ UNCHANGED callerInputs

SubmitOverflowAfterRepeat ==
    /\ Mode \in {"all", "failure"}
    /\ operation = "ordered_add"
    /\ phase = "add_repeated"
    /\ currencyLeft = currencyRight
    /\ SumOverflows(nextLeft, nextRight)
    /\ Reject("failure", TRUE)

AcceptNegativeCredit ==
    /\ operation = "negative_credit"
    /\ phase = "input"
    /\ left = CreditAmount
    /\ right \in {CreditAdjacent, CreditDelta}
    /\ MinAmount <= left + right
    /\ left + right < 0
    /\ currencyLeft = currencyRight
    /\ phase' = IF right = CreditAdjacent THEN "edge" ELSE "priced"
    /\ Publish(left + right, "none")
    /\ UNCHANGED <<callerInputs, hadPriorSuccess>>

TerminalState ==
    \/ phase \in FailurePhases
    \/ phase \in {"priced", "happy", "edge"}
    \/ phase = "add_repeated" /\ Mode = "happy"
    \/ phase = "add_happy" /\ operation = "add"

Finish ==
    /\ TerminalState
    /\ phase' = "done"
    /\ UNCHANGED <<callerInputs, observation>>

Idle ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == AddMoney \/ RejectCurrencyMismatch \/ RejectAddOverflow \/ PriceQuantity \/
        RejectUnitMismatch \/ RejectInexactPrice \/ RejectPriceOverflow \/
        PublishFirstAdd \/ PublishRepeatedAdd \/ SubmitOverflowAfterRepeat \/
        AcceptNegativeCredit \/ Finish \/ Idle

Spec == Init /\ [][Next]_vars

PreserveCallerObservation ==
    /\ UNCHANGED callerInputs
    /\ (phase' = "done" => UNCHANGED observation)
    /\ (phase = "done" => phase' = "done")

CallerObservationIsStable == [][PreserveCallerObservation]_vars

TypeOK ==
    /\ phase \in Phases
    /\ operation \in PermittedOperations
    /\ left \in MoneyCases
    /\ right \in MoneyCases
    /\ nextLeft \in MoneyCases
    /\ nextRight \in MoneyCases
    /\ total \in {0, TenthsSum} \cup AddResults \cup PriceResults
    /\ currencyLeft \in Currencies
    /\ currencyRight \in Currencies
    /\ published \in BOOLEAN
    /\ outcome \in Outcomes
    /\ rejection \in {"none"} \cup Rejections
    /\ hadPriorSuccess \in BOOLEAN
    /\ overflowSubmitted \in BOOLEAN
    /\ rate \in RateCases
    /\ rateDate \in Dates
    /\ quantity \in QuantityCases
    /\ rateUnit \in Units
    /\ quantityUnit \in Units
    /\ pricedAmount \in {0, TenthsSum} \cup AddResults \cup PriceResults
    /\ pricedCurrency \in {"none"} \cup Currencies
    /\ pricedDate \in {"none"} \cup Dates
    /\ pricedUnit \in {"none"} \cup Units
    /\ (~published \/ operation # "price" => pricedUnit = "none")

PublishedValuesAreExact ==
    /\ published = (outcome = "priced")
    /\ (phase = "input" => outcome = "pending")
    /\ (phase \in {"priced", "happy", "add_happy", "add_repeated", "edge"} => published)
    /\ (phase = "done" => outcome # "pending")
    /\ (published =>
        LET expected == CASE operation = "price" -> (rate * quantity) \div Scale
                          [] OTHER -> left + right
        IN /\ total = expected
           /\ pricedAmount = expected
           /\ MinAmount <= expected /\ expected <= MaxAmount
           /\ rejection = "none"
           /\ IF operation = "price" THEN PriceIsExact(rate, quantity) ELSE pricedDate = "none")

PublicationCurrencyMatchesInput == published => pricedCurrency = currencyLeft

PublicationRequiresMatchingCurrency ==
    published => currencyLeft = currencyRight

OverflowCannotPublish ==
    phase = "failure" => /\ ~published /\ total = 0 /\ outcome = "error"

CurrencyMismatchCannotPublish ==
    phase = "currency_failure" => /\ ~published /\ total = 0 /\ outcome = "error"

UnitMismatchCannotPublish ==
    phase = "unit_failure" => /\ ~published /\ total = 0 /\ outcome = "error"

InexactPriceCannotPublish ==
    phase = "inexact_failure" => /\ ~published /\ total = 0 /\ outcome = "error"

ExactTenthsPreserved ==
    phase = "add_happy" =>
        /\ ~hadPriorSuccess
        /\ left = TenthsLeft
        /\ right = TenthsRight
        /\ total = left + right
        /\ total = TenthsSum
        /\ published
        /\ outcome = "priced"
        /\ pricedAmount = total
        /\ pricedCurrency = currencyLeft
        /\ pricedDate = "none"

RepeatedSuccessPreservesResult ==
    phase = "add_repeated" =>
        /\ operation = "ordered_add"
        /\ published
        /\ hadPriorSuccess
        /\ outcome = "priced"
        /\ left = TenthsLeft
        /\ right = TenthsRight
        /\ total = TenthsSum
        /\ pricedAmount = total
        /\ pricedCurrency = currencyLeft
        /\ pricedDate = "none"

NegativeCreditsPreserved ==
    (operation = "negative_credit" /\ phase # "input") =>
        /\ left = CreditAmount
        /\ right \in {CreditAdjacent, CreditDelta}
        /\ (phase = "edge" => right = CreditAdjacent)
        /\ total = CreditAmount + right
        /\ total = left + right
        /\ total < 0
        /\ published
        /\ outcome = "priced"
        /\ pricedAmount = total

CreditPublicationIsExact ==
    (phase = "edge" \/ (operation = "negative_credit" /\ right = CreditAdjacent /\ phase = "done")) =>
        /\ published
        /\ outcome = "priced"
        /\ pricedAmount = total
        /\ pricedCurrency = currencyLeft
        /\ pricedDate = "none"
        /\ operation = "negative_credit"
        /\ left = CreditAmount
        /\ right = CreditAdjacent
        /\ pricedAmount = CreditAmount + CreditAdjacent
        /\ pricedAmount = left + right

PublishedRateAndDateAreExact ==
    /\ (phase = "happy" => published /\ operation = "price")
    /\ (published /\ operation = "price" =>
        /\ outcome = "priced"
        /\ pricedAmount = total
        /\ pricedDate = rateDate
        /\ pricedUnit = quantityUnit
        /\ pricedCurrency = currencyLeft
        /\ quantityUnit = rateUnit
        /\ total = (rate * quantity) \div Scale
        /\ pricedAmount * Scale = rate * quantity
        /\ PriceIsExact(rate, quantity))

ExpectedRejection ==
    IF operation = "price" THEN
        LET product == rate * quantity
            amount == product \div Scale
        IN IF rateUnit # quantityUnit THEN "unit_mismatch"
           ELSE IF product % Scale # 0 THEN "inexact"
           ELSE IF amount < MinAmount \/ amount > MaxAmount THEN "overflow"
           ELSE "none"
    ELSE
        LET sum == IF operation = "ordered_add" THEN nextLeft + nextRight ELSE left + right
        IN IF currencyLeft # currencyRight THEN "currency_mismatch"
           ELSE IF sum < MinAmount \/ sum > MaxAmount THEN "overflow"
           ELSE "none"

PriorSuccessClearedOnOverflow ==
    hadPriorSuccess /\ (phase = "failure" \/ rejection = "overflow") =>
        /\ overflowSubmitted
        /\ ~published
        /\ total = 0
        /\ outcome = "error"
        /\ pricedAmount = 0
        /\ pricedCurrency = "none"
        /\ pricedDate = "none"

OverflowSubmissionIsRejected ==
    (overflowSubmitted \/ (operation = "ordered_add" /\ phase = "done" /\ Mode \in {"all", "failure"})) =>
        /\ overflowSubmitted
        /\ hadPriorSuccess
        /\ operation = "ordered_add"
        /\ phase \in {"failure", "done"}
        /\ rejection = "overflow"
        /\ ~published
        /\ total = 0
        /\ outcome = "error"
        /\ pricedAmount = 0
        /\ pricedCurrency = "none"
        /\ pricedDate = "none"

RejectionClearsAllPublications ==
    (phase \in FailurePhases \/ outcome = "error" \/ rejection # "none") =>
        /\ ~published
        /\ total = 0
        /\ outcome = "error"
        /\ rejection \in Rejections
        /\ rejection = ExpectedRejection
        /\ (phase \in FailurePhases => rejection = FailureReasons[phase])
        /\ pricedAmount = 0
        /\ pricedCurrency = "none"
        /\ pricedDate = "none"

AdverseOperandsAreAdjacentOverflow ==
    (phase = "add_repeated" \/ (operation = "ordered_add" /\ rejection = "overflow")) =>
        /\ operation = "ordered_add"
        /\ \/ nextLeft = OverflowLeft /\ nextRight = OverflowRight
           \/ Mode = "all" /\ nextLeft = MinAmount /\ nextRight = -OverflowRight
        /\ SumOverflows(nextLeft, nextRight)

NotReachedHappy ==
    ~(phase = "add_repeated"
      /\ operation = "ordered_add"
      /\ hadPriorSuccess
      /\ left = TenthsLeft
      /\ right = TenthsRight
      /\ total = TenthsSum
      /\ published
      /\ outcome = "priced"
      /\ pricedAmount = TenthsSum
      /\ pricedCurrency = currencyLeft
      /\ pricedDate = "none")

NotReachedFailure ==
    ~(phase = "failure"
      /\ operation = "ordered_add"
      /\ hadPriorSuccess
      /\ left = TenthsLeft
      /\ right = TenthsRight
      /\ nextLeft = OverflowLeft
      /\ nextRight = OverflowRight
      /\ overflowSubmitted
      /\ ~published
      /\ total = 0
      /\ outcome = "error"
      /\ rejection = "overflow"
      /\ pricedAmount = 0
      /\ pricedCurrency = "none"
      /\ pricedDate = "none")

NotReachedEdge ==
    ~(phase = "edge"
      /\ operation = "negative_credit"
      /\ left = CreditAmount
      /\ right = CreditAdjacent
      /\ published
      /\ outcome = "priced"
      /\ total = CreditAmount + CreditAdjacent
      /\ total = left + right
      /\ total < 0
      /\ pricedAmount = total
      /\ pricedCurrency = currencyLeft
      /\ pricedDate = "none"
      /\ hadPriorSuccess = FALSE)

NotReachedNegativeFailure ==
    ~(phase = "failure"
      /\ operation = "ordered_add"
      /\ hadPriorSuccess
      /\ left = TenthsLeft
      /\ right = TenthsRight
      /\ nextLeft = MinAmount
      /\ nextRight = -OverflowRight
      /\ overflowSubmitted
      /\ ~published
      /\ total = 0
      /\ outcome = "error"
      /\ rejection = "overflow"
      /\ pricedAmount = 0
      /\ pricedCurrency = "none"
      /\ pricedDate = "none")

=============================================================================
