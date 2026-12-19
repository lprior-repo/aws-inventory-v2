---- MODULE AssessmentAiv04 ----
EXTENDS FiniteSets, Naturals, Sequences

AccountA == "123456789012"
AccountB == "999999999999"
Accounts == {AccountA, AccountB}
Statuses == {"complete", "partial", "failed", "unobserved"}
CoverageValues == {"complete", "incomplete", "unobserved"}

Resource(account, region, id, kind) ==
    [account |-> account, region |-> region, id |-> id, kind |-> kind]
LocalNode == Resource(AccountA, "us-east-1", "shared-id", "instance")
LocalRegionalCollision == Resource(AccountA, "us-west-2", "shared-id", "instance")
LocalChild == Resource(AccountA, "us-west-2", "child", "volume")
ForeignCollision == Resource(AccountB, "us-east-1", "shared-id", "instance")
ForeignTarget == Resource(AccountB, "us-west-2", "remote-volume", "volume")
AmbiguousCandidateA == Resource(AccountA, "us-east-1", "candidate-a", "volume")
AmbiguousCandidateB == Resource(AccountA, "us-east-1", "candidate-b", "volume")
AllResources == {LocalNode, LocalRegionalCollision, LocalChild, ForeignCollision, ForeignTarget,
    AmbiguousCandidateA, AmbiguousCandidateB}

ReferenceTarget(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]
Edge(source, target, relation, provenance, evidence, resolved, candidates) ==
    [source |-> source, target |-> target, relation |-> relation,
     provenance |-> provenance, evidence |-> evidence, resolved |-> resolved,
     candidates |-> candidates]
CrossBoundaryEdge == Edge(LocalNode, ForeignTarget, "attaches", "reviewed-rule", "edge-1", TRUE, <<>>)
UnverifiedEdge == Edge(LocalNode, ReferenceTarget(AccountA, "us-east-1", "volume", "missing"), "references", "model", "edge-2", FALSE, <<>>)
AmbiguousSelector == ReferenceTarget(AccountA, "us-east-1", "volume", "candidate-a")
AmbiguousEdge == Edge(LocalNode, AmbiguousSelector, "references", "model", "edge-ambiguous", FALSE,
    <<AmbiguousCandidateA, AmbiguousCandidateB>>)
ForeignEdge == Edge(ForeignCollision, ForeignTarget, "attaches", "model", "edge-foreign", TRUE, <<>>)
AllEdges == {CrossBoundaryEdge, UnverifiedEdge, AmbiguousEdge, ForeignEdge}

ChildScope(account, region, service, operation, outcome) ==
    [account |-> account, region |-> region, service |-> service,
     operation |-> operation, outcome |-> outcome]
CompleteScope == ChildScope(AccountA, "us-east-1", "ec2", "DescribeInstances", "complete")
SecondRegionScope == ChildScope(AccountA, "us-west-2", "ec2", "DescribeInstances", "complete")
GlobalScope == ChildScope(AccountA, "global", "iam", "ListUsers", "complete")
PartialScope == ChildScope(AccountA, "us-east-1", "ec2", "DescribeVolumes", "partial")
ForeignScope == ChildScope(AccountB, "us-east-1", "ec2", "DescribeInstances", "failed")
AllScopes == {CompleteScope, SecondRegionScope, GlobalScope, PartialScope, ForeignScope}

Input(accountPresent, account, outcomeAccount, outcome, graphCoverage, resources, edges, scopes) ==
    [accountPresent |-> accountPresent, account |-> account, outcomeAccount |-> outcomeAccount,
     outcome |-> outcome, graphCoverage |-> graphCoverage, resources |-> resources,
     edges |-> edges, scopes |-> scopes]

InputComplete == Input(TRUE, AccountA, AccountA, "complete", "complete",
    <<LocalNode, LocalRegionalCollision, LocalChild, ForeignCollision, ForeignTarget>>,
    <<CrossBoundaryEdge, UnverifiedEdge, AmbiguousEdge, ForeignEdge>>,
    <<GlobalScope, CompleteScope, SecondRegionScope, ForeignScope>>)
InputIncomplete == Input(TRUE, AccountA, AccountA, "complete", "complete",
    <<LocalNode>>, <<UnverifiedEdge>>, <<PartialScope>>)
InputEmpty == Input(TRUE, AccountA, AccountA, "complete", "complete", <<>>, <<>>, <<>>)
InputUnobserved == Input(TRUE, AccountA, AccountA, "unobserved", "complete", <<>>, <<>>, <<>>)
InputMismatch == Input(TRUE, AccountA, AccountB, "complete", "complete", <<>>, <<>>, <<>>)
InputAbsent == Input(FALSE, AccountA, "absent", "unobserved", "complete", <<>>, <<>>, <<>>)
InputRecovery == Input(TRUE, AccountA, AccountA, "complete", "complete", <<>>, <<>>, <<>>)
Inputs == <<InputComplete, InputIncomplete, InputEmpty, InputUnobserved, InputMismatch, InputAbsent, InputRecovery>>

