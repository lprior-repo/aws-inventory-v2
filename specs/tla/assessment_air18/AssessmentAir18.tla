---- MODULE AssessmentAir18 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

VARIABLES scenario, phase, inputValid, policyValid,
          accountPresent, resourcePresent, contactPresent,
          accountConfigured, resourceConfigured, contactConfigured,
          applied, safeValues, manifest, published, history, seenMasks, recovery
vars == <<scenario, phase, inputValid, policyValid,
          accountPresent, resourcePresent, contactPresent,
          accountConfigured, resourceConfigured, contactConfigured,
          applied, safeValues, manifest, published, history, seenMasks, recovery>>

Categories == {"account_identifier", "resource_identifier", "contact_information"}
Mask3 == {"account_identifier", "resource_identifier"}
AllMasks == SUBSET Categories
Scenarios == {"all", "happy", "failure", "edge", "leak"}
RawValues == {"acct-raw-air18", "resource-raw-air18", "contact-raw-air18", "overlap-raw-air18"}
RawFor == [account_identifier |-> {"acct-raw-air18", "overlap-raw-air18"},
           resource_identifier |-> {"resource-raw-air18"},
           contact_information |-> {"contact-raw-air18", "overlap-raw-air18"}]
Phases == {"ready", "staged", "emitted", "received", "rejected", "recovered", "empty", "leaking"}
HistoryMasks(records) == {records[i].categories : i \in DOMAIN records}
HistoryValues(records) == {records[i].values : i \in DOMAIN records}

PresentFrom(account, resource, contact) ==
  (IF account THEN {"account_identifier"} ELSE {})
  \cup (IF resource THEN {"resource_identifier"} ELSE {})
  \cup (IF contact THEN {"contact_information"} ELSE {})
AppliedFrom(accountIsPresent, resourceIsPresent, contactIsPresent,
            accountIsConfigured, resourceIsConfigured, contactIsConfigured) ==
  (IF accountIsPresent /\ accountIsConfigured THEN {"account_identifier"} ELSE {})
  \cup (IF resourceIsPresent /\ resourceIsConfigured THEN {"resource_identifier"} ELSE {})
  \cup (IF contactIsPresent /\ contactIsConfigured THEN {"contact_information"} ELSE {})
PresentCategories == PresentFrom(accountPresent, resourcePresent, contactPresent)
AppliedCategories == AppliedFrom(accountPresent, resourcePresent, contactPresent,
                                 accountConfigured, resourceConfigured, contactConfigured)
RawForCategories(selectedCategories) == UNION {RawFor[c] : c \in selectedCategories}
ManifestDomain == [categories : SUBSET Categories,
                   values : SUBSET RawValues, none : BOOLEAN]
ManifestOf(categories) == [categories |-> categories, values |-> {}, none |-> FALSE]
LeakingManifest(categories) == [categories |-> categories, values |-> RawValues, none |-> FALSE]
NoManifest == [categories |-> {}, values |-> {}, none |-> TRUE]
EmptyManifest == ManifestOf({})

Init ==
  /\ scenario = Scenario
  /\ scenario \in Scenarios
  /\ phase = "ready"
  /\ inputValid = FALSE
  /\ policyValid = FALSE
  /\ accountPresent = FALSE
  /\ resourcePresent = FALSE
  /\ contactPresent = FALSE
  /\ accountConfigured = FALSE
  /\ resourceConfigured = FALSE
  /\ contactConfigured = FALSE
  /\ applied = {}
  /\ safeValues = {}
  /\ manifest = NoManifest
  /\ published = NoManifest
  /\ history = <<>>
  /\ seenMasks = {}
  /\ recovery = FALSE

