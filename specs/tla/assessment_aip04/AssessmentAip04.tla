---- MODULE AssessmentAip04 ----
EXTENDS Integers, FiniteSets

CONSTANT Mode
Modes == {"happy", "failure", "edge", "recovery", "scopeMiss", "late", "tier2", "tier10", "familyMismatch"}

ASSUME Mode \in Modes

LinuxEarly == [family |-> "Compute Instance", instance |-> "syn.small",
  platform |-> "NA", os |-> "Linux", region |-> "us-east-1", partition |-> "aws",
  tenancy |-> "Shared", license |-> "No License required",
  start |-> "early", hourlyRate |-> 2, currency |-> "USD", unit |-> "Hrs"]
LinuxLate == [LinuxEarly EXCEPT !.start = "late", !.hourlyRate = 3]
WindowsEarly == [LinuxEarly EXCEPT !.platform = "Windows", !.os = "Windows",
  !.license = "License included", !.hourlyRate = 4]
WindowsLate == [WindowsEarly EXCEPT !.start = "late", !.hourlyRate = 5]
OtherRegion == [LinuxEarly EXCEPT !.region = "us-west-2"]
OtherPartition == [LinuxEarly EXCEPT !.partition = "aws-cn"]
ConflictingLicense == [LinuxEarly EXCEPT !.license = "License included"]
WrongFamily == [LinuxEarly EXCEPT !.family = "Database Instance"]
Book == {LinuxEarly, LinuxLate, WindowsEarly, WindowsLate, OtherRegion, OtherPartition}

VARIABLES active, phase, request, selected, pricedTotal, status, priorAmount, reached,
  recoveryPending
vars == <<active, phase, request, selected, pricedTotal, status, priorAmount, reached,
  recoveryPending>>

TieredAmount(hourlyRate, quantity) ==
  IF quantity <= 2 THEN quantity * hourlyRate
  ELSE IF quantity <= 10 THEN 2 * hourlyRate + (quantity - 2) * (2 * hourlyRate)
  ELSE 2 * hourlyRate + 8 * (2 * hourlyRate) + (quantity - 10) * (3 * hourlyRate)

Init ==
  /\ active = IF Mode = "familyMismatch" THEN {WrongFamily} ELSE Book
  /\ Mode \in {"happy", "failure", "edge", "recovery", "scopeMiss", "late", "tier2", "tier10", "familyMismatch"}
  /\ phase = "ready"
  /\ request = [family |-> "Compute Instance", instance |-> "syn.small",
        platform |-> "NA", os |-> "Linux",
       region |-> IF Mode = "scopeMiss" THEN "eu-west-1" ELSE "us-east-1",
       partition |-> "aws",
       tenancy |-> "Shared", license |-> "No License required",
       hours |-> IF Mode = "edge" THEN 0
           ELSE IF Mode = "tier2" THEN 2
           ELSE IF Mode = "tier10" THEN 10 ELSE 24,
       date |-> IF Mode = "scopeMiss" THEN "late" ELSE "early", currency |-> "USD"]
  /\ selected = {}
  /\ pricedTotal = -1
  /\ status = "pending"
  /\ priorAmount = 0
  /\ reached = {}
  /\ recoveryPending = FALSE

Matches(rate, query) ==
  /\ rate.family = query.family
  /\ rate.instance = query.instance
  /\ rate.platform = query.platform
  /\ rate.os = query.os
  /\ rate.region = query.region
  /\ rate.partition = query.partition
  /\ rate.tenancy = query.tenancy
  /\ rate.license = query.license
  /\ rate.start = query.date
  /\ rate.currency = query.currency
  /\ rate.unit = "Hrs"
  /\ rate.hourlyRate \in {2, 3, 4, 5}

Candidates(query) == {rate \in active : Matches(rate, query)}
SelectedRate == CHOOSE rate \in selected : TRUE
HasLicenseConflict(query) == \E rate \in active :
  /\ rate.family = query.family
  /\ rate.instance = query.instance
  /\ rate.platform = query.platform
  /\ rate.os = query.os
  /\ rate.region = query.region
  /\ rate.partition = query.partition
  /\ rate.tenancy = query.tenancy
  /\ rate.license # query.license

Resolve ==
  /\ phase = "ready"
  /\ IF Cardinality(Candidates(request)) = 1 /\ ~HasLicenseConflict(request)
       THEN /\ selected' = Candidates(request)
            /\ status' = "selected"
       ELSE /\ selected' = {}
             /\ status' = IF HasLicenseConflict(request) \/ Cardinality(Candidates(request)) > 1
                THEN "ambiguous" ELSE "unpriced"
  /\ phase' = "resolved"
  /\ UNCHANGED <<active, request, pricedTotal, priorAmount, reached, recoveryPending>>

