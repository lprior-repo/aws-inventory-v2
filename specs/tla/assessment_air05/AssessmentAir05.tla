---- MODULE AssessmentAir05 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
ASSUME Scenario \in {"happy", "failure", "edge", "review"}
MaxRecommendations == 9

SomeDay(value) == [present |-> TRUE, value |-> value]
MissingDay == [present |-> FALSE, value |-> 0]

Recommendation(id, urgency, day, nextAction) ==
  [findingId |-> id, urgency |-> urgency, day |-> day, nextAction |-> nextAction]
R00 == Recommendation("F-00", "critical", SomeDay(0), "assess")
R30 == Recommendation("F-30", "high", SomeDay(30), "assess")
R31 == Recommendation("F-31", "medium", SomeDay(31), "assess")
R60 == Recommendation("F-60", "low", SomeDay(60), "assess")
R61 == Recommendation("F-61", "high", SomeDay(61), "assess")
R90 == Recommendation("F-90", "medium", SomeDay(90), "assess")
R29 == Recommendation("F-29", "critical", SomeDay(29), "assess")
R59 == Recommendation("F-59", "high", SomeDay(59), "assess")
R89 == Recommendation("F-89", "low", SomeDay(89), "assess")
RAdverseValid == Recommendation("F-11", "high", SomeDay(30), "collectMissing")
RResolved == Recommendation("F-11", "high", SomeDay(30), "assess")
RMissingUrgency == Recommendation("F-12", "missing", SomeDay(31), "assess")
RMissingDay == Recommendation("F-13", "critical", MissingDay, "assess")
RInvalidDay == Recommendation("F-14", "low", SomeDay(91), "assess")
ROutOfRangeDay == Recommendation("F-15", "critical", SomeDay(999), "assess")
AcceptedRecommendations == <<R00, R29, R30, R31, R59, R60, R61, R89, R90>>
AdverseRecommendations == <<RAdverseValid, RMissingUrgency, RMissingDay, RInvalidDay, ROutOfRangeDay>>
UnresolvedRecommendations == <<RAdverseValid>>
RecoveryRecommendations == <<RResolved>>
RecommendationDomain == {R00, R29, R30, R31, R59, R60, R61, R89, R90, RAdverseValid, RResolved, RMissingUrgency, RMissingDay, RInvalidDay, ROutOfRangeDay}

PlanEntry(rec) == [findingId |-> rec.findingId, urgency |-> rec.urgency, day |-> rec.day, nextAction |-> rec.nextAction]
PlanEntryDomain == {PlanEntry(rec) : rec \in RecommendationDomain}
NoPlan == [available |-> FALSE]
WindowRanges == <<[first |-> 0, last |-> 30], [first |-> 31, last |-> 60], [first |-> 61, last |-> 90]>>
EmptyWindows == << <<>>, <<>>, <<>> >>
EmptyPlan == [available |-> TRUE, ranges |-> WindowRanges, windows |-> EmptyWindows, unprioritized |-> <<>>]
Plan(windows, unprioritized) == [available |-> TRUE, ranges |-> WindowRanges, windows |-> windows, unprioritized |-> unprioritized]
WindowFromDay(day) ==
  IF day <= 30 THEN 1 ELSE IF day <= 60 THEN 2 ELSE IF day <= 90 THEN 3 ELSE 0

WindowFor(rec) ==
  IF rec.urgency = "missing" \/ ~rec.day.present
  THEN 0
  ELSE WindowFromDay(rec.day.value)

Insert(plan, rec) ==
  LET entry == PlanEntry(rec)
      window == WindowFor(rec)
  IN IF window = 0
     THEN Plan(plan.windows, Append(plan.unprioritized, entry))
     ELSE Plan([plan.windows EXCEPT ![window] = Append(@, entry)], plan.unprioritized)