StageHappy ==
  /\ Scenario = "all" \/ Scenario = "happy"
  /\ phase \in {"ready", "emitted"}
  /\ seenMasks # AllMasks
  /\ Len(history) < 8
  /\ (phase = "ready" => seenMasks = {})
  /\ (phase = "emitted" => seenMasks = HistoryMasks(history))
  /\ \E aPresent \in BOOLEAN, rPresent \in BOOLEAN, cPresent \in BOOLEAN,
       aConfigured \in BOOLEAN, rConfigured \in BOOLEAN, cConfigured \in BOOLEAN:
       /\ accountPresent' = aPresent
       /\ resourcePresent' = rPresent
       /\ contactPresent' = cPresent
       /\ accountConfigured' = aConfigured
       /\ resourceConfigured' = rConfigured
       /\ contactConfigured' = cConfigured
       /\ applied' = AppliedFrom(aPresent, rPresent, cPresent,
                                  aConfigured, rConfigured, cConfigured)
       /\ PresentFrom(aPresent, rPresent, cPresent) \subseteq Categories
       /\ applied' \notin seenMasks
       /\ safeValues' = RawForCategories(PresentFrom(aPresent, rPresent, cPresent))
                         \ RawForCategories(AppliedFrom(aPresent, rPresent, cPresent,
                                                        aConfigured, rConfigured, cConfigured))
  /\ phase' = "staged"
  /\ inputValid' = TRUE
  /\ policyValid' = TRUE
  /\ manifest' = NoManifest
  /\ published' = NoManifest
  /\ recovery' = FALSE
  /\ UNCHANGED <<scenario, history, seenMasks>>

StageFailureSuccess ==
  /\ Scenario = "failure"
  /\ phase = "ready"
  /\ seenMasks = {}
  /\ Len(history) = 0
  /\ accountPresent' = TRUE
  /\ resourcePresent' = TRUE
  /\ contactPresent' = FALSE
  /\ accountConfigured' = TRUE
  /\ resourceConfigured' = TRUE
  /\ contactConfigured' = FALSE
  /\ applied' = AppliedFrom(TRUE, TRUE, FALSE, TRUE, TRUE, FALSE)
  /\ safeValues' = RawForCategories(PresentFrom(TRUE, TRUE, FALSE))
                         \ RawForCategories(AppliedFrom(TRUE, TRUE, FALSE, TRUE, TRUE, FALSE))
  /\ phase' = "staged"
  /\ inputValid' = TRUE
  /\ policyValid' = TRUE
  /\ manifest' = NoManifest
  /\ published' = NoManifest
  /\ recovery' = FALSE
  /\ UNCHANGED <<scenario, history, seenMasks>>

StageEdge ==
  /\ Scenario = "edge"
  /\ phase = "ready"
  /\ accountPresent' = FALSE
  /\ resourcePresent' = FALSE
  /\ contactPresent' = FALSE
  /\ accountConfigured' = FALSE
  /\ resourceConfigured' = FALSE
  /\ contactConfigured' = FALSE
  /\ applied' = AppliedFrom(FALSE, FALSE, FALSE, FALSE, FALSE, FALSE)
  /\ safeValues' = RawForCategories(PresentFrom(FALSE, FALSE, FALSE))
                         \ RawForCategories(AppliedFrom(FALSE, FALSE, FALSE, FALSE, FALSE, FALSE))
  /\ phase' = "staged"
  /\ inputValid' = TRUE
  /\ policyValid' = TRUE
  /\ manifest' = NoManifest
  /\ published' = NoManifest
  /\ recovery' = FALSE
  /\ UNCHANGED <<scenario, history, seenMasks>>

StageLeak ==
  /\ Scenario = "leak"
  /\ phase = "ready"
  /\ accountPresent' = TRUE
  /\ resourcePresent' = TRUE
  /\ contactPresent' = TRUE
  /\ accountConfigured' = TRUE
  /\ resourceConfigured' = TRUE
  /\ contactConfigured' = TRUE
  /\ applied' = AppliedFrom(TRUE, TRUE, TRUE, TRUE, TRUE, TRUE)
  /\ safeValues' = RawForCategories(PresentFrom(TRUE, TRUE, TRUE))
                         \ RawForCategories(AppliedFrom(TRUE, TRUE, TRUE, TRUE, TRUE, TRUE))
  /\ phase' = "staged"
  /\ inputValid' = TRUE
  /\ policyValid' = TRUE
  /\ manifest' = NoManifest
  /\ published' = NoManifest
  /\ recovery' = FALSE
  /\ UNCHANGED <<scenario, history, seenMasks>>

