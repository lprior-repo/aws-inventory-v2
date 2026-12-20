---- MODULE AssessmentAiv02 ----
EXTENDS FiniteSets, Naturals

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary"}
Accounts == {"account-a", "account-b"}
Organizations == {"org-a", "org-b", "org-empty"}
ResolvedOwner(account) == IF account = "account-a" THEN "org-a" ELSE "org-b"

VARIABLES phase, visibleAssigned, visibleUnassigned, visibleOrganizations,
          snapshotOrganizations, pendingOrganizations, pendingSnapshotOrganizations, attempt
vars == <<phase, visibleAssigned, visibleUnassigned, visibleOrganizations,
          snapshotOrganizations, pendingOrganizations, pendingSnapshotOrganizations, attempt>>

PositiveOrganizationCounts ==
    phase = "accepted" =>
        \A organization \in {"org-a", "org-b"} :
            organization \in visibleOrganizations =>
                Cardinality({account \in Accounts : <<account, organization>> \in visibleAssigned}) > 0
MemberConservation ==
    phase \in {"idle", "boundary"} \/
        Cardinality(visibleAssigned) + Cardinality(visibleUnassigned) = Cardinality(Accounts)
TypeOK ==
    /\ phase \in {"idle", "accepted", "rejected", "boundary"}
    /\ visibleAssigned \in SUBSET (Accounts \X Organizations)
    /\ visibleUnassigned \subseteq Accounts
    /\ visibleOrganizations \subseteq Organizations
    /\ snapshotOrganizations \subseteq Organizations
    /\ pendingOrganizations \subseteq Organizations
    /\ pendingSnapshotOrganizations \subseteq Organizations
    /\ attempt \in 0..2

Init ==
    /\ phase = "idle"
    /\ visibleAssigned = {}
    /\ visibleUnassigned = {}
    /\ visibleOrganizations = {}
    /\ snapshotOrganizations = {}
    /\ pendingOrganizations = {}
    /\ pendingSnapshotOrganizations = {}
    /\ attempt = 0

Accept ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ Scenario = "happy"
    /\ visibleAssigned' = {<<account, ResolvedOwner(account)>> : account \in Accounts}
    /\ visibleUnassigned' = {}
    /\ visibleOrganizations' = {"org-a", "org-b"}
    /\ snapshotOrganizations' = {"org-a", "org-b"}
    /\ pendingOrganizations' = {}
    /\ pendingSnapshotOrganizations' = {}
    /\ phase' = "accepted"
    /\ attempt' = 1

AcceptBeforeReject ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ Scenario = "adverse"
    /\ visibleAssigned' = {<<account, ResolvedOwner(account)>> : account \in Accounts}
    /\ visibleUnassigned' = {}
    /\ visibleOrganizations' = {"org-a", "org-b"}
    /\ snapshotOrganizations' = {"org-a", "org-b"}
    /\ pendingOrganizations' = {"org-a", "org-b"}
    /\ pendingSnapshotOrganizations' = {}
    /\ phase' = "accepted"
    /\ attempt' = 1

RejectUnresolvedOwner ==
    /\ phase = "accepted"
    /\ Scenario = "adverse"
    /\ attempt = 1
    /\ pendingOrganizations = {"org-a", "org-b"}
    /\ pendingSnapshotOrganizations = {}
    /\ visibleOrganizations = {"org-a", "org-b"}
    /\ ~(visibleOrganizations \subseteq pendingSnapshotOrganizations)
    /\ visibleAssigned' = {}
    /\ visibleUnassigned' = Accounts
    /\ visibleOrganizations' = {"org-a", "org-b"}
    /\ snapshotOrganizations' = {"org-a", "org-b"}
    /\ pendingOrganizations' = {}
    /\ pendingSnapshotOrganizations' = {}
    /\ phase' = "rejected"
    /\ attempt' = 2

ObservePresentEmptyOrganization ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ Scenario = "boundary"
    /\ visibleAssigned' = {}
    /\ visibleUnassigned' = {}
    /\ visibleOrganizations' = {"org-empty"}
    /\ snapshotOrganizations' = {"org-empty"}
    /\ pendingOrganizations' = {}
    /\ pendingSnapshotOrganizations' = {}
    /\ phase' = "boundary"
    /\ attempt' = 1

Next == Accept \/ AcceptBeforeReject \/ RejectUnresolvedOwner \/ ObservePresentEmptyOrganization
Spec == Init /\ [][Next]_vars

ExactlyOnceResolved ==
    \A account \in Accounts :
        Cardinality({pair \in visibleAssigned : pair[1] = account}) =
            IF account = "account-a" \/ account = "account-b" THEN
                IF phase = "accepted" THEN 1 ELSE 0
            ELSE 0
AssignedOwnerMatchesEvidence ==
    \A pair \in visibleAssigned : pair[2] = ResolvedOwner(pair[1])
NoStalePublicationAfterRejection ==
    phase = "rejected" =>
        /\ visibleAssigned = {}
        /\ visibleUnassigned = Accounts
        /\ visibleOrganizations = snapshotOrganizations
        /\ \A organization \in visibleOrganizations :
            Cardinality({account \in Accounts : <<account, organization>> \in visibleAssigned}) = 0
RecoveryIsFresh ==
    phase = "rejected" => attempt = 2
VisibleOrganizationsAreSnapshotEvidence == visibleOrganizations \subseteq snapshotOrganizations
EmptyOrganizationBoundary == phase = "boundary" => visibleOrganizations = {"org-empty"}
TypeSafety == TypeOK
ReachableHappy == phase = "accepted" /\ visibleAssigned = {<<account, ResolvedOwner(account)>> : account \in Accounts}
ReachableAdverse ==
    /\ phase = "rejected"
    /\ visibleAssigned = {}
    /\ visibleUnassigned = Accounts
    /\ visibleOrganizations = {"org-a", "org-b"}
    /\ attempt = 2
ReachableBoundary == phase = "boundary" /\ "org-empty" \in visibleOrganizations
NotReachedHappy == phase # "accepted"
NotReachedAdverse == phase # "rejected"
NotReachedBoundary == phase # "boundary"

=============================================================================