FlattenPlan(plan) == plan.windows[1] \o plan.windows[2] \o plan.windows[3] \o plan.unprioritized
AcceptedExpectedPlan == Plan(<< <<PlanEntry(R00), PlanEntry(R29), PlanEntry(R30)>>, <<PlanEntry(R31), PlanEntry(R59), PlanEntry(R60)>>, <<PlanEntry(R61), PlanEntry(R89), PlanEntry(R90)>> >>, <<>>)
AdverseExpectedPlan == Plan(<< <<PlanEntry(RAdverseValid)>>, <<>>, <<>> >>, <<PlanEntry(RMissingUrgency), PlanEntry(RMissingDay), PlanEntry(RInvalidDay), PlanEntry(ROutOfRangeDay)>>)
ReviewExpectedPlan == Plan(<< <<PlanEntry(RAdverseValid)>>, <<>>, <<>> >>, <<>>)
RecoveryExpectedPlan == Plan(<< <<PlanEntry(RResolved)>>, <<>>, <<>> >>, <<>>)
RequiresReview(plan) ==
  Len(plan.unprioritized) > 0
  \/ \E position \in 1..Len(FlattenPlan(plan)) :
       FlattenPlan(plan)[position].nextAction # "assess"

VARIABLES phase, mode, recommendations, index, staged, published, previous, resultStatus
vars == <<phase, mode, recommendations, index, staged, published, previous, resultStatus>>

Init ==
  /\ phase = "ready" /\ mode = "initial" /\ recommendations = <<>> /\ index = 1
  /\ staged = EmptyPlan /\ published = NoPlan /\ previous = NoPlan /\ resultStatus = "none"

BeginAccepted ==
  /\ phase = "ready" /\ Scenario \in {"happy", "failure"}
  /\ phase' = "building" /\ mode' = "initial" /\ recommendations' = AcceptedRecommendations /\ index' = 1
  /\ staged' = EmptyPlan /\ published' = NoPlan /\ previous' = previous /\ resultStatus' = "none"

BeginReview ==
  /\ phase = "ready" /\ Scenario = "review"
  /\ phase' = "building" /\ mode' = "review" /\ recommendations' = UnresolvedRecommendations /\ index' = 1
  /\ staged' = EmptyPlan /\ published' = NoPlan /\ previous' = previous /\ resultStatus' = "none"

BeginEmpty ==
  /\ phase = "ready" /\ Scenario = "edge"
  /\ phase' = "building" /\ mode' = "initial" /\ recommendations' = <<>> /\ index' = 1
  /\ staged' = EmptyPlan /\ published' = NoPlan /\ previous' = NoPlan /\ resultStatus' = "none"

BuildNext ==
  /\ phase = "building" /\ index < Len(recommendations)
  /\ staged' = Insert(staged, recommendations[index]) /\ index' = index + 1
  /\ published' = published /\ previous' = previous /\ resultStatus' = resultStatus
  /\ UNCHANGED <<phase, mode, recommendations>>

BuildLast ==
  /\ phase = "building" /\ Len(recommendations) > 0 /\ index = Len(recommendations)
  /\ LET completed == Insert(staged, recommendations[index])
     IN /\ phase' = IF mode = "initial" THEN "acceptedPublished"
                     ELSE IF mode = "adverse" THEN "adversePublished"
                     ELSE IF mode = "review" THEN "reviewPublished" ELSE "recoveryPublished"
        /\ staged' = completed /\ published' = completed
        /\ resultStatus' = IF RequiresReview(completed) THEN "requiresReview" ELSE "prioritized"
  /\ index' = index + 1 /\ previous' = previous /\ UNCHANGED <<mode, recommendations>>

BeginRecovery ==
  /\ phase = "reviewPublished" /\ Scenario = "review"
  /\ phase' = "building" /\ mode' = "recovery" /\ recommendations' = RecoveryRecommendations /\ index' = 1
  /\ staged' = EmptyPlan /\ published' = NoPlan /\ previous' = published /\ resultStatus' = "none"

