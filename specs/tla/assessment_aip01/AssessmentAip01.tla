---------------- MODULE AssessmentAip01 ----------------
EXTENDS Integers, FiniteSets

CONSTANT Mode

VARIABLES phase, operation, left, right, nextLeft, nextRight, total, currencyLeft,
          currencyRight, published, outcome, hadPriorSuccess, rate, rateDate, quantity,
          rateUnit, quantityUnit, pricedAmount, pricedCurrency, pricedUnit, pricedDate

vars == <<phase, operation, left, right, nextLeft, nextRight, total, currencyLeft,
          currencyRight, published, outcome, hadPriorSuccess, rate, rateDate, quantity,
          rateUnit, quantityUnit, pricedAmount, pricedCurrency, pricedUnit, pricedDate>>

Scale == 10
MaxAmount == 32767
MinAmount == -32768
TenthsLeft == 1
TenthsRight == 2
TenthsSum == 3
CreditAmount == -10
CreditDelta == 0
CreditAdjacent == -1
OverflowLeft == MaxAmount
OverflowRight == 1
MoneyCases == {-10, -1, 0, 1, 2, MaxAmount, MinAmount}
ScaleCases == {1, 2, Scale, 20, MaxAmount}
AddResults == {s \in {l + r : l \in MoneyCases, r \in MoneyCases} :
               MinAmount <= s /\ s <= MaxAmount}
ExactProducts == {p \in {r * q : r \in ScaleCases, q \in ScaleCases} :
                  p \div Scale <= MaxAmount /\ p % Scale = 0}
PriceResults == {p \div Scale : p \in ExactProducts}
Currencies == {"USD", "EUR"}
Units == {"hours", "GBMonth"}
Dates == {"2026-01-31", "2026-02-28"}
Phases == {"input", "priced", "happy", "add_happy", "add_repeated", "failure",
           "currency_failure", "unit_failure", "inexact_failure", "edge", "done"}
Operations == {"add", "price", "ordered_add", "negative_credit"}
Outcomes == {"pending", "priced", "error"}
FailurePhases == {"failure", "currency_failure", "unit_failure", "inexact_failure"}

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
    /\ left \in (IF operation = "add"
                   THEN MoneyCases
                   ELSE IF operation = "ordered_add" THEN {TenthsLeft}
                   ELSE {CreditAmount})
    /\ right \in (IF operation = "add"
                    THEN MoneyCases
                    ELSE IF operation = "ordered_add" THEN {TenthsRight}
                    ELSE {CreditAdjacent, CreditDelta})
    /\ nextLeft \in (IF operation = "ordered_add" THEN {OverflowLeft} ELSE {0})
    /\ nextRight \in (IF operation = "ordered_add" THEN {OverflowRight} ELSE {0})
    /\ currencyLeft \in Currencies
    /\ currencyRight \in (IF operation = "add" THEN Currencies ELSE {currencyLeft})
    /\ total = 0
    /\ published = FALSE
    /\ outcome = "pending"
    /\ hadPriorSuccess = FALSE
    /\ rate \in (IF operation = "price" THEN ScaleCases ELSE {Scale})
    /\ rateDate \in (IF operation = "price" THEN Dates ELSE {"2026-01-31"})
    /\ quantity \in (IF operation = "price" THEN ScaleCases ELSE {Scale})
    /\ rateUnit \in (IF operation = "price" THEN Units ELSE {"hours"})
    /\ quantityUnit \in (IF operation = "price" THEN Units ELSE {"hours"})
    /\ pricedAmount = 0
    /\ pricedCurrency = "none"
    /\ pricedUnit = "none"
    /\ pricedDate = "none"

AddMoney ==
    /\ operation = "add"
    /\ phase = "input"
    /\ currencyLeft = currencyRight
    /\ AddInRange(left, right)
    /\ phase' = IF left = TenthsLeft /\ right = TenthsRight
                THEN "add_happy" ELSE "priced"
    /\ total' = left + right
    /\ published' = TRUE
    /\ outcome' = "priced"
    /\ pricedAmount' = left + right
    /\ pricedCurrency' = currencyLeft
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

RejectCurrencyMismatch ==
    /\ operation = "add"
    /\ phase = "input"
    /\ currencyLeft # currencyRight
    /\ phase' = "currency_failure"
    /\ total' = 0
    /\ published' = FALSE
    /\ outcome' = "error"
    /\ pricedAmount' = 0
    /\ pricedCurrency' = "none"
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

