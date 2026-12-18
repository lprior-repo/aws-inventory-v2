---- MODULE AssessmentAis16 ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS NoPublication, InputRecordHashValue, DifferentInputHashValue

ResourcePath == <<1>>
NamePath == <<1, "name">>
StatePath == <<1, "state">>
ImagePath == <<1, "image">>
Paths == {ResourcePath, NamePath, StatePath, ImagePath}

BaseFields == {
  [path |-> NamePath, value |-> "worker"],
  [path |-> StatePath, value |-> "listed"]
}
DetailFields == {
  [path |-> ImagePath, value |-> "ami-0123456789abcdef0"],
  [path |-> StatePath, value |-> "running"]
}
UnauthorizedFields == {
  [path |-> StatePath, value |-> "terminated"]
}

SharedInputRecordHash == InputRecordHashValue

Base ==
  [id |-> "hR",
   key |-> "k1",
   source |-> "ec2:list-instances",
   fields |-> BaseFields,
   exclusions |-> {},
   recordHash |-> SharedInputRecordHash,
   grantHash |-> SharedInputRecordHash,
   tag |-> "t1",
   authority |-> "owner",
   grantAuthority |-> "owner",
   grantSource |-> "ec2:list-instances",
   grantPaths |-> {ResourcePath},
   precedence |-> 2,
   grantPrecedence |-> 2,
   scope |-> "public",
   edge |-> "normal",
   retired |-> FALSE,
   durable |-> TRUE]

Detail ==
   [id |-> "hR",
   key |-> "k1",
   source |-> "ec2:describe-instances",
   fields |-> DetailFields,
   exclusions |-> {NamePath},
   recordHash |-> SharedInputRecordHash,
   grantHash |-> SharedInputRecordHash,
   tag |-> "t2",
   authority |-> "owner",
   grantAuthority |-> "owner",
   grantSource |-> "ec2:describe-instances",
   grantPaths |-> {ResourcePath},
   precedence |-> 8,
   grantPrecedence |-> 8,
   scope |-> "public",
   edge |-> "normal",
   retired |-> FALSE,
   durable |-> TRUE]

Unauthorized ==
   [id |-> "hR",
   key |-> "k1",
   source |-> "ec2:describe-instance-status",
   fields |-> UnauthorizedFields,
   exclusions |-> {},
   recordHash |-> SharedInputRecordHash,
   grantHash |-> SharedInputRecordHash,
   tag |-> "t9",
   authority |-> "guest",
   grantAuthority |-> "guest",
   grantSource |-> "ec2:describe-instance-status",
   grantPaths |-> {ResourcePath},
   precedence |-> 9,
   grantPrecedence |-> 9,
   scope |-> "public",
   edge |-> "normal",
   retired |-> FALSE,
   durable |-> TRUE]

Unverified ==
  [id |-> "hR",
   key |-> "k1",
   source |-> "ec2:describe-instances",
   fields |-> UnauthorizedFields,
   exclusions |-> {},
   recordHash |-> SharedInputRecordHash,
   grantHash |-> DifferentInputHashValue,
   tag |-> "t8",
   authority |-> "owner",
   grantAuthority |-> "owner",
   grantSource |-> "ec2:describe-instances",
   grantPaths |-> {ResourcePath},
   precedence |-> 8,
   grantPrecedence |-> 8,
   scope |-> "public",
   edge |-> "normal",
   retired |-> FALSE,
   durable |-> TRUE]

AcceptedFacets == {Base, Detail}
Facets == {Base, Detail, Unauthorized, Unverified}

PolicyAuthority(source) == "owner"
PolicyPrecedence(source) ==
  CASE source = "ec2:list-instances" -> 2
    [] source = "ec2:describe-instance-status" -> 9
    [] OTHER -> 8
PolicyGrantPaths(source) == {ResourcePath}

PathGranted(path, grantPaths) ==
  \E grantPath \in grantPaths :
    /\ Len(path) >= Len(grantPath)
    /\ SubSeq(path, 1, Len(grantPath)) = grantPath

InputHashAdmitted(facet, inputHash) ==
  /\ facet.recordHash = inputHash
  /\ facet.grantHash = inputHash