Price ==
  /\ phase = "resolved"
  /\ status = "selected"
  /\ Cardinality(selected) = 1
  /\ pricedTotal' = TieredAmount(SelectedRate.hourlyRate, request.hours)
  /\ status' = "priced"
  /\ phase' = "done"
  /\ priorAmount' = IF recoveryPending THEN priorAmount
       ELSE TieredAmount(SelectedRate.hourlyRate, request.hours)
  /\ reached' = reached \cup {
       IF request.hours = 0 THEN "edge"
       ELSE IF request.hours = 2 THEN "tier2"
       ELSE IF request.hours = 10 THEN "tier10"
       ELSE IF request.os = "Windows" THEN "windows" ELSE "happy"
     } \cup (IF request.date = "late" THEN {"late"} ELSE {})
       \cup (IF recoveryPending THEN {"recovered"} ELSE {})
  /\ recoveryPending' = FALSE
  /\ UNCHANGED <<active, request, selected>>

Reject ==
  /\ phase = "resolved"
  /\ status \in {"ambiguous", "unpriced"}
  /\ pricedTotal' = -1
  /\ phase' = "done"
  /\ reached' = reached \cup {IF status = "ambiguous" THEN "failure"
       ELSE IF Mode = "familyMismatch" THEN "familyMismatch" ELSE "scopeMiss"}
       \cup (IF status = "ambiguous" /\ priorAmount > 0 THEN {"adverseAfterPrice"} ELSE {})
  /\ UNCHANGED <<active, request, selected, priorAmount, status, recoveryPending>>

SwitchToLate ==
  /\ phase = "done"
  /\ Mode = "late"
  /\ request.date = "early"
  /\ request' = [request EXCEPT !.date = "late", !.hours = 24]
  /\ phase' = "ready"
  /\ selected' = {}
  /\ status' = "pending"
  /\ pricedTotal' = -1
  /\ UNCHANGED <<active, priorAmount, reached, recoveryPending>>

MakeAmbiguous ==
  /\ phase = "done"
  /\ Mode \in {"failure", "recovery"}
  /\ "happy" \in reached
  /\ "failure" \notin reached
  /\ active' = active \cup {ConflictingLicense}
  /\ request' = [request EXCEPT !.platform = "NA", !.os = "Linux",
       !.license = "No License required", !.date = "early", !.hours = 24]
  /\ phase' = "ready"
  /\ selected' = {}
  /\ status' = "pending"
  /\ pricedTotal' = -1
  /\ UNCHANGED <<priorAmount, reached, recoveryPending>>

Idle ==
  /\ phase = "done"
  /\ UNCHANGED vars

Recover ==
  /\ phase = "done"
  /\ Mode = "recovery"
  /\ "failure" \in reached
  /\ ~recoveryPending
  /\ "recovered" \notin reached
  /\ active' = Book
  /\ request' = [request EXCEPT !.platform = "Windows", !.os = "Windows",
       !.license = "License included", !.date = "early", !.hours = 24]
  /\ recoveryPending' = TRUE
  /\ phase' = "ready"
  /\ selected' = {}
  /\ status' = "pending"
  /\ pricedTotal' = -1
  /\ UNCHANGED <<priorAmount, reached>>

Next == Resolve \/ Price \/ Reject \/ SwitchToLate \/ MakeAmbiguous \/ Recover \/ Idle
Spec == Init /\ [][Next]_vars
PositiveSpec == Spec /\ WF_vars(Resolve) /\ WF_vars(Price) /\ WF_vars(Reject)
  /\ WF_vars(SwitchToLate) /\ WF_vars(MakeAmbiguous) /\ WF_vars(Recover)

TypeOK ==
  /\ active \subseteq Book \cup {ConflictingLicense, WrongFamily}
  /\ phase \in {"ready", "resolved", "done"}
  /\ request.family = "Compute Instance"
  /\ request.os \in {"Linux", "Windows"}
  /\ request.platform \in {"NA", "Windows"}
  /\ request.tenancy = "Shared"
  /\ request.license \in {"No License required", "License included"}
  /\ request.date \in {"early", "late"}
  /\ request.hours \in {0, 2, 10, 24}
  /\ request.currency = "USD"
  /\ request.region \in {"us-east-1", "eu-west-1"}
  /\ request.partition \in {"aws", "aws-cn"}
  /\ selected \subseteq active
  /\ pricedTotal \in -1..300
  /\ status \in {"pending", "selected", "priced", "ambiguous", "unpriced"}
  /\ reached \subseteq {"failure", "scopeMiss", "familyMismatch", "edge", "tier2", "tier10", "late", "windows", "happy", "recovered", "adverseAfterPrice"}
  /\ recoveryPending \in BOOLEAN
  /\ priorAmount \in 0..300