MaxResources == 7
MaxEdges == 4
MaxScopes == 5

InputsWithinBounds ==
    /\ \A n \in 1..Len(Inputs) : Len(Inputs[n].resources) <= MaxResources
    /\ \A n \in 1..Len(Inputs) : Len(Inputs[n].edges) <= MaxEdges
    /\ \A n \in 1..Len(Inputs) : Len(Inputs[n].scopes) <= MaxScopes

RECURSIVE FilterSeq(_, _, _)
FilterSeq(rows, account, field) ==
    IF Len(rows) = 0 THEN <<>>
    ELSE LET row == Head(rows)
             value == IF field = "account" THEN row.account ELSE row.source.account
         IN IF value = account
            THEN <<row>> \o FilterSeq(Tail(rows), account, field)
            ELSE FilterSeq(Tail(rows), account, field)

FilterResources(rows, account) == FilterSeq(rows, account, "account")
FilterEdges(rows, account) == FilterSeq(rows, account, "source")
FilterScopes(rows, account) == FilterSeq(rows, account, "account")

SeqSet(rows) == {rows[index] : index \in 1..Len(rows)}

AllChildScopesComplete(input) ==
    \A scope \in SeqSet(FilterScopes(input.scopes, input.account)) : scope.outcome = "complete"

HasGlobalAndRegionalScopes(input) ==
    LET scopes == SeqSet(FilterScopes(input.scopes, input.account))
    IN /\ \E scope \in scopes : scope.region = "global"
       /\ \E scope \in scopes : scope.region # "global"

CoverageFor(input) ==
    IF ~input.accountPresent \/ (input.accountPresent /\ input.outcome = "unobserved") THEN "unobserved"
    ELSE IF input.outcome = "complete" /\ input.graphCoverage = "complete"
            /\ AllChildScopesComplete(input)
         THEN "complete"
         ELSE "incomplete"

InputPublishes(input) ==
    input.accountPresent /\ input.outcomeAccount = input.account

ProjectionFor(input) ==
    [account |-> input.account,
     coverage |-> CoverageFor(input),
     resources |-> FilterResources(input.resources, input.account),
     edges |-> FilterEdges(input.edges, input.account),
     scopes |-> FilterScopes(input.scopes, input.account)]

NoPublication == [status |-> "empty"]
NotCalled == "not-called"
ExpectedRecord(n) ==
    LET input == Inputs[n]
        projection == ProjectionFor(input)
        mismatch == input.accountPresent /\ input.outcomeAccount # input.account
        result == IF ~input.accountPresent THEN "account-absent"
                  ELSE IF mismatch THEN "outcome-account-mismatch" ELSE "ok"
        published == input.accountPresent /\ ~mismatch
    IN [number |-> n,
        input |-> input,
        result |-> result,
        publication |-> IF published THEN projection ELSE NoPublication]

VARIABLES callNo, publication, result, history
vars == <<callNo, publication, result, history>>

Init ==
    /\ callNo = 0
    /\ publication = NoPublication
    /\ result = NotCalled
    /\ history = <<>>

Project(n) ==
    /\ n \in 1..7
    /\ callNo = n - 1
    /\ callNo' = n
    /\ publication' = ExpectedRecord(n).publication
    /\ result' = ExpectedRecord(n).result
    /\ history' = Append(history, ExpectedRecord(n))

