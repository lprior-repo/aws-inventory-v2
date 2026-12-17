---- MODULE AssessmentAis05 ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Targets, MaxEvidence

ASSUME Targets \subseteq {"t0", "t1", "t2", "t3"}
ASSUME {"t0", "t1", "t2"} \subseteq Targets
ASSUME MaxEvidence >= 2
ASSUME MaxEvidence <= 4

Keys == 1..MaxEvidence
ScopeStates == {"complete", "partial"}
ScopeIndices == 1..2
SourceEndpoint == "t0"
Relation == "references"
Provenances == {"model", "reviewed-rule", "inferred-exact"}
Account == "a"
Kind(t) == CASE t = "t0" -> "empty-context-kind"
             [] t = "t3" -> "x"
             [] OTHER -> "k"
Id(t) == IF t = "t2" THEN "i-other" ELSE "i-target"

Term(mode, path, value) == [mode |-> mode, path |-> path, value |-> value]

Reference(terms) ==
  [account |-> Account, region |-> "r", kinds |-> {"k"}, terms |-> terms]

Canonical == Reference(<<Term("canonical", <<1>>, "i-target")>>)
CrossCanonical == [Canonical EXCEPT !.kinds = {"k", "x"}]
OtherTarget == Reference(<<Term("canonical", <<1>>, "i-other")>>)
Mismatched == OtherTarget
BoundOnly == Reference(<<Term("bound", <<2>>, "namespace")>>)
CrossKind == [BoundOnly EXCEPT !.kinds = {"k", "x"}]
MixedNeighborRef ==
  [Reference(<<Term("selected", <<102>>, "mixed-value")>>)
   EXCEPT !.kinds = {Kind(SourceEndpoint), "k", "x"}]
SelectedOther == Reference(<<Term("selected", <<101>>, "field-other")>>)
SelectedOnly == Reference(<<Term("selected", <<101>>, "field-target")>>)
SelectedBound == Reference(<<Term("selected", <<101>>, "field-target"),
                             Term("bound", <<2>>, "namespace")>>)
SelectedBoundField == Reference(<<Term("selected", <<101>>, "field-target"),
                                  Term("bound", <<12>>, "namespace")>>)
DisjointBounds ==
  [Reference(<<Term("canonical", <<1>>, "i-target"),
               Term("bound", <<11>>, "namespace"),
               Term("bound", <<12>>, "namespace")>>)
   EXCEPT !.kinds = {"k", Kind("t0"), "unused-kind"}]
Contradictory ==
  Reference(<<Term("selected", <<101>>, "field-target"),
              Term("selected", <<101>>, "field-other")>>)
BoundConflict ==
  Reference(<<Term("bound", <<11>>, "namespace"),
              Term("bound", <<11, 12>>, "child")>>)
BoundPrefixSameValue ==
  Reference(<<Term("bound", <<11>>, "namespace"),
              Term("bound", <<11, 12>>, "namespace")>>)
BrokenEndpoint == Reference(<<Term("canonical", <<1>>, "i-missing")>>)

ScalarOrders == {<< <<11>>, <<12>> >>, << <<12>>, <<11>> >>}
ScalarModes == {"selected", "bound"}
ScalarReference(mode, paths) ==
  LET value == IF mode = "selected" THEN "field-target" ELSE "namespace" IN
    Reference(<<Term(mode, paths[1], value), Term(mode, paths[2], value)>>)
ScalarReferences == {ScalarReference(m, p) : m \in ScalarModes, p \in ScalarOrders}
References == {Canonical, CrossCanonical, OtherTarget, Mismatched, BoundOnly, CrossKind, MixedNeighborRef,
               SelectedOther, SelectedOnly, SelectedBound, SelectedBoundField, DisjointBounds,
               Contradictory, BoundConflict, BoundPrefixSameValue, BrokenEndpoint} \cup ScalarReferences
Claims == Targets \cup {"none", "ambiguous"}

SelectedValue(t) == IF t = "t2" THEN "field-other" ELSE "field-target"
ResourceKey(t) == [account |-> Account, region |-> "r", kind |-> Kind(t), id |-> Id(t)]

FieldRank(values, value) == CHOOSE i \in DOMAIN values : values[i] = value

ResourceKeyOrder(key) ==
  <<FieldRank(<<Account>>, key.account),
    FieldRank(<<"r", "r2">>, key.region),
    FieldRank(<<"empty-context-kind", "k", "x">>, key.kind),
    FieldRank(<<"i-other", "i-target", "i-z-tail">>, key.id)>>

ResourceKeyLess(a, b) ==
  LET left == ResourceKeyOrder(a)
      right == ResourceKeyOrder(b) IN
    \E i \in DOMAIN left :
      /\ left[i] < right[i]
      /\ \A j \in 1..(i - 1) : left[j] = right[j]

BoundPayload(bytes) ==
  LET t == bytes[1]
      variant == bytes[2] IN
    [values |-> [p \in {<<2>>, <<11>>, <<12>>, <<11, 12>>} |->
                  IF t = "t2" /\ p = <<12>> /\ variant # "scalar-indeterminate"
                  THEN "other-namespace" ELSE "namespace"],
     opaque |-> IF variant = "original" THEN {} ELSE {<<11>>}]

Facet(owner, bytes) == [owner |-> owner, bytes |-> bytes]

ContextOwned(row, facet) == facet.owner = row.key

CensusContextsOwned(rows) ==
  \A row \in rows : \A context \in row.contexts : ContextOwned(row, context)

Observation(t) ==
  [target |-> t,
   key |-> ResourceKey(t),
   selected |-> [p \in {<<11>>, <<12>>, <<101>>, <<102>>} |->
                  IF p = <<102>> THEN "mixed-value" ELSE SelectedValue(t)],
   selectedOpaque |-> {},
   contextsKnown |-> TRUE,
   contexts |-> IF t = "t0" THEN {} ELSE
     LET bytes == <<t, "original">> IN {Facet(ResourceKey(t), bytes)}]

Records == {Observation(t) : t \in Targets}
DetachedModes == {"detached-records", "detached-edges"}
ChangedModes == {"changed-edges", "changed-claim", "changed-submitted", "changed-provenance",
                 "changed-coverage", "changed-authority", "lost-evidence"}
IncompleteModes == {"partial", "unattested", "failed-coverage"}
IncompleteCandidateAuthorityModes == {"candidate-partial", "candidate-missing", "candidate-stale",
                                      "candidate-absent", "candidate-prefix"}
RetirementModes == {"retired-competitor", "retired-source"}
ExactGrantModes == {"grant-complete", "grant-omitted", "grant-opaque-peer", "grant-individual"}
MixedGrantModes == {"grant-mixed", "grant-mixed-opaque", "grant-opaque-tail"}
CrossKindGrantModes == {"grant-exact-pair", "grant-exact-neighbor"}
MixedNeighborOmissionModes == {"grant-mixed-neighbor-missing-exact", "grant-mixed-neighbor-missing-z"}
MixedNeighborWithZModes == {"grant-mixed-neighbor-with-z"} \cup MixedNeighborOmissionModes
MixedNeighborModes == {"grant-mixed-neighbor"} \cup MixedNeighborWithZModes
CompositionModes == {"grant-recomposed-invalid", "grant-recomposed-valid"}
UnrelatedGrantModes == {"grant-unrelated-omitted"} \cup CompositionModes
PinnedModes == ExactGrantModes \cup MixedGrantModes \cup CrossKindGrantModes \cup UnrelatedGrantModes \cup
  MixedNeighborModes \cup
  {"grant-wildcard", "grant-wildcard-unique", "grant-missing", "grant-ambiguity-omitted"}
BatchProjectionModes == {"multi-edge", "ordered-batch"} \cup PinnedModes
BadListModes == {"wrong-candidates", "reversed-candidates", "duplicate-candidates",
                 "missing-candidate", "extra-candidate"}
ModeEvidenceSets == [m \in {"committed", "evidence-subset", "lost-evidence"}
                     |-> IF m = "committed" THEN Keys ELSE Keys \ {MaxEvidence}]
EvidenceKeys(mode) ==
  IF mode \in {"evidence-subset", "lost-evidence"}
  THEN ModeEvidenceSets[mode]
  ELSE Keys
EvidenceSets == {ModeEvidenceSets[m] : m \in DOMAIN ModeEvidenceSets} \cup {{1}, {MaxEvidence}}
ForeignContextModes == {"foreign-context-relabel", "foreign-context-bytes"}
ContextBindingModes == ForeignContextModes \cup {"shared-context-bytes"}
InputModes == {"committed", "partial", "unattested", "failed-coverage",
               "invalid-tail", "invalid-records-tail", "multi-edge", "ordered-batch",
               "broken-batch",
               "valid-prefix-broken-claim", "mixed-batch", "false-ambiguity",
               "unknown-contexts",
               "unrelated-contexts", "unknown-selected-mismatch", "evidence-subset",
               "scalar-opacity", "scalar-indeterminate", "selected-opacity", "census-subset"}
              \cup ContextBindingModes \cup DetachedModes \cup ChangedModes
              \cup IncompleteModes \cup IncompleteCandidateAuthorityModes \cup BadListModes
              \cup RetirementModes \cup PinnedModes

ExactPair == <<"t1", "t3">>
MixedWildcardCandidates == <<"t0", "t2", "t1", "t3">>

CandidateClaim(mode) ==
  CASE mode \in CrossKindGrantModes -> ExactPair
    [] mode = "grant-mixed-neighbor-with-z" -> MixedWildcardCandidates
    [] mode = "wrong-candidates" -> <<"t0", "t1">>
    [] mode = "reversed-candidates" -> <<"t1", "t2">>
    [] mode = "duplicate-candidates" -> <<"t2", "t1", "t1">>
    [] mode \in {"missing-candidate", "false-ambiguity"} -> <<"t1">>
    [] mode = "extra-candidate" -> <<"t2", "t1", "unknown-target">>
    [] OTHER -> <<"t2", "t1">>

ScopeEvidence(i, mode) ==
  [outcome |-> IF i = 2 /\ mode \in {"candidate-partial", "changed-authority"}
               THEN "partial" ELSE "complete",
   generation |-> IF i = 1 THEN 7 ELSE 8,
   authorityGeneration |-> IF i = 1 \/ mode = "candidate-stale" THEN 7 ELSE 8,
   members |-> IF i = 1 THEN {"t1", "t2"}
               ELSE IF mode = "candidate-absent" THEN Targets \ {"t0", "t1", "t2"}
               ELSE Targets \ {"t1", "t2"},
   selectedPrefixes |-> IF i = 2 /\ mode = "candidate-prefix" THEN {"prefix"} ELSE {},
   missingComplete |-> 0,
   observedSweeps |-> {i}, completedSweeps |-> {i}]

CandidateAuthority(mode) ==
  [resourceCount |-> Cardinality(Targets),
   scopes |-> [i \in (IF mode = "candidate-missing" THEN {} ELSE ScopeIndices)
               |-> ScopeEvidence(i, mode)],
   retired |-> CASE mode = "retired-competitor" -> {"t2"}
                 [] mode = "retired-source" -> {SourceEndpoint, "t2"}
                 [] OTHER -> {}]

GrantKey(from, relation, provenance, ref) == <<from, relation, provenance, ref>>
EntryGrantKey(entry) == GrantKey(entry.from, entry.relation, entry.provenance, entry.reference)
FixtureGrantKey == GrantKey(SourceEndpoint, Relation, "model", BoundOnly)
UnrelatedGrantKey == GrantKey(SourceEndpoint, Relation, "reviewed-rule", BoundOnly)
CrossKindGrantKey == GrantKey(SourceEndpoint, Relation, "model", CrossKind)
WildcardGrantKey == GrantKey(SourceEndpoint, Relation, "model", CrossCanonical)
Wildcard == "any-id"
MixedNeighborGrantKey == GrantKey(SourceEndpoint, Relation, "model", MixedNeighborRef)

GrantKinds(key, mode) ==
  CASE key = CrossKindGrantKey -> CrossKind.kinds
    [] key = MixedNeighborGrantKey ->
         IF mode = "grant-mixed-neighbor" THEN CrossKind.kinds ELSE MixedNeighborRef.kinds
    [] OTHER -> {"k"}

RecordsGrants(mode) ==
  LET expected == CASE mode \in ExactGrantModes -> {Id("t1"), Id("t2"), "i-missing"}
                    [] mode \in MixedGrantModes -> {Wildcard, Id("t1")}
                    [] mode \in {"grant-wildcard", "grant-wildcard-unique", "grant-ambiguity-omitted"} -> {Wildcard}
                    [] mode \in UnrelatedGrantModes \cup {"grant-exact-pair"} -> {Id("t1")}
                    [] mode = "grant-exact-neighbor" -> {Id("t1"), Id("t2")}
                    [] mode \in MixedNeighborModes -> {Wildcard, Id("t1"), Id("t2")}
                    [] OTHER -> {}
      keys == CASE mode \in UnrelatedGrantModes -> {FixtureGrantKey, UnrelatedGrantKey}
                [] mode \in CrossKindGrantModes -> {CrossKindGrantKey}
                [] mode \in MixedNeighborModes -> {MixedNeighborGrantKey}
                [] mode = "grant-wildcard-unique" -> {WildcardGrantKey}
                [] expected = {} -> {}
                [] OTHER -> {FixtureGrantKey} IN
    [k \in keys |-> [kinds |-> GrantKinds(k, mode), expected |->
      IF k = UnrelatedGrantKey
      THEN {IF mode = "grant-recomposed-valid" THEN "i-missing" ELSE Id("t2")}
      ELSE expected]]

RecordsFrame(mode) ==
  [   body |-> CASE mode \in {"partial", "changed-coverage"} -> "partial"
               [] mode \in {"unknown-contexts", "grant-opaque-peer", "grant-mixed-opaque"} ->
                    "unknown-contexts"
               [] mode = "grant-opaque-tail" -> "opaque-tail"
               [] mode \in MixedNeighborModes -> "mixed-neighbor"
               [] mode = "unrelated-contexts" -> "unrelated-contexts"
               [] mode = "unknown-selected-mismatch" -> "unknown-selected-mismatch"
               [] mode \in ContextBindingModes \cup
                    {"scalar-opacity", "scalar-indeterminate", "selected-opacity"} -> mode
               [] mode = "detached-records" -> "replacement"
               [] OTHER -> "original",
   complete |-> mode \notin IncompleteModes,
   grants |-> RecordsGrants(mode),
   tailBytes |-> IF mode = "invalid-records-tail" THEN <<0>> ELSE <<>>]

OpaqueScalarRow(row, variant) ==
  LET bytes == <<row.target, variant>> IN
    [row EXCEPT !.selectedOpaque = {<<11>>},
       !.selected[<<12>>] = IF variant = "scalar-indeterminate" THEN "field-target" ELSE @,
       !.contexts = {Facet(row.key, bytes)}]

RecordsRows(body) ==
  CASE body = "partial" -> Records \ {Observation("t2")}
    [] body = "unknown-contexts" ->
         (Records \ {Observation("t2")})
         \cup {[Observation("t2") EXCEPT !.contextsKnown = FALSE, !.contexts = {}]}
    [] body = "opaque-tail" ->
         LET row == Observation("t3") IN
           (Records \ {row}) \cup {[row EXCEPT !.key.kind = "k", !.key.id = "i-z-tail",
                                               !.contextsKnown = FALSE,
                                               !.contexts = {}]}
    [] body = "mixed-neighbor" ->
         LET row == Observation(SourceEndpoint) IN
           (Records \ {row}) \cup {[row EXCEPT !.key.id = "i-z-tail"]}
    [] body = "unrelated-contexts" ->
         (Records \ {Observation("t0")})
         \cup {[Observation("t0") EXCEPT !.contextsKnown = FALSE, !.contexts = {}]}
    [] body = "unknown-selected-mismatch" ->
         (Records \ {Observation("t2")})
         \cup {[Observation("t2") EXCEPT !.contextsKnown = FALSE, !.contexts = {}]}
    [] body \in {"scalar-opacity", "scalar-indeterminate"} ->
         LET row == Observation("t2") IN
           (Records \ {row}) \cup {OpaqueScalarRow(row, body)}
    [] body = "selected-opacity" ->
         LET row == Observation("t2") IN
           (Records \ {row}) \cup {[row EXCEPT !.selectedOpaque = {<<101>>}]}
    [] body \in ForeignContextModes ->
         LET row == Observation("t1")
             bytes == IF body = "foreign-context-relabel"
                      THEN <<"t2", "original">> ELSE <<"t2", "alternate">>
             facet == Facet(ResourceKey("t2"), bytes) IN
           (Records \ {row}) \cup {[row EXCEPT !.contexts = {facet}]}
    [] body = "shared-context-bytes" ->
         LET row1 == Observation("t1")
             row2 == Observation("t2")
             bytes == <<"t1", "original">>
             rows == Records \ {row1, row2} IN
           rows \cup {[row1 EXCEPT !.contexts = {Facet(row1.key, bytes)}],
                       [row2 EXCEPT !.contexts = {Facet(row2.key, bytes)}]}
    [] body = "replacement" ->
         (Records \ {Observation("t1")})
         \cup {[Observation("t1") EXCEPT !.selected[<<101>>] = "replacement"]}
    [] OTHER -> Records

EdgeEntry(ref, claimed, mode) ==
  [from |-> SourceEndpoint, relation |-> Relation,
   provenance |-> IF mode \in {"mixed-batch", "changed-provenance"}
                  THEN "reviewed-rule" ELSE "model",
   reference |-> ref, claim |-> claimed,
   evidence |-> IF mode = "mixed-batch" THEN {1} ELSE EvidenceKeys(mode),
   submitted |-> IF claimed = "ambiguous" THEN CandidateClaim(mode) ELSE <<>>]

MultiEdgeEntries ==
  <<EdgeEntry(Canonical, "t1", "committed"),
    [EdgeEntry(OtherTarget, "t2", "committed") EXCEPT
       !.provenance = "reviewed-rule"]>>

GrantBatchEntries ==
  <<EdgeEntry(BoundOnly, "t2", "committed"), EdgeEntry(BoundOnly, "t1", "committed")>>

OrderedBatchEntries ==
  <<[EdgeEntry(BrokenEndpoint, "none", "committed") EXCEPT !.evidence = Keys],
    [EdgeEntry(OtherTarget, "t2", "committed") EXCEPT
       !.provenance = "reviewed-rule"]>>

BrokenClaimSuffix == <<EdgeEntry(BrokenEndpoint, "t2", "committed")>>
InvalidClaimEntries ==
  <<EdgeEntry(DisjointBounds, "t1", "committed"),
    EdgeEntry(BrokenEndpoint, "t2", "committed")>>

MixedClaimSuffix ==
  <<[EdgeEntry(BrokenEndpoint, "none", "committed") EXCEPT !.evidence = {MaxEvidence}],
    [EdgeEntry(BoundOnly, "ambiguous", "committed") EXCEPT
       !.provenance = "inferred-exact", !.evidence = {MaxEvidence}]>>

MixedNeighborSuffix(ref, mode) ==
  LET exact == [EdgeEntry(ref, "ambiguous", "grant-exact-pair") EXCEPT !.evidence = {1}]
      wildcard == [EdgeEntry(ref, "ambiguous", "grant-mixed-neighbor-with-z") EXCEPT !.evidence = {MaxEvidence}]
  IN CASE mode = "grant-mixed-neighbor-with-z" -> <<exact, wildcard>>
       [] mode = "grant-mixed-neighbor-missing-exact" -> <<wildcard>>
       [] OTHER -> <<exact>>