RefreshAdverse ==
  /\ phase = "acceptedPublished" /\ Scenario = "failure"
  /\ phase' = "building" /\ mode' = "adverse" /\ recommendations' = AdverseRecommendations /\ index' = 1
  /\ staged' = EmptyPlan /\ published' = NoPlan /\ previous' = published /\ resultStatus' = "none"

FinishEmpty ==
  /\ phase = "building" /\ mode = "initial" /\ recommendations = <<>> /\ index = 1
  /\ staged = EmptyPlan /\ published = NoPlan
  /\ phase' = IF Scenario = "edge" THEN "edgePublished" ELSE "acceptedPublished"
  /\ index' = 1 /\ staged' = EmptyPlan /\ published' = EmptyPlan /\ previous' = previous
  /\ resultStatus' = "prioritized" /\ UNCHANGED <<mode, recommendations>>

Terminal ==
  \/ /\ phase = "acceptedPublished" /\ Scenario = "happy" /\ UNCHANGED vars
  \/ /\ phase = "adversePublished" /\ Scenario = "failure" /\ UNCHANGED vars
  \/ /\ phase = "edgePublished" /\ Scenario = "edge" /\ UNCHANGED vars
  \/ /\ phase = "recoveryPublished" /\ Scenario = "review" /\ UNCHANGED vars

Next == BeginAccepted \/ BeginReview \/ BeginRecovery \/ BeginEmpty \/ BuildNext \/ BuildLast \/ RefreshAdverse \/ FinishEmpty \/ Terminal
Spec == Init /\ [][Next]_vars

PlanShape(plan) ==
  IF plan = NoPlan THEN TRUE
  ELSE /\ plan.available = TRUE /\ plan.ranges = WindowRanges /\ Len(plan.windows) = 3
       /\ plan.windows \in Seq(Seq(PlanEntryDomain))
       /\ \A window \in 1..3 : Len(plan.windows[window]) <= MaxRecommendations
       /\ Len(plan.unprioritized) <= MaxRecommendations

InputIdsUnique(items) ==
  \A left \in 1..Len(items) : \A right \in 1..Len(items) :
    left # right => items[left].findingId # items[right].findingId

PlanCorresponds(items, plan, processed) ==
  /\ processed \in 0..Len(items)
  /\ Len(FlattenPlan(plan)) = processed
  /\ \A position \in 1..processed :
       LET rec == items[position]
       IN IF WindowFor(rec) = 0 \/ rec.urgency = "missing" \/ ~rec.day.present
          THEN \E p \in 1..Len(plan.unprioritized) : plan.unprioritized[p] = PlanEntry(rec)
          ELSE \E p \in 1..Len(plan.windows[WindowFor(rec)]) : plan.windows[WindowFor(rec)][p] = PlanEntry(rec)
  /\ \A w \in 1..3 : \A p \in 1..Len(plan.windows[w]) :
       \E sourcePosition \in 1..processed :
         plan.windows[w][p] = PlanEntry(items[sourcePosition]) /\ WindowFor(items[sourcePosition]) = w
  /\ \A p \in 1..Len(plan.unprioritized) :
       \E sourcePosition \in 1..processed :
         plan.unprioritized[p] = PlanEntry(items[sourcePosition])
         /\ (WindowFor(items[sourcePosition]) = 0
             \/ items[sourcePosition].urgency = "missing"
             \/ ~items[sourcePosition].day.present)

TypeOK ==
  /\ Scenario \in {"happy", "failure", "edge", "review"}
  /\ phase \in {"ready", "building", "acceptedPublished", "adversePublished", "reviewPublished", "recoveryPublished", "edgePublished"}
  /\ mode \in {"initial", "adverse", "review", "recovery"}
  /\ recommendations \in {<<>>, AcceptedRecommendations, AdverseRecommendations, UnresolvedRecommendations, RecoveryRecommendations}
  /\ index \in 1..(MaxRecommendations + 1)
  /\ PlanShape(staged) /\ PlanShape(published) /\ PlanShape(previous)
  /\ resultStatus \in {"none", "prioritized", "requiresReview"}
  /\ InputIdsUnique(recommendations)