Next ==
    \/ \E n \in 1..7 : Project(n)
    \/ (callNo = 7 /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ callNo \in 0..7
    /\ publication \in {NoPublication} \cup {ExpectedRecord(n).publication : n \in 1..7}
    /\ result \in {NotCalled, "ok", "account-absent", "outcome-account-mismatch"}
    /\ history \in Seq({ExpectedRecord(n) : n \in 1..7})
    /\ Len(history) <= 7

HistoryFaithful ==
    /\ Len(history) = callNo
    /\ \A n \in 1..callNo : history[n] = ExpectedRecord(n)
LatestCallPublished ==
    IF callNo = 0
    THEN publication = NoPublication /\ result = NotCalled
    ELSE publication = ExpectedRecord(callNo).publication /\ result = ExpectedRecord(callNo).result

ExactAccountMembership ==
    \A n \in 1..callNo :
        InputPublishes(history[n].input) =>
            LET snapshot == history[n].publication
            IN /\ \A i \in 1..Len(snapshot.resources) : snapshot.resources[i].account = snapshot.account
               /\ \A i \in 1..Len(snapshot.edges) : snapshot.edges[i].source.account = snapshot.account
               /\ \A i \in 1..Len(snapshot.scopes) : snapshot.scopes[i].account = snapshot.account

ResourceIdentityIncludesAccount ==
    LocalNode.id = ForeignCollision.id /\ LocalNode.account # ForeignCollision.account
    /\ LocalNode.region = ForeignCollision.region /\ LocalNode # ForeignCollision
    /\ LocalRegionalCollision.id = LocalNode.id
    /\ LocalRegionalCollision.account = LocalNode.account
    /\ LocalRegionalCollision.region # LocalNode.region
    /\ LocalRegionalCollision # LocalNode

AccountScopePreservesGlobalAndRegionalIdentity ==
    callNo >= 1 =>
        /\ history[1].publication.scopes = <<GlobalScope, CompleteScope, SecondRegionScope>>
        /\ HasGlobalAndRegionalScopes(history[1].input)
        /\ CompleteScope.service = SecondRegionScope.service
        /\ CompleteScope.operation = SecondRegionScope.operation
        /\ CompleteScope.region # SecondRegionScope.region
        /\ GlobalScope.region = "global"

CrossBoundaryRelationsRemainTyped ==
    callNo >= 1 =>
        \E edge \in SeqSet(history[1].publication.edges) :
            edge.source = LocalNode /\ edge.target = ForeignTarget
            /\ edge.relation = "attaches" /\ edge.provenance = "reviewed-rule"
            /\ edge.evidence = "edge-1" /\ edge.resolved

UnresolvedRelationsRemainExplicit ==
    callNo >= 1 =>
        \E edge \in SeqSet(history[1].publication.edges) : edge = UnverifiedEdge /\ ~edge.resolved

AmbiguousClaimRemainsNonAuthoritative ==
    callNo >= 1 =>
        \E edge \in SeqSet(history[1].publication.edges) :
            /\ edge = AmbiguousEdge
            /\ ~edge.resolved
            /\ edge.candidates = <<AmbiguousCandidateA, AmbiguousCandidateB>>
            /\ edge.target = AmbiguousSelector
            /\ edge.target.account = edge.source.account
            /\ edge.target.region = edge.source.region
            /\ edge.target.kind = AmbiguousCandidateA.kind
            /\ AmbiguousCandidateA.region = AmbiguousCandidateB.region
            /\ AmbiguousCandidateA.kind = AmbiguousCandidateB.kind
            /\ AmbiguousCandidateA \notin SeqSet(history[1].publication.resources)
            /\ AmbiguousCandidateB \notin SeqSet(history[1].publication.resources)

CoverageReflectsGraphAndChildScopes ==
    /\ \A n \in 1..callNo :
        InputPublishes(history[n].input) =>
            history[n].publication.coverage = CoverageFor(history[n].input)
    /\ callNo >= 1 => HasGlobalAndRegionalScopes(history[1].input)

IncompleteNeverImpliesAbsence ==
    callNo >= 2 =>
        /\ history[2].publication.coverage = "incomplete"
        /\ history[2].publication.resources = <<LocalNode>>
        /\ history[2].publication.resources # <<>>

NoForeignResourceLeakage ==
    callNo >= 1 =>
        /\ ForeignCollision \notin SeqSet(history[1].publication.resources)
        /\ ForeignTarget \notin SeqSet(history[1].publication.resources)
        /\ ForeignEdge \notin SeqSet(history[1].publication.edges)
        /\ ForeignScope \notin SeqSet(history[1].publication.scopes)

EmptyCompleteAccountIsNotAbsent ==
    callNo >= 3 =>
        /\ history[3].result = "ok"
        /\ history[3].publication.coverage = "complete"
        /\ history[3].publication.resources = <<>>
        /\ history[3].publication.edges = <<>>
        /\ history[3].publication.scopes = <<>>

UnobservedAccountRemainsObserved ==
    callNo >= 4 =>
        /\ history[4].result = "ok"
        /\ history[4].input.accountPresent
        /\ history[4].input.outcome = "unobserved"
        /\ history[4].publication.coverage = "unobserved"

MismatchedAccountOutcomeIsRejected ==
    callNo >= 5 =>
        /\ history[5].result = "outcome-account-mismatch"
        /\ history[5].publication = NoPublication
        /\ (callNo = 5 => publication = NoPublication)

AbsentAccountClearsPublication ==
    callNo >= 6 =>
        /\ history[6].result = "account-absent"
        /\ history[6].publication = NoPublication
        /\ (callNo = 6 => publication = NoPublication)

ReachedHappy ==
    callNo >= 1
    /\ history[1].publication.coverage = "complete"
    /\ history[1].publication.resources = <<LocalNode, LocalRegionalCollision, LocalChild>>
    /\ Len(history[1].publication.edges) = 3
ReachedAdverse ==
    callNo >= 2
    /\ history[2].publication.coverage = "incomplete"
    /\ history[2].input.graphCoverage = "complete"
    /\ history[2].input.scopes = <<PartialScope>>
ReachedRecovery ==
    callNo >= 7
    /\ history[5].result = "outcome-account-mismatch"
    /\ history[5].publication = NoPublication
    /\ history[6].result = "account-absent"
    /\ history[6].publication = NoPublication
    /\ history[7].result = "ok"
    /\ history[7].publication.coverage = "complete"
    /\ publication = history[7].publication

NotReachedRecovery == ~ReachedRecovery

ReachedBoundary == EmptyCompleteAccountIsNotAbsent /\ UnobservedAccountRemainsObserved
    /\ MismatchedAccountOutcomeIsRejected /\ AbsentAccountClearsPublication /\ ReachedRecovery

NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary

====