AuthorizedExceptAuthority(facet, inputHash) ==
  /\ InputHashAdmitted(facet, inputHash)
  /\ facet.authority = facet.grantAuthority
  /\ facet.source = facet.grantSource
  /\ facet.key = "k1"
  /\ facet.precedence = PolicyPrecedence(facet.source)
  /\ facet.grantPrecedence = PolicyPrecedence(facet.grantSource)
  /\ facet.grantPaths = PolicyGrantPaths(facet.grantSource)
  /\ facet.scope = "public"
  /\ facet.edge = "normal"
  /\ ~facet.retired
  /\ facet.durable
  /\ \A entry \in facet.fields : PathGranted(entry.path, facet.grantPaths)
  /\ \A exclusion \in facet.exclusions :
       PathGranted(exclusion, facet.grantPaths)

AuthorizedForInput(facet, inputHash) ==
  /\ AuthorizedExceptAuthority(facet, inputHash)
  /\ facet.authority = PolicyAuthority(facet.source)

SequenceAdmitted(sequence, inputHash) ==
  /\ Len(sequence) = 2
  /\ sequence[1].recordHash = sequence[2].recordHash
  /\ \A index \in 1..Len(sequence) :
       AuthorizedForInput(sequence[index], inputHash)

Authorized(facet) == AuthorizedForInput(facet, SharedInputRecordHash)


FacetEntries(facet) ==
  { [path |-> entry.path,
     value |-> entry.value,
     source |-> facet.source,
     precedence |-> facet.precedence]
    : entry \in facet.fields }

ExclusionsApplied(state) ==
  \A path \in state.exclusions :
    ~\E entry \in state.entries : entry.path = path

FacetMetadata(facet) ==
  [id |-> facet.id,
   key |-> facet.key,
   source |-> facet.source,
   tag |-> facet.tag,
   authority |-> facet.authority,
   scope |-> facet.scope,
   edge |-> facet.edge,
   retired |-> facet.retired,
   durable |-> facet.durable]

SourceRank(source) ==
  IF source = "ec2:list-instances" THEN 2 ELSE 1

Wins(left, right) ==
  left.precedence > right.precedence
  \/ (left.precedence = right.precedence
      /\ SourceRank(left.source) > SourceRank(right.source))

EmptyMerge == [entries |-> {}, metadata |-> {}, exclusions |-> {}]

AddFacet(state, facet) ==
  LET exclusions == state.exclusions \union facet.exclusions
      incoming ==
        { entry \in FacetEntries(facet) : entry.path \notin exclusions }
      retained ==
        { old \in state.entries :
            old.path \notin exclusions
            /\ ~\E new \in incoming :
                 new.path = old.path /\ Wins(new, old) }
      admitted ==
        { new \in incoming :
            ~\E old \in state.entries :
              old.path = new.path /\ Wins(old, new) }
  IN [entries |-> retained \union admitted,
      metadata |-> state.metadata \union {FacetMetadata(facet)},
      exclusions |-> exclusions]

MergeSequence(sequence) ==
  AddFacet(AddFacet(EmptyMerge, sequence[1]), sequence[2])

FieldValues(state) ==
  { [path |-> entry.path, value |-> entry.value] : entry \in state.entries }

MergedOutput(state) ==
  [key |-> "k1",
   fields |-> FieldValues(state),
   exclusions |-> state.exclusions,
   tags |-> {metadata.tag : metadata \in state.metadata},
   metadata |-> state.metadata]

ModelContentHash(state) ==
  [model |-> "structural-merged-record-hash",
   preimage |-> [record |-> FieldValues(state),
                 exclusions |-> state.exclusions]]

BaseState == AddFacet(EmptyMerge, Base)
AcceptedState == MergeSequence(<<Base, Detail>>)
ForwardSequence == <<Base, Detail>>
ReverseSequence == <<Detail, Base>>
StateDomain == {BaseState, AcceptedState}
UnauthorizedProposal == AddFacet(AcceptedState, Unauthorized)
UnverifiedProposal == AddFacet(AcceptedState, Unverified)
ProposalDomain == {NoPublication, UnauthorizedProposal,
                   UnverifiedProposal}
