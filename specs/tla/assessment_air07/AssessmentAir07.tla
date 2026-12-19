---- MODULE AssessmentAir07 ----
EXTENDS Naturals, Sequences, FiniteSets

AccountIds == {"account-001", "account-002"}
ContactIds == {"contact-001", "contact-002"}
ResourceIds == {"resource-001", "resource-002", "resource-003"}

Findings ==
  << [rank |-> 1,
      evidenceAvailability |-> "available",
      evidenceStatus |-> "verified",
      successful |-> TRUE],
     [rank |-> 2,
      evidenceAvailability |-> "unavailable",
      evidenceStatus |-> "unverified",
      successful |-> FALSE] >>

Coverage ==
  [status |-> "partial",
   available |-> TRUE,
   covered |-> 2,
   expected |-> 3]

PrivateReport ==
  [present |-> TRUE,
   accounts |-> AccountIds,
   contacts |-> ContactIds,
   resources |-> ResourceIds,
   inventoryCount |-> Cardinality(ResourceIds),
   findings |-> Findings,
   findingCount |-> Len(Findings),
   evidenceAvailable |-> TRUE,
   coverage |-> Coverage,
   cost |-> [state |-> "available", value |-> 125]]

NoView ==
  [present |-> FALSE,
   accounts |-> {},
   contacts |-> {},
   resources |-> {},
   inventoryCount |-> 0,
   findings |-> <<>>,
   findingCount |-> 0,
   evidenceAvailable |-> FALSE,
   coverage |-> [status |-> "none", available |-> FALSE, covered |-> 0, expected |-> 0],
   cost |-> [state |-> "omitted", value |-> 0]]

NoPolicy ==
  [accounts |-> {}, contacts |-> {}, resources |-> {},
   removeCoverage |-> FALSE, removeSeverity |-> FALSE,
   costConsent |-> FALSE]

AcceptedPolicy ==
  [accounts |-> {"account-002"}, contacts |-> {"contact-002"},
   resources |-> {"resource-002"},
   removeCoverage |-> FALSE, removeSeverity |-> FALSE,
   costConsent |-> FALSE]

PaidPolicy ==
  [accounts |-> {"account-002"}, contacts |-> {"contact-002"},
   resources |-> {"resource-002"},
   removeCoverage |-> FALSE, removeSeverity |-> FALSE,
   costConsent |-> TRUE]

EmptyPolicy == NoPolicy

RemoveCoveragePolicy ==
  [accounts |-> {"account-002"}, contacts |-> {"contact-002"},
   resources |-> {"resource-002"},
   removeCoverage |-> TRUE, removeSeverity |-> FALSE,
   costConsent |-> FALSE]

RemoveSeverityPolicy ==
  [accounts |-> {"account-002"}, contacts |-> {"contact-002"},
   resources |-> {"resource-002"},
   removeCoverage |-> FALSE, removeSeverity |-> TRUE,
   costConsent |-> FALSE]

UnsafePolicies == {RemoveCoveragePolicy, RemoveSeverityPolicy}
PolicyDomain == {NoPolicy, AcceptedPolicy, PaidPolicy, RemoveCoveragePolicy, RemoveSeverityPolicy}

ProjectedView(policy) ==
  [present |-> TRUE,
   accounts |-> PrivateReport.accounts \ policy.accounts,
   contacts |-> PrivateReport.contacts \ policy.contacts,
   resources |-> PrivateReport.resources \ policy.resources,
   inventoryCount |-> PrivateReport.inventoryCount,
   findings |-> PrivateReport.findings,
   findingCount |-> PrivateReport.findingCount,
   evidenceAvailable |-> PrivateReport.evidenceAvailable,
   coverage |-> PrivateReport.coverage,
   cost |-> IF policy.costConsent THEN PrivateReport.cost ELSE [state |-> "omitted", value |-> 0]]

AcceptedView == ProjectedView(AcceptedPolicy)
PaidView == ProjectedView(PaidPolicy)
EmptyView == ProjectedView(EmptyPolicy)
ViewDomain == {NoView, PrivateReport, AcceptedView, PaidView, EmptyView}

PhaseDomain == {"ready", "validating", "candidateReady", "shared", "rejected"}
ScenarioDomain == {"none", "happy", "adverse", "edge", "paid"}

VARIABLES phase, scenario, policy, candidate, published, lastAcceptedPublished
vars == <<phase, scenario, policy, candidate, published, lastAcceptedPublished>>

Init ==
  /\ phase = "ready"
  /\ scenario = "none"
  /\ policy = NoPolicy
  /\ candidate = NoView
  /\ published = NoView
  /\ lastAcceptedPublished = FALSE

BeginHappy ==
  /\ phase = "ready"
  /\ phase' = "validating"
  /\ scenario' = "happy"
  /\ policy' = AcceptedPolicy
  /\ candidate' = NoView
  /\ published' = NoView
  /\ lastAcceptedPublished' = FALSE

