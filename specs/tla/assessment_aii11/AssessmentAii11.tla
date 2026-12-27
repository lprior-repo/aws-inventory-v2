---- MODULE AssessmentAii11 ----
EXTENDS Naturals, Sequences, FiniteSets

VARIABLES seed, input, attempt, phase, visible, history, reason, comparison
vars == <<seed, input, attempt, phase, visible, history, reason, comparison>>

Sha40 == "abcdef0123456789abcdef0123456789abcdef01"
Sha64 == "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
Neighbor64 == "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdee"
Sha39 == "abcdef0123456789abcdef0123456789abcdef0"
Sha41 == "abcdef0123456789abcdef0123456789abcdef012"
Sha63 == "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde"
Sha65 == "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0"
Sha40G == "abcdef0123456789abcdef0123456789abcdef0g"
Sha64Upper == "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF"
Null40 == "0000000000000000000000000000000000000000"
Null64 == "0000000000000000000000000000000000000000000000000000000000000000"

PrecomposedRepo == "https://h/café"
AsciiLookalikeRepo == "https://h/cafe"
EncodedRepo == "https://h/caf%C3%A9"
SubDelimRepo == "https://h/org/repo+name"
CaseRepo == "https://h.example:8443/Org/Repo"
FoldedRepo == "https://h.example:8443/org/repo"
UpperPath == "Infra/Stack.YAML"
LowerPath == "infra/stack.yaml"

Repositories == {"https://h/r", "ssh://h/r", SubDelimRepo, CaseRepo,
                 PrecomposedRepo, AsciiLookalikeRepo}
Revisions == {Sha40, Sha64, Neighbor64}
Paths == {"main.tf", LowerPath}
Kinds == {"Terraform", "OpenTofu", "CloudFormation", "Cdk", "Pulumi"}

RepoBadAxes ==
  [ empty    |-> {""},
    scheme   |-> {"http://h/r", "ftp://h/r"},
    userinfo |-> {"ssh://u@h/r"},
    host     |-> {"https://-h/r", "https://h..r/x"},
    port     |-> {"https://h:0/r", "https://h:65536/r"},
    query    |-> {"https://h/r?q", "https://h/r#f"},
    symbol   |-> {"https://h/org/repo|bad", "https://h/org/<repo>",
                  "https://h/org/repo>", "https://h/org/[repo]",
                  "https://h/org/repo]", "https://h/org/repo`bad",
                  "https://h/org/repo^bad", "https://h/org/repo{bad}",
                  "https://h/org/repo}bad", "https://h/org/repo%bad",
                  "https://h/org/repo bad", EncodedRepo},
    segment  |-> {"https://h/a//b", "https://h/a/../b"} ]

RevBadAxes ==
  [ empty   |-> {""},
    form    |-> {"HEAD", "main"},
    length  |-> {Sha39, Sha41, Sha63, Sha65},
    symbol  |-> {Sha40G, Sha64Upper},
    nullid  |-> {Null40, Null64} ]

PathBadAxes ==
  [ empty   |-> {""},
    dot     |-> {".", ".."},
    segment |-> {"a//b", "a/../b", "/abs", "a/", "a/./b"},
    symbol  |-> {"%2e"} ]

AxisValues(axes) == UNION {axes[f] : f \in DOMAIN axes}
BadRepo == AxisValues(RepoBadAxes)
BadRev == AxisValues(RevBadAxes)
BadPath == AxisValues(PathBadAxes)

Valid == [repo : Repositories, rev : Revisions, path : Paths, kind : Kinds]

Key(s) == <<s.repo, s.rev, s.path>>
Linked(s) == [status |-> "linked", source |-> Key(s), kind |-> s.kind]
NoKey == <<"", "", "">>
NoSource == [status |-> "unknown", source |-> NoKey, kind |-> "none"]
UnknownFor(expected) == [NoSource EXCEPT !.source[3] = expected.path]
Associate(expected, parsed) ==
  IF Key(expected) = Key(parsed) /\ expected.kind = parsed.kind
  THEN Linked(parsed) ELSE UnknownFor(expected)
SuccessOutcome(s) == [parser |-> "ok", association |-> Associate(s, s)]
FailureOutcome(stage) ==
  [parser |-> "error", reason |-> stage, association |-> UnknownFor(seed),
   error |-> CASE stage = "repository" ->
                    IF input.repo = "" THEN "IncompleteRepository" ELSE "InvalidRepository"
               [] stage = "revision" ->
                    IF input.rev = "" THEN "IncompleteRevision" ELSE "InvalidRevision"
               [] OTHER -> "InvalidArtifactPath"]