ProgressIsFaithful ==
  /\ index - 1 <= Len(recommendations)
  /\ PlanCorresponds(recommendations, staged, index - 1)
  /\ (phase = "ready" => staged = EmptyPlan)

NoPartialPublication == phase = "building" => published = NoPlan /\ resultStatus = "none"
ActionBridge ==
  phase = "acceptedPublished" =>
    /\ recommendations = AcceptedRecommendations
    /\ Len(FlattenPlan(published)) = Len(AcceptedRecommendations)
    /\ \A position \in 1..Len(AcceptedRecommendations) :
         LET rec == AcceptedRecommendations[position]
             window == WindowFor(rec)
         IN /\ window \in 1..3
            /\ \E outputPosition \in 1..Len(published.windows[window]) :
                 published.windows[window][outputPosition] = PlanEntry(rec)

OutputHasNoUnsupportedClaims ==
  /\ PlanShape(staged)
  /\ PlanShape(published)
  /\ PlanShape(previous)
  /\ (published # NoPlan => published.available = TRUE)
  /\ (published # NoPlan => \A i \in 1..Len(FlattenPlan(published)) : FlattenPlan(published)[i] \in PlanEntryDomain)
  /\ (resultStatus = "prioritized" => published # NoPlan /\ ~RequiresReview(published))
  /\ (resultStatus = "requiresReview" => published # NoPlan /\ RequiresReview(published))


InitialPublicationIsExact ==
  phase = "acceptedPublished" =>
    /\ mode = "initial" /\ published = staged
    /\ resultStatus = IF RequiresReview(staged) THEN "requiresReview" ELSE "prioritized"
    /\ (recommendations = AcceptedRecommendations => staged = AcceptedExpectedPlan /\ resultStatus = "prioritized")
    /\ (recommendations = <<>> => staged = EmptyPlan)

ReviewPublicationIsExplicit ==
  phase = "reviewPublished" =>
    /\ mode = "review" /\ recommendations = UnresolvedRecommendations
    /\ staged = ReviewExpectedPlan /\ published = ReviewExpectedPlan
    /\ resultStatus = "requiresReview"

RecoveryPublicationIsExact ==
  phase = "recoveryPublished" =>
    /\ mode = "recovery" /\ recommendations = RecoveryRecommendations
    /\ previous = ReviewExpectedPlan
    /\ staged = RecoveryExpectedPlan /\ published = RecoveryExpectedPlan
    /\ resultStatus = "prioritized"

AdversePublicationIsExplicit ==
  phase = "adversePublished" =>
    /\ mode = "adverse" /\ recommendations = AdverseRecommendations
    /\ staged = AdverseExpectedPlan /\ published = AdverseExpectedPlan
    /\ resultStatus = "requiresReview" /\ Len(published.unprioritized) = 4
    /\ published.unprioritized[2].day = [present |-> FALSE, value |-> 0]
    /\ published.unprioritized[4].day = [present |-> TRUE, value |-> 999]

EmptyInputProducesThreeWindows ==
  /\ (phase = "building" /\ recommendations = <<>> => published = NoPlan)
  /\ (phase = "edgePublished" =>
      /\ recommendations = <<>> /\ published = EmptyPlan
      /\ published.windows = EmptyWindows /\ published.ranges = WindowRanges
      /\ published.ranges[1] = [first |-> 0, last |-> 30]
      /\ published.ranges[2] = [first |-> 31, last |-> 60]
      /\ published.ranges[3] = [first |-> 61, last |-> 90]
      /\ Len(published.windows) = 3
      /\ \A w \in 1..3 : published.windows[w] = <<>>
      /\ published.unprioritized = <<>> /\ resultStatus = "prioritized")

EmptyInitialPublicationIsExact ==
  phase = "acceptedPublished" /\ recommendations = <<>> =>
    /\ staged = EmptyPlan /\ published = EmptyPlan /\ resultStatus = "prioritized"

RefreshClearsPriorPublication ==
  /\ (phase = "building" /\ mode = "adverse" =>
       /\ previous = AcceptedExpectedPlan /\ published = NoPlan /\ resultStatus = "none")
  /\ (phase = "adversePublished" =>
       /\ previous = AcceptedExpectedPlan /\ published # previous
       /\ published = AdverseExpectedPlan /\ resultStatus = "requiresReview")
  /\ (phase = "building" /\ mode = "recovery" =>
       /\ previous = ReviewExpectedPlan /\ published = NoPlan /\ resultStatus = "none")
  /\ (phase = "recoveryPublished" =>
       /\ previous = ReviewExpectedPlan /\ published # previous
       /\ published = RecoveryExpectedPlan /\ resultStatus = "prioritized")

SuppliedValuesOnly ==
  /\ (phase = "acceptedPublished" => PlanCorresponds(recommendations, published, Len(recommendations)))
  /\ (phase = "adversePublished" => PlanCorresponds(recommendations, published, Len(recommendations)))
  /\ (phase = "reviewPublished" => PlanCorresponds(recommendations, published, Len(recommendations)))
  /\ (phase = "recoveryPublished" => PlanCorresponds(recommendations, published, Len(recommendations)))
  /\ (phase = "edgePublished" => PlanCorresponds(recommendations, published, 0))

Safety ==
  /\ TypeOK /\ ProgressIsFaithful /\ EmptyInitialPublicationIsExact /\ ActionBridge
  /\ NoPartialPublication /\ OutputHasNoUnsupportedClaims /\ InitialPublicationIsExact /\ AdversePublicationIsExplicit
  /\ EmptyInputProducesThreeWindows /\ RefreshClearsPriorPublication /\ SuppliedValuesOnly
  /\ ReviewPublicationIsExplicit /\ RecoveryPublicationIsExact

ReachedHappy ==
  /\ Scenario = "happy" /\ phase = "acceptedPublished" /\ recommendations = AcceptedRecommendations
  /\ published = AcceptedExpectedPlan
  /\ published.windows = << <<PlanEntry(R00), PlanEntry(R29), PlanEntry(R30)>>, <<PlanEntry(R31), PlanEntry(R59), PlanEntry(R60)>>, <<PlanEntry(R61), PlanEntry(R89), PlanEntry(R90)>> >>
  /\ resultStatus = "prioritized"
ReachedFailure ==
  /\ Scenario = "failure" /\ phase = "adversePublished" /\ previous = AcceptedExpectedPlan
  /\ published = AdverseExpectedPlan
  /\ published.unprioritized = <<PlanEntry(RMissingUrgency), PlanEntry(RMissingDay), PlanEntry(RInvalidDay), PlanEntry(ROutOfRangeDay)>>
  /\ resultStatus = "requiresReview"
ReachedEdge ==
  /\ Scenario = "edge" /\ phase = "edgePublished" /\ published = EmptyPlan
  /\ published.ranges = WindowRanges /\ Len(published.windows) = 3
  /\ \A w \in 1..3 : published.windows[w] = <<>>
  /\ published.unprioritized = <<>>

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
ReachedReview ==
  /\ Scenario = "review" /\ phase = "recoveryPublished"
  /\ previous = ReviewExpectedPlan /\ published = RecoveryExpectedPlan
  /\ published.windows[1] = <<PlanEntry(RResolved)>> /\ published.unprioritized = <<>>
  /\ resultStatus = "prioritized"
NotReachedReview == ~ReachedReview
====