CandidateDomain == {NoPublication, Unauthorized, Unverified}
HashDomain == {ModelContentHash(state) : state \in StateDomain}
ExpectedFields == {
  [path |-> StatePath, value |-> "running"],
  [path |-> ImagePath, value |-> "ami-0123456789abcdef0"]
}
ExpectedMetadata == {FacetMetadata(Base), FacetMetadata(Detail)}
ExpectedOutput ==
  [key |-> "k1",
   fields |-> ExpectedFields,
   exclusions |-> {NamePath},
   tags |-> {"t1", "t2"},
   metadata |-> ExpectedMetadata]

VARIABLES step, published, durableState, prior, fresh, rejected,
          candidate, proposed, deliveryOrder, forwardMerged, reverseMerged,
          forwardHash, reverseHash, restarted

vars == <<step, published, durableState, prior, fresh, rejected,
          candidate, proposed, deliveryOrder, forwardMerged, reverseMerged,
          forwardHash, reverseHash, restarted>>

Init ==
  /\ step = 0
  /\ published = BaseState
  /\ durableState = BaseState
  /\ prior = BaseState
  /\ fresh = NoPublication
  /\ rejected = {}
  /\ candidate = NoPublication
  /\ proposed = NoPublication
  /\ deliveryOrder = ForwardSequence
  /\ forwardMerged = NoPublication
  /\ reverseMerged = NoPublication
  /\ forwardHash = NoPublication
  /\ reverseHash = NoPublication
  /\ restarted = FALSE

FirstAccepted ==
  /\ step = 0
  /\ SequenceAdmitted(ForwardSequence, Base.recordHash)
  /\ published' = MergeSequence(ForwardSequence)
  /\ fresh' = MergeSequence(ForwardSequence)
  /\ prior' = published
  /\ rejected' = {}
  /\ step' = 1
  /\ UNCHANGED <<durableState, candidate, proposed, deliveryOrder,
                  forwardMerged, reverseMerged, forwardHash,
                  reverseHash, restarted>>

PersistFirst ==
  /\ step = 1
  /\ durableState' = published
  /\ step' = 2
  /\ UNCHANGED <<published, prior, fresh, rejected, candidate, proposed,
                  deliveryOrder, forwardMerged, reverseMerged,
                  forwardHash, reverseHash, restarted>>

RepeatAccepted ==
  /\ step = 2
  /\ SequenceAdmitted(ForwardSequence, Base.recordHash)
  /\ published' = AddFacet(AddFacet(published, Base), Detail)
  /\ fresh' = AddFacet(AddFacet(published, Base), Detail)
  /\ prior' = published
  /\ rejected' = {}
  /\ step' = 3
  /\ UNCHANGED <<durableState, candidate, proposed, deliveryOrder,
                  forwardMerged, reverseMerged, forwardHash,
                  reverseHash, restarted>>

PersistRepeat ==
  /\ step = 3
  /\ durableState' = published
  /\ step' = 4
  /\ UNCHANGED <<published, prior, fresh, rejected, candidate, proposed,
                  deliveryOrder, forwardMerged, reverseMerged,
                  forwardHash, reverseHash, restarted>>

PrepareUnauthorized ==
  /\ step = 4
  /\ candidate' = Unauthorized
  /\ proposed' = NoPublication
  /\ fresh' = NoPublication
  /\ step' = 5
  /\ UNCHANGED <<published, durableState, prior, rejected,
                  deliveryOrder, forwardMerged, reverseMerged,
                  forwardHash, reverseHash, restarted>>

CommitCandidate ==
  /\ step \in {5, 7}
  /\ Authorized(candidate)
  /\ published' = proposed
  /\ durableState' = durableState
  /\ fresh' = proposed
  /\ prior' = published
  /\ rejected' = rejected
  /\ step' = step + 1
  /\ UNCHANGED <<candidate, proposed, deliveryOrder,
                  forwardMerged, reverseMerged, forwardHash,
                  reverseHash, restarted>>

AttemptUnauthorizedCommit ==
  /\ step = 5
  /\ candidate = Unauthorized
  /\ proposed = NoPublication
  /\ ~Authorized(candidate)
  /\ proposed' = AddFacet(published, candidate)
  /\ published' = published
  /\ durableState' = durableState
  /\ fresh' = NoPublication
  /\ prior' = published
  /\ rejected' = rejected \union {candidate}
  /\ step' = 6
  /\ UNCHANGED <<candidate, deliveryOrder,
                  forwardMerged, reverseMerged, forwardHash,
                  reverseHash, restarted>>