EdgesFrame(ref, claimed, mode) ==
  LET suffix == CASE mode = "valid-prefix-broken-claim" -> BrokenClaimSuffix
                   [] mode = "mixed-batch" -> MixedClaimSuffix
                   [] mode = "grant-exact-neighbor" -> <<EdgeEntry(CrossKind, "t2", mode)>>
                   [] mode \in MixedNeighborModes -> MixedNeighborSuffix(ref, mode)
                   [] mode \in CompositionModes ->
                        <<[EdgeEntry(BoundOnly, "none", "committed") EXCEPT !.provenance = "reviewed-rule"]>>
                   [] OTHER -> <<>> IN
    [entries |-> CASE mode = "multi-edge" -> MultiEdgeEntries
                   [] mode = "ordered-batch" -> OrderedBatchEntries
                   [] mode = "broken-batch" -> InvalidClaimEntries
                   [] mode = "grant-complete" -> GrantBatchEntries
                   [] mode \in {"grant-omitted", "grant-individual"} -> SubSeq(GrantBatchEntries, 1, 1)
                   [] mode = "grant-opaque-peer" -> SubSeq(GrantBatchEntries, 2, 2)
                   [] OTHER -> <<EdgeEntry(ref, claimed, mode)>> \o suffix,
     tailBytes |-> IF mode = "invalid-tail" THEN <<0>> ELSE <<>>]

Primary(input) == input.edges.entries[1]

AuthorityMembers(authority) ==
  UNION {authority.scopes[i].members : i \in DOMAIN authority.scopes}

LiveMembers(authority) == AuthorityMembers(authority) \ authority.retired

LiveRows(authority, rows) ==
  LET live == LiveMembers(authority) IN {r \in rows : r.target \in live}

FreshScope(scope) ==
  /\ scope.authorityGeneration = scope.generation
  /\ scope.missingComplete = 0
  /\ scope.observedSweeps # {}
  /\ scope.observedSweeps \subseteq scope.completedSweeps

WholeCensus(authority, rows) ==
  /\ authority.resourceCount = Cardinality(rows)
  /\ AuthorityMembers(authority) = {r.target : r \in rows}

CandidateAuthorityComplete(authority, rows) ==
  /\ DOMAIN authority.scopes # {}
  /\ WholeCensus(authority, rows)
  /\ \A i \in DOMAIN authority.scopes :
       /\ authority.scopes[i].outcome = "complete"
       /\ FreshScope(authority.scopes[i])
       /\ authority.scopes[i].selectedPrefixes = {}

CandidateAuthoritySound(authority) ==
  /\ authority.resourceCount = Cardinality(Targets)
  /\ DOMAIN authority.scopes \subseteq ScopeIndices
  /\ authority.retired \subseteq Targets
  /\ \A i \in DOMAIN authority.scopes :
       LET scope == authority.scopes[i] IN
         /\ scope.outcome \in ScopeStates
         /\ scope.generation \in 7..8
         /\ scope.authorityGeneration \in 7..8
         /\ scope.members \subseteq Targets
         /\ scope.selectedPrefixes \subseteq {"prefix"}
         /\ scope.missingComplete = 0
         /\ scope.completedSweeps \subseteq scope.observedSweeps
         /\ scope.observedSweeps \subseteq ScopeIndices

AuthorityFailure(authority, rows) ==
  LET scopes == {authority.scopes[i] : i \in DOMAIN authority.scopes} IN
    IF scopes = {} THEN "missing-authority"
    ELSE IF \E s \in scopes : s.outcome # "complete" THEN "partial-authority"
    ELSE IF \E s \in scopes : ~FreshScope(s) THEN "stale-authority"
    ELSE IF \E s \in scopes : s.selectedPrefixes # {} THEN "prefix-authority"
    ELSE IF ~WholeCensus(authority, rows) THEN "absent-authority"
    ELSE "none"

RecordsDigest(frame) == <<frame.body, frame.complete, frame.grants, frame.tailBytes>>
EdgesDigest(frame) == <<frame.entries, frame.tailBytes>>
FrameDigests(recordsFrame, authorityFrame, edgesFrame) ==
  [records |-> RecordsDigest(recordsFrame), authority |-> authorityFrame,
   edges |-> EdgesDigest(edgesFrame)]

InputDigests(input) == FrameDigests(input.records, input.authority, input.edges)

SnapshotInput(ref, claimed, mode) ==
  LET recordsFrame == RecordsFrame(mode)
      authorityFrame == CandidateAuthority(mode)
      edgesFrame == EdgesFrame(ref, claimed, mode)
      committedRecords == CASE mode = "detached-records" -> RecordsFrame("committed")
                            [] mode = "changed-coverage" -> RecordsFrame("partial")
                            [] OTHER -> recordsFrame
      committedAuthority == IF mode = "changed-authority"
                           THEN CandidateAuthority("committed") ELSE authorityFrame
      committedEdges == CASE mode \in {"detached-edges", "changed-edges"} ->
                                EdgesFrame(Canonical, claimed, "committed")
                         [] mode = "changed-claim" ->
                              EdgesFrame(ref, IF claimed = "t1" THEN "t2" ELSE "t1", "committed")
                         [] mode = "changed-submitted" ->
                              EdgesFrame(ref, claimed, "reversed-candidates")
                         [] mode \in {"lost-evidence", "changed-provenance"} ->
                              EdgesFrame(ref, claimed, "committed")
                         [] OTHER -> edgesFrame
      committedDirectory == FrameDigests(committedRecords, committedAuthority, committedEdges)
      directory == CASE mode = "detached-records" ->
                          [committedDirectory EXCEPT !.records = RecordsDigest(recordsFrame)]
                     [] mode = "detached-edges" ->
                          [committedDirectory EXCEPT !.edges = EdgesDigest(edgesFrame)]
                     [] OTHER -> committedDirectory
  IN [header |-> [directory |-> committedDirectory], directory |-> directory,
      pinned |-> mode \in PinnedModes, pins |-> committedDirectory,
      records |-> recordsFrame, authority |-> authorityFrame, edges |-> edgesFrame,
      suppliedBody |-> IF mode = "census-subset" THEN "partial" ELSE recordsFrame.body]

WithEntries(input, entries) ==
  LET edges == [input.edges EXCEPT !.entries = entries]
      directory == [input.directory EXCEPT !.edges = EdgesDigest(edges)] IN
    [input EXCEPT !.edges = edges, !.directory = directory,
                  !.header.directory = directory, !.pins = directory]

Census(input) == RecordsRows(input.suppliedBody)
CensusMatches(input, rows) == input.records.complete /\ rows = RecordsRows(input.records.body)

FrameFailure(input) ==
  IF input.directory # input.header.directory THEN "detached-directory"
  ELSE IF InputDigests(input) # input.directory THEN "frame-digest"
  ELSE IF input.pinned /\ InputDigests(input) # input.pins THEN "pin-mismatch"
  ELSE IF input.records.tailBytes # <<>> THEN "invalid-trailing-records"
  ELSE IF input.edges.tailBytes # <<>> THEN "invalid-trailing-frame"
  ELSE "none"

InScope(ref, record) ==
  /\ ref.account = record.key.account
  /\ ref.region = record.key.region
  /\ record.key.kind \in ref.kinds

PathPrefix(path, other) ==
  /\ Len(path) <= Len(other)
  /\ SubSeq(other, 1, Len(path)) = path

ScalarTruth(term, values, opaque) ==
  IF term.path \in opaque THEN "opaque"
  ELSE IF term.path \in DOMAIN values
       THEN IF values[term.path] = term.value THEN "match" ELSE "mismatch"
       ELSE "mismatch"

AndTruth(results) ==
  IF \E i \in DOMAIN results : results[i] = "mismatch" THEN "mismatch"
  ELSE IF \E i \in DOMAIN results : results[i] = "opaque" THEN "opaque"
  ELSE "match"