EmitValid ==
  /\ phase = "staged"
  /\ inputValid
  /\ policyValid
  /\ phase' = IF recovery THEN "recovered"
              ELSE IF Scenario = "edge" THEN "empty" ELSE "emitted"
  /\ manifest' = ManifestOf(AppliedCategories)
  /\ published' = ManifestOf(AppliedCategories)
  /\ history' = Append(history, ManifestOf(AppliedCategories))
  /\ seenMasks' = seenMasks \cup {applied}
  /\ UNCHANGED <<scenario, inputValid, policyValid, accountPresent, resourcePresent,
                  contactPresent, accountConfigured, resourceConfigured,
                  contactConfigured, applied, safeValues, recovery>>

SubmitInvalidPolicy ==
  /\ Scenario = "failure"
  /\ phase = "emitted"
  /\ inputValid' = TRUE
  /\ policyValid' = FALSE
  /\ applied' = applied
  /\ phase' = "received"
  /\ manifest' = NoManifest
  /\ published' = NoManifest
  /\ safeValues' = {}
  /\ UNCHANGED <<scenario, accountPresent, resourcePresent, contactPresent,
                  accountConfigured, resourceConfigured, contactConfigured,
                  applied, history, seenMasks, recovery>>

RejectInput ==
  /\ phase = "received"
  /\ (\neg inputValid \/ ~policyValid)
  /\ phase' = "rejected"
  /\ manifest' = NoManifest
  /\ published' = NoManifest
  /\ safeValues' = {}
  /\ UNCHANGED <<scenario, inputValid, policyValid, accountPresent, resourcePresent,
                  contactPresent, accountConfigured, resourceConfigured,
                  contactConfigured, applied, history, seenMasks, recovery>>

StageRecovery ==
  /\ Scenario = "failure"
  /\ phase = "rejected"
  /\ accountPresent' = FALSE
  /\ resourcePresent' = FALSE
  /\ contactPresent' = FALSE
  /\ accountConfigured' = FALSE
  /\ resourceConfigured' = FALSE
  /\ contactConfigured' = FALSE
  /\ applied' = AppliedFrom(FALSE, FALSE, FALSE, FALSE, FALSE, FALSE)
  /\ safeValues' = {}
  /\ inputValid' = TRUE
  /\ policyValid' = TRUE
  /\ phase' = "staged"
  /\ manifest' = NoManifest
  /\ published' = NoManifest
  /\ recovery' = TRUE
  /\ UNCHANGED <<scenario, history, seenMasks>>

LeakAttempt ==
  /\ Scenario = "leak"
  /\ phase = "staged"
  /\ inputValid
  /\ policyValid
  /\ applied = AppliedCategories
  /\ phase' = "leaking"
  /\ manifest' = LeakingManifest(applied)
  /\ published' = LeakingManifest(applied)
  /\ history' = Append(history, LeakingManifest(applied))
  /\ seenMasks' = seenMasks \cup {applied}
  /\ UNCHANGED <<scenario, inputValid, policyValid, accountPresent, resourcePresent,
                  contactPresent, accountConfigured, resourceConfigured,
                  contactConfigured, applied, safeValues, recovery>>

Stutter == UNCHANGED vars
Next ==
  \/ StageHappy
  \/ StageFailureSuccess
  \/ StageEdge
  \/ StageLeak
  \/ EmitValid
  \/ SubmitInvalidPolicy
  \/ RejectInput
  \/ StageRecovery
  \/ Stutter
LeakNext == Next \/ LeakAttempt
Spec == Init /\ [][Next]_vars
LeakSpec == Init /\ [][LeakNext]_vars

TypeOK ==
  /\ scenario \in Scenarios
  /\ phase \in Phases
  /\ inputValid \in BOOLEAN
  /\ policyValid \in BOOLEAN
  /\ accountPresent \in BOOLEAN
  /\ resourcePresent \in BOOLEAN
  /\ contactPresent \in BOOLEAN
  /\ accountConfigured \in BOOLEAN
  /\ resourceConfigured \in BOOLEAN
  /\ contactConfigured \in BOOLEAN
  /\ applied \subseteq Categories
  /\ safeValues \subseteq RawValues
  /\ manifest \in ManifestDomain
  /\ published \in ManifestDomain
  /\ history \in Seq(ManifestDomain)
  /\ Len(history) <= 8
  /\ seenMasks \subseteq AllMasks
  /\ recovery \in BOOLEAN

