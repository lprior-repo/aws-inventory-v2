---- MODULE AssessmentAie06 ----
EXTENDS Integers, FiniteSets, Sequences

MAX_RULES == 64
MAX_EVALUATIONS == 1000000
MissingReasons == {"missing-scope", "partial-scope", "failed-scope"}
SelectedFact(id, eligibility) ==
  [status |-> "selected", eligibility |-> eligibility, reason |-> "none", id |-> id]
HeldFact(id, reason) ==
  [status |-> "held", eligibility |-> "eligible", reason |-> reason, id |-> id]
SuppressedFact(id, reason) ==
  [status |-> "suppressed", eligibility |-> "eligible", reason |-> reason, id |-> id]
UnknownFact(id, reason) ==
  [status |-> "unknown", eligibility |-> "eligible", reason |-> reason, id |-> id]
EligibleRule == [id |-> "eligible", check |-> "eligible"]
SelectedRule == [id |-> "selected", check |-> "selected"]
DefaultRule == [id |-> "default", check |-> "default"]
DuplicateRule == [id |-> "selected", check |-> "other"]
Rules == {EligibleRule, SelectedRule, DefaultRule}
DuplicateRules == {SelectedRule, DuplicateRule}
RuleIdsFor(registry) == {rule.id : rule \in registry}
SequenceSet(sequence) == {sequence[index] : index \in 1..Len(sequence)}
SortedRuleIds == <<"default", "eligible", "selected">>

InputFacts ==
  {<<>>, <<SelectedFact("r1", "eligible")>>,
   <<SelectedFact("r1", "default")>>,
   <<SelectedFact("r1", "eligible"), SelectedFact("r2", "eligible")>>,
   <<HeldFact("r1", "age")>>,
   <<SuppressedFact("r1", "policy")>>,
   <<UnknownFact("r1", "missing-scope")>>,
   <<UnknownFact("r1", "partial-scope")>>,
   <<UnknownFact("r1", "failed-scope")>>}

IsSelected(fact) == fact.status = "selected"
Matches(rule, fact) ==
  IsSelected(fact) /\
  CASE rule.check = "eligible" -> fact.eligibility = "eligible"
    [] rule.check = "selected" -> fact.status = "selected" /\ fact.eligibility = "eligible"
    [] rule.check = "default" -> fact.status = "selected" /\ fact.eligibility = "default"
    [] OTHER -> FALSE
RuleFindings(rule, facts) == {fact \in SequenceSet(facts): Matches(rule, fact)}
RuleNonMatches(rule, facts) ==
  {fact \in SequenceSet(facts): IsSelected(fact) /\ ~Matches(rule, fact)}
RuleSkips(facts) == {fact \in SequenceSet(facts): fact.status \in {"held", "suppressed", "unknown"}}
RuleCoverage(rule, facts) ==
  [facts |-> Len(facts),
   findings |-> Cardinality(RuleFindings(rule, facts)),
   skipped |-> Cardinality(RuleSkips(facts)),
   not_matched |-> Cardinality(RuleNonMatches(rule, facts)),
   evaluated |-> Cardinality(RuleFindings(rule, facts)) + Cardinality(RuleNonMatches(rule, facts))]
ValidRegistry(registry) ==
  Cardinality(RuleIdsFor(registry)) = Cardinality(registry) /\
  Cardinality(registry) <= MAX_RULES
Publishable(registry, facts) ==
  ValidRegistry(registry) /\ Cardinality(registry) * Len(facts) <= MAX_EVALUATIONS
Published(registry, facts) ==
  [rules |-> SortedRuleIds,
   facts |-> facts,
   findings |-> [id \in RuleIdsFor(registry) |->
     RuleFindings(CHOOSE rule \in registry: rule.id = id, facts)],
   skips |-> [id \in RuleIdsFor(registry) |-> RuleSkips(facts)],
   non_matches |-> [id \in RuleIdsFor(registry) |->
     RuleNonMatches(CHOOSE rule \in registry: rule.id = id, facts)],
   coverage |-> [id \in RuleIdsFor(registry) |->
     RuleCoverage(CHOOSE rule \in registry: rule.id = id, facts)]]

NoPublication ==
  [rules |-> <<>>, facts |-> <<>>,
   findings |-> [id \in {} |-> {}], skips |-> [id \in {} |-> {}],
   non_matches |-> [id \in {} |-> {}],
   coverage |-> [id \in {} |-> [facts |-> 0, findings |-> 0, skipped |-> 0, not_matched |-> 0, evaluated |-> 0]]]
ValidOutput == Published(Rules, <<SelectedFact("r1", "eligible")>>)
DefaultOutput == Published(Rules, <<SelectedFact("r1", "default")>>)
EmptyOutput == Published(Rules, <<>>)
MissingOutput == Published(Rules, <<UnknownFact("r1", "missing-scope")>>)
PartialOutput == Published(Rules, <<UnknownFact("r1", "partial-scope")>>)
FailedOutput == Published(Rules, <<UnknownFact("r1", "failed-scope")>>)
HeldOutput == Published(Rules, <<HeldFact("r1", "age")>>)
SuppressedOutput == Published(Rules, <<SuppressedFact("r1", "policy")>>)