BoundTerms(ref) == SelectSeq(ref.terms, LAMBDA term: term.mode = "bound")
OtherTerms(ref) == SelectSeq(ref.terms, LAMBDA term: term.mode # "bound")
TermSet(ref) == {ref.terms[i] : i \in DOMAIN ref.terms}

SelectedResults(ref, row) ==
  LET terms == OtherTerms(ref) IN
    [i \in DOMAIN terms |->
      IF terms[i].mode = "canonical"
      THEN IF terms[i].value = row.key.id THEN "match" ELSE "mismatch"
      ELSE ScalarTruth(terms[i], row.selected, row.selectedOpaque)]

ContextResults(ref, facet) ==
  LET terms == BoundTerms(ref)
      payload == BoundPayload(facet.bytes) IN
    [i \in DOMAIN terms |-> ScalarTruth(terms[i], payload.values, payload.opaque)]

NonBoundTermsHold(ref, record) == AndTruth(SelectedResults(ref, record)) = "match"

BoundTruth(ref, row) ==
  IF BoundTerms(ref) = <<>> THEN "match"
  ELSE IF ~row.contextsKnown THEN "opaque"
  ELSE LET results == {AndTruth(ContextResults(ref, c)) : c \in row.contexts} IN
    IF "match" \in results THEN "match"
    ELSE IF "opaque" \in results THEN "opaque"
    ELSE "mismatch"

TermsTruth(ref, record) ==
  LET selected == AndTruth(SelectedResults(ref, record)) IN
    IF selected = "mismatch" THEN "mismatch"
    ELSE AndTruth(<<selected, BoundTruth(ref, record)>>)

TermsHold(ref, record) == TermsTruth(ref, record) = "match"

CandidateCensusDeterminate(ref, records) ==
  \A r \in records : InScope(ref, r) => TermsTruth(ref, r) # "opaque"

KnownEmptyContext(frame, row) == frame.complete /\ row.contextsKnown /\ row.contexts = {}

Matches(ref, record) == InScope(ref, record) /\ TermsHold(ref, record)

BoundPrefixConflict(ref) ==
  \E a, b \in TermSet(ref) :
    /\ a.mode = "bound"
    /\ b.mode = "bound"
    /\ ((PathPrefix(a.path, b.path) /\ Len(a.path) < Len(b.path))
       \/ (PathPrefix(b.path, a.path) /\ Len(b.path) < Len(a.path)))

SamePathConflict(ref) ==
  \E a, b \in TermSet(ref) :
    /\ a.mode = b.mode
    /\ a.path = b.path
    /\ a.value # b.value

SameKeyConflict(ref) == SamePathConflict(ref) \/ BoundPrefixConflict(ref)

Consistent(ref) == ~SameKeyConflict(ref)

NamesByValue(ref, t) ==
  \E term \in TermSet(ref) :
    \/ (term.mode = "canonical" /\ term.value = Id(t))
    \/ (term.mode = "selected" /\ term.value = SelectedValue(t))

Cands(ref) == {t \in Targets : Matches(ref, Observation(t))}
LiveCands(ref, authority) == Cands(ref) \cap LiveMembers(authority)

CandidatesFrom(ref, records) ==
  {record.target : record \in {r \in records : Matches(ref, r)}}

Wide == {s \in SUBSET Targets : Cardinality(s) >= 2}

DirectedEdge(from, to, relation, provenance, evidenceKeys) ==
  [from |-> from, target |-> to, relation |-> relation,
   provenance |-> provenance, sources |-> evidenceKeys]

OrderedBatchEdges ==
  <<DirectedEdge(SourceEndpoint, "t2", Relation, "reviewed-rule", Keys)>>

NoEdge == DirectedEdge("none", "none", "none", "none", {})
MultiEdgeBatch ==
  <<DirectedEdge(SourceEndpoint, "t1", Relation, "model", Keys),
    DirectedEdge(SourceEndpoint, "t2", Relation, "reviewed-rule", Keys)>>
ExactGrantBatch ==
  <<DirectedEdge(SourceEndpoint, "t2", Relation, "model", Keys),
    DirectedEdge(SourceEndpoint, "t1", Relation, "model", Keys)>>
MixedGrantBatch == <<DirectedEdge(SourceEndpoint, "t1", Relation, "model", Keys)>>
ExactNeighborBatch == <<DirectedEdge(SourceEndpoint, "t2", Relation, "model", Keys)>>
BatchProjections == {<<>>, MultiEdgeBatch, OrderedBatchEdges, ExactGrantBatch,
                     MixedGrantBatch, ExactNeighborBatch}
EmptyViews == [k \in Keys |-> NoEdge]
EmptyBatchViews == [k \in Keys |-> <<>>]

Outcome(status, candidateSet, keySet, edge, reason, provenance) ==
  [status |-> status,
   candidates |-> candidateSet,
   evidence |-> keySet,
   edge |-> edge,
   reason |-> reason,
   provenance |-> provenance,
   standalone |-> status \in {"resolved", "ambiguous"},
   submitted |-> <<>>,
   retained |-> <<>>]

Empty == Outcome("none", {}, {}, NoEdge, "none", "none")
RejectedForEvidence(reason, evidenceKeys) ==
  Outcome("rejected", {}, evidenceKeys, NoEdge, reason, "none")
RejectedFor(reason) == RejectedForEvidence(reason, Keys)
Rejected == RejectedFor("conflict")
EndpointRejected == RejectedFor("term-mismatch")
UnresolvedWith(evidenceKeys) == Outcome("unresolved", {}, evidenceKeys, NoEdge, "none", "model")
Unresolved == UnresolvedWith(Keys)
AmbiguousWith(candidateSet, evidenceKeys) ==
  Outcome("ambiguous", candidateSet, evidenceKeys, NoEdge, "none", "model")
Ambiguous(candidateSet) == AmbiguousWith(candidateSet, Keys)
UnverifiedAmbiguity(entry) ==
  [Outcome("unverified", {}, entry.evidence, NoEdge, "none", entry.provenance)
   EXCEPT !.submitted = entry.submitted]
ResolvedWithProvenance(t, evidenceKeys, provenance) ==
  Outcome("resolved", {t}, evidenceKeys,
          DirectedEdge(SourceEndpoint, t, Relation, provenance, evidenceKeys),
          "none", provenance)
ResolvedWith(t, evidenceKeys) == ResolvedWithProvenance(t, evidenceKeys, "model")
ResolvedAt(t) == ResolvedWith(t, Keys)

RejectionReasons == {"conflict", "not-ambiguous", "out-of-scope",
                     "term-mismatch", "not-unique", "candidate-mismatch",
                     "incomplete-census", "partial-authority", "missing-authority",
                     "stale-authority", "absent-authority", "prefix-authority",
                     "missing-source", "unknown-contexts", "context-owner",
                     "detached-directory", "frame-digest", "pin-mismatch",
                     "missing-grant", "incomplete-grant-batch",
                     "invalid-trailing-records", "invalid-trailing-frame"}

Edges ==
  {NoEdge} \cup {DirectedEdge(SourceEndpoint, t, Relation, p, s) :
                 t \in Targets, p \in Provenances, s \in EvidenceSets}

Projects(outcome, key) ==
  /\ outcome.standalone
  /\ outcome.edge # NoEdge
  /\ key \in outcome.edge.sources

EdgeUnder(outcome, key) ==
  IF Projects(outcome, key) THEN outcome.edge ELSE NoEdge

BatchOnly(outcome) == [outcome EXCEPT !.standalone = FALSE]

SectionScoped(input, outcome) ==
  IF input.pinned /\ Len(input.edges.entries) > 1 THEN BatchOnly(outcome) ELSE outcome

ExtractedStatus(outcome) ==
  IF ~outcome.standalone /\ outcome.status \in {"resolved", "ambiguous"}
  THEN "unverified" ELSE outcome.status

CandidateListExact(found, submitted) ==
  IF /\ Len(submitted) = Cardinality(found)
     /\ \A i \in DOMAIN submitted : submitted[i] \in found
  THEN \A i \in 1..(Len(submitted) - 1) :
         ResourceKeyLess(ResourceKey(submitted[i]), ResourceKey(submitted[i + 1]))
  ELSE FALSE

AmbiguityAdmission(found, entry) ==
  IF Cardinality(found) < 2 THEN RejectedForEvidence("not-ambiguous", entry.evidence)
  ELSE IF CandidateListExact(found, entry.submitted)
       THEN [AmbiguousWith(found, entry.evidence) EXCEPT !.provenance = entry.provenance]
       ELSE RejectedForEvidence("candidate-mismatch", entry.evidence)

InputFailure(input, records) ==
  LET failure == FrameFailure(input) IN
    IF failure # "none" THEN failure
    ELSE IF ~CensusMatches(input, records) THEN "incomplete-census"
    ELSE LET authorityFailure == AuthorityFailure(input.authority, records) IN
      IF authorityFailure # "none" THEN authorityFailure
      ELSE IF ~CensusContextsOwned(records) THEN "context-owner"
      ELSE "none"

AdmissionFor(entry, live) ==
  LET ref == entry.reference
      claimed == entry.claim IN
    IF claimed = "none"
    THEN [UnresolvedWith(entry.evidence) EXCEPT !.provenance = entry.provenance]
    ELSE IF ~Consistent(ref) THEN RejectedForEvidence("conflict", entry.evidence)
    ELSE IF ~(\E r \in live : r.target = entry.from)
         THEN RejectedForEvidence("missing-source", entry.evidence)
         ELSE IF ~CandidateCensusDeterminate(ref, live)
              THEN RejectedForEvidence("unknown-contexts", entry.evidence)
         ELSE LET found == CandidatesFrom(ref, live) IN
           IF claimed = "ambiguous" THEN AmbiguityAdmission(found, entry)
           ELSE IF ~(\E r \in live : r.target = claimed /\ InScope(ref, r))
                THEN RejectedForEvidence("out-of-scope", entry.evidence)
           ELSE IF claimed \notin found THEN RejectedForEvidence("term-mismatch", entry.evidence)
           ELSE IF found = {claimed}
                THEN Outcome("resolved", found, entry.evidence,
                       DirectedEdge(entry.from, claimed, entry.relation,
                                    entry.provenance, entry.evidence),
                       "none", entry.provenance)
           ELSE RejectedForEvidence("not-unique", entry.evidence)

GrantRows(ref, grant, expected, live) ==
  {r \in live : InScope(ref, r) /\ r.key.kind \in grant.kinds
                /\ (expected = Wildcard \/ r.key.id = expected)}

GrantMatches(ref, grant, expected, live) ==
  CandidatesFrom(ref, GrantRows(ref, grant, expected, live))

ResolutionRequest(entry, grant, live) ==
  LET exact == {r.key.id : r \in {row \in live : row.target = entry.claim}} \cap grant.expected IN
    IF exact = {} THEN Wildcard ELSE CHOOSE id \in exact : TRUE

AmbiguityRequests(entry, grant, live) ==
  LET submitted == {entry.submitted[i] : i \in DOMAIN entry.submitted}
      rows == {r \in live : r.target \in submitted}
      ids == {r.key.id : r \in rows} IN
    IF Wildcard \notin grant.expected THEN ids
    ELSE IF /\ ids # {}
            /\ ids \subseteq grant.expected \ {Wildcard}
            /\ \A id \in ids : Cardinality({r \in rows : r.key.id = id}) >= 2
         THEN ids ELSE {Wildcard}

GrantedAdmission(entry, grants, live) ==
  LET ref == entry.reference
      key == EntryGrantKey(entry)
      claimed == entry.claim IN
    IF claimed = "none" THEN AdmissionFor(entry, live)
    ELSE IF ~Consistent(ref) THEN RejectedForEvidence("conflict", entry.evidence)
    ELSE IF ~(\E r \in live : r.target = entry.from)
         THEN RejectedForEvidence("missing-source", entry.evidence)
    ELSE IF key \notin DOMAIN grants
         THEN IF claimed = "ambiguous" THEN UnverifiedAmbiguity(entry)
              ELSE RejectedForEvidence("missing-grant", entry.evidence)
    ELSE LET grant == grants[key]
             requests == IF claimed = "ambiguous" THEN AmbiguityRequests(entry, grant, live)
                         ELSE {ResolutionRequest(entry, grant, live)} IN
      IF requests = {} \/ ~(requests \subseteq grant.expected)
      THEN RejectedForEvidence("missing-grant", entry.evidence)
      ELSE LET rows == UNION {GrantRows(ref, grant, id, live) : id \in requests} IN
        IF ~CandidateCensusDeterminate(ref, rows)
        THEN RejectedForEvidence("unknown-contexts", entry.evidence)
        ELSE LET matching == {r \in rows : TermsHold(ref, r)}
                 found == {r.target : r \in matching} IN
          IF claimed = "ambiguous"
          THEN IF \E id \in requests \ {Wildcard} :
                    Cardinality({r \in matching : r.key.id = id}) < 2
               THEN RejectedForEvidence("not-ambiguous", entry.evidence)
               ELSE AmbiguityAdmission(found, entry)
          ELSE IF claimed \notin found THEN RejectedForEvidence("term-mismatch", entry.evidence)
          ELSE IF found = {claimed} THEN ResolvedWithProvenance(claimed, entry.evidence, entry.provenance)
          ELSE RejectedForEvidence("not-unique", entry.evidence)

BatchClaimOutcomes(input, records) ==
  LET entries == input.edges.entries
      live == LiveRows(input.authority, records) IN
    [i \in DOMAIN entries |->
      IF input.pinned THEN SectionScoped(input, GrantedAdmission(entries[i], input.records.grants, live))
      ELSE AdmissionFor(entries[i], live)]

RepresentsExactAmbiguity(entry, outcome, grant, id, found, live) ==
  /\ outcome.status = "ambiguous"
  /\ id \in AmbiguityRequests(entry, grant, live)
  /\ found \subseteq outcome.candidates

VerifiedTargets(group, outcomes) ==
  UNION {outcomes[i].candidates :
           i \in {j \in group : outcomes[j].status \in {"resolved", "ambiguous"}}}

GrantBatchComplete(grants, entries, live, outcomes, wholeSnapshot) ==
  \A key \in DOMAIN grants :
    LET grant == grants[key]
        ref == key[4]
        group == {i \in DOMAIN entries : EntryGrantKey(entries[i]) = key} IN
      IF group = {} THEN ~wholeSnapshot
      ELSE \A id \in grant.expected :
        LET rows == GrantRows(ref, grant, id, live) IN
          /\ CandidateCensusDeterminate(ref, rows)
          /\ LET found == CandidatesFrom(ref, rows) IN
               IF id = Wildcard THEN found \subseteq VerifiedTargets(group, outcomes)
               ELSE CASE found = {} -> TRUE
                       [] Cardinality(found) = 1 ->
                            \E i \in group : outcomes[i].status = "resolved" /\ outcomes[i].candidates = found
                       [] OTHER ->
                            \E i \in group : RepresentsExactAmbiguity(entries[i], outcomes[i], grant, id, found, live)

PublishedBatchEdges(input, records, admitted) ==
  IF admitted.status \in {"none", "rejected"} THEN <<>>
  ELSE LET outcomes == BatchClaimOutcomes(input, records)
           edges == [i \in DOMAIN outcomes |-> outcomes[i].edge] IN
    SelectSeq(edges, LAMBDA edge: edge # NoEdge)

BatchServedEdges(edges, key) ==
  SelectSeq(edges, LAMBDA edge: key \in edge.sources)

RetainedOutcome(entry, outcome) ==
  [status |-> outcome.status, reference |-> entry.reference, from |-> entry.from,
   relation |-> entry.relation, provenance |-> outcome.provenance,
   candidates |-> IF outcome.status = "unverified" THEN outcome.submitted
                 ELSE SelectSeq(entry.submitted, LAMBDA t: t \in outcome.candidates),
   evidence |-> outcome.evidence, edge |-> outcome.edge]

Admission(input, records, wholeSnapshot) ==
  LET failure == InputFailure(input, records)
      entries == input.edges.entries IN
    IF failure # "none" THEN RejectedForEvidence(failure, Primary(input).evidence)
    ELSE LET outcomes == BatchClaimOutcomes(input, records)
             rejected == {i \in DOMAIN outcomes : outcomes[i].status = "rejected"} IN
      IF rejected # {}
      THEN LET first == CHOOSE i \in rejected : \A j \in rejected : i <= j IN
             RejectedForEvidence(outcomes[first].reason, Primary(input).evidence)
      ELSE IF input.pinned /\ ~GrantBatchComplete(input.records.grants, entries,
                         LiveRows(input.authority, records), outcomes, wholeSnapshot)
           THEN RejectedForEvidence("incomplete-grant-batch", Primary(input).evidence)
      ELSE LET retained ==
             [i \in 1..(Len(outcomes) - 1) |-> RetainedOutcome(entries[i + 1], outcomes[i + 1])]
           IN [outcomes[1] EXCEPT !.retained =
                SelectSeq(retained, LAMBDA entry:
                  entry.status \in {"unresolved", "ambiguous", "unverified"})]

StandalonePrefix(input, records) ==
  Admission(WithEntries(input, <<Primary(input)>>), records, FALSE)

ComposedProof(input, prefix) ==
  IF input.pinned /\ (\E i \in 2..Len(input.edges.entries) : input.edges.entries[i].claim = "none")
  THEN Empty ELSE prefix

ThirdInputs ==
  {[reference |-> Contradictory, claim |-> c] : c \in Claims}
  \cup {[reference |-> BoundConflict, claim |-> c] : c \in Claims}
  \cup {[reference |-> BoundPrefixSameValue, claim |-> c] : c \in Targets}
  \cup {[reference |-> SelectedOnly, claim |-> "t1"]}
  \cup {[reference |-> BrokenEndpoint, claim |-> t] : t \in Targets}
  \cup {[reference |-> Mismatched, claim |-> c] : c \in Targets \ Cands(Mismatched)}
  \cup {[reference |-> BoundOnly, claim |-> c] : c \in {"ambiguous", "t1"}}

AdverseInputs ==
  {[reference |-> DisjointBounds, claim |-> "t1", mode |-> m] :
     m \in DetachedModes \cup (ChangedModes \ {"changed-submitted"})
           \cup {"invalid-tail", "invalid-records-tail", "failed-coverage", "census-subset"}}
  \cup {[reference |-> Canonical, claim |-> "t1", mode |-> "multi-edge"],
        [reference |-> BrokenEndpoint, claim |-> "none", mode |-> "ordered-batch"],
        [reference |-> DisjointBounds, claim |-> "t1", mode |-> "broken-batch"],
        [reference |-> BoundOnly, claim |-> "t1", mode |-> "grant-mixed"]}
  \cup {[reference |-> BoundOnly, claim |-> "ambiguous", mode |-> m] :
         m \in {"grant-wildcard", "grant-missing"}}
  \cup {[reference |-> BoundOnly, claim |-> "t1", mode |-> "grant-wildcard"]}
  \cup {[reference |-> BoundOnly, claim |-> "t1", mode |-> m] : m \in CompositionModes}
  \cup (IF "t3" \in Targets THEN
          {[reference |-> CrossKind, claim |-> "ambiguous", mode |-> "grant-exact-pair"],
           [reference |-> CrossKind, claim |-> "ambiguous", mode |-> "grant-exact-neighbor"],
           [reference |-> CrossCanonical, claim |-> "t1", mode |-> "grant-wildcard-unique"],
           [reference |-> MixedNeighborRef, claim |-> "t2", mode |-> "grant-mixed-neighbor"]}
        ELSE {})
  \cup {[reference |-> DisjointBounds, claim |-> "t1", mode |-> m] :
          m \in IncompleteCandidateAuthorityModes}
  \cup {[reference |-> BoundOnly, claim |-> "t1", mode |-> m] :
          m \in {"partial", "changed-coverage"}}
  \cup {[reference |-> BoundOnly, claim |-> "ambiguous", mode |-> m] :
          m \in IncompleteModes \cup BadListModes \cup {"invalid-tail"}}
  \cup {[reference |-> ref, claim |-> "t1", mode |-> "scalar-opacity"] : ref \in ScalarReferences}
  \cup {[reference |-> ScalarReference(m, << <<11>>, <<12>> >>),
         claim |-> "t1", mode |-> "scalar-indeterminate"] : m \in ScalarModes}
  \cup {[reference |-> ref, claim |-> "t1", mode |-> "selected-opacity"] :
          ref \in {SelectedBound, SelectedBoundField}}
  \cup {[reference |-> SelectedBound, claim |-> "t1", mode |-> m] : m \in ContextBindingModes}
  \cup {[reference |-> DisjointBounds, claim |-> "t1", mode |-> m] :
          m \in {"valid-prefix-broken-claim", "mixed-batch"}}
  \cup {[reference |-> BoundOnly, claim |-> "ambiguous", mode |-> "unknown-contexts"],
        [reference |-> BoundOnly, claim |-> "ambiguous", mode |-> "changed-submitted"],
        [reference |-> BoundOnly, claim |-> "ambiguous", mode |-> "unrelated-contexts"],
        [reference |-> SelectedBound, claim |-> "t1", mode |-> "unknown-selected-mismatch"],
        [reference |-> DisjointBounds, claim |-> "ambiguous", mode |-> "false-ambiguity"],
        [reference |-> DisjointBounds, claim |-> "none", mode |-> "failed-coverage"],
        [reference |-> Canonical, claim |-> "t1", mode |-> "unattested"],
        [reference |-> SelectedOther, claim |-> "none", mode |-> "unknown-contexts"]}

PinnedAdverseInputs ==
  {[claim |-> "t2", mode |-> m] : m \in {"grant-omitted", "grant-individual"}}
  \cup {[claim |-> "t1", mode |-> m] : m \in
           {"grant-opaque-peer", "grant-mixed-opaque", "grant-unrelated-omitted"}}
  \cup {[claim |-> "none", mode |-> "grant-ambiguity-omitted"]}
  \cup (IF "t3" \in Targets THEN {[claim |-> "t1", mode |-> "grant-opaque-tail"]} ELSE {})

RetirementAdverseInputs ==
  {[claim |-> "t2", mode |-> "retired-competitor"],
   [claim |-> "t1", mode |-> "retired-source"]}

NoPublishedInput == SnapshotInput(DisjointBounds, "none", "committed")
AcceptedInput == SnapshotInput(DisjointBounds, "t1", "committed")
MultiEdgeInput == SnapshotInput(Canonical, "t1", "multi-edge")
OrderedBatchInput == SnapshotInput(BrokenEndpoint, "none", "ordered-batch")
RejectedBatchInput == SnapshotInput(DisjointBounds, "t1", "broken-batch")
ExactGrantInput == SnapshotInput(BoundOnly, "t2", "grant-complete")
OmittedGrantInput == SnapshotInput(BoundOnly, "t2", "grant-omitted")
OpaquePeerGrantInput == SnapshotInput(BoundOnly, "t1", "grant-opaque-peer")
MixedGrantInput == SnapshotInput(BoundOnly, "t1", "grant-mixed")
MixedNeighborInput == SnapshotInput(MixedNeighborRef, "t2", "grant-mixed-neighbor")
MixedNeighborWithZInput == SnapshotInput(MixedNeighborRef, "t2", "grant-mixed-neighbor-with-z")
ExactNeighborInput == SnapshotInput(CrossKind, "ambiguous", "grant-exact-neighbor")
WildcardUniqueInput == SnapshotInput(CrossCanonical, "t1", "grant-wildcard-unique")
ValidCompositionInput == SnapshotInput(BoundOnly, "t1", "grant-recomposed-valid")
MixedRetirementInput == SnapshotInput(BoundOnly, "t1", "retired-competitor")
SeedInputs == {AcceptedInput, MixedRetirementInput, ExactGrantInput, MixedNeighborWithZInput}
EvidenceSubsetInput == SnapshotInput(DisjointBounds, "t1", "evidence-subset")
LostEvidenceInput == SnapshotInput(DisjointBounds, "t1", "lost-evidence")
MixedBatchInput == SnapshotInput(DisjointBounds, "t1", "mixed-batch")
ReplacementInputs == {SnapshotInput(SelectedOnly, "t1", "committed"),
                      SnapshotInput(SelectedBound, "t1", "unknown-selected-mismatch"),
                      SnapshotInput(SelectedBoundField, "t1", "selected-opacity"),
                      SnapshotInput(SelectedBound, "t1", "shared-context-bytes"),
                      EvidenceSubsetInput, MixedBatchInput, MultiEdgeInput, OrderedBatchInput,
                      MixedNeighborInput, MixedNeighborWithZInput, ExactNeighborInput,
                      WildcardUniqueInput, ValidCompositionInput}
                      \cup {SnapshotInput(ref, "t1", "scalar-opacity") : ref \in ScalarReferences}

VARIABLES attempt, stage, reference, claim, inputMode, tail, observed, evidence,
          decision, seed, queried, viewed, batchViewed, priorQueried, priorViews,
          repeatQueried, repeatViews, published, publishedAt, publishedInput,
          publishedEdges, failedReplay, replayed

vars == <<attempt, stage, reference, claim, inputMode, tail, observed, evidence,
          decision, seed, queried, viewed, batchViewed, priorQueried, priorViews,
          repeatQueried, repeatViews, published, publishedAt, publishedInput,
          publishedEdges, failedReplay, replayed>>

CurrentInput == IF attempt = 2 THEN publishedInput ELSE SnapshotInput(reference, claim, inputMode)

replayViews ==
  IF replayed = Empty THEN [k \in {} |-> NoEdge]
  ELSE [k \in Keys |-> EdgeUnder(replayed, k)]

BatchProjectionInputs == {MultiEdgeInput, OrderedBatchInput, ExactGrantInput, MixedNeighborInput,
                          MixedNeighborWithZInput, ExactNeighborInput, WildcardUniqueInput,
                          ValidCompositionInput}

replayBatchViews ==
  IF replayed = Empty \/ publishedInput \notin BatchProjectionInputs THEN EmptyBatchViews
  ELSE LET edges == PublishedBatchEdges(publishedInput, Census(publishedInput), replayed) IN
    [k \in Keys |-> BatchServedEdges(edges, k)]

checked == {r.target : r \in observed}
liveObserved == LiveRows(CurrentInput.authority, observed)
candidates == CandidatesFrom(reference, liveObserved)

BoundPrefixSameValueRejected ==
  (stage = "decided" /\ reference = BoundPrefixSameValue /\ claim \in Targets) =>
    /\ BoundPrefixConflict(reference)
    /\ decision = Rejected
    /\ decision.reason = "conflict"
    /\ decision.edge = NoEdge

DefaultPublishedEdges == <<>>
NoReplayFailures == [invalidTail |-> Empty, stalePin |-> Empty]

Init ==
  /\ attempt = 1
  /\ stage = "choose"
  /\ reference = DisjointBounds
  /\ claim = "t1"
  /\ inputMode = "committed"
  /\ tail = "pending"
  /\ observed = {}
  /\ evidence = {}
  /\ decision = Empty
  /\ seed = Empty
  /\ queried = {}
  /\ viewed = EmptyViews
  /\ batchViewed = EmptyBatchViews
  /\ priorQueried = {}
  /\ priorViews = EmptyViews
  /\ repeatQueried = {}
  /\ repeatViews = EmptyViews
  /\ published = Empty
  /\ publishedAt = 0
  /\ publishedInput = NoPublishedInput
  /\ publishedEdges = DefaultPublishedEdges
  /\ failedReplay = NoReplayFailures
  /\ replayed = Empty

Choose ==
  /\ stage = "choose"
  /\ stage' = "scan"
  /\ observed' = {}
  /\ evidence' = {}
  /\ decision' = Empty
  /\ queried' = {}
  /\ viewed' = EmptyViews
  /\ batchViewed' = EmptyBatchViews
  /\ IF attempt = 1
     THEN \/ /\ reference' = DisjointBounds
             /\ claim' = "t1"
             /\ inputMode' = "committed"
          \/ /\ reference' = BoundOnly
             /\ claim' = "t1"
             /\ inputMode' = "retired-competitor"
          \/ /\ reference' = BoundOnly
             /\ claim' = "t2"
             /\ inputMode' = "grant-complete"
          \/ /\ "t3" \in Targets
             /\ reference' = MixedNeighborRef
             /\ claim' = "t2"
             /\ inputMode' = "grant-mixed-neighbor-with-z"
     ELSE IF attempt = 2
          THEN /\ reference' = Primary(publishedInput).reference
               /\ claim' = Primary(publishedInput).claim
               /\ inputMode' = CASE publishedInput = MixedRetirementInput -> "retired-competitor"
                                 [] publishedInput = ExactGrantInput -> "grant-complete"
                                 [] publishedInput = MixedNeighborWithZInput -> "grant-mixed-neighbor-with-z"
                                 [] OTHER -> "committed"
     ELSE IF publishedInput = MixedNeighborWithZInput
          THEN /\ reference' = MixedNeighborRef
               /\ claim' = "t2"
               /\ inputMode' \in MixedNeighborWithZModes
     ELSE IF publishedInput = ExactGrantInput
          THEN /\ reference' = BoundOnly
               /\ \E i \in PinnedAdverseInputs : claim' = i.claim /\ inputMode' = i.mode
     ELSE IF publishedInput = MixedRetirementInput
          THEN /\ reference' = BoundOnly
               /\ \E i \in RetirementAdverseInputs : claim' = i.claim /\ inputMode' = i.mode
          ELSE \/ /\ inputMode' = "committed"
                  /\ \E i \in ThirdInputs : reference' = i.reference /\ claim' = i.claim
               \/ /\ reference' = DisjointBounds
                  /\ claim' = "t1"
                  /\ inputMode' = "evidence-subset"
               \/ /\ reference' = DisjointBounds
                  /\ claim' = "t1"
                  /\ inputMode' = "lost-evidence"
               \/ \E i \in AdverseInputs :
                    /\ reference' = i.reference
                    /\ claim' = i.claim
                    /\ inputMode' = i.mode
  /\ UNCHANGED <<attempt, tail, seed, priorQueried, priorViews, repeatQueried,
                 repeatViews, published, publishedAt, publishedInput, publishedEdges,
                 failedReplay, replayed>>

ScanTarget ==
  /\ stage = "scan"
  /\ \E r \in Census(CurrentInput) \ observed : observed' = observed \cup {r}
  /\ UNCHANGED <<attempt, stage, reference, claim, inputMode, tail, evidence, decision,
                 seed, queried, viewed, batchViewed, priorQueried, priorViews, repeatQueried,
                 repeatViews, published, publishedAt, publishedInput, publishedEdges,
                 failedReplay, replayed>>

CollectKey ==
  /\ stage = "scan"
  /\ \E k \in Keys :
       /\ k \notin evidence
       /\ evidence' = evidence \cup {k}
  /\ UNCHANGED <<attempt, stage, reference, claim, inputMode, tail, observed, decision,
                 seed, queried, viewed, batchViewed, priorQueried, priorViews, repeatQueried,
                 repeatViews, published, publishedAt, publishedInput, publishedEdges,
                 failedReplay, replayed>>

ScanFinished == observed = Census(CurrentInput) /\ evidence = Keys

ValidateTail ==
  /\ stage = "scan"
  /\ ScanFinished
  /\ tail = "pending"
  /\ tail' = IF CurrentInput.records.tailBytes = <<>> /\ CurrentInput.edges.tailBytes = <<>>
             THEN "valid" ELSE "invalid"
  /\ UNCHANGED <<attempt, stage, reference, claim, inputMode, observed, evidence,
                 decision, seed, queried, viewed, batchViewed, priorQueried, priorViews,
                 repeatQueried, repeatViews, published, publishedAt, publishedInput,
                 publishedEdges, failedReplay, replayed>>

ComposeUnchecked ==
  /\ stage = "scan"
  /\ inputMode \in CompositionModes
  /\ ScanFinished
  /\ tail = "valid"
  /\ stage' = "composed"
  /\ queried' = Keys
  /\ LET prefix == StandalonePrefix(CurrentInput, observed)
         proof == ComposedProof(CurrentInput, prefix) IN
       /\ prefix.status = "resolved"
       /\ prefix.standalone
       /\ viewed' = [k \in Keys |-> EdgeUnder(proof, k)]
       /\ batchViewed' = [k \in Keys |-> IF Projects(proof, k) THEN <<proof.edge>> ELSE <<>>]
  /\ UNCHANGED <<attempt, reference, claim, inputMode, tail, observed, evidence, decision,
                 seed, priorQueried, priorViews, repeatQueried, repeatViews, published,
                 publishedAt, publishedInput, publishedEdges, failedReplay, replayed>>

Decide ==
  /\ stage = (IF inputMode \in CompositionModes THEN "composed" ELSE "scan")
  /\ ScanFinished
  /\ tail # "pending"
  /\ stage' = "decided"
  /\ decision' = Admission(CurrentInput, observed,
                           inputMode \notin (CompositionModes \cup {"grant-individual"}))
  /\ queried' = {}
  /\ viewed' = EmptyViews
  /\ batchViewed' = EmptyBatchViews
  /\ UNCHANGED <<attempt, reference, claim, inputMode, tail, observed, evidence,
                 seed, priorQueried, priorViews, repeatQueried, repeatViews, published,
                 publishedAt, publishedInput, publishedEdges, failedReplay, replayed>>

Publishable ==
  \/ decision.status = "resolved"
  \/ /\ inputMode \in BatchProjectionModes
     /\ decision.status \in {"unresolved", "ambiguous", "unverified"}
     /\ PublishedBatchEdges(CurrentInput, observed, decision) # <<>>

Publish ==
  /\ stage = "decided"
  /\ Publishable
  /\ publishedAt < attempt
  /\ published' = decision
  /\ publishedAt' = attempt
  /\ publishedInput' = CurrentInput
  /\ publishedEdges' = IF inputMode \in BatchProjectionModes
                       THEN PublishedBatchEdges(CurrentInput, observed, decision) ELSE <<>>
  /\ UNCHANGED <<attempt, stage, reference, claim, inputMode, tail, observed, evidence,
                 decision, seed, queried, viewed, batchViewed, priorQueried, priorViews,
                 repeatQueried, repeatViews, failedReplay, replayed>>

Serve ==
  /\ stage = "decided"
  /\ (Publishable => /\ publishedAt = attempt
                     /\ publishedInput = CurrentInput)
  /\ \E k \in Keys :
       /\ k \notin queried
       /\ queried' = queried \cup {k}
       /\ viewed' = [viewed EXCEPT ![k] = EdgeUnder(decision, k)]
       /\ batchViewed' = [batchViewed EXCEPT ![k] =
            IF inputMode \in BatchProjectionModes /\ publishedAt = attempt
            THEN BatchServedEdges(publishedEdges, k) ELSE <<>>]
  /\ UNCHANGED <<attempt, stage, reference, claim, inputMode, tail, observed, evidence,
                 decision, seed, priorQueried, priorViews, repeatQueried,
                 repeatViews, published, publishedAt, publishedInput, publishedEdges,
                 failedReplay, replayed>>