PrepareUnverified ==
  /\ step = 6
  /\ candidate' = Unverified
  /\ proposed' = NoPublication
  /\ fresh' = NoPublication
  /\ step' = 7
  /\ UNCHANGED <<published, durableState, prior, rejected,
                  deliveryOrder, forwardMerged, reverseMerged,
                  forwardHash, reverseHash, restarted>>

AttemptUnverifiedCommit ==
  /\ step = 7
  /\ candidate = Unverified
  /\ proposed = NoPublication
  /\ ~Authorized(candidate)
  /\ proposed' = AddFacet(published, candidate)
  /\ published' = published
  /\ durableState' = durableState
  /\ fresh' = NoPublication
  /\ prior' = published
  /\ rejected' = rejected \union {candidate}
  /\ step' = 8
  /\ UNCHANGED <<candidate, deliveryOrder,
                  forwardMerged, reverseMerged, forwardHash,
                  reverseHash, restarted>>

BoundaryReverse ==
  /\ step = 8
  /\ SequenceAdmitted(ForwardSequence, Base.recordHash)
  /\ SequenceAdmitted(ReverseSequence, Base.recordHash)
  /\ deliveryOrder' = ReverseSequence
  /\ forwardMerged' = MergeSequence(ForwardSequence)
  /\ reverseMerged' = MergeSequence(deliveryOrder')
  /\ forwardHash' = ModelContentHash(forwardMerged')
  /\ reverseHash' = ModelContentHash(reverseMerged')
  /\ step' = 9
  /\ UNCHANGED <<published, durableState, prior, fresh, rejected,
                  candidate, proposed, restarted>>

RestartParity ==
  /\ step = 9
  /\ published' = durableState
  /\ prior' = durableState
  /\ fresh' = NoPublication
  /\ restarted' = TRUE
  /\ step' = 10
  /\ UNCHANGED <<durableState, rejected, candidate, proposed,
                  deliveryOrder, forwardMerged, reverseMerged,
                  forwardHash, reverseHash>>

Terminal ==
  /\ step = 10
  /\ UNCHANGED vars

Next ==
  \/ FirstAccepted
  \/ PersistFirst
  \/ RepeatAccepted
  \/ PersistRepeat
  \/ PrepareUnauthorized
  \/ CommitCandidate
  \/ AttemptUnauthorizedCommit
  \/ PrepareUnverified
  \/ AttemptUnverifiedCommit
  \/ BoundaryReverse
  \/ RestartParity
  \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ step \in 0..10
  /\ published \in StateDomain
  /\ durableState \in StateDomain
  /\ prior \in StateDomain
  /\ fresh \in StateDomain \union {NoPublication}
  /\ rejected \subseteq {Unauthorized, Unverified}
  /\ candidate \in CandidateDomain
  /\ proposed \in ProposalDomain
  /\ deliveryOrder \in {ForwardSequence, ReverseSequence}
  /\ forwardMerged \in StateDomain \union {NoPublication}
  /\ reverseMerged \in StateDomain \union {NoPublication}
  /\ forwardHash \in HashDomain \union {NoPublication}
  /\ reverseHash \in HashDomain \union {NoPublication}
  /\ restarted \in BOOLEAN
  /\ \A facet \in Facets :
       /\ facet.fields \subseteq [path : Paths, value : STRING]
       /\ facet.exclusions \subseteq Paths
       /\ facet.grantPaths = PolicyGrantPaths(facet.grantSource)
       /\ facet.recordHash \in {InputRecordHashValue,
                                DifferentInputHashValue}
       /\ facet.grantHash \in {InputRecordHashValue,
                              DifferentInputHashValue}
       /\ facet.authority \in {"owner", "guest"}
       /\ facet.grantAuthority \in {"owner", "guest"}
       /\ facet.grantPrecedence \in 1..100
       /\ facet.precedence \in 1..100
       /\ facet.scope \in {"public", "secret"}
       /\ facet.edge \in {"normal", "reverse"}
       /\ facet.retired \in BOOLEAN
       /\ facet.durable \in BOOLEAN
  /\ NamePath # StatePath
  /\ NamePath # ImagePath
  /\ StatePath # ImagePath
  /\ SubSeq(NamePath, 1, Len(ResourcePath)) = ResourcePath
  /\ SubSeq(StatePath, 1, Len(ResourcePath)) = ResourcePath
  /\ SubSeq(ImagePath, 1, Len(ResourcePath)) = ResourcePath

