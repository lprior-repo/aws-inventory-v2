---- MODULE AssessmentAii12 ----
EXTENDS Naturals, Sequences

VARIABLES callResults, revision, kind, fault, candidateKind
vars == <<callResults, revision, kind, fault, candidateKind>>

Path == "stacks/network.yaml"
Declaration == [id |-> "vpc-1", resource |-> "network"]
Kinds == {"CloudFormation", "Cdk", "Terraform", "OpenTofu", "Pulumi"}

Rev40First == "3f9c2a1b8d4e6f0a2c5b7d9e1f3a5c7b9d0e2f4a"
Rev40Second == "7b1e3d5f9a0c2e4b6d8f0a2c4e6b8d0f2a4c6e8b"
Rev64First == "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde0"
Rev64Second == "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde1"
Revisions == {Rev40First, Rev40Second, Rev64First, Rev64Second}

Faults == {"absent", "wrong-path", "basename-only", "name-only",
          "wrong-kind", "wrong-revision", "wrong-repository"}
RepoCapture == "https://example.com/infra"
RepoOther == "https://example.com/fork"
MaxAttempts == 4

Other(r) ==
    CASE r = Rev40First -> Rev40Second
      [] r = Rev40Second -> Rev40First
      [] r = Rev64First -> Rev64Second
      [] r = Rev64Second -> Rev64First

AdverseKinds(expected, faultClass) ==
    IF faultClass = "wrong-kind" THEN Kinds \ {expected} ELSE {expected}

RevisionAt(n) == IF n >= 3 THEN Other(revision) ELSE revision

CaptureKey(n) == [repository |-> RepoCapture,
                  revision |-> RevisionAt(n),
                  path |-> Path,
                  kind |-> kind]

ParsedProvenance(n) ==
    [present |-> TRUE,
     repository |-> RepoCapture,
     revision |-> RevisionAt(n),
     path |-> Path,
     kind |-> kind]

NegativeProvenance(s) ==
    CASE fault = "absent" -> [s EXCEPT !.present = FALSE]
      [] fault = "wrong-path" -> [s EXCEPT !.path = "stacks/network.yml"]
      [] fault = "basename-only" -> [s EXCEPT !.path = "network.yaml"]
      [] fault = "name-only" -> [s EXCEPT !.path = Declaration.resource]
      [] fault = "wrong-kind" -> [s EXCEPT !.kind = candidateKind]
      [] fault = "wrong-revision" -> [s EXCEPT !.revision = revision]
      [] fault = "wrong-repository" -> [s EXCEPT !.repository = RepoOther]

Supplied(n) ==
    IF n = 3
    THEN NegativeProvenance(ParsedProvenance(3))
    ELSE ParsedProvenance(n)

ExactCapture(n) ==
    LET expected == CaptureKey(n)
        supplied == Supplied(n)
    IN /\ supplied.present
       /\ supplied.repository = expected.repository
       /\ supplied.revision = expected.revision
       /\ supplied.path = expected.path
       /\ supplied.kind = expected.kind

Associate(declaration, expected, supplied) ==
    IF (supplied.present
        /\ supplied.repository = expected.repository
        /\ supplied.revision = expected.revision
        /\ supplied.path = expected.path
        /\ supplied.kind = expected.kind)
    THEN [variant |-> "SourceLinked",
          declaration |-> declaration,
          source |-> <<expected.repository, expected.revision, expected.path>>,
          kind |-> expected.kind]
    ELSE [variant |-> "SourceUnknown",
          declaration |-> declaration,
          artifact |-> expected.path]

OracleLinked(r) ==
    [variant |-> "SourceLinked",
     declaration |-> Declaration,
     source |-> <<RepoCapture, r, Path>>,
     kind |-> kind]

OracleUnknown ==
    [variant |-> "SourceUnknown",
     declaration |-> Declaration,
     artifact |-> Path]

OracleOutcome(n) ==
    CASE n = 3 -> OracleUnknown
      [] n = 4 -> OracleLinked(Other(revision))
      [] OTHER -> OracleLinked(revision)