StageOf(s) == IF s.repo \in BadRepo THEN "repository"
              ELSE IF s.rev \in BadRev THEN "revision"
              ELSE "path"

DiffCount(s, t) == (IF s.repo # t.repo THEN 1 ELSE 0)
                 + (IF s.rev # t.rev THEN 1 ELSE 0)
                 + (IF s.path # t.path THEN 1 ELSE 0)
                 + (IF s.kind # t.kind THEN 1 ELSE 0)

Failures(s) == {[s EXCEPT !.repo = r] : r \in BadRepo}
           \cup {[s EXCEPT !.rev = v] : v \in BadRev}
           \cup {[s EXCEPT !.path = p] : p \in BadPath}

RepoSymbolWitnesses == RepoBadAxes["symbol"]
RevSymbolWitnesses == RevBadAxes["symbol"]
ShapeWitnesses == RevBadAxes["length"] \cup RevBadAxes["nullid"]
RepoFailureWitness(s) == {[s EXCEPT !.repo = r] : r \in RepoSymbolWitnesses}
RevisionFailureWitness(s) == {[s EXCEPT !.rev = v] : v \in RevSymbolWitnesses \cup ShapeWitnesses}
AdverseWitness(s) == RepoFailureWitness(s) \cup RevisionFailureWitness(s)

Accepted == phase = "published"
Rejected == phase = "rejected"
PreAdmission == phase \in {"repository", "revision", "path", "admitted"}

Init == /\ seed \in Valid /\ input = seed /\ attempt = 1 /\ phase = "repository"
        /\ visible = NoSource /\ history = <<>> /\ reason = "none"
        /\ comparison = <<>>

Check(stage, ok, next) ==
  /\ phase = stage
  /\ visible = NoSource
  /\ phase' = IF ok THEN next ELSE "rejected"
  /\ reason' = IF ok THEN "none" ELSE stage
  /\ history' = IF ok THEN history ELSE Append(history, FailureOutcome(stage))
  /\ UNCHANGED <<seed, input, attempt, visible, comparison>>

Publish ==
  /\ phase = "admitted"
  /\ visible = NoSource
  /\ phase' = "published"
  /\ visible' = Associate(seed, input)
  /\ history' = Append(history, SuccessOutcome(input))
  /\ UNCHANGED <<seed, input, attempt, reason, comparison>>

Compare ==
  /\ Accepted /\ attempt = 2 /\ comparison = <<>>
  /\ \E expected \in Valid :
      /\ DiffCount(expected, input) <= 1
      /\ comparison' = <<expected, Associate(expected, input)>>
  /\ UNCHANGED <<seed, input, attempt, phase, visible, history, reason>>

Retry ==
  /\ phase = "published"
  /\ attempt < 3
  /\ (attempt = 1 \/ comparison # <<>>)
  /\ comparison' = <<>>
  /\ attempt' = attempt + 1
  /\ phase' = "repository"
  /\ visible' = NoSource
  /\ input' \in (IF attempt = 1 THEN {seed} ELSE Failures(seed))
  /\ UNCHANGED <<seed, history, reason>>

Advancing == Check("repository", input.repo \notin BadRepo, "revision")
          \/ Check("revision", input.rev \notin BadRev, "path")
          \/ Check("path", input.path \notin BadPath, "admitted")
          \/ Publish
          \/ Compare
          \/ Retry

Next == Advancing \/ (Rejected /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars /\ WF_vars(Advancing)

AxisCoverage ==
  /\ \A f \in DOMAIN RepoBadAxes : RepoBadAxes[f] \cap Repositories = {}
  /\ \A f \in DOMAIN RepoBadAxes : RepoBadAxes[f] \subseteq Repositories \cup BadRepo
  /\ \A f \in DOMAIN RevBadAxes : RevBadAxes[f] \cap Revisions = {}
  /\ \A f \in DOMAIN RevBadAxes : RevBadAxes[f] \subseteq Revisions \cup BadRev
  /\ \A f \in DOMAIN PathBadAxes : PathBadAxes[f] \cap Paths = {}
  /\ \A f \in DOMAIN PathBadAxes : PathBadAxes[f] \subseteq Paths \cup BadPath

DistinctKeys ==
  /\ Cardinality({s.repo : s \in Valid}) = Cardinality(Repositories)
  /\ Cardinality({s.rev : s \in Valid}) = Cardinality(Revisions)
  /\ Cardinality({s.path : s \in Valid}) = Cardinality(Paths)
  /\ Cardinality({Key(s) : s \in Valid})
       = Cardinality(Repositories) * Cardinality(Revisions) * Cardinality(Paths)

TypeOK ==
  /\ seed \in Valid
  /\ input.repo \in Repositories \cup BadRepo
  /\ input.rev \in Revisions \cup BadRev
  /\ input.path \in Paths \cup BadPath
  /\ input.kind \in Kinds
  /\ attempt \in 1..3
  /\ phase \in {"repository", "revision", "path", "admitted", "published", "rejected"}
  /\ reason \in {"none", "repository", "revision", "path"}
  /\ visible.status \in {"linked", "unknown"}
  /\ Len(visible.source) = 3
  /\ Len(history) <= 3
  /\ \A i \in 1..Len(history) :
       (history[i] = SuccessOutcome(seed)
        \/ history[i] \in {FailureOutcome("repository"),
                            FailureOutcome("revision"),
                            FailureOutcome("path")})

VerbatimIdentity ==
  /\ (Accepted /\ input.repo = PrecomposedRepo => visible.source[1] = PrecomposedRepo)
  /\ (Accepted /\ input.repo = AsciiLookalikeRepo => visible.source[1] = AsciiLookalikeRepo)
  /\ (Accepted /\ input.repo = SubDelimRepo => visible.source[1] = SubDelimRepo)
  /\ (Accepted /\ input.repo = CaseRepo => visible.source[1] = CaseRepo)
  /\ (Accepted /\ input.rev = Sha64 => visible.source[2] = Sha64)
  /\ (Accepted /\ input.path = LowerPath => visible.source[3] = LowerPath)
  /\ (Accepted => visible.source[1] # EncodedRepo)
  /\ (Accepted /\ input.repo = PrecomposedRepo => visible.source[1] # AsciiLookalikeRepo)
  /\ (Accepted /\ input.repo = CaseRepo => visible.source[1] # FoldedRepo)
  /\ (Accepted /\ input.path = LowerPath => visible.source[3] # UpperPath)
  /\ (Accepted => visible.kind = input.kind)
  /\ \A i \in 1..Len(history) :
       (history[i] = SuccessOutcome(seed) =>
          history[i].association.source[1] # EncodedRepo)

RejectionNamesAxis ==
  /\ (Rejected /\ reason = "repository") =>
       (input.repo \in BadRepo /\ input.rev = seed.rev /\ input.path = seed.path)
  /\ (Rejected /\ reason = "revision") =>
       (input.rev \in BadRev /\ input.repo = seed.repo /\ input.path = seed.path)
  /\ (Rejected /\ reason = "path") =>
       (input.path \in BadPath /\ input.repo = seed.repo /\ input.rev = seed.rev)

UnknownAt(result, path) ==
  /\ result.status = "unknown"
  /\ result.source = <<"", "", path>>
  /\ result.kind = "none"

ProvenanceSafety ==
  /\ (comparison # <<>> =>
        /\ Accepted /\ attempt = 2 /\ Len(comparison) = 2
        /\ comparison[1] \in Valid
        /\ IF comparison[1] = input
           THEN comparison[2] = Linked(input)
           ELSE UnknownAt(comparison[2], comparison[1].path))
  /\ (attempt <= 2) => input = seed
  /\ (attempt = 3) => (input \in Failures(seed) /\ DiffCount(input, seed) = 1)
  /\ PreAdmission => (visible = NoSource /\ reason = "none")
  /\ Accepted => (input \in Valid /\ visible = Linked(input) /\ reason = "none")
  /\ Rejected => (input \notin Valid /\ visible = NoSource
                  /\ reason = StageOf(input)
                  /\ reason \in {"repository", "revision", "path"})
  /\ RejectionNamesAxis
  /\ (PreAdmission => Len(history) = attempt - 1)
  /\ ((Accepted \/ Rejected) => Len(history) = attempt)
  /\ \A i \in 1..(attempt - 1) : history[i] = SuccessOutcome(seed)
  /\ (Accepted => history[attempt] = SuccessOutcome(input))
  /\ (Rejected => history[attempt] = FailureOutcome(reason)
                  /\ UnknownAt(history[attempt].association, seed.path))

NoStalePublication ==
  /\ (Accepted <=> (visible # NoSource))
  /\ ((visible = NoSource) \/ (visible = Linked(input)))
  /\ ((visible # NoSource) =>
        (visible.source[1] \in Repositories /\ visible.source[2] \in Revisions
         /\ visible.source[3] \in Paths /\ visible.kind \in Kinds))
  /\ \A i \in 1..Len(history) :
       history[i] = SuccessOutcome(seed)
       \/ history[i] \in {FailureOutcome("repository"),
                           FailureOutcome("revision"),
                           FailureOutcome("path")}

RepeatPreserved ==
  (attempt = 2 /\ Accepted) =>
     (input = seed /\ Len(history) = 2
      /\ history[1] = SuccessOutcome(seed) /\ history[2] = SuccessOutcome(seed)
      /\ history[1].association = visible /\ history[2].association = visible)

EventuallyDecided == <>(Accepted \/ Rejected)

RepeatEventually == []((Accepted /\ attempt = 1) => <>(Accepted /\ attempt = 2))

AdverseSettles == []((Accepted /\ attempt = 2) => <>Rejected)

ReachedHappy ==
  /\ attempt = 2 /\ Accepted /\ input = seed /\ reason = "none"
  /\ seed.rev = Sha40
  /\ visible = Linked(seed)
  /\ Len(history) = 2
  /\ history[1] = SuccessOutcome(seed) /\ history[2] = SuccessOutcome(seed)
  /\ history[1].parser = "ok" /\ history[2].parser = "ok"
  /\ history[1].association = visible /\ history[2].association = visible

ReachedFailure ==
  /\ attempt = 3 /\ Rejected
  /\ Len(history) = 3
  /\ history[1] = SuccessOutcome(seed) /\ history[2] = SuccessOutcome(seed)
  /\ history[3] = FailureOutcome(reason)
  /\ history[3].parser = "error" /\ UnknownAt(history[3].association, seed.path)
  /\ visible = NoSource
  /\ input \notin Valid
  /\ DiffCount(input, seed) = 1
  /\ reason = StageOf(input)
  /\ ((reason = "repository" /\ input \in RepoFailureWitness(seed))
     \/ (reason = "revision" /\ input \in RevisionFailureWitness(seed)))

ReachedRepositoryFailure(value) ==
  /\ attempt = 3 /\ Rejected
  /\ input = [seed EXCEPT !.repo = value]
  /\ reason = "repository"
  /\ Len(history) = 3
  /\ history[1] = SuccessOutcome(seed) /\ history[2] = SuccessOutcome(seed)
  /\ history[3] = FailureOutcome("repository")
  /\ visible = NoSource

ReachedRevisionFailure(value) ==
  /\ attempt = 3 /\ Rejected
  /\ input = [seed EXCEPT !.rev = value]
  /\ reason = "revision"
  /\ Len(history) = 3
  /\ history[1] = SuccessOutcome(seed) /\ history[2] = SuccessOutcome(seed)
  /\ history[3] = FailureOutcome("revision")
  /\ visible = NoSource

ReachedRepoEmpty == ReachedRepositoryFailure("") /\ history[3].error = "IncompleteRepository"
ReachedRepoMalformed == ReachedRepositoryFailure("http://h/r") /\ history[3].error = "InvalidRepository"
ReachedRevisionEmpty == ReachedRevisionFailure("") /\ history[3].error = "IncompleteRevision"
ReachedRevisionMalformed == ReachedRevisionFailure("HEAD") /\ history[3].error = "InvalidRevision"

ReachedEdge ==
  /\ attempt = 2 /\ Accepted /\ input = seed
  /\ Len(history) = 2
  /\ seed.rev = Sha64
  /\ visible = Linked(seed)
  /\ visible.source = <<seed.repo, Sha64, seed.path>>
  /\ history[1] = SuccessOutcome(seed)
  /\ history[2] = SuccessOutcome(seed)
  /\ history[1].parser = "ok" /\ history[2].parser = "ok"
  /\ history[1].association.source = <<seed.repo, Sha64, seed.path>>
  /\ history[2].association.source = <<seed.repo, Sha64, seed.path>>
  /\ visible.kind = seed.kind

ReachedMismatch ==
  /\ Accepted /\ attempt = 2 /\ input.rev = Neighbor64
  /\ visible.source = <<input.repo, Neighbor64, input.path>>
  /\ Len(comparison) = 2
  /\ comparison[1] = [input EXCEPT !.rev = Sha64]
  /\ UnknownAt(comparison[2], input.path)
  /\ history[2].parser = "ok"

ReachedPathMismatch ==
  /\ Accepted /\ attempt = 2 /\ input.path = "main.tf"
  /\ Len(comparison) = 2
  /\ comparison[1] = [input EXCEPT !.path = LowerPath]
  /\ comparison[2].status = "unknown"
  /\ comparison[2].source = <<"", "", "infra/stack.yaml">>
  /\ comparison[2].kind = "none"
  /\ visible.source[3] = "main.tf"
NotReachedPathMismatch == ~ReachedPathMismatch
NotReachedMismatch == ~ReachedMismatch
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRepoEmpty == ~ReachedRepoEmpty
NotReachedRepoMalformed == ~ReachedRepoMalformed
NotReachedRevisionEmpty == ~ReachedRevisionEmpty
NotReachedRevisionMalformed == ~ReachedRevisionMalformed
====