ExactSelection == status = "priced" => Cardinality(selected) = 1
NoRegionalFallback == status = "priced" => \A rate \in selected :
  rate.region = request.region /\ rate.partition = request.partition
SourceMatchesRequest == status = "priced" => \A rate \in selected :
  rate.family = request.family /\ rate.instance = request.instance
    /\ rate.platform = request.platform /\ rate.os = request.os
    /\ rate.region = request.region /\ rate.partition = request.partition
    /\ rate.tenancy = request.tenancy /\ rate.license = request.license
    /\ rate.start = request.date /\ rate.currency = request.currency /\ rate.unit = "Hrs"
NoUnknownZero == status = "priced" /\ request.hours = 0 => Cardinality(selected) = 1 /\ pricedTotal = 0
TieredConservation == status = "priced" =>
  \A rate \in selected :
    /\ pricedTotal = TieredAmount(rate.hourlyRate, request.hours)
    /\ pricedTotal = rate.hourlyRate *
        (Cardinality({h \in 1..request.hours : h <= 2})
        + 2 * Cardinality({h \in 1..request.hours : 2 < h /\ h <= 10})
        + 3 * Cardinality({h \in 1..request.hours : 10 < h}))
AmbiguityIsRejected == status = "ambiguous" => selected = {}
UniqueDimensionsAreRequired == status = "selected" => Cardinality(Candidates(request)) = 1 /\ ~HasLicenseConflict(request)
ReachedHappy == "happy" \in reached
ReachedLate == "late" \in reached
ReachedFailure == "failure" \in reached
ReachedScopeMiss == "scopeMiss" \in reached
ReachedEdge == "edge" \in reached
ReachedWindows == "windows" \in reached
ReachedValidState == "happy" \in reached /\ status = "priced" /\ pricedTotal = 120
ReachedAmbiguousState == "failure" \in reached /\ status = "ambiguous" /\ selected = {} /\ pricedTotal = -1
ReachedZeroHours == "edge" \in reached /\ status = "priced" /\ request.hours = 0 /\ pricedTotal = 0 /\ selected # {}
ReachedTierTwo == "tier2" \in reached /\ status = "priced" /\ request.hours = 2 /\ pricedTotal = 4
ReachedTierTen == "tier10" \in reached /\ status = "priced" /\ request.hours = 10 /\ pricedTotal = 36
ReachedDatedRate == "late" \in reached /\ status = "priced" /\ request.date = "late" /\ pricedTotal = 180
ReachedScopeMissState == "scopeMiss" \in reached /\ status = "unpriced" /\ selected = {} /\ pricedTotal = -1
ReachedFamilyMismatch == "familyMismatch" \in reached /\ Mode = "familyMismatch"
  /\ request.family = "Compute Instance" /\ active = {WrongFamily}
  /\ status = "unpriced" /\ selected = {} /\ pricedTotal = -1
ReachedRecovery == "recovered" \in reached /\ "windows" \in reached /\ "failure" \in reached
  /\ "adverseAfterPrice" \in reached /\ priorAmount = 120
  /\ status = "priced" /\ pricedTotal = 240
EventuallyValidState == <>ReachedValidState
EventuallyAmbiguousState == <>ReachedAmbiguousState
EventuallyZeroHours == <>ReachedZeroHours
EventuallyTierTwo == <>ReachedTierTwo
EventuallyTierTen == <>ReachedTierTen
EventuallyDatedRate == <>ReachedDatedRate
EventuallyRecovery == <>ReachedRecovery
EventuallyScopeMiss == <>ReachedScopeMissState
EventuallyFamilyMismatch == <>ReachedFamilyMismatch
NoFallbackOnMissingScope == status = "unpriced" => selected = {} /\ pricedTotal = -1
PricedHasNumericAmount == status = "priced" => pricedTotal \in 0..300
NonSuccessHasNoAmount == status \in {"ambiguous", "unpriced"} => pricedTotal = -1
PendingIsUnpriced == status \in {"pending", "selected"} => pricedTotal = -1
RejectedResultHasNoActivePrice == status = "ambiguous" => pricedTotal = -1 /\ selected = {}
NotReachedHappy == ~ReachedHappy
NotReachedTierTwo == ~ReachedTierTwo
NotReachedTierTen == ~ReachedTierTen
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedLate == ~ReachedLate
NotReachedScopeMiss == ~ReachedScopeMiss
NotReachedFamilyMismatch == ~ReachedFamilyMismatch
====