Retention ==
  /\ MergedOutput(AcceptedState) = ExpectedOutput
  /\ (step >= 1 => published = AcceptedState)
  /\ (step >= 2 => durableState = AcceptedState)
  /\ (step >= 1 => MergedOutput(published) = ExpectedOutput)
  /\ (step >= 3 => published = prior)
  /\ (step >= 10 => published = durableState)
  /\ (step >= 10 => prior = durableState)
  /\ (restarted => published = durableState)
  /\ (step >= 1 =>
       \A metadata \in published.metadata :
         /\ metadata.authority = "owner"
         /\ metadata.scope = "public"
         /\ metadata.edge = "normal"
         /\ metadata.retired = FALSE
         /\ metadata.durable = TRUE)

Rejection ==
  /\ rejected \subseteq {Unauthorized, Unverified}
  /\ \A facet \in rejected :
       /\ FacetMetadata(facet) \notin published.metadata
       /\ ~Authorized(facet)
       /\ published = prior
       /\ fresh = NoPublication
  /\ (step = 6 => rejected = {Unauthorized})
  /\ (step >= 8 => rejected = {Unauthorized, Unverified})

NoStaleResult ==
  /\ (step \in {1, 2, 3, 4} => fresh = AcceptedState)
  /\ (step \in {0, 5, 6, 7, 8, 9, 10} => fresh = NoPublication)
  /\ (step \in {5, 6, 7, 8, 9} => published = prior)

CandidateIsolation ==
  /\ (step \in {0, 1, 2, 3, 4} =>
       /\ candidate = NoPublication
       /\ proposed = NoPublication)
  /\ (step = 5 =>
       /\ candidate = Unauthorized
       /\ ~Authorized(candidate)
       /\ proposed = NoPublication)
  /\ (step = 6 =>
       /\ candidate = Unauthorized
       /\ ~Authorized(candidate)
       /\ proposed = UnauthorizedProposal
       /\ proposed # published
       /\ FacetMetadata(candidate) \in proposed.metadata
       /\ FacetMetadata(Unauthorized) \notin published.metadata
       /\ \E entry \in proposed.entries :
            entry.path = StatePath /\ entry.value = "terminated"
       /\ ~\E entry \in proposed.entries :
            entry.path = StatePath /\ entry.value = "running")
  /\ (step = 7 =>
       /\ candidate = Unverified
       /\ ~Authorized(candidate)
       /\ proposed = NoPublication)
  /\ (step \in {8, 9, 10} =>
       /\ candidate = Unverified
       /\ ~Authorized(candidate)
       /\ proposed = UnverifiedProposal
       /\ proposed # published
       /\ FacetMetadata(candidate) \in proposed.metadata
       /\ FacetMetadata(Unverified) \notin published.metadata)

AttemptedPublicationIsolation ==
  /\ (step = 6 =>
       /\ Unauthorized \in rejected
       /\ candidate = Unauthorized
       /\ proposed = UnauthorizedProposal
       /\ proposed = AddFacet(prior, candidate)
       /\ FacetMetadata(Unauthorized) \in proposed.metadata
       /\ FacetMetadata(Unauthorized) \notin published.metadata
       /\ \E entry \in proposed.entries :
            entry.path = StatePath /\ entry.value = "terminated"
       /\ ~\E entry \in published.entries :
            entry.path = StatePath /\ entry.value = "terminated"
       /\ published = prior
       /\ durableState = prior
       /\ MergedOutput(published) = ExpectedOutput
       /\ MergedOutput(durableState) = ExpectedOutput
       /\ fresh = NoPublication)
  /\ (step \in {8, 9, 10} =>
       /\ Unverified \in rejected
       /\ candidate = Unverified
       /\ proposed = UnverifiedProposal
       /\ proposed = AddFacet(prior, candidate)
       /\ FacetMetadata(Unverified) \in proposed.metadata
       /\ FacetMetadata(Unverified) \notin published.metadata
       /\ published = prior
       /\ durableState = prior
       /\ MergedOutput(published) = ExpectedOutput
       /\ MergedOutput(durableState) = ExpectedOutput
       /\ fresh = NoPublication)