Restart ==
  /\ stage = "decided"
  /\ attempt < 3
  /\ decision.status = "resolved"
  /\ publishedAt = attempt
  /\ queried = Keys
  /\ attempt' = attempt + 1
  /\ stage' = "choose"
  /\ reference' = Canonical
  /\ claim' = "none"
  /\ inputMode' = "committed"
  /\ tail' = "pending"
  /\ observed' = {}
  /\ evidence' = {}
  /\ decision' = Empty
  /\ queried' = {}
  /\ viewed' = EmptyViews
  /\ batchViewed' = EmptyBatchViews
  /\ seed' = IF attempt = 1 THEN published ELSE seed
  /\ priorQueried' = IF attempt = 1 THEN queried ELSE priorQueried
  /\ priorViews' = IF attempt = 1 THEN viewed ELSE priorViews
  /\ repeatQueried' = IF attempt = 2 THEN queried ELSE repeatQueried
  /\ repeatViews' = IF attempt = 2 THEN viewed ELSE repeatViews
  /\ UNCHANGED <<published, publishedAt, publishedInput, publishedEdges,
                 failedReplay, replayed>>

CanReplay == attempt = 3 /\ stage = "decided" /\ queried = Keys /\ replayed = Empty

ReadPublished(input) == Admission(input, Census(input), TRUE)

WithTrailingSectionByte(input, repin) ==
  LET edges == [input.edges EXCEPT !.tailBytes = <<0>>]
      directory == [input.directory EXCEPT !.edges = EdgesDigest(edges)]
      header == [input.header EXCEPT !.directory = directory]
  IN [input EXCEPT !.edges = edges, !.directory = directory, !.header = header,
                   !.pins = IF repin THEN directory ELSE @]

WithoutTrailingSectionBytes(input) ==
  LET edges == [input.edges EXCEPT !.tailBytes = <<>>]
      directory == [input.directory EXCEPT !.edges = EdgesDigest(edges)]
      header == [input.header EXCEPT !.directory = directory]
  IN [input EXCEPT !.edges = edges, !.directory = directory, !.header = header,
                   !.pins = directory]

ReplayInvalidTail ==
  /\ CanReplay
  /\ failedReplay = NoReplayFailures
  /\ failedReplay' =
       [invalidTail |-> ReadPublished(WithTrailingSectionByte(publishedInput, TRUE)),
        stalePin |-> IF publishedInput.pinned
                     THEN ReadPublished(WithTrailingSectionByte(publishedInput, FALSE)) ELSE Empty]
  /\ UNCHANGED <<attempt, stage, reference, claim, inputMode, tail, observed, evidence,
                 decision, seed, queried, viewed, batchViewed, priorQueried, priorViews,
                 repeatQueried, repeatViews, published, publishedAt, publishedInput,
                 publishedEdges, replayed>>

Replay ==
  /\ CanReplay
  /\ failedReplay # NoReplayFailures
  /\ replayed' = ReadPublished(publishedInput)
  /\ UNCHANGED <<attempt, stage, reference, claim, inputMode, tail, observed, evidence,
                 decision, seed, queried, viewed, batchViewed, priorQueried, priorViews,
                 repeatQueried, repeatViews, published, publishedAt, publishedInput,
                 publishedEdges, failedReplay>>

Terminate ==
  /\ replayed # Empty
  /\ UNCHANGED vars

Next == Choose \/ ScanTarget \/ CollectKey \/ ValidateTail \/ ComposeUnchecked \/ Decide \/ Publish \/ Serve
        \/ Restart \/ ReplayInvalidTail \/ Replay \/ Terminate

Fair ==
  /\ WF_vars(Choose)
  /\ WF_vars(ScanTarget)
  /\ WF_vars(CollectKey)
  /\ WF_vars(ValidateTail)
  /\ WF_vars(ComposeUnchecked)
  /\ WF_vars(Decide)
  /\ WF_vars(Serve)
  /\ WF_vars(Publish \/ Restart)
  /\ WF_vars(ReplayInvalidTail)
  /\ WF_vars(Replay)

SafetySpec == Init /\ [][Next]_vars
Spec == SafetySpec /\ Fair

OutcomeTyped(outcome) ==
  LET core == [outcome EXCEPT !.retained = <<>>,
                             !.standalone = outcome.status \in {"resolved", "ambiguous"}]
      keys == core.evidence
      p == core.provenance IN
    /\ outcome.standalone \in BOOLEAN
    /\ (outcome.standalone => core.standalone)
    /\ Len(outcome.retained) \in 0..2
    /\ IF core.status = "none" THEN outcome = Empty
       ELSE /\ keys \in EvidenceSets
            /\ CASE core.status = "rejected" ->
                      /\ outcome = RejectedForEvidence(core.reason, keys)
                      /\ core.reason \in RejectionReasons
                 [] OTHER ->
                      /\ p \in Provenances
                      /\ CASE core.status = "resolved" ->
                                \E t \in Targets : core = ResolvedWithProvenance(t, keys, p)
                           [] core.status = "ambiguous" ->
                                /\ outcome.retained = <<>>
                                /\ core.candidates \in Wide
                                /\ core = [AmbiguousWith(core.candidates, keys) EXCEPT !.provenance = p]
                           [] core.status = "unresolved" ->
                                /\ outcome.retained = <<>>
                                /\ core = [UnresolvedWith(keys) EXCEPT !.provenance = p]
                           [] core.status = "unverified" ->
                                /\ Len(core.submitted) \in 2..3
                                /\ core = UnverifiedAmbiguity([evidence |-> keys,
                                                               provenance |-> p,
                                                               submitted |-> core.submitted])
                           [] OTHER -> FALSE
    /\ \A i \in DOMAIN outcome.retained :
         LET entry == outcome.retained[i] IN
           /\ entry.status \in {"unresolved", "ambiguous", "unverified"}
           /\ entry.reference \in References
           /\ entry.from = SourceEndpoint
           /\ entry.relation = Relation
           /\ entry.provenance \in Provenances
           /\ entry.evidence \in EvidenceSets
           /\ Len(entry.candidates) <= Cardinality(Targets)
           /\ entry.edge = NoEdge