VARIABLES phase, registry, facts, output
vars == <<phase, registry, facts, output>>

Init ==
  /\ phase = "ready"
  /\ registry = {}
  /\ facts = <<>>
  /\ output = NoPublication

SelectValidRegistry ==
  /\ phase = "ready"
  /\ registry' = Rules
  /\ ValidRegistry(registry')
  /\ Cardinality(registry') = 3
  /\ SortedRuleIds = <<"default", "eligible", "selected">>
  /\ phase' = "registered"
  /\ UNCHANGED <<facts, output>>

RejectDuplicateRegistry ==
  /\ phase = "ready"
  /\ ~ValidRegistry(DuplicateRules)
  /\ registry' = {}
  /\ phase' = "duplicate-rejected"
  /\ output' = NoPublication
  /\ UNCHANGED facts

EvaluateValidFacts ==
  /\ phase = "registered"
  /\ registry = Rules
  /\ facts' = <<SelectedFact("r1", "eligible")>>
  /\ Publishable(registry, facts')
  /\ output' = Published(registry, facts')
  /\ phase' = "published-valid"
  /\ UNCHANGED registry

EvaluateDefaultFacts ==
  /\ phase = "registered"
  /\ registry = Rules
  /\ facts' = <<SelectedFact("r1", "default")>>
  /\ Publishable(registry, facts')
  /\ output' = Published(registry, facts')
  /\ phase' = "published-default"
  /\ UNCHANGED registry

EvaluateEmptyFacts ==
  /\ phase = "registered"
  /\ registry = Rules
  /\ facts' = <<>>
  /\ Publishable(registry, facts')
  /\ output' = Published(registry, facts')
  /\ phase' = "published-empty"
  /\ UNCHANGED registry

EvaluateHeldFact ==
  /\ phase = "registered"
  /\ registry = Rules
  /\ facts' = <<HeldFact("r1", "age")>>
  /\ Publishable(registry, facts')
  /\ output' = Published(registry, facts')
  /\ phase' = "published-held"
  /\ UNCHANGED registry

EvaluateSuppressedFact ==
  /\ phase = "registered"
  /\ registry = Rules
  /\ facts' = <<SuppressedFact("r1", "policy")>>
  /\ Publishable(registry, facts')
  /\ output' = Published(registry, facts')
  /\ phase' = "published-suppressed"
  /\ UNCHANGED registry

EvaluateUnknownPrerequisite(reason) ==
  /\ phase \in {"published-valid", "published-empty", "registered"}
  /\ registry = Rules
  /\ reason \in MissingReasons
  /\ facts' = <<UnknownFact("r1", reason)>>
  /\ Publishable(registry, facts')
  /\ output' = Published(registry, facts')
  /\ phase' = "published-adverse"
  /\ UNCHANGED registry

RecoverValidFacts ==
  /\ phase = "published-adverse"
  /\ registry = Rules
  /\ facts' = <<SelectedFact("r1", "eligible")>>
  /\ Publishable(registry, facts')
  /\ output' = Published(registry, facts')
  /\ phase' = "recovered"
  /\ UNCHANGED registry

Terminal ==
  /\ phase \in {"duplicate-rejected", "published-valid", "published-default",
    "published-empty", "published-held", "published-suppressed", "recovered"}
  /\ UNCHANGED vars

Next == SelectValidRegistry \/ RejectDuplicateRegistry \/ EvaluateValidFacts \/
        EvaluateDefaultFacts \/ EvaluateEmptyFacts \/ EvaluateHeldFact \/
        EvaluateSuppressedFact \/
        (\E reason \in MissingReasons: EvaluateUnknownPrerequisite(reason)) \/
        RecoverValidFacts \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"ready", "registered", "duplicate-rejected", "published-valid", "published-default", "published-empty", "published-held", "published-suppressed", "published-adverse", "recovered"}
  /\ registry \subseteq Rules
  /\ facts \in InputFacts
  /\ output \in {NoPublication, ValidOutput, DefaultOutput, EmptyOutput, HeldOutput, SuppressedOutput, MissingOutput, PartialOutput, FailedOutput}

SharedFactSafety ==
  (phase \in {"published-valid", "published-default", "published-empty", "published-held", "published-suppressed", "published-adverse", "recovered"}) =>
    /\ output.facts = facts
    /\ Cardinality(SequenceSet(output.facts)) = Len(facts)
    /\ \A rule \in registry:
      /\ output.findings[rule.id] = RuleFindings(rule, facts)
      /\ output.skips[rule.id] = RuleSkips(facts)
      /\ output.non_matches[rule.id] = RuleNonMatches(rule, facts)
      /\ output.coverage[rule.id] = RuleCoverage(rule, facts)
      /\ RuleFindings(rule, facts) \cup RuleNonMatches(rule, facts) \cup RuleSkips(facts) = SequenceSet(facts)
      /\ RuleFindings(rule, facts) \cap RuleNonMatches(rule, facts) = {}
      /\ RuleFindings(rule, facts) \cap RuleSkips(facts) = {}
      /\ RuleNonMatches(rule, facts) \cap RuleSkips(facts) = {}

EmptySafety ==
  (phase = "published-empty") =>
    /\ facts = <<>>
    /\ output.facts = <<>>
    /\ \A id \in RuleIdsFor(registry):
      /\ output.findings[id] = {}
      /\ output.skips[id] = {}
      /\ output.non_matches[id] = {}
      /\ output.coverage[id] = [facts |-> 0, findings |-> 0, skipped |-> 0, not_matched |-> 0, evaluated |-> 0]

NoUnselectedSuccess ==
  (phase \in {"published-held", "published-suppressed", "published-adverse"}) =>
    /\ facts \in {<<HeldFact("r1", "age")>>, <<SuppressedFact("r1", "policy")>>,
      <<UnknownFact("r1", "missing-scope")>>, <<UnknownFact("r1", "partial-scope")>>,
      <<UnknownFact("r1", "failed-scope")>>}
    /\ \A id \in RuleIdsFor(registry):
      /\ output.findings[id] = {}
      /\ output.skips[id] = SequenceSet(facts)
      /\ output.non_matches[id] = {}
      /\ output.coverage[id] = [facts |-> 1, findings |-> 0, skipped |-> 1, not_matched |-> 0, evaluated |-> 0]
    /\ output # ValidOutput

DefaultSafety ==
  (phase = "published-default") =>
    /\ facts = <<SelectedFact("r1", "default")>>
    /\ output.findings["default"] = {SelectedFact("r1", "default")}
    /\ output.findings["eligible"] = {}
    /\ output.findings["selected"] = {}
    /\ output.skips["default"] = {}
    /\ output.skips["eligible"] = {}
    /\ output.skips["selected"] = {}
    /\ output.non_matches["default"] = {}
    /\ output.non_matches["eligible"] = {SelectedFact("r1", "default")}
    /\ output.non_matches["selected"] = {SelectedFact("r1", "default")}

RecoverySafety ==
  (phase = "recovered") =>
    /\ facts = <<SelectedFact("r1", "eligible")>>
    /\ output.findings["eligible"] = {SelectedFact("r1", "eligible")}
    /\ output.findings["selected"] = {SelectedFact("r1", "eligible")}
    /\ output.findings["default"] = {}
    /\ output.skips["eligible"] = {}
    /\ output.skips["selected"] = {}
    /\ output.non_matches["default"] = {SelectedFact("r1", "eligible")}

SelectedNegativeExact ==
  (phase = "published-default") =>
    /\ output.non_matches["eligible"] = {SelectedFact("r1", "default")}
    /\ output.coverage["eligible"].not_matched = 1
    /\ output.coverage["eligible"].findings = 0
    /\ output.coverage["eligible"].skipped = 0
    /\ output.coverage["eligible"].evaluated = 1
    /\ output.non_matches["selected"] = {SelectedFact("r1", "default")}
    /\ output.coverage["selected"].not_matched = 1
    /\ output.coverage["selected"].findings = 0
    /\ output.coverage["selected"].skipped = 0
    /\ output.coverage["selected"].evaluated = 1

DuplicateRejected ==
  (phase = "duplicate-rejected") =>
    /\ ~ValidRegistry(DuplicateRules)
    /\ registry = {}
    /\ output = NoPublication

Safety == TypeOK /\ SharedFactSafety /\ EmptySafety /\ NoUnselectedSuccess /\ DefaultSafety /\ RecoverySafety /\ SelectedNegativeExact /\ DuplicateRejected

HappyExact == phase = "published-valid" /\ output = ValidOutput
DefaultExact == phase = "published-default" /\ output = DefaultOutput
EmptyExact == phase = "published-empty" /\ output = EmptyOutput
AdverseExact == phase = "published-adverse" /\ output = MissingOutput
PartialExact == phase = "published-adverse" /\ output = PartialOutput
FailedExact == phase = "published-adverse" /\ output = FailedOutput
HeldExact == phase = "published-held" /\ output = HeldOutput
SuppressedExact == phase = "published-suppressed" /\ output = SuppressedOutput
RecoveryExact == phase = "recovered" /\ output = ValidOutput
DuplicateExact == phase = "duplicate-rejected" /\ output = NoPublication
NotReachedHappy == ~HappyExact
NotReachedDefault == ~DefaultExact
NotReachedEmpty == ~EmptyExact
NotReachedAdverse == ~AdverseExact
NotReachedPartial == ~PartialExact
NotReachedFailed == ~FailedExact
NotReachedHeld == ~HeldExact
NotReachedSuppressed == ~SuppressedExact
NotReachedRecovery == ~RecoveryExact
NotReachedDuplicateRejected == ~DuplicateExact
NotReachedNegative == phase # "published-default"
====