RejectAddOverflow ==
    /\ operation = "add"
    /\ phase = "input"
    /\ currencyLeft = currencyRight
    /\ SumOverflows(left, right)
    /\ phase' = "failure"
    /\ total' = 0
    /\ published' = FALSE
    /\ outcome' = "error"
    /\ pricedAmount' = 0
    /\ pricedCurrency' = "none"
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

PriceQuantity ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit = quantityUnit
    /\ currencyLeft = currencyRight
    /\ PriceInRange(rate, quantity)
    /\ PriceIsExact(rate, quantity)
    /\ phase' = "happy"
    /\ total' = (rate * quantity) \div Scale
    /\ published' = TRUE
    /\ outcome' = "priced"
    /\ pricedAmount' = (rate * quantity) \div Scale
    /\ pricedCurrency' = currencyLeft
    /\ pricedUnit' = rateUnit
    /\ pricedDate' = rateDate
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

RejectUnitMismatch ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit # quantityUnit
    /\ phase' = "unit_failure"
    /\ total' = 0
    /\ published' = FALSE
    /\ outcome' = "error"
    /\ pricedAmount' = 0
    /\ pricedCurrency' = "none"
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

RejectInexactPrice ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit = quantityUnit
    /\ ~PriceIsExact(rate, quantity)
    /\ phase' = "inexact_failure"
    /\ total' = 0
    /\ published' = FALSE
    /\ outcome' = "error"
    /\ pricedAmount' = 0
    /\ pricedCurrency' = "none"
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

RejectPriceOverflow ==
    /\ operation = "price"
    /\ phase = "input"
    /\ rateUnit = quantityUnit
    /\ PriceIsExact(rate, quantity)
    /\ ~PriceInRange(rate, quantity)
    /\ phase' = "failure"
    /\ total' = 0
    /\ published' = FALSE
    /\ outcome' = "error"
    /\ pricedAmount' = 0
    /\ pricedCurrency' = "none"
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

PublishFirstAdd ==
    /\ operation = "ordered_add"
    /\ phase = "input"
    /\ currencyLeft = currencyRight
    /\ AddInRange(left, right)
    /\ phase' = "add_happy"
    /\ total' = left + right
    /\ published' = TRUE
    /\ outcome' = "priced"
    /\ hadPriorSuccess' = TRUE
    /\ pricedAmount' = left + right
    /\ pricedCurrency' = currencyLeft
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, rate, rateDate, quantity, rateUnit, quantityUnit>>

PublishRepeatedAdd ==
    /\ operation = "ordered_add"
    /\ phase = "add_happy"
    /\ published
    /\ outcome = "priced"
    /\ AddInRange(left, right)
    /\ phase' = "add_repeated"
    /\ total' = left + right
    /\ published' = TRUE
    /\ outcome' = "priced"
    /\ pricedAmount' = left + right
    /\ pricedCurrency' = currencyLeft
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

RejectOverflowAfterRepeat ==
    /\ Mode \in {"all", "failure"}
    /\ operation = "ordered_add"
    /\ phase = "add_repeated"
    /\ currencyLeft = currencyRight
    /\ SumOverflows(nextLeft, nextRight)
    /\ phase' = "failure"
    /\ total' = 0
    /\ published' = FALSE
    /\ outcome' = "error"
    /\ pricedAmount' = 0
    /\ pricedCurrency' = "none"
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

AcceptNegativeCredit ==
    /\ operation = "negative_credit"
    /\ phase = "input"
    /\ left = CreditAmount
    /\ right \in {CreditAdjacent, CreditDelta}
    /\ MinAmount <= left + right
    /\ left + right < 0
    /\ currencyLeft = currencyRight
    /\ phase' = IF right = CreditAdjacent THEN "edge" ELSE "priced"
    /\ total' = left + right
    /\ published' = TRUE
    /\ outcome' = "priced"
    /\ pricedAmount' = left + right
    /\ pricedCurrency' = currencyLeft
    /\ pricedUnit' = "none"
    /\ pricedDate' = "none"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, currencyLeft,
                   currencyRight, hadPriorSuccess, rate, rateDate, quantity, rateUnit,
                   quantityUnit>>

TerminalState ==
    \/ phase \in FailurePhases
    \/ phase \in {"priced", "happy", "edge", "add_repeated"}
    \/ phase = "add_happy" /\ operation = "add"