OracleSequence ==
    <<OracleOutcome(1), OracleOutcome(2), OracleOutcome(3), OracleOutcome(4)>>

ModeledLinkIffExactCapture ==
    \A i \in 1..Len(callResults) :
        (callResults[i].variant = "SourceLinked") <=> ExactCapture(i)

MatchesModeledOutcomes ==
    \A i \in 1..Len(callResults) : callResults[i] = OracleOutcome(i)

AdverseNearMissInput ==
    LET key == CaptureKey(3)
        given == Supplied(3)
    IN
    /\ (fault = "absent"
        => /\ ~given.present
           /\ given.repository = key.repository
           /\ given.revision = key.revision
           /\ given.path = key.path
           /\ given.kind = key.kind)
    /\ (fault \in {"wrong-path", "basename-only", "name-only"}
        => /\ given.present
           /\ given.repository = key.repository
           /\ given.revision = key.revision
           /\ given.kind = key.kind
           /\ given.path # key.path)
    /\ (fault = "wrong-kind"
        => /\ given.present
           /\ given.repository = key.repository
           /\ given.revision = key.revision
           /\ given.path = key.path
           /\ key.kind = kind
           /\ given.kind = candidateKind
           /\ given.kind # key.kind)
    /\ (fault = "wrong-revision"
        => /\ given.present
           /\ given.repository = key.repository
           /\ given.path = key.path
           /\ given.kind = key.kind
           /\ given.revision = revision
           /\ key.revision # given.revision)
    /\ (fault = "wrong-repository"
        => /\ given.present
           /\ given.revision = key.revision
           /\ given.path = key.path
           /\ given.kind = key.kind
           /\ given.repository # key.repository)

Safety ==
    /\ ModeledLinkIffExactCapture
    /\ MatchesModeledOutcomes
    /\ AdverseNearMissInput

TypeOK ==
    /\ revision \in Revisions
    /\ kind \in Kinds
    /\ fault \in Faults
    /\ candidateKind \in Kinds
    /\ Len(callResults) \in 0..MaxAttempts
    /\ \A i \in 1..Len(callResults) :
           callResults[i].variant \in {"SourceLinked", "SourceUnknown"}

Init ==
    /\ callResults = <<>>
    /\ revision \in Revisions
    /\ kind \in Kinds
    /\ fault \in Faults
    /\ candidateKind \in AdverseKinds(kind, fault)

Attempt ==
    /\ Len(callResults) < MaxAttempts
    /\ LET n == Len(callResults) + 1
       IN callResults' = Append(callResults,
              Associate(Declaration, CaptureKey(n), Supplied(n)))
    /\ UNCHANGED <<revision, kind, fault, candidateKind>>

Idle ==
    /\ Len(callResults) = MaxAttempts
    /\ UNCHANGED vars

Next == Attempt \/ Idle

Spec == Init /\ [][Next]_vars /\ WF_vars(Attempt)

Completes == (Len(callResults) < MaxAttempts) ~> (Len(callResults) = MaxAttempts)

ObservesAll ==
    <>[](Len(callResults) = MaxAttempts /\ callResults = OracleSequence)

CallHistoryOnlyAppends ==
    [][ /\ Len(callResults') = Len(callResults) + 1
        /\ \A i \in 1..Len(callResults) : callResults'[i] = callResults[i] ]_vars

Happy ==
    /\ Len(callResults) = 2
    /\ callResults[1] = OracleLinked(revision)
    /\ callResults[2] = callResults[1]

Failure ==
    /\ Len(callResults) = 3
    /\ fault = "wrong-revision"
    /\ AdverseNearMissInput
    /\ callResults[1] = OracleLinked(revision)
    /\ callResults[2] = callResults[1]
    /\ callResults[3] = OracleUnknown

Edge ==
    /\ Len(callResults) = MaxAttempts
    /\ revision \in {Rev64First, Rev64Second}
    /\ fault = "wrong-revision"
    /\ AdverseNearMissInput
    /\ callResults = OracleSequence
    /\ callResults[1].source[2] # callResults[4].source[2]

NotReachedHappy == ~Happy
NotReachedFailure == ~Failure
NotReachedEdge == ~Edge
====