TransformHappy ==
  /\ phase = "validating"
  /\ scenario = "happy"
  /\ policy = AcceptedPolicy
  /\ phase' = "candidateReady"
  /\ candidate' = AcceptedView
  /\ UNCHANGED <<scenario, policy, published, lastAcceptedPublished>>

PublishHappy ==
  /\ phase = "candidateReady"
  /\ scenario = "happy"
  /\ candidate = AcceptedView
  /\ phase' = "shared"
  /\ published' = candidate
  /\ lastAcceptedPublished' = TRUE
  /\ UNCHANGED <<scenario, policy, candidate>>

BeginAdverse ==
  /\ phase = "shared"
  /\ scenario = "happy"
  /\ published = AcceptedView
  /\ lastAcceptedPublished
  /\ policy' \in UnsafePolicies
  /\ phase' = "validating"
  /\ scenario' = "adverse"
  /\ candidate' = NoView
  /\ published' = NoView
  /\ UNCHANGED lastAcceptedPublished

RejectAdverse ==
  /\ phase = "validating"
  /\ scenario = "adverse"
  /\ policy \in UnsafePolicies
  /\ lastAcceptedPublished
  /\ candidate = NoView
  /\ published = NoView
  /\ phase' = "rejected"
  /\ UNCHANGED <<scenario, policy, candidate, published, lastAcceptedPublished>>

BeginEmpty ==
  /\ phase = "ready"
  /\ phase' = "validating"
  /\ scenario' = "edge"
  /\ policy' = EmptyPolicy
  /\ candidate' = NoView
  /\ published' = NoView
  /\ lastAcceptedPublished' = FALSE

TransformEmpty ==
  /\ phase = "validating"
  /\ scenario = "edge"
  /\ policy = EmptyPolicy
  /\ phase' = "candidateReady"
  /\ candidate' = ProjectedView(EmptyPolicy)
  /\ UNCHANGED <<scenario, policy, published, lastAcceptedPublished>>

PublishEmpty ==
  /\ phase = "candidateReady"
  /\ scenario = "edge"
  /\ candidate = ProjectedView(EmptyPolicy)
  /\ phase' = "shared"
  /\ published' = candidate
  /\ UNCHANGED <<scenario, policy, candidate, lastAcceptedPublished>>
BeginPaid ==
  /\ phase = "ready"
  /\ phase' = "validating"
  /\ scenario' = "paid"
  /\ policy' = PaidPolicy
  /\ candidate' = NoView
  /\ published' = NoView
  /\ lastAcceptedPublished' = FALSE

TransformPaid ==
  /\ phase = "validating"
  /\ scenario = "paid"
  /\ policy = PaidPolicy
  /\ phase' = "candidateReady"
  /\ candidate' = PaidView
  /\ UNCHANGED <<scenario, policy, published, lastAcceptedPublished>>

PublishPaid ==
  /\ phase = "candidateReady"
  /\ scenario = "paid"
  /\ candidate = PaidView
  /\ phase' = "shared"
  /\ published' = candidate
  /\ UNCHANGED <<scenario, policy, candidate, lastAcceptedPublished>>

Terminal ==
  /\ phase \in {"shared", "rejected"}
  /\ UNCHANGED vars

Next ==
  \/ BeginHappy
  \/ TransformHappy
  \/ PublishHappy
  \/ BeginAdverse
  \/ RejectAdverse
  \/ BeginEmpty
  \/ TransformEmpty
  \/ PublishEmpty
  \/ BeginPaid
  \/ TransformPaid
  \/ PublishPaid
  \/ Terminal

Spec == Init /\ [][Next]_vars

PreservesReport(view) ==
  /\ view.present
  /\ view.inventoryCount = PrivateReport.inventoryCount
  /\ view.findingCount = PrivateReport.findingCount
  /\ view.findings = PrivateReport.findings
  /\ view.evidenceAvailable = PrivateReport.evidenceAvailable
  /\ view.coverage = PrivateReport.coverage

EvidenceIsTruthful(view) ==
  \A i \in 1..Len(view.findings):
    (view.findings[i].evidenceStatus = "unverified" => ~view.findings[i].successful)

IdentifiersHidden(view, selected) ==
  /\ view.accounts \cap selected.accounts = {}
  /\ view.contacts \cap selected.contacts = {}
  /\ view.resources \cap selected.resources = {}

RankPreserved(view) ==
  \A i \in 1..Len(view.findings):
    view.findings[i].rank = PrivateReport.findings[i].rank

ProjectionIsExact ==
  /\ (phase = "candidateReady" /\ scenario = "happy" => candidate = AcceptedView)
  /\ (phase = "shared" /\ scenario = "happy" => published = AcceptedView)
  /\ (phase = "candidateReady" /\ scenario = "edge" => candidate = EmptyView)
  /\ (phase = "shared" /\ scenario = "edge" => published = EmptyView)
  /\ (phase = "candidateReady" /\ scenario = "paid" => candidate = PaidView)
  /\ (phase = "shared" /\ scenario = "paid" => published = PaidView)