Finish ==
    /\ TerminalState
    /\ phase' = "done"
    /\ UNCHANGED <<operation, left, right, nextLeft, nextRight, total, currencyLeft,
                   currencyRight, published, outcome, hadPriorSuccess, rate, rateDate,
                   quantity, rateUnit, quantityUnit, pricedAmount, pricedCurrency,
                   pricedUnit, pricedDate>>

Idle ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == AddMoney \/ RejectCurrencyMismatch \/ RejectAddOverflow \/ PriceQuantity \/
        RejectUnitMismatch \/ RejectInexactPrice \/ RejectPriceOverflow \/
        PublishFirstAdd \/ PublishRepeatedAdd \/ RejectOverflowAfterRepeat \/
        AcceptNegativeCredit \/ Finish \/ Idle

Spec == Init /\ [][Next]_vars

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
    /\ hadPriorSuccess \in BOOLEAN
    /\ rate \in ScaleCases
    /\ rateDate \in Dates
    /\ quantity \in ScaleCases
    /\ rateUnit \in Units
    /\ quantityUnit \in Units
    /\ pricedAmount \in {0, TenthsSum} \cup AddResults \cup PriceResults
    /\ pricedCurrency \in {"none"} \cup Currencies
    /\ pricedUnit \in {"none"} \cup Units
    /\ pricedDate \in {"none"} \cup Dates

PublishedValuesAreExact == published => total = pricedAmount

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
        /\ left = TenthsLeft
        /\ right = TenthsRight
        /\ total = left + right
        /\ total = TenthsSum
        /\ published
        /\ outcome = "priced"
        /\ pricedAmount = total
        /\ pricedCurrency = currencyLeft
        /\ pricedUnit = "none"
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
        /\ pricedUnit = "none"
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
    phase = "edge" =>
        /\ published
        /\ outcome = "priced"
        /\ left = CreditAmount
        /\ right = CreditAdjacent
        /\ pricedAmount = total
        /\ pricedAmount = CreditAmount + CreditAdjacent
        /\ pricedAmount = left + right
        /\ pricedCurrency = currencyLeft
        /\ pricedUnit = "none"
        /\ pricedDate = "none"

PublishedRateAndDateAreExact ==
    phase = "happy" =>
        /\ published
        /\ outcome = "priced"
        /\ pricedAmount = total
        /\ pricedDate = rateDate
        /\ pricedCurrency = currencyLeft
        /\ pricedUnit = rateUnit
        /\ total = (rate * quantity) \div Scale
        /\ PriceIsExact(rate, quantity)

PriorSuccessClearedOnOverflow ==
    hadPriorSuccess /\ phase = "failure" =>
        /\ ~published
        /\ total = 0
        /\ outcome = "error"
        /\ pricedAmount = 0
        /\ pricedCurrency = "none"
        /\ pricedUnit = "none"
        /\ pricedDate = "none"

RejectionClearsAllPublications ==
    phase \in FailurePhases =>
        /\ ~published
        /\ total = 0
        /\ outcome = "error"
        /\ pricedAmount = 0
        /\ pricedCurrency = "none"
        /\ pricedUnit = "none"
        /\ pricedDate = "none"

AdverseOperandsAreAdjacentOverflow ==
    phase = "add_repeated" =>
        /\ nextLeft = OverflowLeft
        /\ nextRight = OverflowRight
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
      /\ pricedUnit = "none"
      /\ pricedDate = "none")

NotReachedFailure ==
    ~(phase = "failure"
      /\ operation = "ordered_add"
      /\ hadPriorSuccess
      /\ left = TenthsLeft
      /\ right = TenthsRight
      /\ nextLeft = OverflowLeft
      /\ nextRight = OverflowRight
      /\ ~published
      /\ total = 0
      /\ outcome = "error"
      /\ pricedAmount = 0
      /\ pricedCurrency = "none"
      /\ pricedUnit = "none"
      /\ pricedDate = "none")

NotReachedEdge ==
    ~(phase = "edge"
      /\ operation = "negative_credit"
      /\ left = CreditAmount
      /\ right = CreditAdjacent
      /\ published
      /\ outcome = "priced"
      /\ MinAmount <= left + right
      /\ total = left + right
      /\ total < 0
      /\ pricedAmount = total
      /\ pricedCurrency = currencyLeft
      /\ pricedUnit = "none"
      /\ pricedDate = "none"
      /\ hadPriorSuccess = FALSE)

=============================================================================