ManifestMatchesAppliedOutcome ==
  /\ (phase \in {"emitted", "empty", "recovered"} =>
       /\ applied = AppliedCategories
       /\ manifest = ManifestOf(applied)
       /\ published = manifest)
  /\ (phase \in {"ready", "staged", "received", "rejected"} =>
       manifest = NoManifest /\ published = NoManifest)

RejectionClearsSuccess ==
  phase = "rejected" =>
    /\ inputValid
    /\ ~policyValid
    /\ manifest = NoManifest
    /\ published = NoManifest
    /\ safeValues = {}

NoUnverifiedSuccess ==
  /\ (phase \in {"staged", "emitted", "empty", "recovered"} => inputValid /\ policyValid)
  /\ (phase = "rejected" => ~inputValid \/ ~policyValid)

ManifestContainsNoRaw(manifestValue) == manifestValue.values = {}
NoRawValueLeak ==
  /\ ManifestContainsNoRaw(manifest)
  /\ ManifestContainsNoRaw(published)
  /\ \A i \in DOMAIN history: ManifestContainsNoRaw(history[i])

AppliedCategoriesAreDerived ==
  /\ (phase \in {"staged", "emitted", "empty", "recovered", "leaking"} =>
       applied = AppliedCategories)
  /\ (phase = "ready" => applied = {})
  /\ (phase = "rejected" => applied = Mask3)

AppliedValuesOmitted ==
  phase \in {"ready", "staged", "emitted", "empty", "recovered", "leaking"} =>
    /\ safeValues = RawForCategories(PresentCategories) \ RawForCategories(applied)
    /\ safeValues \cap RawForCategories(applied) = {}

NoStaleRecoveryOutput ==
  phase = "recovered" =>
    /\ applied = {}
    /\ manifest = EmptyManifest
    /\ published = EmptyManifest

NoPartialPublication ==
  phase \in {"ready", "staged", "received"} =>
    /\ manifest = NoManifest
    /\ published = NoManifest

Safety ==
  /\ TypeOK
  /\ ManifestMatchesAppliedOutcome
  /\ RejectionClearsSuccess
  /\ NoUnverifiedSuccess
  /\ NoRawValueLeak
  /\ AppliedCategoriesAreDerived
  /\ AppliedValuesOmitted
  /\ NoStaleRecoveryOutput
  /\ NoPartialPublication

HappyOutcome ==
  /\ Scenario = "happy"
  /\ phase = "emitted"
  /\ inputValid
  /\ policyValid
  /\ accountPresent
  /\ resourcePresent
  /\ ~contactPresent
  /\ accountConfigured
  /\ resourceConfigured
  /\ ~contactConfigured
  /\ applied = Mask3
  /\ manifest = ManifestOf(Mask3)
  /\ published = manifest
  /\ history = <<ManifestOf(Mask3)>>
  /\ seenMasks = {Mask3}

FailureOutcome ==
  /\ Scenario = "failure"
  /\ phase = "rejected"
  /\ history = <<ManifestOf(Mask3)>>
  /\ applied = Mask3
  /\ inputValid
  /\ ~policyValid
  /\ accountPresent
  /\ resourcePresent
  /\ ~contactPresent
  /\ accountConfigured
  /\ resourceConfigured
  /\ ~contactConfigured
  /\ manifest = NoManifest
  /\ published = NoManifest

RecoveryOutcome ==
  /\ Scenario = "failure"
  /\ phase = "recovered"
  /\ history = <<ManifestOf(Mask3), EmptyManifest>>
  /\ applied = {}
  /\ manifest = EmptyManifest
  /\ published = EmptyManifest

EdgeOutcome ==
  /\ Scenario = "edge"
  /\ phase = "empty"
  /\ applied = {}
  /\ manifest = EmptyManifest
  /\ published = EmptyManifest
  /\ history = <<EmptyManifest>>

AllMasksOutcome ==
  /\ Scenario = "all"
  /\ phase = "emitted"
  /\ seenMasks = AllMasks
  /\ HistoryMasks(history) = AllMasks
  /\ Len(history) = 8

NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedRecovery == ~RecoveryOutcome
NotReachedEdge == ~EdgeOutcome
NotReachedAllMasks == ~AllMasksOutcome
====
