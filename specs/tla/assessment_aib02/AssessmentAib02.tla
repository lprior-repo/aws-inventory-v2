---- MODULE AssessmentAib02 ----
EXTENDS Naturals

VARIABLES attempts, req, fresh, committed

vars == <<attempts, req, fresh, committed>>

UsageInput == [chargeType |-> "usage", usageType |-> "metered"]
CreditInput == [chargeType |-> "credit", usageType |-> "adjustment"]
RefundInput == [chargeType |-> "refund", usageType |-> "adjustment"]
TaxInput == [chargeType |-> "tax", usageType |-> "assessment"]
FeeInput == [chargeType |-> "fee", usageType |-> "fixed"]
DiscountInput == [chargeType |-> "discount", usageType |-> "adjustment"]
CommitmentInput == [chargeType |-> "commitment", usageType |-> "committed"]
UnknownInput == [chargeType |-> "unknown", usageType |-> "metered"]
NoInput == [chargeType |-> "none", usageType |-> "none"]

KnownInputs == {UsageInput, CreditInput, RefundInput, TaxInput,
                FeeInput, DiscountInput, CommitmentInput}
Inputs == KnownInputs \cup {UnknownInput, NoInput}

Categories == {"usage", "credit", "refund", "tax", "fee",
               "discount", "commitment", "unclassified"}

Classify(inp) ==
    IF (inp.chargeType = "usage") /\ (inp.usageType = "metered") THEN "usage"
    ELSE IF (inp.chargeType = "credit") /\ (inp.usageType = "adjustment") THEN "credit"
    ELSE IF (inp.chargeType = "refund") /\ (inp.usageType = "adjustment") THEN "refund"
    ELSE IF (inp.chargeType = "tax") /\ (inp.usageType = "assessment") THEN "tax"
    ELSE IF (inp.chargeType = "fee") /\ (inp.usageType = "fixed") THEN "fee"
    ELSE IF (inp.chargeType = "discount") /\ (inp.usageType = "adjustment") THEN "discount"
    ELSE IF (inp.chargeType = "commitment") /\ (inp.usageType = "committed") THEN "commitment"
    ELSE "unclassified"

Init ==
    /\ attempts = 0
    /\ req = NoInput
    /\ fresh = "none"
    /\ committed = {}

UsageAccepted ==
    /\ attempts = 0
    /\ req = NoInput
    /\ fresh = "none"
    /\ committed = {}
    /\ attempts' = 1
    /\ req' = UsageInput
    /\ fresh' = Classify(UsageInput)
    /\ committed' = {Classify(UsageInput)}

RepeatUsage ==
    /\ attempts = 1
    /\ req = UsageInput
    /\ fresh = "usage"
    /\ committed = {"usage"}
    /\ attempts' = 2
    /\ req' = UsageInput
    /\ fresh' = Classify(UsageInput)
    /\ committed' = committed \cup {Classify(UsageInput)}

UnknownRejected ==
    /\ attempts = 2
    /\ req = UsageInput
    /\ fresh = "usage"
    /\ committed = {"usage"}
    /\ attempts' = 3
    /\ req' = UnknownInput
    /\ fresh' = Classify(UnknownInput)
    /\ committed' = committed

CommitmentBoundary ==
    /\ attempts = 3
    /\ req = UnknownInput
    /\ fresh = "unclassified"
    /\ committed = {"usage"}
    /\ attempts' = 4
    /\ req' = CommitmentInput
    /\ fresh' = Classify(CommitmentInput)
    /\ committed' = committed \cup {Classify(CommitmentInput)}

Terminal ==
    /\ attempts = 4
    /\ UNCHANGED <<attempts, req, fresh, committed>>

Next ==
    UsageAccepted \/ RepeatUsage \/ UnknownRejected \/
    CommitmentBoundary \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ attempts \in 0..4
    /\ req \in Inputs
    /\ fresh \in (Categories \cup {"none"})
    /\ committed \subseteq Categories

Retention ==
    /\ (attempts >= 1 => "usage" \in committed)
    /\ (attempts = 4 => "commitment" \in committed)
    /\ (attempts = 0 => committed = {})
    /\ (attempts = 0 => fresh = "none")
    /\ (attempts >= 1 => fresh \in Categories)

Rejection ==
    /\ "unclassified" \notin committed
    /\ (req = UnknownInput => fresh = "unclassified")
    /\ (attempts = 3 => (req = UnknownInput /\ fresh = "unclassified"))

NoStaleResult ==
    /\ (attempts = 0 => fresh = "none")
    /\ (attempts = 1 => fresh = "usage")
    /\ (attempts = 2 => fresh = "usage")
    /\ (attempts = 3 => fresh = "unclassified")
    /\ (attempts = 4 => fresh = "commitment")

ResourceBounds ==
    /\ attempts \in 0..4
    /\ committed \subseteq {"usage", "commitment"}
    /\ (attempts = 0 => committed = {})
    /\ (attempts = 1 => committed = {"usage"})
    /\ (attempts = 2 => committed = {"usage"})
    /\ (attempts = 3 => committed = {"usage"})
    /\ (attempts = 4 => committed = {"usage", "commitment"})

Safety ==
    /\ TypeOK
    /\ Retention
    /\ Rejection
    /\ NoStaleResult
    /\ ResourceBounds

\* TLC reachability probes. Each negates a reachable exact witness, so an
\* INVARIANT run is expected to report a violation at the stated state.
NotReachedHappy ==
    ~( /\ attempts = 2
       /\ req = UsageInput
       /\ fresh = "usage"
       /\ committed = {"usage"}
     )

NotReachedFailure ==
    ~( /\ attempts = 3
       /\ req = UnknownInput
       /\ fresh = "unclassified"
       /\ committed = {"usage"}
     )

NotReachedEdge ==
    ~( /\ attempts = 4
       /\ req = CommitmentInput
       /\ fresh = "commitment"
       /\ committed = {"usage", "commitment"}
     )

\* Findings: the exact states negated above are reachable, so TLC can produce
\* a witness for each probe: happy at attempts = 2, failure at attempts = 3,
\* and boundary at attempts = 4. These probes are not conjuncts of Safety.
\* Limitations: the bounded trace exercises usage, unknown, and commitment
\* fixtures only. Credit, refund, tax, fee, and discount have pure Classify
\* mappings but no consuming-boundary transition here. Monetary amounts, CUR
\* reconciliation, unallocated amounts, net realized savings, unit costs, AI
\* costs, and an external Rust API are outside this classification-only model.
\* No unbounded attempt sequence exists.
====