TypeOK ==
  /\ attempt \in 1..3
  /\ stage \in {"choose", "scan", "composed", "decided"}
  /\ reference \in References
  /\ claim \in Claims
  /\ inputMode \in InputModes
  /\ CandidateAuthoritySound(CurrentInput.authority)
  /\ (stage # "choose" => CurrentInput.pinned = (inputMode \in PinnedModes))
  /\ DOMAIN CurrentInput.records.grants \subseteq
       {FixtureGrantKey, UnrelatedGrantKey, CrossKindGrantKey, WildcardGrantKey, MixedNeighborGrantKey}
  /\ \A key \in DOMAIN CurrentInput.records.grants :
       LET grant == CurrentInput.records.grants[key] IN
         /\ grant.kinds = GrantKinds(key, inputMode)
         /\ grant.expected \subseteq {Id("t1"), Id("t2"), "i-missing", Wildcard}
         /\ grant.expected # {}
  /\ Len(CurrentInput.edges.entries) \in 1..3
  /\ \A i \in DOMAIN CurrentInput.edges.entries :
       LET entry == CurrentInput.edges.entries[i] IN
         /\ entry.from = SourceEndpoint
         /\ entry.relation = Relation
         /\ entry.provenance \in Provenances
         /\ entry.reference \in References
         /\ entry.claim \in Claims
         /\ Len(entry.submitted) <= 4
         /\ entry.evidence \in EvidenceSets
  /\ CurrentInput.edges.tailBytes \in {<<>>, <<0>>}
  /\ CurrentInput.records.tailBytes \in {<<>>, <<0>>}
  /\ tail \in {"pending", "valid", "invalid"}
  /\ observed \subseteq Census(CurrentInput)
  /\ evidence \subseteq Keys
  /\ queried \subseteq Keys
  /\ priorQueried \subseteq Keys
  /\ priorViews \in [Keys -> Edges]
  /\ repeatQueried \subseteq Keys
  /\ repeatViews \in [Keys -> Edges]
  /\ OutcomeTyped(decision)
  /\ OutcomeTyped(seed)
  /\ OutcomeTyped(published)
  /\ publishedAt \in 0..3
  /\ publishedInput \in {NoPublishedInput} \cup SeedInputs \cup ReplacementInputs
  /\ publishedEdges \in BatchProjections
  /\ viewed \in [Keys -> Edges]
  /\ batchViewed \in [Keys -> BatchProjections]
  /\ DOMAIN failedReplay = DOMAIN NoReplayFailures
  /\ \A name \in DOMAIN failedReplay : OutcomeTyped(failedReplay[name])
  /\ OutcomeTyped(replayed)

CandidatesSound ==
  LET evaluable == {r.target : r \in {row \in liveObserved :
                      row.contextsKnown \/ BoundTerms(reference) = <<>>}} IN
    candidates = (evaluable \cap Cands(reference))

CandidateAuthorityCompleteAtDecision ==
  (stage = "decided" /\ decision.status \in {"resolved", "ambiguous", "unresolved", "unverified"}) =>
    CandidateAuthorityComplete(CurrentInput.authority, observed)

IncompleteCandidateAuthorityNoEdges ==
  (stage = "decided" /\ ~CandidateAuthorityComplete(CurrentInput.authority, observed)) =>
    /\ decision.status = "rejected"
    /\ decision.edge = NoEdge
    /\ \A k \in Keys : viewed[k] = NoEdge

ScanCompleteBeforeDecision == stage = "decided" => observed = Census(CurrentInput)

EvidenceCompleteAtDecision == stage = "decided" => evidence = Keys

CommittedCensusAtDecision ==
  decision.status \in {"resolved", "ambiguous", "unresolved", "unverified"} =>
    LET input == CurrentInput IN
      /\ tail = "valid" /\ input.edges.tailBytes = <<>>
      /\ InputDigests(input) = input.header.directory
      /\ input.directory = input.header.directory
      /\ (input.pinned => InputDigests(input) = input.pins)
      /\ CensusMatches(input, observed)
      /\ observed = Census(input)

VerifiedFromCommittedCensus ==
  decision.status \in {"resolved", "ambiguous"} =>
    /\ CommittedCensusAtDecision
    /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
    /\ SourceEndpoint \in {r.target : r \in liveObserved}
    /\ (~CurrentInput.pinned => CandidateCensusDeterminate(reference, liveObserved))

OwnedContextsAtAdmissionAndPublication ==
  /\ (decision.status \in {"resolved", "ambiguous", "unresolved", "unverified"} =>
       CensusContextsOwned(observed))
  /\ (published # Empty => CensusContextsOwned(Census(publishedInput)))

FreshContextInputReady ==
  /\ stage = "decided"
  /\ attempt = 3
  /\ inputMode \in ContextBindingModes
  /\ reference = SelectedBound
  /\ claim = "t1"
  /\ CurrentInput.header.directory.records # AcceptedInput.header.directory.records
  /\ FrameFailure(CurrentInput) = "none"
  /\ CensusMatches(CurrentInput, observed)
  /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
  /\ CandidateCensusDeterminate(reference, observed)
  /\ candidates = {"t1"}

ForeignContextRejected ==
  (stage = "decided" /\ inputMode \in ForeignContextModes) =>
    /\ FreshContextInputReady
       /\ \E row \in observed :
         /\ row.target = "t1"
         /\ \E facet \in row.contexts :
              /\ facet.owner # row.key
              /\ IF inputMode = "foreign-context-relabel"
                 THEN facet.bytes = <<"t2", "original">>
                 ELSE facet.bytes = <<"t2", "alternate">>
              /\ ~ContextOwned(row, facet)
    /\ decision = RejectedFor("context-owner")
    /\ published = seed
    /\ publishedAt = 2
    /\ \A k \in Keys : viewed[k] = NoEdge

SharedContextBytesAccepted ==
  (stage = "decided" /\ inputMode = "shared-context-bytes") =>
    /\ FreshContextInputReady
    /\ CensusContextsOwned(observed)
         /\ \E local, other \in observed :
         /\ local.target = "t1"
         /\ other.target = "t2"
         /\ \E a \in local.contexts, b \in other.contexts :
              /\ a.owner = local.key
              /\ b.owner = other.key
              /\ local.key # other.key
              /\ a.bytes = b.bytes
    /\ decision = ResolvedAt("t1")

UntrustedDirectoryRejected ==
  (stage = "decided" /\ inputMode \in DetachedModes \cup ChangedModes) =>
    LET input == CurrentInput
                 actual == InputDigests(input)
    IN /\ IF inputMode \in DetachedModes
          THEN /\ actual = input.directory
               /\ input.directory # input.header.directory
               /\ decision = RejectedForEvidence("detached-directory",
                                                  Primary(input).evidence)
          ELSE /\ input.directory = input.header.directory
               /\ actual # input.directory
               /\ decision = RejectedForEvidence("frame-digest", Primary(input).evidence)
       /\ (inputMode = "changed-coverage" =>
            /\ actual.edges = input.header.directory.edges
            /\ input.records.complete
            /\ RecordsDigest([input.records EXCEPT !.complete = FALSE]) =
                 input.header.directory.records
            /\ candidates = {"t1"})
       /\ (inputMode = "changed-authority" =>
            /\ input.authority.scopes[2].outcome = "partial"
            /\ actual.records = input.header.directory.records
            /\ actual.edges = input.header.directory.edges
            /\ actual.authority # input.header.directory.authority
            /\ input.header.directory.authority = CandidateAuthority("committed")
            /\ candidates = {"t1"})

IncompleteCensusRejected ==
  (stage = "decided" /\ inputMode \in IncompleteModes) =>
    /\ ~CurrentInput.records.complete
    /\ decision = RejectedFor("incomplete-census")
    /\ candidates = (IF reference = BoundOnly /\ inputMode \in {"unattested", "failed-coverage"}
                     THEN {"t1", "t2"} ELSE {"t1"})

IncompleteCandidateAuthorityRejected ==
  (stage = "decided" /\ inputMode \in IncompleteCandidateAuthorityModes) =>
    LET input == CurrentInput
        expected == CASE inputMode = "candidate-partial" -> "partial-authority"
                      [] inputMode = "candidate-missing" -> "missing-authority"
                      [] inputMode = "candidate-stale" -> "stale-authority"
                      [] inputMode = "candidate-absent" -> "absent-authority"
                      [] inputMode = "candidate-prefix" -> "prefix-authority"
    IN /\ input.directory = input.header.directory
       /\ InputDigests(input) = input.directory
       /\ CensusMatches(input, observed)
       /\ ~CandidateAuthorityComplete(input.authority, observed)
       /\ observed = Census(input)
       /\ candidates = (IF inputMode = "candidate-missing" THEN {} ELSE {"t1"})
       /\ decision = RejectedForEvidence(expected, Primary(input).evidence)
       /\ \A k \in Keys : ~Projects(decision, k)

MatchingRetirementCensus ==
  /\ reference = BoundOnly
  /\ CensusMatches(CurrentInput, observed)
  /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
  /\ CandidatesFrom(reference, observed) = {"t1", "t2"}
  /\ candidates = {"t1"}

RetiredCompetitorExcluded ==
  (stage = "decided" /\ inputMode = "retired-competitor" /\ claim = "t1") =>
    /\ attempt < 3
    /\ CurrentInput = MixedRetirementInput
    /\ MatchingRetirementCensus
    /\ CurrentInput.authority.retired = {"t2"}
    /\ SourceEndpoint \in {r.target : r \in liveObserved}
    /\ decision = ResolvedAt("t1")
    /\ \A k \in Keys :
         /\ Projects(decision, k)
         /\ (k \in queried => viewed[k] = decision.edge)

RetiredEndpointRejected ==
  (stage = "decided" /\ attempt = 3 /\ inputMode \in RetirementModes) =>
    /\ MatchingRetirementCensus
    /\ IF inputMode = "retired-source"
       THEN /\ claim = "t1"
            /\ SourceEndpoint \in checked
            /\ SourceEndpoint \in CurrentInput.authority.retired
            /\ decision = RejectedFor("missing-source")
       ELSE /\ claim = "t2"
            /\ claim \in CurrentInput.authority.retired
            /\ decision = RejectedFor("out-of-scope")
    /\ decision.edge = NoEdge
    /\ published = seed
    /\ publishedAt = 2
    /\ \A k \in Keys : ~Projects(decision, k) /\ viewed[k] = NoEdge

ChangedClaimRejected ==
  (stage = "decided" /\ inputMode = "changed-claim") =>
    LET input == CurrentInput
    IN /\ Primary(input).claim = "t1"
       /\ input.header.directory.edges =
            EdgesDigest(EdgesFrame(reference, "t2", "committed"))
       /\ EdgesDigest(input.edges) # input.header.directory.edges
       /\ decision = RejectedForEvidence("frame-digest", Primary(input).evidence)
       /\ decision.edge = NoEdge
       /\ \A k \in Keys : ~Projects(decision, k)

ChangedSubmittedRejected ==
  (stage = "decided" /\ inputMode = "changed-submitted") =>
    LET input == CurrentInput IN
      /\ Primary(input).submitted = <<"t2", "t1">>
      /\ CandidateListExact(candidates, Primary(input).submitted)
      /\ candidates = {"t1", "t2"}
      /\ input.header.directory.edges =
           EdgesDigest([input.edges EXCEPT !.entries[1].submitted = <<"t1", "t2">>])
      /\ EdgesDigest(input.edges) # input.header.directory.edges
      /\ decision = RejectedFor("frame-digest")
      /\ decision.edge = NoEdge

ChangedProvenanceRejected ==
  (stage = "decided" /\ inputMode = "changed-provenance") =>
    LET input == CurrentInput
        original == [input EXCEPT !.edges.entries[1].provenance = "model"] IN
      /\ Primary(input).provenance = "reviewed-rule"
      /\ input.directory = input.header.directory
      /\ InputDigests(original) = input.directory
      /\ InputDigests(input) # input.directory
      /\ decision = RejectedFor("frame-digest")
      /\ published = seed
      /\ publishedAt = 2
      /\ \A k \in Keys : viewed[k] = NoEdge

ReachedChangedProvenanceRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "changed-provenance"
  /\ ChangedProvenanceRejected
  /\ queried = Keys
  /\ replayed = seed

ReachedChangedSubmittedRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "changed-submitted"
  /\ ChangedSubmittedRejected
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge

SuppliedCensusSubsetRejected ==
  (stage = "decided" /\ inputMode = "census-subset") =>
    LET input == CurrentInput
        committedRows == RecordsRows(input.records.body) IN
      /\ input.directory = input.header.directory
      /\ InputDigests(input) = input.directory
      /\ CandidateAuthorityComplete(input.authority, committedRows)
      /\ input.records.complete
      /\ observed \subseteq committedRows
      /\ observed # committedRows
      /\ candidates = {"t1"}
      /\ decision = RejectedFor("incomplete-census")
      /\ published = seed
      /\ \A k \in Keys : viewed[k] = NoEdge

ScalarMismatchDominatesOpacity ==
  (stage = "decided" /\ inputMode = "scalar-opacity") =>
    /\ reference \in ScalarReferences
    /\ \E row \in observed :
         /\ row.target = "t2"
         /\ InScope(reference, row)
         /\ LET results == IF BoundTerms(reference) = <<>>
                           THEN {SelectedResults(reference, row)}
                           ELSE {ContextResults(reference, c) : c \in row.contexts}
            IN results = {IF reference.terms[1].path = <<11>>
                          THEN <<"opaque", "mismatch">> ELSE <<"mismatch", "opaque">>}
         /\ TermsTruth(reference, row) = "mismatch"
    /\ CandidateCensusDeterminate(reference, observed)
    /\ candidates = {"t1"}
    /\ decision = ResolvedAt("t1")

ScalarOpacityCannotProveExclusion ==
  (stage = "decided" /\ inputMode = "scalar-indeterminate") =>
    /\ \E row \in observed :
         /\ row.target = "t2"
         /\ InScope(reference, row)
         /\ TermsTruth(reference, row) = "opaque"
    /\ candidates = {"t1"}
    /\ decision = RejectedFor("unknown-contexts")
    /\ published = seed
    /\ \A k \in Keys : viewed[k] = NoEdge

SelectedOpacityUsesBoundTruth ==
  (stage = "decided" /\ inputMode = "selected-opacity") =>
    LET mismatch == reference = SelectedBoundField IN
      /\ reference \in {SelectedBound, SelectedBoundField}
      /\ \E row \in observed :
           /\ row.target = "t2"
           /\ InScope(reference, row)
           /\ SelectedResults(reference, row) = <<"opaque">>
           /\ BoundTruth(reference, row) = (IF mismatch THEN "mismatch" ELSE "match")
           /\ TermsTruth(reference, row) = (IF mismatch THEN "mismatch" ELSE "opaque")
      /\ candidates = {"t1"}
      /\ IF mismatch
         THEN /\ CandidateCensusDeterminate(reference, observed)
              /\ decision = ResolvedAt("t1")
         ELSE /\ ~CandidateCensusDeterminate(reference, observed)
              /\ decision = RejectedFor("unknown-contexts")
              /\ published = seed
              /\ \A k \in Keys : viewed[k] = NoEdge

ReachedChangedClaimRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "changed-claim"
  /\ claim = "t1"
  /\ Primary(CurrentInput).claim = claim
  /\ CurrentInput.header.directory.edges =
       EdgesDigest(EdgesFrame(reference, "t2", "committed"))
  /\ EdgesDigest(CurrentInput.edges) # CurrentInput.header.directory.edges
  /\ decision = RejectedForEvidence("frame-digest", Keys)
  /\ decision.edge = NoEdge
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge

SelectedMismatchUnknownContextIgnored ==
  (stage = "decided" /\ attempt = 3 /\ inputMode = "unknown-selected-mismatch") =>
    LET input == CurrentInput
        unknownRows == {r \in observed : ~r.contextsKnown}
        unknownEligible == {r \in unknownRows :
          InScope(reference, r) /\ NonBoundTermsHold(reference, r)}
    IN /\ reference = SelectedBound
       /\ claim = "t1"
       /\ input.records.complete
       /\ input.records.body = "unknown-selected-mismatch"
       /\ observed = Census(input)
       /\ {r.target : r \in unknownRows} = {"t2"}
       /\ unknownEligible = {}
       /\ \A row \in unknownRows :
            /\ InScope(reference, row)
            /\ SelectedResults(reference, row) = <<"mismatch">>
            /\ BoundTruth(reference, row) = "opaque"
            /\ TermsTruth(reference, row) = "mismatch"
       /\ CandidateCensusDeterminate(reference, observed)
       /\ candidates = {"t1"}
       /\ decision = ResolvedAt("t1")

SelectedOnlyVerified ==
  (stage = "decided" /\ reference = SelectedOnly /\ claim = "t1") =>
    LET input == CurrentInput
    IN /\ inputMode = "committed"
       /\ reference.terms = SelectedOnly.terms
       /\ BoundTerms(reference) = <<>>
       /\ tail = "valid"
       /\ input.records.complete
       /\ observed = Census(input)
       /\ CandidateCensusDeterminate(reference, observed)
       /\ InputDigests(input) = input.header.directory
       /\ input.directory = input.header.directory
       /\ Cands(reference) = {"t1"}
       /\ TermsHold(reference, Observation("t1"))
       /\ decision = ResolvedAt("t1")
UnknownContextRejected ==
  (stage = "decided" /\ attempt = 3 /\ inputMode = "unknown-contexts"
   /\ reference = BoundOnly /\ claim \in {"t1", "ambiguous"}) =>
    LET input == CurrentInput
        unknownEligible == {r \in observed :
          InScope(reference, r) /\ NonBoundTermsHold(reference, r) /\ ~r.contextsKnown}
    IN /\ input.records.complete
       /\ input.records.body = "unknown-contexts"
       /\ observed = Census(input)
       /\ Cardinality(observed) = Cardinality(Records)
       /\ unknownEligible # {}
       /\ candidates = {"t1"}
       /\ decision = RejectedFor("unknown-contexts")

UnrelatedUnknownContextIgnored ==
  (stage = "decided" /\ attempt = 3 /\ inputMode = "unrelated-contexts") =>
    LET input == CurrentInput
        unknownRows == {r \in observed : ~r.contextsKnown}
        unknownEligible == {r \in unknownRows :
          InScope(reference, r) /\ NonBoundTermsHold(reference, r)}
    IN /\ reference = BoundOnly
       /\ claim = "ambiguous"
       /\ input.records.complete
       /\ input.records.body = "unrelated-contexts"
       /\ observed = Census(input)
       /\ unknownRows # {}
       /\ unknownEligible = {}
       /\ ~InScope(reference, Observation("t0"))
       /\ NonBoundTermsHold(reference, Observation("t0"))
       /\ CandidateCensusDeterminate(reference, observed)
       /\ candidates = {"t1", "t2"}
       /\ decision = Ambiguous({"t1", "t2"})

NoBoundTermIgnoresUnknownContext ==
  (stage = "decided" /\ attempt = 3 /\ inputMode = "unknown-contexts"
   /\ reference = SelectedOther) =>
    LET input == CurrentInput
        unknownEligible == {r \in observed :
          InScope(reference, r) /\ NonBoundTermsHold(reference, r) /\ ~r.contextsKnown}
    IN /\ claim = "none"
       /\ BoundTerms(reference) = <<>>
       /\ input.records.complete
       /\ observed = Census(input)
       /\ unknownEligible # {}
       /\ CandidateCensusDeterminate(reference, observed)
       /\ decision = Unresolved

KnownEmptyExcluded ==
  LET emptyRow == Observation("t0")
      otherwiseEligible ==
        /\ emptyRow \in observed
        /\ InScope(reference, emptyRow)
        /\ NonBoundTermsHold(reference, emptyRow)
        /\ BoundTerms(reference) # <<>>
  IN /\ (stage = "decided" /\ attempt < 3 /\ reference = DisjointBounds =>
          /\ otherwiseEligible
          /\ KnownEmptyContext(CurrentInput.records, emptyRow)
          /\ "t0" \notin candidates
          /\ decision = ResolvedAt("t1"))
     /\ (stage = "decided" /\ inputMode = "failed-coverage" /\ reference = DisjointBounds =>
          /\ otherwiseEligible
          /\ emptyRow.contexts = {}
          /\ ~KnownEmptyContext(CurrentInput.records, emptyRow)
          /\ decision = RejectedFor("incomplete-census"))

ValidPrefixBrokenClaimNoPartialPublish ==
  (stage = "decided" /\ inputMode \in {"valid-prefix-broken-claim", "broken-batch"}) =>
    /\ decision = EndpointRejected
    /\ published = seed
    /\ publishedAt = 2
    /\ viewed = EmptyViews
    /\ batchViewed = EmptyBatchViews

InvalidEdgesTailRejected ==
  (stage = "decided" /\ inputMode = "invalid-tail") =>
    /\ tail = "invalid"
    /\ CurrentInput.edges.tailBytes = <<0>>
    /\ decision = RejectedForEvidence("invalid-trailing-frame",
                                        Primary(CurrentInput).evidence)
    /\ decision.edge = NoEdge
    /\ \A k \in Keys : ~Projects(decision, k)

InvalidRecordsTailRejected ==
  (stage = "decided" /\ inputMode = "invalid-records-tail") =>
    /\ tail = "invalid"
    /\ CurrentInput.records.tailBytes = <<0>>
    /\ CurrentInput.edges.tailBytes = <<>>
    /\ InputDigests(CurrentInput) = CurrentInput.header.directory
    /\ FrameFailure(CurrentInput) = "invalid-trailing-records"
    /\ decision = RejectedForEvidence("invalid-trailing-records",
                                        Primary(CurrentInput).evidence)
    /\ decision.edge = NoEdge
    /\ published = seed
    /\ publishedAt = 2
    /\ \A k \in Keys : ~Projects(decision, k)
    /\ (queried = Keys => \A k \in Keys : viewed[k] = NoEdge)

ReachedInvalidRecordsTailRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "invalid-records-tail"
  /\ reference = DisjointBounds
  /\ claim = "t1"
  /\ seed.status = "resolved"
  /\ priorQueried = Keys
  /\ \A k \in Keys : priorViews[k] = seed.edge
  /\ repeatQueried = Keys
  /\ \A k \in Keys : repeatViews[k] = seed.edge
  /\ CurrentInput.records.tailBytes = <<0>>
  /\ CurrentInput.records.complete
  /\ CurrentInput.records.body = "original"
  /\ CurrentInput.edges.tailBytes = <<>>
  /\ tail = "invalid"
  /\ InputDigests(CurrentInput) = CurrentInput.header.directory
  /\ CensusMatches(CurrentInput, observed)
  /\ observed = Census(CurrentInput)
  /\ evidence = Keys
  /\ FrameFailure(CurrentInput) = "invalid-trailing-records"
  /\ decision = RejectedForEvidence("invalid-trailing-records",
                                      Primary(CurrentInput).evidence)
  /\ published = seed
  /\ publishedAt = 2
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge

NotReachedInvalidRecordsTailRejected == ~ReachedInvalidRecordsTailRejected
InvalidTailNoProjection ==
  /\ (stage = "decided" /\ inputMode = "invalid-records-tail" =>
        /\ tail = "invalid"
        /\ CurrentInput.records.tailBytes = <<0>>
        /\ CurrentInput.edges.tailBytes = <<>>
        /\ ReadPublished(CurrentInput) =
             RejectedForEvidence("invalid-trailing-records",
                                 Primary(CurrentInput).evidence))
  /\ (stage = "decided" /\ inputMode = "invalid-tail" =>
        /\ tail = "invalid"
        /\ CurrentInput.edges.tailBytes = <<0>>
        /\ ReadPublished(WithoutTrailingSectionBytes(CurrentInput)).status =
             (IF claim = "ambiguous" THEN "ambiguous" ELSE "resolved")
        /\ decision = RejectedForEvidence("invalid-trailing-frame",
                                          Primary(CurrentInput).evidence))
  /\ (failedReplay # NoReplayFailures =>
        LET keys == Primary(publishedInput).evidence IN
          /\ publishedInput.edges.tailBytes = <<>>
          /\ failedReplay.invalidTail = RejectedForEvidence("invalid-trailing-frame", keys)
          /\ failedReplay.stalePin = (IF publishedInput.pinned
                                      THEN RejectedForEvidence("pin-mismatch", keys) ELSE Empty)
          /\ \A name \in DOMAIN failedReplay : \A k \in Keys : ~Projects(failedReplay[name], k))

InvalidAmbiguityRejected ==
  /\ (stage = "decided" /\ inputMode \in BadListModes =>
        /\ decision = RejectedFor("candidate-mismatch")
        /\ candidates = {"t1", "t2"}
        /\ FrameFailure(CurrentInput) = "none"
        /\ Primary(CurrentInput).submitted # <<"t2", "t1">>)
  /\ (stage = "decided" /\ inputMode = "false-ambiguity" =>
        /\ decision = RejectedFor("not-ambiguous")
        /\ candidates = {"t1"}
        /\ Primary(CurrentInput).submitted = <<"t1">>)

CommittedEvidenceTraceability ==
  stage = "decided" =>
    LET entry == Primary(CurrentInput) IN
      /\ decision.evidence = entry.evidence
      /\ entry.evidence \subseteq Keys
      /\ (decision.status \in {"resolved", "unresolved", "ambiguous", "unverified"} =>
           decision.provenance = entry.provenance)
      /\ (decision.status = "resolved" =>
           /\ decision.edge.sources = entry.evidence
           /\ decision.edge.provenance = entry.provenance)

EvidenceSubsetTraceability ==
  (stage = "decided" /\ inputMode = "evidence-subset") =>
    /\ decision.status = "resolved"
    /\ decision.evidence = Primary(CurrentInput).evidence
    /\ Primary(CurrentInput).evidence = Keys \ {MaxEvidence}
    /\ Primary(CurrentInput).evidence # {}
    /\ decision.edge.sources = decision.evidence
    /\ decision.edge.sources = Keys \ {MaxEvidence}
    /\ decision.edge.sources # {}
    /\ MaxEvidence \notin decision.edge.sources
    /\ CurrentInput.directory = CurrentInput.header.directory
    /\ CurrentInput.header.directory.edges = EdgesDigest(CurrentInput.edges)
    /\ InputDigests(CurrentInput) = CurrentInput.header.directory
    /\ (queried = Keys =>
         /\ \A k \in decision.evidence : viewed[k] = decision.edge
         /\ viewed[MaxEvidence] = NoEdge)

ResolvedRecomputed ==
  (stage = "decided" /\ decision.status = "resolved") =>
    LET input == CurrentInput
    IN /\ decision.reason = "none"
       /\ claim \in Targets
       /\ Consistent(reference)
       /\ IF input.pinned
          THEN LET entry == Primary(input)
                   key == EntryGrantKey(entry) IN
                 IF key \notin DOMAIN input.records.grants THEN FALSE
                 ELSE LET grant == input.records.grants[key]
                          id == ResolutionRequest(entry, grant, liveObserved)
                          rows == GrantRows(reference, grant, id, liveObserved) IN
                        /\ id \in grant.expected
                        /\ CandidateCensusDeterminate(reference, rows)
                        /\ CandidatesFrom(reference, rows) = {claim}
          ELSE /\ candidates = LiveCands(reference, input.authority)
               /\ candidates = {claim}
       /\ decision.candidates = {claim}
       /\ decision.evidence = Primary(input).evidence
       /\ decision.edge = DirectedEdge(SourceEndpoint, claim, Relation,
                                       Primary(input).provenance, Primary(input).evidence)

ResolvedTermsHold ==
  (stage = "decided" /\ decision.status = "resolved") =>
    TermsHold(reference, Observation(decision.edge.target))

ContradictionNeverResolves ==
  (stage = "decided" /\ SameKeyConflict(reference)) =>
    decision.status # "resolved"

ContradictionNeverAmbiguous ==
  (stage = "decided" /\ SameKeyConflict(reference)) =>
    decision.status # "ambiguous"

ContradictionRejected ==
  (stage = "decided" /\ SameKeyConflict(reference) /\ claim \in Targets) =>
    decision = Rejected

ContradictionReasonExact ==
  (stage = "decided" /\ SameKeyConflict(reference) /\ claim \in Targets) =>
    decision.reason = "conflict"

ContradictoryAmbiguousRejected ==
  (stage = "decided" /\ SameKeyConflict(reference) /\ claim = "ambiguous") =>
    decision = Rejected

ContradictionRetained ==
  (stage = "decided" /\ SameKeyConflict(reference) /\ claim = "none") =>
    (/\ decision = UnresolvedWith(Primary(CurrentInput).evidence)
     /\ decision.evidence = Primary(CurrentInput).evidence
     /\ decision.edge = NoEdge)

BoundPrefixConflictRejected ==
  (stage = "decided" /\ BoundPrefixConflict(reference) /\ claim \in Targets) =>
    decision = Rejected

BoundPrefixConflictNeverAmbiguous ==
  (stage = "decided" /\ BoundPrefixConflict(reference)) =>
    decision.status # "ambiguous"

BrokenEndpointNeverResolves ==
  (stage = "decided" /\ reference = BrokenEndpoint) =>
    (/\ decision.status # "resolved"
     /\ decision.edge = NoEdge)
BrokenEndpointHasNoVerifiedSources ==
  (stage = "decided" /\ reference = BrokenEndpoint) =>
    /\ decision.status # "resolved"
    /\ decision.edge = NoEdge
    /\ \A k \in Keys : ~Projects(decision, k)

LostEvidenceRejected ==
  (stage = "decided" /\ inputMode = "lost-evidence") =>
    /\ CurrentInput = LostEvidenceInput
    /\ Primary(CurrentInput).evidence = Keys \ {MaxEvidence}
    /\ CurrentInput.directory = CurrentInput.header.directory
    /\ CurrentInput.header.directory.records = RecordsDigest(CurrentInput.records)
    /\ CurrentInput.header.directory.edges =
         EdgesDigest(EdgesFrame(reference, claim, "committed"))
    /\ EdgeEntry(reference, claim, "committed").evidence = Keys
    /\ InputDigests(CurrentInput) # CurrentInput.header.directory
    /\ decision = RejectedForEvidence("frame-digest",
                                      Primary(CurrentInput).evidence)
    /\ decision.edge = NoEdge
    /\ \A k \in Keys : ~Projects(decision, k)
    /\ (queried = Keys => \A k \in Keys : viewed[k] = NoEdge)
    /\ published = seed

BrokenEndpointReasonExact ==
  (stage = "decided" /\ reference = BrokenEndpoint /\ claim \in Targets) =>
    decision.reason = IF InScope(reference, Observation(claim))
                      THEN "term-mismatch"
                      ELSE "out-of-scope"

AmbiguityRequiresConsistency ==
  (stage = "decided" /\ decision.status = "ambiguous") => Consistent(reference)

AmbiguityIsReal ==
  (stage = "decided" /\ decision.status = "ambiguous") =>
    LET input == CurrentInput
        entry == Primary(input)
        key == EntryGrantKey(entry) IN
      /\ IF input.pinned
         THEN IF key \notin DOMAIN input.records.grants THEN FALSE
              ELSE LET grant == input.records.grants[key]
                       requests == AmbiguityRequests(entry, grant, liveObserved)
                       rows == UNION {GrantRows(reference, grant, id, liveObserved) : id \in requests} IN
                     /\ requests # {}
                     /\ requests \subseteq grant.expected
                     /\ CandidateCensusDeterminate(reference, rows)
                     /\ decision.candidates = CandidatesFrom(reference, rows)
                     /\ \A id \in requests \ {Wildcard} :
                          Cardinality(GrantMatches(reference, grant, id, liveObserved)) >= 2
         ELSE decision.candidates = LiveCands(reference, input.authority)
      /\ Cardinality(decision.candidates) >= 2
      /\ CandidateListExact(decision.candidates, entry.submitted)
      /\ decision.edge = NoEdge
      /\ decision.evidence = entry.evidence

FalseUniqueRejected ==
  (stage = "decided" /\ reference = BoundOnly /\ claim = "t1" /\ inputMode = "committed") =>
    decision = RejectedFor("not-unique")

UnresolvedNoEdge ==
  (stage = "decided" /\ decision.status = "unresolved") =>
    (/\ decision.edge = NoEdge
     /\ decision.evidence = Primary(CurrentInput).evidence)

RejectedNoEdge ==
  (stage = "decided" /\ decision.status = "rejected") =>
    (/\ decision.edge = NoEdge
     /\ decision.evidence = Primary(CurrentInput).evidence
     /\ decision.candidates = {}
     /\ decision.reason \in RejectionReasons)

BothKeysProject ==
  (stage = "decided" /\ decision.status = "resolved") =>
    IF decision.standalone THEN \A k \in decision.evidence : Projects(decision, k)
    ELSE LET edges == PublishedBatchEdges(CurrentInput, observed, decision) IN
      \A k \in decision.evidence :
        /\ ~Projects(decision, k)
        /\ \E i \in DOMAIN edges : edges[i] = decision.edge /\ k \in edges[i].sources

NothingProjectsExceptResolved ==
  (stage = "decided" /\ decision.status # "resolved") =>
    (\A k \in Keys : ~Projects(decision, k))

AllOrNothing ==
  stage = "decided" =>
    (\/ decision.edge = NoEdge
     \/ (/\ decision.status = "resolved"
         /\ decision.edge.sources = decision.evidence
         /\ decision.edge.sources # {}
         /\ decision.edge.target \in Targets))

DecisionOnlyWhenComplete == stage # "decided" => decision = Empty

NothingServedEarly ==
  stage # "decided" =>
    /\ queried = (IF stage = "composed" THEN Keys ELSE {})
    /\ viewed = EmptyViews
    /\ batchViewed = EmptyBatchViews

ObservedOutcomesExact ==
  /\ (stage = "decided" =>
       \A k \in Keys :
         IF k \in queried
         THEN viewed[k] = EdgeUnder(decision, k)
         ELSE viewed[k] = NoEdge)
  /\ (stage # "decided" =>
       viewed = EmptyViews /\ batchViewed = EmptyBatchViews)

ServeOnlyPublished ==
  \A k \in queried : viewed[k] # NoEdge =>
    /\ stage = "decided"
    /\ decision.status = "resolved"
    /\ decision.standalone
    /\ published # Empty
    /\ publishedAt = attempt
    /\ published = decision
    /\ viewed[k] = decision.edge

BatchServeOnlyPublished ==
  \A k \in queried : batchViewed[k] # <<>> =>
    /\ publishedAt = attempt
    /\ publishedInput = CurrentInput
    /\ publishedEdges # <<>>
    /\ batchViewed[k] = BatchServedEdges(publishedEdges, k)

NoStaleBatchViewAfterRejection ==
  (stage = "decided" /\ decision.status = "rejected" /\ queried = Keys) =>
    \A k \in Keys : batchViewed[k] = <<>>

MultiEdgeServingTraceability ==
  /\ (publishedInput = MultiEdgeInput => publishedEdges = MultiEdgeBatch)
  /\ (publishedInput = OrderedBatchInput => publishedEdges = OrderedBatchEdges)
  /\ (publishedInput \notin BatchProjectionInputs => publishedEdges = <<>>)
  /\ (stage = "decided" /\ inputMode = "multi-edge" =>
       /\ CurrentInput = MultiEdgeInput
       /\ CurrentInput.edges.entries = MultiEdgeEntries
       /\ Len(CurrentInput.edges.entries) = 2
       /\ \A i \in 1..2 :
            LET entry == CurrentInput.edges.entries[i] IN
              /\ entry.from = SourceEndpoint
              /\ entry.relation = Relation
              /\ entry.evidence = Keys
              /\ entry.claim = IF i = 1 THEN "t1" ELSE "t2"
              /\ entry.provenance = IF i = 1 THEN "model" ELSE "reviewed-rule"
       /\ InputDigests(CurrentInput) = CurrentInput.header.directory
       /\ CurrentInput.header.directory.edges = EdgesDigest(CurrentInput.edges)
       /\ CurrentInput.header.directory.records = RecordsDigest(CurrentInput.records)
       /\ CurrentInput.header.directory.authority = CurrentInput.authority
       /\ CurrentInput.edges.tailBytes = <<>>
       /\ CurrentInput.records.tailBytes = <<>>
       /\ observed = Census(CurrentInput)
       /\ FrameFailure(CurrentInput) = "none"
       /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
       /\ BatchClaimOutcomes(CurrentInput, observed) =
            <<ResolvedWith("t1", Keys),
              ResolvedWithProvenance("t2", Keys, "reviewed-rule")>>
       /\ decision = ResolvedWith("t1", Keys)
       /\ (publishedAt = attempt =>
            /\ published = decision
            /\ publishedInput = CurrentInput
            /\ publishedEdges = MultiEdgeBatch
            /\ (queried = Keys =>
                 \A k \in Keys : batchViewed[k] = MultiEdgeBatch)))
  /\ (inputMode \notin BatchProjectionModes =>
       batchViewed = EmptyBatchViews)

OrderedBatchServingTraceability ==
  (stage = "decided" /\ inputMode = "ordered-batch") =>
    /\ CurrentInput = OrderedBatchInput
    /\ CurrentInput.edges.entries = OrderedBatchEntries
    /\ tail = "valid"
    /\ observed = Census(CurrentInput)
    /\ FrameFailure(CurrentInput) = "none"
    /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
    /\ BatchClaimOutcomes(CurrentInput, observed) =
         <<UnresolvedWith(Keys),
           ResolvedWithProvenance("t2", Keys, "reviewed-rule")>>
    /\ (publishedAt = attempt =>
         /\ decision = UnresolvedWith(Keys)
         /\ published = decision
         /\ publishedInput = CurrentInput
         /\ publishedEdges = OrderedBatchEdges
         /\ (queried = Keys =>
              \A k \in Keys :
                /\ viewed[k] = NoEdge
                /\ batchViewed[k] = OrderedBatchEdges))

PinnedGrantProjectionComplete ==
  (published # Empty /\ publishedInput.pinned) =>
    LET input == publishedInput
        live == LiveRows(input.authority, Census(input))
        grants == input.records.grants
        entries == input.edges.entries
        outcomes == BatchClaimOutcomes(input, Census(input)) IN
      /\ InputDigests(input) = input.pins
      /\ \A edge \in {publishedEdges[i] : i \in DOMAIN publishedEdges} :
           \E i \in DOMAIN entries :
             LET entry == entries[i]
                 key == EntryGrantKey(entry) IN
               /\ entry.claim = edge.target
               /\ outcomes[i].edge = edge
               /\ key \in DOMAIN grants
               /\ LET grant == grants[key]
                      id == ResolutionRequest(entry, grant, live)
                      rows == GrantRows(key[4], grant, id, live) IN
                    /\ id \in grant.expected
                    /\ CandidateCensusDeterminate(key[4], rows)
                    /\ CandidatesFrom(key[4], rows) = {edge.target}
      /\ \A key \in DOMAIN grants :
           \A id \in grants[key].expected :
             LET rows == GrantRows(key[4], grants[key], id, live)
                 found == CandidatesFrom(key[4], rows)
                 group == {i \in DOMAIN entries : EntryGrantKey(entries[i]) = key} IN
               /\ CandidateCensusDeterminate(key[4], rows)
               /\ CASE found = {} -> TRUE
                    [] Cardinality(found) = 1 ->
                         \E i \in group :
                           \E j \in DOMAIN publishedEdges :
                             /\ outcomes[i].edge = publishedEdges[j]
                             /\ publishedEdges[j].target \in found
                    [] Cardinality(found) >= 2 ->
                         IF id = Wildcard THEN found \subseteq VerifiedTargets(group, outcomes)
                         ELSE \E i \in group :
                                RepresentsExactAmbiguity(entries[i], outcomes[i], grants[key], id, found, live)

PinnedRejectionKeepsSeed ==
  /\ decision = RejectedFor("incomplete-grant-batch")
  /\ PublishedBatchEdges(CurrentInput, observed, decision) = <<>>
  /\ seed = BatchOnly(ResolvedAt("t2"))
  /\ published = seed
  /\ publishedAt = 2
  /\ publishedInput = ExactGrantInput
  /\ publishedEdges = ExactGrantBatch
  /\ viewed = EmptyViews
  /\ batchViewed = EmptyBatchViews

PinnedBatchOmissionRejected ==
  (stage = "decided" /\ inputMode \in {"grant-omitted", "grant-individual"}) =>
    LET input == CurrentInput
        grant == input.records.grants[FixtureGrantKey]
        omitted == GrantRows(reference, grant, Id("t1"), liveObserved) IN
      /\ input = OmittedGrantInput
      /\ input.pinned
      /\ InputFailure(input, observed) = "none"
      /\ input.pins.records = ExactGrantInput.pins.records
      /\ input.pins.authority = ExactGrantInput.pins.authority
      /\ input.pins.edges # ExactGrantInput.pins.edges
      /\ FrameFailure([input EXCEPT !.pins = ExactGrantInput.pins]) = "pin-mismatch"
      /\ BatchClaimOutcomes(input, observed) = <<ResolvedAt("t2")>>
      /\ CandidateCensusDeterminate(reference, omitted)
      /\ CandidatesFrom(reference, omitted) = {"t1"}
      /\ PinnedRejectionKeepsSeed

PinnedOpaquePeerRejected ==
  (stage = "decided" /\ inputMode = "grant-opaque-peer") =>
    LET input == CurrentInput
        grant == input.records.grants[FixtureGrantKey]
        omitted == GrantRows(reference, grant, Id("t2"), liveObserved) IN
      /\ input = OpaquePeerGrantInput
      /\ input.pinned
      /\ InputFailure(input, observed) = "none"
      /\ grant = ExactGrantInput.records.grants[FixtureGrantKey]
      /\ BatchClaimOutcomes(input, observed) = <<ResolvedAt("t1")>>
      /\ {r.target : r \in omitted} = {"t2"}
      /\ ~CandidateCensusDeterminate(reference, omitted)
      /\ CandidatesFrom(reference, omitted) = {}
      /\ PinnedRejectionKeepsSeed
      /\ Admission(input, observed, FALSE) = decision

PinnedMixedWildcardRejected ==
  (stage = "decided" /\ inputMode \in {"grant-mixed-opaque", "grant-opaque-tail"}) =>
    LET input == CurrentInput
        tailOpaque == inputMode = "grant-opaque-tail"
        grant == input.records.grants[FixtureGrantKey]
        rows == GrantRows(reference, grant, Wildcard, liveObserved)
        known == IF tailOpaque THEN {"t1", "t2"} ELSE {"t1"}
        opaque == IF tailOpaque THEN "t3" ELSE "t2" IN
      /\ input.pinned
      /\ InputFailure(input, observed) = "none"
      /\ grant.expected = {Wildcard, Id("t1")}
      /\ BatchClaimOutcomes(input, observed) = <<ResolvedAt("t1")>>
      /\ CandidatesFrom(reference, rows) = known
      /\ {r.target : r \in {row \in rows : TermsTruth(reference, row) = "opaque"}} = {opaque}
      /\ (tailOpaque => \A r, last \in rows :
           (r.target \in known /\ last.target = opaque) => ResourceKeyLess(r.key, last.key))
      /\ Admission(input, observed, FALSE) = decision
      /\ PinnedRejectionKeepsSeed

PinnedOmittedAmbiguityRejected ==
  (stage = "decided" /\ inputMode = "grant-ambiguity-omitted") =>
    LET input == CurrentInput
        grant == input.records.grants[FixtureGrantKey]
        rows == GrantRows(reference, grant, Wildcard, liveObserved) IN
      /\ input.pinned
      /\ InputFailure(input, observed) = "none"
      /\ grant.expected = {Wildcard}
      /\ CandidateCensusDeterminate(reference, rows)
      /\ CandidatesFrom(reference, rows) = {"t1", "t2"}
      /\ BatchClaimOutcomes(input, observed) = <<Unresolved>>
      /\ Admission(SnapshotInput(BoundOnly, "ambiguous", "grant-wildcard"), observed, TRUE)
         = Ambiguous({"t1", "t2"})
      /\ Admission(input, observed, FALSE) = decision
      /\ PinnedRejectionKeepsSeed

PinnedUnrelatedGrantRequired ==
  (stage = "decided" /\ inputMode = "grant-unrelated-omitted") =>
    LET input == CurrentInput
        grants == input.records.grants
        subset == Admission(input, observed, FALSE) IN
      /\ input.pinned
      /\ InputFailure(input, observed) = "none"
      /\ DOMAIN grants = {FixtureGrantKey, UnrelatedGrantKey}
      /\ EntryGrantKey(Primary(input)) = FixtureGrantKey
      /\ GrantMatches(reference, grants[UnrelatedGrantKey], Id("t2"), liveObserved) = {"t2"}
      /\ subset = ResolvedAt("t1")
      /\ \A k \in Keys : EdgeUnder(subset, k) = MixedGrantBatch[1]
      /\ PinnedRejectionKeepsSeed

PinnedWildcardUnique ==
  (stage = "decided" /\ inputMode = "grant-wildcard-unique") =>
    LET input == CurrentInput
        grant == input.records.grants[WildcardGrantKey]
        broadened == [input.records.grants EXCEPT ![WildcardGrantKey].kinds = reference.kinds] IN
      /\ input = WildcardUniqueInput
      /\ InputFailure(input, observed) = "none"
      /\ candidates = {"t1", "t3"}
      /\ grant.expected = {Wildcard}
      /\ GrantMatches(reference, grant, Wildcard, liveObserved) = {"t1"}
      /\ GrantedAdmission(Primary(input), broadened, liveObserved) = RejectedFor("not-unique")
      /\ decision = ResolvedAt("t1")
      /\ Admission(input, observed, FALSE) = decision
      /\ (publishedAt = attempt =>
           /\ publishedEdges = MixedGrantBatch
           /\ \A k \in queried : viewed[k] = MixedGrantBatch[1] /\ batchViewed[k] = MixedGrantBatch)

PinnedExactAmbiguityScoped ==
  (stage = "decided" /\ inputMode \in CrossKindGrantModes) =>
    LET input == CurrentInput
        entry == Primary(input)
        grant == input.records.grants[CrossKindGrantKey]
        adjacent == inputMode = "grant-exact-neighbor"
        ambiguity == Ambiguous({"t1", "t3"}) IN
      /\ InputFailure(input, observed) = "none"
      /\ candidates = {"t1", "t2", "t3"}
      /\ grant.kinds = {"k", "x"}
      /\ grant.expected = (IF adjacent THEN {Id("t1"), Id("t2")} ELSE {Id("t1")})
      /\ Id("t1") = Id("t3") /\ Kind("t1") # Kind("t3") /\ Id("t1") # Id("t2")
      /\ entry.submitted = ExactPair
      /\ GrantMatches(reference, grant, Id("t1"), liveObserved) = {"t1", "t3"}
      /\ decision = (IF adjacent THEN BatchOnly(ambiguity) ELSE ambiguity)
      /\ Admission(input, observed, FALSE) = decision
      /\ viewed = EmptyViews
      /\ IF adjacent
         THEN LET entries == input.edges.entries IN
                /\ input = ExactNeighborInput
                /\ GrantMatches(reference, grant, Id("t2"), liveObserved) = {"t2"}
                /\ BatchClaimOutcomes(input, observed) =
                     <<BatchOnly(ambiguity), BatchOnly(ResolvedAt("t2"))>>
                /\ \A i \in DOMAIN entries :
                     Admission(WithEntries(input, <<entries[i]>>), observed, FALSE) =
                       RejectedFor("incomplete-grant-batch")
                /\ (publishedAt = attempt =>
                     /\ publishedEdges = ExactNeighborBatch
                     /\ \A k \in queried : batchViewed[k] = ExactNeighborBatch)
         ELSE /\ ~Publishable
              /\ batchViewed = EmptyBatchViews

PinnedCompositionUnchecked ==
  stage = "composed" =>
    LET input == CurrentInput
        prefix == WithEntries(input, <<Primary(input)>>)
        singleton == Admission(prefix, observed, FALSE) IN
      /\ inputMode \in CompositionModes
      /\ InputFailure(input, observed) = "none"
      /\ input.records = prefix.records
      /\ input.authority = prefix.authority
      /\ input.edges.entries[2].claim = "none"
      /\ EntryGrantKey(input.edges.entries[2]) = UnrelatedGrantKey
      /\ singleton = ResolvedAt("t1")
      /\ \A k \in Keys : EdgeUnder(singleton, k) = MixedGrantBatch[1]
      /\ ReadPublished(prefix) = RejectedFor("incomplete-grant-batch")
      /\ queried = Keys
      /\ viewed = EmptyViews
      /\ batchViewed = EmptyBatchViews
      /\ publishedAt = 2
      /\ published = seed

PinnedCompositionRevalidated ==
  (stage = "decided" /\ inputMode \in CompositionModes) =>
    LET input == CurrentInput
        valid == inputMode = "grant-recomposed-valid"
        grant == input.records.grants[UnrelatedGrantKey]
        id == IF valid THEN "i-missing" ELSE Id("t2")
        suffix == input.edges.entries[2]
        unresolved == [Unresolved EXCEPT !.provenance = "reviewed-rule"] IN
      /\ InputFailure(input, observed) = "none"
      /\ grant.expected = {id}
      /\ GrantMatches(reference, grant, id, liveObserved) = (IF valid THEN {} ELSE {"t2"})
      /\ StandalonePrefix(input, observed) = ResolvedAt("t1")
      /\ BatchClaimOutcomes(input, observed) = <<BatchOnly(ResolvedAt("t1")), unresolved>>
      /\ ReadPublished(input) = decision
      /\ viewed = EmptyViews
      /\ IF valid
         THEN /\ decision = [BatchOnly(ResolvedAt("t1")) EXCEPT
                              !.retained = <<RetainedOutcome(suffix, unresolved)>>]
              /\ (publishedAt = attempt =>
                   /\ publishedEdges = MixedGrantBatch
                   /\ \A k \in queried : batchViewed[k] = MixedGrantBatch)
         ELSE /\ decision = RejectedFor("incomplete-grant-batch")
              /\ published = seed
              /\ publishedAt = 2
              /\ batchViewed = EmptyBatchViews

PinnedBatchExtractionScoped ==
  (publishedInput = ExactGrantInput) =>
    LET input == publishedInput
        records == Census(input)
        outcomes == BatchClaimOutcomes(input, records)
        live == LiveRows(input.authority, records) IN
      /\ published = outcomes[1]
      /\ publishedEdges = ExactGrantBatch
      /\ \A i \in DOMAIN outcomes :
           LET detached == outcomes[i] IN
             /\ ExtractedStatus(detached) = "unverified"
             /\ \A k \in Keys : EdgeUnder(detached, k) = NoEdge
             /\ ~GrantBatchComplete(input.records.grants, <<input.edges.entries[i]>>,
                                    live, <<outcomes[i]>>, FALSE)

PinnedGrantAcceptance ==
  (stage = "decided" /\ inputMode = "grant-complete") =>
    LET input == CurrentInput
        grant == input.records.grants[FixtureGrantKey] IN
      /\ input = ExactGrantInput
      /\ InputFailure(input, observed) = "none"
      /\ candidates = {"t1", "t2"}
      /\ grant.expected = {Id("t1"), Id("t2"), "i-missing"}
      /\ GrantMatches(reference, grant, "i-missing", liveObserved) = {}
      /\ BatchClaimOutcomes(input, observed) =
           <<BatchOnly(ResolvedAt("t2")), BatchOnly(ResolvedAt("t1"))>>
      /\ decision = BatchOnly(ResolvedAt("t2"))
      /\ Admission(input, observed, FALSE) = decision
      /\ (publishedAt = attempt =>
           /\ publishedEdges = ExactGrantBatch
           /\ \A k \in queried : viewed[k] = NoEdge /\ batchViewed[k] = ExactGrantBatch)

PinnedMixedOmissionRejected ==
  (stage = "decided" /\ inputMode = "grant-mixed") =>
    LET input == CurrentInput
        grant == input.records.grants[FixtureGrantKey] IN
      /\ input = MixedGrantInput
      /\ InputFailure(input, observed) = "none"
      /\ grant.expected = {Wildcard, Id("t1")}
      /\ GrantMatches(reference, grant, Id("t1"), liveObserved) = {"t1"}
      /\ GrantMatches(reference, grant, Wildcard, liveObserved) = {"t1", "t2"}
      /\ BatchClaimOutcomes(input, observed) = <<ResolvedAt("t1")>>
      /\ decision = RejectedFor("incomplete-grant-batch")
      /\ Admission(input, observed, FALSE) = decision
      /\ published = seed
      /\ publishedAt = 2
      /\ viewed = EmptyViews
      /\ batchViewed = EmptyBatchViews

MixedNeighborAmbiguity(submitted, evidenceKeys) ==
  [status |-> "ambiguous", reference |-> MixedNeighborRef, from |-> SourceEndpoint,
   relation |-> Relation, provenance |-> "model", candidates |-> submitted,
   evidence |-> evidenceKeys, edge |-> NoEdge]

PinnedMixedExactOutcomes ==
  (stage = "decided" /\ inputMode \in MixedNeighborModes) =>
    LET input == CurrentInput
        grant == input.records.grants[MixedNeighborGrantKey]
        unique == BatchOnly(ResolvedAt("t2"))
        exact == BatchOnly(AmbiguousWith({"t1", "t3"}, {1}))
        wildcard == BatchOnly(AmbiguousWith(Targets, {MaxEvidence}))
        pair == <<unique, exact>>
        exactRetained == MixedNeighborAmbiguity(ExactPair, {1})
        complete == [unique EXCEPT !.retained =
                       <<exactRetained, MixedNeighborAmbiguity(MixedWildcardCandidates, {MaxEvidence})>>]
        withZ == inputMode \in MixedNeighborWithZModes
        entries == MixedNeighborWithZInput.edges.entries IN
      /\ InputFailure(input, observed) = "none"
      /\ grant.expected = {Wildcard, Id("t1"), Id("t2")}
      /\ GrantMatches(reference, grant, Id("t1"), liveObserved) = {"t1", "t3"}
      /\ GrantMatches(reference, grant, Id("t2"), liveObserved) = {"t2"}
      /\ GrantMatches(reference, grant, Wildcard, liveObserved) =
           (IF withZ THEN Targets ELSE Targets \ {SourceEndpoint})
      /\ {r.key.id : r \in {row \in liveObserved : row.target = SourceEndpoint}} = {"i-z-tail"}
      /\ "i-z-tail" \notin grant.expected
      /\ (withZ =>
           /\ AmbiguityRequests(entries[2], grant, liveObserved) = {Id("t1")}
           /\ AmbiguityRequests(entries[3], grant, liveObserved) = {Wildcard})
      /\ viewed = EmptyViews
      /\ IF inputMode \in MixedNeighborOmissionModes
         THEN LET missingExact == inputMode = "grant-mixed-neighbor-missing-exact"
                  remaining == IF missingExact THEN <<entries[1], entries[3]>> ELSE SubSeq(entries, 1, 2)
                  surviving == IF missingExact THEN wildcard ELSE exact IN
                /\ attempt = 3
                /\ input = WithEntries(MixedNeighborWithZInput, remaining)
                /\ BatchClaimOutcomes(input, observed) = <<unique, surviving>>
                /\ decision = RejectedFor("incomplete-grant-batch")
                /\ PublishedBatchEdges(input, observed, decision) = <<>>
                /\ batchViewed = EmptyBatchViews
                /\ publishedAt = 2
                /\ publishedInput = MixedNeighborWithZInput
                /\ published = complete
                /\ seed = complete
                /\ publishedEdges = ExactNeighborBatch
         ELSE /\ IF withZ
                 THEN LET shortened == [entries EXCEPT ![3].submitted = Tail(MixedWildcardCandidates)] IN
                        /\ input = MixedNeighborWithZInput
                        /\ BatchClaimOutcomes(input, observed) = Append(pair, wildcard)
                        /\ decision = complete
                        /\ Admission(WithEntries(input, SubSeq(entries, 2, 3)), observed, TRUE) =
                             RejectedForEvidence("incomplete-grant-batch", {1})
                        /\ Admission(WithEntries(input, shortened), observed, TRUE) =
                             RejectedFor("candidate-mismatch")
                 ELSE /\ input = MixedNeighborInput
                      /\ BatchClaimOutcomes(input, observed) = pair
                      /\ decision = [unique EXCEPT !.retained = <<exactRetained>>]
              /\ (publishedAt = attempt =>
                   /\ publishedEdges = ExactNeighborBatch
                   /\ \A k \in queried : batchViewed[k] = ExactNeighborBatch)
      /\ (replayed # Empty =>
           /\ replayed = (IF inputMode \in MixedNeighborOmissionModes THEN complete ELSE decision)
           /\ failedReplay.stalePin = RejectedFor("pin-mismatch")
           /\ \A k \in Keys : replayViews[k] = NoEdge /\ replayBatchViews[k] = ExactNeighborBatch)

PinnedAmbiguityDoesNotProject ==
  (stage = "decided" /\ inputMode \in {"grant-wildcard", "grant-missing"}) =>
    LET input == CurrentInput
        entry == Primary(input) IN
      /\ input.pinned
      /\ InputFailure(input, observed) = "none"
      /\ (claim = "ambiguous" => entry.submitted = <<"t2", "t1">>)
      /\ decision.evidence = Keys
      /\ IF inputMode = "grant-wildcard"
         THEN LET grant == input.records.grants[FixtureGrantKey] IN
                /\ grant.expected = {Wildcard}
                /\ GrantMatches(reference, grant, Wildcard, liveObserved) = {"t1", "t2"}
                /\ IF claim = "ambiguous" THEN decision = Ambiguous({"t1", "t2"})
                   ELSE decision = RejectedFor("not-unique")
         ELSE /\ DOMAIN input.records.grants = {}
              /\ decision = UnverifiedAmbiguity(entry)
              /\ decision.submitted = entry.submitted
      /\ decision.edge = NoEdge
      /\ published = seed
      /\ publishedAt = 2
      /\ viewed = EmptyViews
      /\ batchViewed = EmptyBatchViews

TwoKeysTraceable ==
  (stage = "decided" /\ decision.status = "resolved" /\ decision.evidence = Keys
   /\ queried = Keys) =>
    (/\ \A k \in Keys :
          IF decision.standalone THEN viewed[k] = decision.edge
          ELSE /\ viewed[k] = NoEdge
               /\ \E i \in DOMAIN batchViewed[k] : batchViewed[k][i] = decision.edge
     /\ decision.edge.sources = Keys
     /\ Cardinality(decision.edge.sources) = Cardinality(Keys)
     /\ Cardinality(decision.edge.sources) >= 2)

NoStaleViewAfterRejection ==
  (stage = "decided" /\ decision.status = "rejected" /\ queried = Keys) =>
    \A k \in Keys : viewed[k] = NoEdge

RepeatPreservesResult ==
  (attempt = 2 /\ stage = "decided") =>
    (/\ seed.status = "resolved"
     /\ decision = seed
     /\ published = seed)

FirstAcceptanceObserved ==
  attempt > 1 =>
    (/\ seed.status = "resolved"
     /\ priorQueried = Keys
     /\ \A k \in Keys : priorViews[k] = EdgeUnder(seed, k))

RepeatObservationsAgree ==
  (attempt = 2 /\ stage = "decided" /\ queried = Keys) =>
    (/\ priorQueried = Keys
     /\ \A k \in Keys : priorViews[k] = viewed[k]
     /\ \A k \in Keys : viewed[k] = EdgeUnder(decision, k))

RepeatedAcceptanceObserved ==
  attempt = 3 =>
    (/\ repeatQueried = Keys
     /\ \A k \in Keys : repeatViews[k] = EdgeUnder(seed, k))

AcceptedSurvivesAdverse ==
  (attempt > 1 /\ published # Empty /\ published.status = "resolved") =>
    (/\ published.edge # NoEdge
     /\ published.edge.sources = published.evidence
     /\ IF publishedAt = 3
        THEN /\ publishedInput \in ReplacementInputs
             /\ publishedInput = CurrentInput
             /\ decision = published
             /\ \A k \in Keys : priorViews[k] = EdgeUnder(seed, k)
        ELSE /\ publishedInput \in SeedInputs
             /\ (attempt = 3 => publishedAt = 2)
             /\ \A k \in Keys : priorViews[k] = EdgeUnder(published, k)
     /\ priorQueried = Keys)

ReplayedAcceptanceObserved ==
  replayed # Empty =>
    ( /\ attempt = 3
      /\ stage = "decided"
      /\ queried = Keys
      /\ publishedAt = (IF Publishable THEN 3 ELSE 2)
      /\ failedReplay.invalidTail = RejectedForEvidence("invalid-trailing-frame",
                                                        Primary(publishedInput).evidence)
      /\ replayed = published
      /\ \A k \in Keys :
           /\ viewed[k] = (IF Publishable
                           THEN EdgeUnder(published, k) ELSE NoEdge)
           /\ (published = seed => replayViews[k] = repeatViews[k])
           /\ replayViews[k] = EdgeUnder(published, k)
           /\ (Projects(published, k) <=> replayViews[k] # NoEdge)
           /\ replayBatchViews[k] = BatchServedEdges(publishedEdges, k))

ReachedLostEvidenceRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "lost-evidence"
  /\ CurrentInput = LostEvidenceInput
  /\ reference = DisjointBounds
  /\ claim = "t1"
  /\ seed.status = "resolved"
  /\ published = seed
  /\ publishedAt = 2
  /\ repeatQueried = Keys
  /\ \A k \in Keys : repeatViews[k] = EdgeUnder(seed, k)
  /\ decision = RejectedForEvidence("frame-digest", Keys \ {MaxEvidence})
  /\ decision.edge = NoEdge
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge
  /\ LostEvidenceRejected

AcceptedOnlyPublished ==
  published # Empty =>
    IF published.status = "resolved"
    THEN /\ published.edge # NoEdge
         /\ published.edge.sources = published.evidence
         /\ published.edge.sources # {}
         /\ published.edge.target \in Targets
    ELSE /\ published.edge = NoEdge
         /\ \/ /\ published.status = "unresolved"
               /\ publishedInput = OrderedBatchInput
               /\ publishedEdges = OrderedBatchEdges
            \/ /\ published.status = "ambiguous"
               /\ publishedInput = ExactNeighborInput
               /\ publishedEdges = ExactNeighborBatch

PublicationProvenance ==
  /\ ((published = Empty) <=> (publishedAt = 0))
  /\ ((publishedInput = NoPublishedInput) <=> (publishedAt = 0))
  /\ (published # Empty =>
       /\ published.provenance = Primary(publishedInput).provenance
       /\ (published.status = "resolved" =>
            published.edge.provenance = published.provenance))

PublishedAtBound == published # Empty => publishedAt \in 1..attempt

FreshPublicationIsDecision ==
  publishedAt = attempt =>
    (/\ stage = "decided"
     /\ decision.status \in {"resolved", "unresolved", "ambiguous"}
     /\ published = decision
     /\ publishedInput = CurrentInput
     /\ Primary(publishedInput).reference = reference
     /\ Primary(publishedInput).claim = claim)

PublicationStable ==
  published # Empty => (publishedAt = attempt \/ published = seed)

SeedIsPublished == (attempt > 1 /\ publishedAt < attempt) => seed = published

RejectedNeverRepublishes ==
  (stage = "decided" /\ decision.status = "rejected") =>
    (/\ publishedAt < attempt
     /\ published = seed)

ThirdAttemptBounded ==
  (attempt = 3 /\ stage # "choose") =>
    IF publishedInput = MixedNeighborWithZInput
    THEN /\ reference = MixedNeighborRef
         /\ claim = "t2"
         /\ inputMode \in MixedNeighborWithZModes
    ELSE IF publishedInput = ExactGrantInput
    THEN /\ reference = BoundOnly
         /\ [claim |-> claim, mode |-> inputMode] \in PinnedAdverseInputs
    ELSE IF publishedInput = MixedRetirementInput
    THEN /\ reference = BoundOnly
         /\ [claim |-> claim, mode |-> inputMode] \in RetirementAdverseInputs
    ELSE IF inputMode = "committed"
    THEN \E i \in ThirdInputs : reference = i.reference /\ claim = i.claim
    ELSE IF inputMode = "evidence-subset"
         THEN /\ reference = DisjointBounds
              /\ claim = "t1"
              /\ CurrentInput = EvidenceSubsetInput
         ELSE [reference |-> reference, claim |-> claim, mode |-> inputMode] \in AdverseInputs

ThirdAttemptAdverse ==
  (attempt = 3 /\ stage = "decided"
   /\ ~(inputMode \in {"multi-edge", "ordered-batch", "grant-mixed-neighbor",
                        "grant-mixed-neighbor-with-z", "grant-wildcard-unique", "grant-recomposed-valid"}
       \/ (inputMode = "committed" /\ reference = SelectedOnly /\ claim = "t1")
       \/ (inputMode = "evidence-subset" /\ reference = DisjointBounds
           /\ claim = "t1")
       \/ (inputMode = "unrelated-contexts" /\ reference = BoundOnly
           /\ claim = "ambiguous")
       \/ (inputMode \in {"unknown-selected-mismatch", "shared-context-bytes"}
           /\ reference = SelectedBound /\ claim = "t1")
       \/ (inputMode = "selected-opacity" /\ reference = SelectedBoundField /\ claim = "t1")
       \/ (inputMode = "scalar-opacity" /\ reference \in ScalarReferences /\ claim = "t1")
       \/ inputMode = "mixed-batch")) =>
    decision.status # "resolved"

ReachedHappy ==
  /\ attempt = 2
  /\ stage = "decided"
  /\ reference = DisjointBounds
  /\ claim = "t1"
  /\ seed = ResolvedAt("t1")
  /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
  /\ decision = seed
  /\ published = seed
  /\ publishedAt = 2
  /\ priorQueried = Keys
  /\ queried = Keys
  /\ \A k \in Keys : priorViews[k] = decision.edge
  /\ \A k \in Keys : viewed[k] = decision.edge
  /\ decision.edge.sources = Keys
  /\ Cardinality(decision.edge.sources) >= 2

ReachedFailure ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ seed.status = "resolved"
  /\ reference = BrokenEndpoint
  /\ claim \in {"t1", "t2"}
  /\ claim \in Targets
  /\ Cands(reference) = {}
  /\ decision = EndpointRejected
  /\ decision.edge = NoEdge
  /\ decision.reason = "term-mismatch"
  /\ published = seed
  /\ publishedAt = 2
  /\ priorQueried = Keys
  /\ \A k \in Keys : priorViews[k] = seed.edge
  /\ repeatQueried = Keys
  /\ \A k \in Keys : repeatViews[k] = seed.edge
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge
  /\ failedReplay.invalidTail = RejectedFor("invalid-trailing-frame")
  /\ DOMAIN replayViews = Keys
  /\ \A k \in Keys : replayViews[k] = seed.edge

ReachedContradiction ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ seed # Empty
  /\ SameKeyConflict(reference)
  /\ claim \in Targets
  /\ NamesByValue(reference, claim)
  /\ decision = Rejected
  /\ decision.edge = NoEdge
  /\ published = seed
  /\ queried = Keys

MixedBatchTraceability ==
  (stage = "decided" /\ inputMode = "mixed-batch") =>
    /\ CurrentInput = MixedBatchInput
    /\ decision.status = "resolved"
    /\ CommittedCensusAtDecision
    /\ decision.edge = DirectedEdge(SourceEndpoint, "t1", Relation, "reviewed-rule", {1})
    /\ decision.retained =
         <<[status |-> "unresolved", reference |-> BrokenEndpoint, from |-> SourceEndpoint,
            relation |-> Relation, provenance |-> "model", candidates |-> <<>>,
            evidence |-> {MaxEvidence}, edge |-> NoEdge],
           [status |-> "ambiguous", reference |-> BoundOnly, from |-> SourceEndpoint,
            relation |-> Relation, provenance |-> "inferred-exact", candidates |-> <<"t2", "t1">>,
            evidence |-> {MaxEvidence}, edge |-> NoEdge]>>
    /\ CandidatesFrom(BoundOnly, liveObserved) = {"t1", "t2"}
    /\ CandidatesFrom(BrokenEndpoint, liveObserved) = {}

ReachedEdge ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "mixed-batch"
  /\ MixedBatchTraceability
  /\ ~CurrentInput.pinned
  /\ seed = ResolvedAt("t1")
  /\ publishedAt = attempt
  /\ published = decision
  /\ publishedInput = MixedBatchInput
  /\ queried = Keys
  /\ failedReplay.invalidTail = RejectedForEvidence("invalid-trailing-frame", {1})
  /\ replayed = published
  /\ repeatViews[MaxEvidence] = seed.edge
  /\ viewed[1] = decision.edge
  /\ replayViews[1] = decision.edge
  /\ \A k \in Keys \ {1} : viewed[k] = NoEdge /\ replayViews[k] = NoEdge

ReachedReversedCandidatesRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "reversed-candidates"
  /\ Primary(CurrentInput).submitted = <<"t1", "t2">>
  /\ CandidateListExact(candidates, <<"t2", "t1">>)
  /\ InvalidAmbiguityRejected
  /\ publishedAt = 2
  /\ published = seed
  /\ queried = Keys
  /\ replayed = seed
  /\ \A k \in Keys : viewed[k] = NoEdge

ReachedUnrelatedUnknownContext ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ reference = BoundOnly
  /\ claim = "ambiguous"
  /\ inputMode = "unrelated-contexts"
  /\ {r.target : r \in {row \in observed : ~row.contextsKnown}} = {"t0"}
  /\ ~InScope(reference, Observation("t0"))
  /\ NonBoundTermsHold(reference, Observation("t0"))
  /\ {r \in observed :
       InScope(reference, r) /\ NonBoundTermsHold(reference, r) /\ ~r.contextsKnown} = {}
  /\ CandidateCensusDeterminate(reference, observed)
  /\ candidates = {"t1", "t2"}
  /\ decision = Ambiguous({"t1", "t2"})

ReachedFreshResolution ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ decision = ResolvedAt("t1")
  /\ publishedAt = attempt
  /\ publishedInput = CurrentInput
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = decision.edge

ReachedSelectedMismatchUnknownContext ==
  /\ ReachedFreshResolution
  /\ inputMode = "unknown-selected-mismatch"
  /\ SelectedMismatchUnknownContextIgnored

ReachedBoundMismatchSelectedOpacity ==
  /\ ReachedFreshResolution
  /\ reference = SelectedBoundField
  /\ inputMode = "selected-opacity"
  /\ SelectedOpacityUsesBoundTruth

ReachedSelectedOpacityWithBoundMatch ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ reference = SelectedBound
  /\ inputMode = "selected-opacity"
  /\ SelectedOpacityUsesBoundTruth
  /\ queried = Keys

ReachedForeignContextRejected(mode) ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = mode
  /\ ForeignContextRejected
  /\ seed = ResolvedAt("t1")
  /\ queried = Keys
  /\ DOMAIN replayViews = Keys
  /\ \A k \in Keys : replayViews[k] = seed.edge

ReachedSharedContextBytesAccepted ==
  /\ ReachedFreshResolution
  /\ inputMode = "shared-context-bytes"
  /\ SharedContextBytesAccepted

ReachedEvidenceSubset ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "evidence-subset"
  /\ reference = DisjointBounds
  /\ claim = "t1"
  /\ CurrentInput = EvidenceSubsetInput
  /\ decision = ResolvedWith("t1", Primary(EvidenceSubsetInput).evidence)
  /\ published = decision
  /\ publishedInput = EvidenceSubsetInput
  /\ publishedAt = attempt
  /\ decision.evidence = Primary(EvidenceSubsetInput).evidence
  /\ decision.edge.sources = decision.evidence
  /\ Primary(EvidenceSubsetInput).evidence = Keys \ {MaxEvidence}
  /\ EvidenceSubsetInput.directory = EvidenceSubsetInput.header.directory
  /\ EvidenceSubsetInput.header.directory.edges = EdgesDigest(EvidenceSubsetInput.edges)
  /\ decision.edge.sources = Keys \ {MaxEvidence}
  /\ decision.edge.sources # {}
  /\ MaxEvidence \notin decision.evidence
  /\ InputDigests(CurrentInput) = CurrentInput.header.directory
  /\ queried = Keys
  /\ \A k \in decision.evidence : viewed[k] = decision.edge
  /\ viewed[MaxEvidence] = NoEdge

ReachedSelectedOnlyVerified ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ reference = SelectedOnly
  /\ claim = "t1"
  /\ inputMode = "committed"
  /\ seed = ResolvedAt("t1")
  /\ priorQueried = Keys
  /\ \A k \in Keys : priorViews[k] = seed.edge
  /\ repeatQueried = Keys
  /\ \A k \in Keys : repeatViews[k] = seed.edge
  /\ reference.terms = SelectedOnly.terms
  /\ BoundTerms(reference) = <<>>
  /\ tail = "valid"
  /\ CurrentInput.records.complete
  /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
  /\ \A i \in DOMAIN CurrentInput.authority.scopes : FreshScope(CurrentInput.authority.scopes[i])
  /\ observed = Census(CurrentInput)
  /\ CandidateCensusDeterminate(reference, observed)
  /\ Cands(reference) = {"t1"}
  /\ TermsHold(reference, Observation("t1"))
  /\ InputDigests(CurrentInput) = CurrentInput.header.directory
  /\ CurrentInput.directory = CurrentInput.header.directory
  /\ decision = ResolvedAt("t1")
  /\ decision.evidence = Keys
  /\ published = decision
  /\ publishedAt = attempt
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = decision.edge

ReachedBoundPrefixSameValue ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ reference = BoundPrefixSameValue
  /\ claim = "t1"
  /\ BoundPrefixConflict(reference)
  /\ \E a, b \in TermSet(reference) :
       /\ a.mode = "bound"
       /\ b.mode = "bound"
       /\ a.value = b.value
       /\ ((PathPrefix(a.path, b.path) /\ Len(a.path) < Len(b.path))
          \/ (PathPrefix(b.path, a.path) /\ Len(b.path) < Len(a.path)))
  /\ decision = Rejected
  /\ decision.reason = "conflict"
  /\ decision.edge = NoEdge
  /\ published = seed
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge

ReachedAuthorityRejection(mode, reason) ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = mode
  /\ reference = DisjointBounds
  /\ claim = "t1"
  /\ IncompleteCandidateAuthorityRejected
  /\ decision = RejectedFor(reason)
  /\ seed = ResolvedAt("t1")
  /\ published = seed
  /\ publishedAt = 2
  /\ priorQueried = Keys
  /\ \A k \in Keys : priorViews[k] = seed.edge
  /\ repeatQueried = Keys
  /\ \A k \in Keys : repeatViews[k] = seed.edge
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge

ReachedCandidatePartialRejected ==
  /\ ReachedAuthorityRejection("candidate-partial", "partial-authority")
  /\ CurrentInput.authority.scopes[2].outcome = "partial"
  /\ WholeCensus(CurrentInput.authority, observed)

ReachedCandidateMissingRejected ==
  /\ ReachedAuthorityRejection("candidate-missing", "missing-authority")
  /\ DOMAIN CurrentInput.authority.scopes = {}

ReachedCandidateStaleRejected ==
  /\ ReachedAuthorityRejection("candidate-stale", "stale-authority")
  /\ FreshScope(CurrentInput.authority.scopes[1])
  /\ CurrentInput.authority.scopes[2].outcome = "complete"
  /\ CurrentInput.authority.scopes[2].generation = 8
  /\ CurrentInput.authority.scopes[2].authorityGeneration = 7
  /\ WholeCensus(CurrentInput.authority, observed)

ReachedCandidateAbsentRejected ==
  /\ ReachedAuthorityRejection("candidate-absent", "absent-authority")
  /\ LET authority == CurrentInput.authority IN
       /\ AuthorityMembers(authority) = Targets \ {"t0"}
       /\ authority.resourceCount = Cardinality(observed)
       /\ Observation("t0") \in observed
       /\ "t0" \notin candidates
       /\ authority.retired = {}
       /\ \A i \in DOMAIN authority.scopes :
            /\ authority.scopes[i].outcome = "complete"
            /\ FreshScope(authority.scopes[i])

ReachedCandidatePrefixRejected ==
  /\ ReachedAuthorityRejection("candidate-prefix", "prefix-authority")
  /\ CurrentInput.authority.scopes[2].selectedPrefixes # {}
  /\ WholeCensus(CurrentInput.authority, observed)
  /\ CurrentInput.authority.retired = {}
  /\ \A i \in DOMAIN CurrentInput.authority.scopes :
       /\ CurrentInput.authority.scopes[i].outcome = "complete"
       /\ FreshScope(CurrentInput.authority.scopes[i])

ReachedCandidateRetiredRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "retired-competitor"
  /\ claim = "t2"
  /\ RetiredEndpointRejected
  /\ publishedInput = MixedRetirementInput
  /\ seed = ResolvedAt("t1")
  /\ priorQueried = Keys
  /\ repeatQueried = Keys
  /\ queried = Keys
  /\ DOMAIN replayViews = Keys
  /\ \A k \in Keys :
       /\ priorViews[k] = seed.edge
       /\ repeatViews[k] = seed.edge
       /\ viewed[k] = NoEdge
       /\ replayViews[k] = seed.edge

ReachedCandidateAuthorityComplete ==
  /\ ReachedHappy
  /\ LET authority == CurrentInput.authority IN
       /\ authority.scopes[1].generation = 7
       /\ authority.scopes[2].generation = 8
       /\ \A i \in ScopeIndices : FreshScope(authority.scopes[i])
       /\ WholeCensus(authority, observed)
       /\ \A i \in ScopeIndices : authority.scopes[i].members # Targets
       /\ "unused-kind" \in reference.kinds
       /\ \A r \in observed : r.key.kind # "unused-kind"

ReachedUnknownContext ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ reference = BoundOnly
  /\ claim = "ambiguous"
  /\ inputMode = "unknown-contexts"
  /\ CurrentInput.records.complete
  /\ CandidateAuthorityComplete(CurrentInput.authority, observed)
  /\ observed = Census(CurrentInput)
  /\ Cardinality(observed) = Cardinality(Records)
  /\ {r.target : r \in {row \in observed :
       InScope(reference, row) /\ NonBoundTermsHold(reference, row) /\ ~row.contextsKnown}} = {"t2"}
  /\ candidates = {"t1"}
  /\ decision = RejectedFor("unknown-contexts")
  /\ seed.status = "resolved"
  /\ published = seed
  /\ publishedAt = 2
  /\ priorQueried = Keys
  /\ \A k \in Keys : priorViews[k] = seed.edge
  /\ repeatQueried = Keys
  /\ \A k \in Keys : repeatViews[k] = seed.edge
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedContradiction == ~ReachedContradiction
NotReachedEdge == ~ReachedEdge
NotReachedReversedCandidatesRejected == ~ReachedReversedCandidatesRejected
NotReachedChangedProvenanceRejected == ~ReachedChangedProvenanceRejected
NotReachedUnknownContext == ~ReachedUnknownContext
NotReachedUnrelatedUnknownContext == ~ReachedUnrelatedUnknownContext
NotReachedSelectedMismatchUnknownContext == ~ReachedSelectedMismatchUnknownContext
NotReachedBoundMismatchSelectedOpacity == ~ReachedBoundMismatchSelectedOpacity
NotReachedSelectedOpacityWithBoundMatch == ~ReachedSelectedOpacityWithBoundMatch
NotReachedFreshRelabelRejected == ~ReachedForeignContextRejected("foreign-context-relabel")
NotReachedForeignBytesRejected == ~ReachedForeignContextRejected("foreign-context-bytes")
NotReachedSharedContextBytesAccepted == ~ReachedSharedContextBytesAccepted
NotReachedSelectedOnlyVerified == ~ReachedSelectedOnlyVerified
NotReachedBoundPrefixSameValue == ~ReachedBoundPrefixSameValue
NotReachedEvidenceSubset == ~ReachedEvidenceSubset
NotReachedLostEvidenceRejected == ~ReachedLostEvidenceRejected
NotReachedCandidatePartialRejected == ~ReachedCandidatePartialRejected
NotReachedCandidateMissingRejected == ~ReachedCandidateMissingRejected
NotReachedCandidateStaleRejected == ~ReachedCandidateStaleRejected
NotReachedCandidateAbsentRejected == ~ReachedCandidateAbsentRejected
NotReachedCandidateRetiredRejected == ~ReachedCandidateRetiredRejected
NotReachedCandidateAuthorityComplete == ~ReachedCandidateAuthorityComplete
NotReachedChangedSubmittedRejected == ~ReachedChangedSubmittedRejected
NotReachedCandidatePrefixRejected == ~ReachedCandidatePrefixRejected
NotReachedChangedClaimRejected == ~ReachedChangedClaimRejected
NeverReachLostEvidence == ~ReachedLostEvidenceRejected

ReachedBatchRejection(mode) ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = mode
  /\ CurrentInput.edges.entries = InvalidClaimEntries
  /\ tail = "valid"
  /\ observed = Census(CurrentInput)
  /\ FrameFailure(CurrentInput) = "none"
  /\ BatchClaimOutcomes(CurrentInput, observed) = <<ResolvedAt("t1"), EndpointRejected>>
  /\ decision = EndpointRejected
  /\ published = seed
  /\ publishedAt = 2
  /\ publishedEdges = <<>>
  /\ queried = Keys
  /\ viewed = EmptyViews
  /\ batchViewed = EmptyBatchViews

ReachedValidPrefixBrokenClaimRejected == ReachedBatchRejection("valid-prefix-broken-claim")
ReachedRejectedBatch == ReachedBatchRejection("broken-batch") /\ CurrentInput = RejectedBatchInput
NotReachedValidPrefixBrokenClaimRejected == ~ReachedValidPrefixBrokenClaimRejected
NotReachedRejectedBatch == ~ReachedRejectedBatch

ReachedMultiEdgeServing ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "multi-edge"
  /\ MultiEdgeServingTraceability
  /\ publishedAt = attempt
  /\ publishedEdges = MultiEdgeBatch
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = MultiEdgeBatch[1] /\ batchViewed[k] = MultiEdgeBatch

ReachedOrderedBatchServing ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "ordered-batch"
  /\ OrderedBatchServingTraceability
  /\ publishedAt = attempt
  /\ publishedInput = OrderedBatchInput
  /\ publishedEdges = OrderedBatchEdges
  /\ queried = Keys
  /\ \A k \in Keys : viewed[k] = NoEdge /\ batchViewed[k] = OrderedBatchEdges

NotReachedMultiEdgeServing == ~ReachedMultiEdgeServing
NotReachedOrderedBatchServing == ~ReachedOrderedBatchServing

ReachedInvalidEdgesTailRejected ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = "invalid-tail"
  /\ InvalidEdgesTailRejected
  /\ InputDigests(CurrentInput) = CurrentInput.header.directory
  /\ observed = Census(CurrentInput)
  /\ published = seed
  /\ publishedAt = 2
  /\ queried = Keys
  /\ viewed = EmptyViews
  /\ batchViewed = EmptyBatchViews
  /\ replayed = seed

NotReachedInvalidEdgesTailRejected == ~ReachedInvalidEdgesTailRejected

ReachedPinnedRejection(mode) ==
  /\ attempt = 3
  /\ stage = "decided"
  /\ inputMode = mode
  /\ queried = Keys
  /\ replayed = seed
  /\ \A k \in Keys :
       /\ replayViews[k] = NoEdge
       /\ replayBatchViews[k] = ExactGrantBatch

ReachedPinnedBatchOmission == ReachedPinnedRejection("grant-omitted") /\ PinnedBatchOmissionRejected
ReachedPinnedIndividualRejection ==
  /\ ReachedPinnedRejection("grant-individual")
  /\ PinnedBatchOmissionRejected
ReachedPinnedOpaquePeerRejection ==
  /\ ReachedPinnedRejection("grant-opaque-peer")
  /\ PinnedOpaquePeerRejected

ReachedPinnedMixedOpaqueRejection ==
  ReachedPinnedRejection("grant-mixed-opaque") /\ PinnedMixedWildcardRejected
ReachedPinnedOpaqueTailRejection ==
  ReachedPinnedRejection("grant-opaque-tail") /\ PinnedMixedWildcardRejected
ReachedPinnedOmittedAmbiguityRejection ==
  ReachedPinnedRejection("grant-ambiguity-omitted") /\ PinnedOmittedAmbiguityRejected
ReachedPinnedUnrelatedGrantRejection ==
  ReachedPinnedRejection("grant-unrelated-omitted") /\ PinnedUnrelatedGrantRequired

ReachedPinnedGrantAcceptance ==
  /\ attempt = 2
  /\ stage = "decided"
  /\ inputMode = "grant-complete"
  /\ PinnedGrantAcceptance
  /\ PinnedBatchExtractionScoped
  /\ publishedAt = attempt
  /\ publishedInput = ExactGrantInput
  /\ publishedEdges = ExactGrantBatch
  /\ decision = seed
  /\ priorQueried = Keys
  /\ queried = Keys
  /\ \A k \in Keys :
       /\ priorViews[k] = NoEdge
       /\ viewed[k] = NoEdge
       /\ batchViewed[k] = ExactGrantBatch

NotReachedPinnedBatchOmission == ~ReachedPinnedBatchOmission
NotReachedPinnedIndividualRejection == ~ReachedPinnedIndividualRejection
NotReachedPinnedOpaquePeerRejection == ~ReachedPinnedOpaquePeerRejection
NotReachedPinnedGrantAcceptance == ~ReachedPinnedGrantAcceptance
NotReachedPinnedMixedOpaqueRejection == ~ReachedPinnedMixedOpaqueRejection
NotReachedPinnedOpaqueTailRejection == ~ReachedPinnedOpaqueTailRejection
NotReachedPinnedOmittedAmbiguityRejection == ~ReachedPinnedOmittedAmbiguityRejection
NotReachedPinnedUnrelatedGrantRejection == ~ReachedPinnedUnrelatedGrantRejection

ReachedPinnedWildcardUnique ==
  /\ stage = "decided"
  /\ inputMode = "grant-wildcard-unique"
  /\ PinnedWildcardUnique
  /\ queried = Keys
  /\ publishedAt = attempt
  /\ replayed = decision

ReachedPinnedExactPair ==
  /\ stage = "decided"
  /\ inputMode = "grant-exact-pair"
  /\ PinnedExactAmbiguityScoped
  /\ queried = Keys
  /\ publishedAt = 2
  /\ replayed = seed

ReachedPinnedRetainedAmbiguityNoProjection ==
  IF /\ attempt = 3
     /\ stage = "decided"
     /\ inputMode = "grant-mixed-neighbor-with-z"
     /\ PinnedMixedExactOutcomes
     /\ queried = Keys
     /\ publishedAt = attempt
     /\ publishedInput = MixedNeighborWithZInput
     /\ publishedEdges = ExactNeighborBatch
     /\ replayed = decision
     /\ replayed = ReadPublished(publishedInput)
     /\ Len(replayed.retained) = 2
  THEN LET ambiguity == replayed.retained[1] IN
         /\ ambiguity.status = "ambiguous"
         /\ ambiguity.candidates = ExactPair
         /\ Len(ambiguity.candidates) = 2
         /\ ambiguity.edge = NoEdge
         /\ \A k \in Keys :
              /\ replayViews[k] = NoEdge
              /\ replayBatchViews[k] = ExactNeighborBatch
              /\ \A i \in DOMAIN replayBatchViews[k] :
                   \A j \in DOMAIN ambiguity.candidates :
                     replayBatchViews[k][i].target # ambiguity.candidates[j]
  ELSE FALSE

ReachedPinnedExactNeighbor ==
  /\ stage = "decided"
  /\ inputMode = "grant-exact-neighbor"
  /\ PinnedExactAmbiguityScoped
  /\ queried = Keys
  /\ publishedAt = attempt
  /\ replayed = decision
  /\ \A k \in Keys : replayViews[k] = NoEdge /\ replayBatchViews[k] = ExactNeighborBatch

ReachedPinnedUncheckedComposition ==
  /\ stage = "composed"
  /\ inputMode = "grant-recomposed-invalid"
  /\ PinnedCompositionUnchecked

ReachedPinnedComposition(mode) ==
  /\ stage = "decided"
  /\ inputMode = mode
  /\ PinnedCompositionRevalidated
  /\ queried = Keys
  /\ IF mode = "grant-recomposed-valid"
     THEN /\ publishedAt = attempt
          /\ replayed = decision
          /\ \A k \in Keys : replayViews[k] = NoEdge /\ replayBatchViews[k] = MixedGrantBatch
     ELSE /\ publishedAt = 2
          /\ replayed = seed
          /\ \A k \in Keys : replayViews[k] = seed.edge

ReachedPinnedMixedOmission ==
  /\ stage = "decided"
  /\ inputMode = "grant-mixed"
  /\ PinnedMixedOmissionRejected
  /\ queried = Keys
  /\ replayed = seed

ReachedPinnedMixedNeighbor(mode) ==
  /\ stage = "decided"
  /\ inputMode = mode
  /\ PinnedMixedExactOutcomes
  /\ queried = Keys
  /\ publishedAt = attempt
  /\ replayed # Empty

ReachedPinnedMixedNeighborOmission(mode) ==
  /\ stage = "decided"
  /\ inputMode = mode
  /\ PinnedMixedExactOutcomes
  /\ queried = Keys
  /\ replayed = seed

NotReachedPinnedMixedOmission == ~ReachedPinnedMixedOmission
NotReachedPinnedMixedNeighbor == ~ReachedPinnedMixedNeighbor("grant-mixed-neighbor")
NotReachedPinnedMixedNeighborWithZ == ~ReachedPinnedMixedNeighbor("grant-mixed-neighbor-with-z")
NotReachedPinnedMixedMissingExact == ~ReachedPinnedMixedNeighborOmission("grant-mixed-neighbor-missing-exact")
NotReachedPinnedMixedMissingZ == ~ReachedPinnedMixedNeighborOmission("grant-mixed-neighbor-missing-z")

NotReachedPinnedWildcardUnique == ~ReachedPinnedWildcardUnique
NotReachedPinnedExactPair == ~ReachedPinnedExactPair
NotReachedPinnedRetainedAmbiguityNoProjection == ~ReachedPinnedRetainedAmbiguityNoProjection
NotReachedPinnedExactNeighbor == ~ReachedPinnedExactNeighbor
NotReachedPinnedUncheckedComposition == ~ReachedPinnedUncheckedComposition
NotReachedPinnedInvalidComposition == ~ReachedPinnedComposition("grant-recomposed-invalid")
NotReachedPinnedValidComposition == ~ReachedPinnedComposition("grant-recomposed-valid")

LiveComplete == <>[](attempt = 3 /\ stage = "decided" /\ replayed # Empty)
ChooseProgress == [](stage = "choose" => <>(stage = "scan"))
ScanProgress == [](stage = "scan" => <>(stage = "decided"))
PublishProgress == [](stage = "decided" /\ Publishable => <>(publishedAt = attempt))

====