SharePreservesMeaning ==
  /\ (phase \in {"candidateReady", "shared"} /\ scenario = "happy" =>
       /\ PreservesReport(IF phase = "shared" THEN published ELSE candidate)
       /\ EvidenceIsTruthful(IF phase = "shared" THEN published ELSE candidate)
       /\ RankPreserved(IF phase = "shared" THEN published ELSE candidate)
       /\ IdentifiersHidden(IF phase = "shared" THEN published ELSE candidate, AcceptedPolicy)
       /\ (IF phase = "shared" THEN published ELSE candidate).cost = [state |-> "omitted", value |-> 0])
  /\ (phase \in {"candidateReady", "shared"} /\ scenario = "paid" =>
       /\ PreservesReport(IF phase = "shared" THEN published ELSE candidate)
       /\ EvidenceIsTruthful(IF phase = "shared" THEN published ELSE candidate)
       /\ RankPreserved(IF phase = "shared" THEN published ELSE candidate)
       /\ IdentifiersHidden(IF phase = "shared" THEN published ELSE candidate, PaidPolicy)
       /\ (IF phase = "shared" THEN published ELSE candidate).cost = [state |-> "available", value |-> 125])

UnsafePolicyRejected ==
  /\ (scenario = "adverse" /\ phase \in {"validating", "rejected"} =>
       /\ lastAcceptedPublished
       /\ policy \in UnsafePolicies
       /\ candidate = NoView
       /\ published = NoView)
  /\ (phase = "rejected" =>
       /\ (policy.removeCoverage \/ policy.removeSeverity)
       /\ candidate = NoView
       /\ published = NoView)

NoStaleOrPartialPublication ==
  scenario = "adverse" /\ phase \in {"validating", "rejected"} =>
    /\ lastAcceptedPublished
    /\ candidate = NoView
    /\ published = NoView

EmptyPolicyIsIdentity ==
  /\ EmptyView.accounts = PrivateReport.accounts
  /\ EmptyView.contacts = PrivateReport.contacts
  /\ EmptyView.resources = PrivateReport.resources
  /\ EmptyView.cost = [state |-> "omitted", value |-> 0]
  /\ (phase = "candidateReady" /\ scenario = "edge" =>
       /\ candidate = EmptyView
       /\ candidate.cost = [state |-> "omitted", value |-> 0])
  /\ (phase = "shared" /\ scenario = "edge" =>
       /\ published = EmptyView
       /\ published.cost = [state |-> "omitted", value |-> 0]
       /\ PreservesReport(published)
       /\ EvidenceIsTruthful(published)
       /\ RankPreserved(published))

PaidConsentPreserved ==
  /\ (phase = "candidateReady" /\ scenario = "paid" => candidate.cost = [state |-> "available", value |-> 125])
  /\ (phase = "shared" /\ scenario = "paid" => published.cost = [state |-> "available", value |-> 125])

Safety ==
  /\ phase \in PhaseDomain
  /\ scenario \in ScenarioDomain
  /\ policy \in PolicyDomain
  /\ candidate \in ViewDomain
  /\ published \in ViewDomain
  /\ lastAcceptedPublished \in BOOLEAN
  /\ ProjectionIsExact
  /\ SharePreservesMeaning
  /\ UnsafePolicyRejected
  /\ PaidConsentPreserved
  /\ NoStaleOrPartialPublication
  /\ EmptyPolicyIsIdentity

HappyOutcome ==
  /\ phase = "shared"
  /\ scenario = "happy"
  /\ published = AcceptedView
  /\ PreservesReport(published)
  /\ IdentifiersHidden(published, AcceptedPolicy)
  /\ EvidenceIsTruthful(published)
  /\ published.cost = [state |-> "omitted", value |-> 0]

FailureOutcome ==
  /\ phase = "rejected"
  /\ scenario = "adverse"
  /\ lastAcceptedPublished
  /\ policy \in UnsafePolicies
  /\ (policy.removeCoverage \/ policy.removeSeverity)
  /\ candidate = NoView
  /\ published = NoView

EdgeOutcome ==
  /\ phase = "shared"
  /\ scenario = "edge"
  /\ policy = EmptyPolicy
  /\ published = EmptyView
  /\ PreservesReport(published)

PaidOutcome ==
  /\ phase = "shared"
  /\ scenario = "paid"
  /\ policy = PaidPolicy
  /\ published = PaidView
  /\ RankPreserved(published)
  /\ published.cost = [state |-> "available", value |-> 125]
  /\ PreservesReport(published)

NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
NotReachedPaid == ~PaidOutcome
====