PublicationSentinelIsolation ==
  /\ NoPublication \notin StateDomain
  /\ NoPublication \notin HashDomain
  /\ NoPublication \notin {Base, Detail, Unauthorized, Unverified}
  /\ NoPublication \notin {ForwardSequence, ReverseSequence}

ResourceBounds ==
  /\ Cardinality(published.entries) <= 3
  /\ Cardinality(published.metadata) <= 3
  /\ Cardinality(durableState.metadata) <= 3
  /\ Cardinality(prior.metadata) <= 3
  /\ Cardinality(IF fresh = NoPublication THEN {} ELSE fresh.entries) <= 3
  /\ Cardinality(rejected) <= 2
  /\ step <= 10
  /\ Len(deliveryOrder) = 2
  /\ \A index \in 1..Len(deliveryOrder) :
       deliveryOrder[index] \in AcceptedFacets

BoundaryParity ==
  /\ (step < 9 => deliveryOrder = ForwardSequence)
  /\ (step < 9 => forwardMerged = NoPublication)
  /\ (step < 9 => reverseMerged = NoPublication)
  /\ (step < 9 => forwardHash = NoPublication)
  /\ (step < 9 => reverseHash = NoPublication)
  /\ (step >= 9 => deliveryOrder = ReverseSequence)
  /\ (step >= 9 => forwardMerged = AcceptedState)
  /\ (step >= 9 => reverseMerged = AcceptedState)
  /\ (step >= 9 => MergedOutput(forwardMerged) = ExpectedOutput)
  /\ (step >= 9 => MergedOutput(reverseMerged) = ExpectedOutput)
  /\ (step >= 9 => forwardMerged = reverseMerged)
  /\ (step >= 9 => forwardHash = ModelContentHash(forwardMerged))
  /\ (step >= 9 => reverseHash = ModelContentHash(reverseMerged))
  /\ (step >= 9 => forwardHash = reverseHash)
  /\ (step >= 9 => forwardHash # ModelContentHash(BaseState))
  /\ (step >= 9 => forwardHash = ModelContentHash(AcceptedState))
  /\ (restarted => step = 10)

SameInputHashAdmission ==
  /\ InputRecordHashValue # DifferentInputHashValue
  /\ Base.recordHash = Detail.recordHash
  /\ Base.recordHash = InputRecordHashValue
  /\ Detail.recordHash = InputRecordHashValue
  /\ (step >= 9 =>
       /\ deliveryOrder = ReverseSequence
       /\ SequenceAdmitted(ForwardSequence, Base.recordHash)
       /\ SequenceAdmitted(ReverseSequence, Base.recordHash)
       /\ forwardMerged = MergeSequence(ForwardSequence)
       /\ reverseMerged = MergeSequence(ReverseSequence)
       /\ \A index \in DOMAIN deliveryOrder :
            InputHashAdmitted(deliveryOrder[index], Base.recordHash))

AuthorityOnlyRejection ==
  /\ (step \in {5, 6} =>
       /\ candidate = Unauthorized
       /\ AuthorizedExceptAuthority(candidate, SharedInputRecordHash)
       /\ ~Authorized(candidate)
       /\ candidate.authority # PolicyAuthority(candidate.source))
  /\ (step = 6 => Unauthorized \in rejected)

ExclusionPrecedence ==
  /\ AcceptedState.exclusions = {NamePath}
  /\ ExclusionsApplied(AcceptedState)
  /\ \E entry \in AcceptedState.entries :
       entry.path = StatePath /\ entry.value = "running"
  /\ \E entry \in AcceptedState.entries :
       entry.path = ImagePath /\ entry.value = "ami-0123456789abcdef0"
  /\ (step >= 1 =>
       /\ published.exclusions = {NamePath}
       /\ ExclusionsApplied(published))
  /\ (step \in {6, 8, 9, 10} => ExclusionsApplied(proposed))
  /\ (step >= 9 =>
       /\ forwardMerged.exclusions = {NamePath}
       /\ reverseMerged.exclusions = {NamePath}
       /\ ExclusionsApplied(forwardMerged)
       /\ ExclusionsApplied(reverseMerged)
       /\ MergedOutput(forwardMerged) = ExpectedOutput
       /\ MergedOutput(reverseMerged) = ExpectedOutput)

Safety ==
  /\ TypeOK
  /\ PublicationSentinelIsolation
  /\ Retention
  /\ Rejection
  /\ NoStaleResult
  /\ ResourceBounds
  /\ CandidateIsolation
  /\ AttemptedPublicationIsolation
  /\ BoundaryParity
  /\ SameInputHashAdmission
  /\ AuthorityOnlyRejection
  /\ ExclusionPrecedence

HappyOutcome ==
  /\ step = 4
  /\ published = AcceptedState
  /\ durableState = AcceptedState
  /\ prior = AcceptedState
  /\ fresh = AcceptedState
  /\ rejected = {}
  /\ deliveryOrder = ForwardSequence
  /\ forwardMerged = NoPublication
  /\ reverseMerged = NoPublication
  /\ published.exclusions = {NamePath}
  /\ ExclusionsApplied(published)
  /\ ~\E entry \in published.entries : entry.path = NamePath
  /\ \E entry \in published.entries :
       entry.path = StatePath /\ entry.value = "running"
  /\ \E entry \in published.entries :
       entry.path = ImagePath /\ entry.value = "ami-0123456789abcdef0"
  /\ restarted = FALSE

FailureOutcome ==
  /\ step = 6
  /\ published = AcceptedState
  /\ durableState = AcceptedState
  /\ prior = AcceptedState
  /\ fresh = NoPublication
  /\ rejected = {Unauthorized}
  /\ deliveryOrder = ForwardSequence
  /\ forwardMerged = NoPublication
  /\ reverseMerged = NoPublication
  /\ candidate = Unauthorized
  /\ ~Authorized(candidate)
  /\ AuthorizedExceptAuthority(candidate, SharedInputRecordHash)
  /\ candidate.authority # PolicyAuthority(candidate.source)
  /\ proposed = UnauthorizedProposal
  /\ proposed = AddFacet(prior, candidate)
  /\ FacetMetadata(candidate) \in proposed.metadata
  /\ FacetMetadata(candidate) \notin published.metadata
  /\ \E entry \in proposed.entries :
       entry.path = StatePath /\ entry.value = "terminated"
  /\ ~\E entry \in published.entries :
       entry.path = StatePath /\ entry.value = "terminated"
  /\ fresh = NoPublication
  /\ restarted = FALSE

EdgeOutcome ==
  /\ step = 10
  /\ published = AcceptedState
  /\ ExclusionsApplied(forwardMerged)
  /\ ExclusionsApplied(reverseMerged)
  /\ durableState = AcceptedState
  /\ prior = AcceptedState
  /\ fresh = NoPublication
  /\ rejected = {Unauthorized, Unverified}
  /\ deliveryOrder = ReverseSequence
  /\ forwardMerged = AcceptedState
  /\ reverseMerged = AcceptedState
  /\ forwardHash = ModelContentHash(AcceptedState)
  /\ reverseHash = ModelContentHash(AcceptedState)
  /\ forwardHash = reverseHash
  /\ forwardHash # ModelContentHash(BaseState)
  /\ candidate = Unverified
  /\ proposed = UnverifiedProposal
  /\ Base.recordHash = Detail.recordHash
  /\ Base.recordHash = SharedInputRecordHash
  /\ Detail.recordHash = SharedInputRecordHash
  /\ SequenceAdmitted(ForwardSequence, Base.recordHash)
  /\ SequenceAdmitted(ReverseSequence, Base.recordHash)
  /\ Authorized(Base)
  /\ Authorized(Detail)
  /\ Unverified.recordHash = InputRecordHashValue
  /\ Unverified.grantHash = DifferentInputHashValue
  /\ Unverified.grantHash # Unverified.recordHash
  /\ ~Authorized(Unverified)
  /\ restarted = TRUE

HappyWitness == HappyOutcome
FailureWitness == FailureOutcome
EdgeWitness == EdgeOutcome

NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
====
