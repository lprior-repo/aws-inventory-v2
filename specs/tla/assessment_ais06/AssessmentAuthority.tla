---- MODULE AssessmentAuthority ----
EXTENDS Naturals, Sequences, FiniteSets

Scope(name, account, region) == [name |-> name, account |-> account, region |-> region]
Scopes == <<Scope("root", "a", "us-west-2"), Scope("child", "a", "us-east-1"),
            Scope("other", "a", "us-west-2")>>
Complete == 0
Failed == 4
Unobserved == 5
NoSweep == ""
WireVersion == 6

Outcome(id, sequence, code, authority, prefix, generation, confirmed) ==
  [id |-> id, sequence |-> sequence, code |-> code, authority |-> authority,
   prefix |-> prefix, generation |-> generation, confirmed |-> confirmed]

Root == <<Outcome("seen", 1, Complete, TRUE, "s3/", 1, 1),
          Outcome("first-miss", 2, Complete, TRUE, "s3/", 2, 2),
          Outcome("failed", 3, Failed, FALSE, "", 3, 2),
          Outcome("not-selected", 4, Complete, FALSE, "", 4, 2),
          Outcome("last-miss", 5, Complete, TRUE, "s3/", 5, 5),
          Outcome("again", 6, Complete, TRUE, "s3/", 6, 6)>>
Child == <<Outcome("seen", 1, Failed, FALSE, "", 1, 0),
           Outcome("first-miss", 2, Failed, FALSE, "", 2, 0),
           Outcome("failed", 3, Failed, FALSE, "", 3, 0),
           Outcome("not-selected", 4, Complete, FALSE, "", 4, 0),
           Outcome("last-miss", 5, Complete, FALSE, "", 5, 5),
           Outcome("again", 6, Complete, TRUE, "ec2/", 6, 6)>>
Other == Child

Authorized(o) == o.authority /\ o.code = Complete /\ o.prefix /= "" /\
                 o.generation > 0 /\ o.generation = o.confirmed
Observe(r, id) == [r EXCEPT !.observed = id, !.miss = 0]
Miss(r, o) ==
  IF Authorized(o) /\ o.id /= r.observed /\ o.id /= r.completed
  THEN [r EXCEPT !.miss = IF @ < 2 THEN @ + 1 ELSE 2, !.completed = o.id]
  ELSE r
Row(i) == [scope |-> 0, child |-> 1, member |-> i, observed |-> "seen",
           completed |-> NoSweep, miss |-> 0, inherited |-> FALSE]
Membership(r, activated) ==
  [scope |-> r.scope, child |-> r.child, member |-> r.member, observed |-> r.observed,
   completed |-> r.completed, miss |-> r.miss, inherited |-> r.inherited, activated |-> activated]
First == Miss(Row(0), Root[2])
ParentRetired == Membership(Miss(First, Root[5]), "seen")
Retired == [Miss(First, Root[5]) EXCEPT !.scope = 1, !.member = 1, !.inherited = TRUE]
ReobservedElsewhere == [Observe(Miss(Row(1), Root[2]), "again") EXCEPT !.child = 2]
ElsewhereMember == Membership(ReobservedElsewhere, "seen")
LiveBeforeDrain == Membership(Observe(Row(1), "first-miss"), "first-miss")
RefreshedMember == Observe(LiveBeforeDrain, "again")
PostDrainMember == [RefreshedMember EXCEPT !.activated = "again"]
LiveAlternativeAtDrain == [LiveBeforeDrain EXCEPT !.observed = "last-miss", !.activated = "last-miss"]
AlternateResourceSource == [Row(0) EXCEPT !.scope = 2, !.observed = "again"]
Links == << <<0, 1>>, <<0, 2>> >>
DurableLinks == Append(Links, <<2, 1>>)
Base == [version |-> WireVersion, resource_count |-> 2, keys |-> Scopes,
         outcomes |-> <<Root, Child, Other>>, members |-> <<ParentRetired, ElsewhereMember>>,
         retired_members |-> <<>>, links |-> Links, resources |-> <<Retired, ReobservedElsewhere>>]
MultipleRetired == [Base EXCEPT !.members[2] = [ParentRetired EXCEPT !.member = 1]]
ReappearedAfterDelete == Observe(Retired, "again")
ReappearedSnapshot == [Base EXCEPT !.members[2] = PostDrainMember,
                       !.resources[1] = ReappearedAfterDelete]
BlockedReset == [ReappearedSnapshot EXCEPT !.members[2] = LiveBeforeDrain]
BlockedRefreshedReset == [ReappearedSnapshot EXCEPT !.members[2] = RefreshedMember]
DurablePostDrain == [Base EXCEPT !.members = <<ElsewhereMember>>,
                     !.retired_members = <<ParentRetired>>,
                     !.links = DurableLinks,
                     !.resources = <<Retired, AlternateResourceSource>>]
MissingWitnessAfterDrain == [DurablePostDrain EXCEPT !.retired_members = <<>>]
ReactivatedMember == [PostDrainMember EXCEPT !.member = ParentRetired.member]
DurableReappearedSnapshot ==
  [DurablePostDrain EXCEPT !.members = Append(@, ReactivatedMember),
                          !.resources[1] = ReappearedAfterDelete]
LinkFreeRetirement == [Base EXCEPT !.links = <<>>]
ArchivedLiveAlternative == [ParentRetired EXCEPT !.scope = 2, !.activated = "first-miss",
                            !.observed = "first-miss", !.completed = "again"]
ArchivedAlternativeAtDrainRetirement ==
  [DurablePostDrain EXCEPT !.retired_members = Append(@, ArchivedLiveAlternative)]
BlockedArchivedReset ==
  [ArchivedAlternativeAtDrainRetirement EXCEPT
    !.outcomes[3] = Append(@, Outcome("later-drain", 7, Complete, TRUE, "ec2/", 7, 7)),
    !.retired_members[2] = [ArchivedLiveAlternative EXCEPT !.observed = "again", !.completed = "later-drain"],
    !.resources[1] = ReappearedAfterDelete]
Empty(o) == [version |-> WireVersion, resource_count |-> 0, keys |-> <<Scopes[1]>>,
             outcomes |-> << <<o>> >>, members |-> <<>>, retired_members |-> <<>>,
             links |-> <<>>, resources |-> <<>>]
FailedEmpty == Empty(Outcome("empty", 1, Failed, FALSE, "", 1, 1))
CompleteEmpty == Empty(Outcome("empty", 1, Complete, TRUE, "s3/", 1, 1))
InvalidEmptyOutcome == [FailedEmpty EXCEPT !.outcomes[1][1].code = 6]
LegacyWire == [Base EXCEPT !.version = 5]
BadChild == [DurableReappearedSnapshot EXCEPT !.links[1][2] = Len(Scopes)]
BadParent == [DurableReappearedSnapshot EXCEPT !.links[1][1] = Len(Scopes)]
BadMember == [Base EXCEPT !.members[1].child = Len(Scopes)]
ForeignChild(s) == [s EXCEPT !.keys[2].account = "b", !.links = <<>>]
ForeignCurrentMember == ForeignChild(Base)
ForeignArchivedMember == ForeignChild(DurablePostDrain)
ForeignParentLink == [Base EXCEPT !.keys[2].account = "b", !.members = <<ElsewhereMember>>,
                      !.resources = <<ReobservedElsewhere>>]
BadResource == [Base EXCEPT !.resources[1].member = 2]
ForgedInheritance == [Base EXCEPT !.resources[1].inherited = FALSE]
WrongScope == [Base EXCEPT !.members[1].scope = 1]
SameSweepRetirement == [Base EXCEPT !.resources[1].observed = "last-miss"]
LaterObservedRetirement == [Base EXCEPT !.resources[1].observed = "again"]
LiveAlternativeRetirement == [Base EXCEPT !.members[2] = PostDrainMember]
LiveAlternativeAtDrainRetirement == [Base EXCEPT !.members[2] = LiveAlternativeAtDrain]
RefreshedAlternativeRetirement == [Base EXCEPT !.members[2] = RefreshedMember]
UnlinkedLiveAlternativeRetirement ==
  [Base EXCEPT !.members[2] = [LiveAlternativeAtDrain EXCEPT !.scope = 2]]
ForgedFailed == [Base EXCEPT !.members[1].completed = "failed"]
ForgedUnselected == [Base EXCEPT !.resources[1].completed = "not-selected"]
ForgedGeneration == [Base EXCEPT !.outcomes[1][2].confirmed = 1]
BadActivation == [ReappearedSnapshot EXCEPT !.members[2].observed = "first-miss"]
UnobservedHistory == [Base EXCEPT !.outcomes[1][3].code = Unobserved]
FailedActivation == [Base EXCEPT !.members[2].activated = "failed"]
UnobservedActivation == [FailedActivation EXCEPT !.outcomes[1][3].code = Unobserved]
FailedResourceObservation == [Base EXCEPT !.resources[2].observed = "failed"]
UnobservedResourceObservation == [FailedResourceObservation EXCEPT !.outcomes[1][3].code = Unobserved]
UnobservedInheritedObservation == [DurablePostDrain EXCEPT !.outcomes[2][1].code = Unobserved]
FailedInheritedReobservation ==
  [DurableReappearedSnapshot EXCEPT !.outcomes[2][6] = Outcome("again", 6, Failed, FALSE, "", 6, 5)]
UnobservedInheritedReobservation == [FailedInheritedReobservation EXCEPT !.outcomes[2][6].code = Unobserved]
SparseChronology == [Base EXCEPT !.outcomes[3] = <<[Other[6] EXCEPT !.id = "other-again", !.sequence = 7]>>]
ConflictingSequence == [SparseChronology EXCEPT !.outcomes[3][1].sequence = 6]
ConflictingId == [Base EXCEPT !.outcomes[3][6].sequence = 7]
PermutedHistory == [Base EXCEPT !.outcomes[1][2] = Root[5], !.outcomes[1][5] = Root[2]]
DuplicateOutcome == [Base EXCEPT !.outcomes[1] = Append(@, Root[2])]
BadLinks == {BadChild, BadParent}
Bad == BadLinks \cup {BadMember, BadResource, ForgedInheritance, WrongScope,
                       SameSweepRetirement, LaterObservedRetirement, LiveAlternativeAtDrainRetirement,
                       RefreshedAlternativeRetirement, ArchivedAlternativeAtDrainRetirement,
                       UnlinkedLiveAlternativeRetirement, BlockedReset, BlockedRefreshedReset,
                       BlockedArchivedReset, BadActivation, MissingWitnessAfterDrain,
                       UnobservedActivation, UnobservedResourceObservation,
                       UnobservedInheritedObservation, UnobservedInheritedReobservation,
                       ForgedFailed, ForgedUnselected, ForgedGeneration,
                       ConflictingSequence, ConflictingId, DuplicateOutcome,
                       ForeignCurrentMember, ForeignArchivedMember, ForeignParentLink,
                       LegacyWire, InvalidEmptyOutcome}
Good == {Base, FailedEmpty, CompleteEmpty, ReappearedSnapshot, MultipleRetired,
         LiveAlternativeRetirement, DurablePostDrain, DurableReappearedSnapshot,
         LinkFreeRetirement, SparseChronology, PermutedHistory, UnobservedHistory,
         FailedActivation, FailedResourceObservation, FailedInheritedReobservation}
Inputs == Good \cup Bad

ParentLink(s, parent, child) ==
  \E i \in DOMAIN s.links :
    s.links[i][1] = parent /\ s.links[i][2] = child
ScopeIndices(s) == {i - 1 : i \in DOMAIN s.keys}
SameAccount(s, source, child) ==
  IF source \in ScopeIndices(s) /\ child \in ScopeIndices(s)
  THEN s.keys[source + 1].account = s.keys[child + 1].account
  ELSE FALSE
SequencePairs(s) ==
  UNION {{<<s.outcomes[i][j].id, s.outcomes[i][j].sequence>> : j \in DOMAIN s.outcomes[i]} :
          i \in DOMAIN s.outcomes}
Ids(pairs) == {pair[1] : pair \in pairs}
GlobalSequenceOK(pairs) ==
  /\ Cardinality(pairs) = Cardinality(Ids(pairs))
  /\ Cardinality(pairs) = Cardinality({pair[2] : pair \in pairs})
Timeline(pairs) ==
  [id \in Ids(pairs) |-> LET entry == CHOOSE pair \in pairs : pair[1] = id IN entry[2]]
SweepBefore(timeline, first, second) ==
  /\ first \in DOMAIN timeline /\ second \in DOMAIN timeline
  /\ timeline[first] < timeline[second]
SweepAtOrBefore(timeline, first, second) ==
  first = second \/ SweepBefore(timeline, first, second)
ObservationMatches(outcome, id) == outcome.id = id /\ outcome.code \in 0..(Unobserved - 1)
ParentRetirementWitness(s, timeline, m, r) ==
  /\ m.scope \in ScopeIndices(s) /\ m.child = r.scope
  /\ m.completed = r.completed /\ m.miss = 2 /\ ~m.inherited
  /\ LET history == s.outcomes[m.scope + 1]
     IN \E seen \in DOMAIN history :
          /\ ObservationMatches(history[seen], m.observed)
          /\ \E last \in DOMAIN history :
               /\ history[last].id = m.completed
               /\ Authorized(history[last])
               /\ SweepBefore(timeline, m.observed, m.completed)
CompletedParentMembership(s, timeline, r) ==
  \/ \E i \in DOMAIN s.members : ParentRetirementWitness(s, timeline, s.members[i], r)
  \/ \E i \in DOMAIN s.retired_members : ParentRetirementWitness(s, timeline, s.retired_members[i], r)
MembershipLiveAtRetirement(timeline, m, r) ==
  /\ m.child = r.scope
  /\ SweepAtOrBefore(timeline, m.activated, r.completed)
  /\ (m.miss < 2 \/ SweepBefore(timeline, r.completed, m.completed))
NoLiveAlternativesAtRetirement(s, timeline, r) ==
  /\ ~\E i \in DOMAIN s.members : MembershipLiveAtRetirement(timeline, s.members[i], r)
  /\ ~\E i \in DOMAIN s.retired_members : MembershipLiveAtRetirement(timeline, s.retired_members[i], r)
NoChildAuthority(s, r) ==
  LET history == s.outcomes[r.scope + 1] IN
    ~\E i \in DOMAIN history : history[i].id = r.completed /\ Authorized(history[i])
ValidRow(s, timeline, r) ==
  /\ r.scope \in ScopeIndices(s) /\ r.child \in ScopeIndices(s)
  /\ r.miss \in 0..2 /\ r.inherited \in BOOLEAN
  /\ LET history == s.outcomes[r.scope + 1]
     IN \E seen \in DOMAIN history :
          /\ ObservationMatches(history[seen], r.observed)
          /\ IF r.completed = NoSweep
                THEN r.miss = 0 /\ ~r.inherited
                ELSE IF r.inherited
                        THEN /\ CompletedParentMembership(s, timeline, r)
                             /\ NoChildAuthority(s, r)
                             /\ NoLiveAlternativesAtRetirement(s, timeline, r)
                             /\ IF r.miss = 2
                                   THEN SweepBefore(timeline, r.observed, r.completed)
                                   ELSE r.miss = 0 /\ SweepBefore(timeline, r.completed, r.observed)
                        ELSE \E last \in DOMAIN history :
                              /\ history[last].id = r.completed /\ Authorized(history[last])
                              /\ IF r.miss = 0
                                    THEN SweepBefore(timeline, r.completed, r.observed)
                                    ELSE SweepBefore(timeline, r.observed, r.completed)
ValidMembership(s, timeline, m) ==
  /\ SameAccount(s, m.scope, m.child)
  /\ m.member \in 0..1 /\ ~m.inherited /\ ValidRow(s, timeline, m)
  /\ \E i \in DOMAIN s.outcomes[m.scope + 1] : ObservationMatches(s.outcomes[m.scope + 1][i], m.activated)
  /\ SweepAtOrBefore(timeline, m.activated, m.observed)
ValidHistory(history) ==
  /\ Len(history) > 0
  /\ Cardinality({history[i].id : i \in DOMAIN history}) = Len(history)
  /\ \A i \in DOMAIN history :
       LET o == history[i] IN o.code \in 0..Unobserved /\ (o.authority => Authorized(o))
UniqueRows(rows) ==
  Cardinality({<<rows[i].scope, rows[i].child, rows[i].member>> : i \in DOMAIN rows}) = Len(rows)
Valid(s) ==
  /\ s.version = WireVersion /\ s.resource_count \in 0..2
  /\ Len(s.keys) = Len(s.outcomes)
  /\ \A i \in DOMAIN s.links : SameAccount(s, s.links[i][1], s.links[i][2])
  /\ \A i \in DOMAIN s.outcomes : ValidHistory(s.outcomes[i])
  /\ LET pairs == SequencePairs(s)
     IN /\ GlobalSequenceOK(pairs)
        /\ LET timeline == Timeline(pairs)
           IN /\ \A i \in DOMAIN s.members : ValidMembership(s, timeline, s.members[i])
              /\ \A i \in DOMAIN s.retired_members :
                   s.retired_members[i].miss = 2 /\ ValidMembership(s, timeline, s.retired_members[i])
              /\ \A i \in DOMAIN s.resources :
                   LET row == s.resources[i] IN
                     /\ 0 <= row.member /\ row.member < s.resource_count
                     /\ ValidRow(s, timeline, row)
  /\ UniqueRows(s.members) /\ UniqueRows(s.retired_members) /\ UniqueRows(s.resources)

Pack(s) == <<s.version, s.resource_count, <<s.keys, s.outcomes, s.members, s.retired_members>>,
             s.links, s.resources>>
Unpack(w) == [version |-> w[1], resource_count |-> w[2], keys |-> w[3][1],
              outcomes |-> w[3][2], members |-> w[3][3], retired_members |-> w[3][4],
              links |-> w[4], resources |-> w[5]]
PackSize == Len(Pack(Base))
None == <<>>
BufferValues == {None} \cup {SubSeq(Pack(s), 1, i) : s \in Inputs, i \in 1..PackSize}
EmptyRequest == [version |-> WireVersion, resource_count |-> 0, keys |-> <<>>,
                 outcomes |-> <<>>, members |-> <<>>, retired_members |-> <<>>,
                 links |-> <<>>, resources |-> <<>>]
TraceEntry == [input : Inputs,
               result : {"accepted", "rejected", "recovered"}, visible : Good]
InitialAttempt == 1
DrainAttempt == 2
RecoveryAttempt == 3
ReplayAttempt == 4
ReappearanceAttempt == 5
ScenarioAttempt == 6
FailedEmptyAttempt == 7
CompleteEmptyAttempt == 8
VARIABLES phase, attempt, request, buffer, published, durable, before, result, readback, replay, trace
vars == <<phase, attempt, request, buffer, published, durable, before, result, readback, replay, trace>>
Init ==
  /\ phase = "idle" /\ attempt = 0 /\ request = Base /\ buffer = None
  /\ published = None /\ durable = None /\ before = None /\ result = "none" /\ readback = None
  /\ replay = None /\ trace = <<>>
Choices == LET next == attempt + 1 IN
  CASE next = InitialAttempt -> {Base}
    [] next = DrainAttempt -> {DurablePostDrain}
    [] next = ReplayAttempt -> IF replay = None THEN {} ELSE {Unpack(replay)}
    [] next = ReappearanceAttempt -> {DurableReappearedSnapshot}
    [] next = ScenarioAttempt -> Inputs
    [] next = FailedEmptyAttempt -> {FailedEmpty}
    [] next = CompleteEmptyAttempt -> {CompleteEmpty}
    [] OTHER -> {}
Begin(input) ==
  /\ phase = "idle" /\ input \in Choices /\ request' = input
  /\ phase' = "write" /\ attempt' = attempt + 1 /\ before' = published
  /\ result' = "none" /\ buffer' = None /\ readback' = None
  /\ UNCHANGED <<published, durable, replay, trace>>
Write ==
  /\ phase = "write" /\ Len(buffer) < PackSize
  /\ buffer' = Append(buffer, Pack(request)[Len(buffer)+1])
  /\ UNCHANGED <<phase, attempt, request, published, durable, before, result, readback, replay, trace>>
Decide ==
  /\ phase = "write" /\ Len(buffer) = PackSize
  /\ LET accepted == Valid(Unpack(buffer)) IN
       /\ published' = IF accepted THEN buffer ELSE published
       /\ durable' = IF accepted THEN buffer ELSE durable
       /\ result' = IF accepted THEN "accepted" ELSE "rejected"
  /\ phase' = "decided" /\ buffer' = None
  /\ UNCHANGED <<attempt, request, before, readback, replay, trace>>
Restart ==
  /\ phase = "idle" /\ attempt = DrainAttempt /\ durable # None
  /\ phase' = "recover" /\ attempt' = RecoveryAttempt /\ published' = None
  /\ request' = EmptyRequest /\ buffer' = None /\ before' = None
  /\ result' = "none" /\ readback' = None /\ replay' = None
  /\ UNCHANGED <<durable, trace>>
Recover ==
  /\ phase = "recover" /\ durable # None /\ published = None
  /\ phase' = "recovered" /\ published' = durable /\ replay' = durable
  /\ result' = "recovered"
  /\ UNCHANGED <<attempt, request, buffer, durable, before, readback, trace>>
Read ==
  /\ phase \in {"decided", "recovered"} /\ phase' = "read"
  /\ readback' = IF result = "rejected" THEN None ELSE published
  /\ trace' = Append(trace,
       IF phase = "recovered"
       THEN [input |-> Unpack(durable), result |-> "recovered", visible |-> Unpack(published)]
       ELSE [input |-> request, result |-> result, visible |-> Unpack(published)])
  /\ UNCHANGED <<attempt, request, buffer, published, durable, before, result, replay>>
Finish ==
  /\ phase = "read" /\ phase' = "idle"
  /\ replay' = replay
  /\ readback' = None /\ result' = "none" /\ before' = published
  /\ UNCHANGED <<attempt, request, buffer, published, durable, trace>>
Stop == phase = "idle" /\ attempt = CompleteEmptyAttempt /\ UNCHANGED vars
Next == (\E input \in Choices : Begin(input)) \/ Write \/ Decide \/ Restart \/ Recover \/ Read \/ Finish \/ Stop
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
  /\ phase \in {"idle", "write", "decided", "recover", "recovered", "read"}
  /\ attempt \in 0..CompleteEmptyAttempt
  /\ request \in Inputs \cup {EmptyRequest} /\ buffer \in BufferValues
  /\ Len(trace) = (IF phase \in {"idle", "read"} THEN attempt ELSE attempt - 1)
  /\ \A i \in DOMAIN trace : trace[i] \in TraceEntry
  /\ result \in {"none", "accepted", "rejected", "recovered"}
  /\ published \in {None} \cup {Pack(s) : s \in Good}
  /\ durable \in {None} \cup {Pack(s) : s \in Good}
  /\ before \in {None} \cup {Pack(s) : s \in Good}
  /\ readback \in {None} \cup {Pack(s) : s \in Good}
  /\ replay \in {None} \cup {Pack(s) : s \in Good}
StagingPrivate == phase = "write" =>
  published = before /\ durable = before   /\ buffer = SubSeq(Pack(request), 1, Len(buffer))
WholePublication == published /= None =>
  /\ Valid(Unpack(published))
  /\ Pack(Unpack(published)) = published
DurablePublication == durable /= None =>
  /\ Valid(Unpack(durable))
  /\ Pack(Unpack(durable)) = durable
ExactRead == phase = "read" =>
  /\ published /= None /\ trace[attempt].visible = Unpack(published)
  /\ readback = (IF result = "rejected" THEN None ELSE published)
AcceptedRead == result = "accepted" => request \in Good /\ published = Pack(request) /\ durable = published
RejectedRead == result = "rejected" =>
  request \in Bad /\ published = before /\ durable = before /\ published /= Pack(request)
Admission == \A s \in Inputs : Valid(s) <=> s \in Good
ScenarioChoicesEnabled == phase = "idle" /\ attempt = ReappearanceAttempt =>
  \A input \in Inputs : ENABLED (Next /\ phase' = "write" /\ request' = input)
ScenarioRead == phase = "read" /\ attempt = ScenarioAttempt =>
  LET entry == trace[ScenarioAttempt]
      prior == trace[ReappearanceAttempt].visible
  IN /\ entry.input = request
     /\ IF request \in Good
           THEN entry.result = "accepted" /\ entry.visible = request
           ELSE entry.result = "rejected" /\ entry.visible = prior /\ durable = Pack(prior)
Authority ==
  /\ First.miss = 1 /\ First.completed = "first-miss"
  /\ Miss(First, Root[2]) = First /\ Miss(First, Root[3]) = First /\ Miss(First, Root[4]) = First
  /\ Retired.miss = 2 /\ Retired.observed = "seen" /\ Retired.completed = "last-miss"
  /\ Retired.inherited /\ ~Authorized(Child[5])
  /\ ParentRetired.miss = 2 /\ ParentRetired.completed = "last-miss" /\ ~ParentRetired.inherited
  /\ ElsewhereMember.miss = 0 /\ ElsewhereMember.observed = "again" /\ ElsewhereMember.completed = "first-miss"
  /\ (published = Pack(Base) => Unpack(published).members = <<ParentRetired, ElsewhereMember>> /\
        Unpack(published).resources = <<Retired, ReobservedElsewhere>>)
InheritanceAuthority ==
  /\ Valid(Base) /\ ~Valid(ForgedInheritance)
  /\ ~Valid(SameSweepRetirement) /\ ~Valid(LaterObservedRetirement)
  /\ Valid(LiveAlternativeRetirement) /\ ~Valid(LiveAlternativeAtDrainRetirement)
  /\ ~Valid(RefreshedAlternativeRetirement) /\ ~Valid(ArchivedAlternativeAtDrainRetirement)
  /\ ~Valid(UnlinkedLiveAlternativeRetirement)
  /\ ~Valid(BlockedReset) /\ ~Valid(BlockedRefreshedReset) /\ ~Valid(BlockedArchivedReset)
  /\ Valid(LinkFreeRetirement)
  /\ SameAccount(Base, 0, 1) /\ Base.keys[1].region /= Base.keys[2].region
  /\ ~Valid(MissingWitnessAfterDrain)
  /\ Valid(ReappearedSnapshot) /\ Valid(MultipleRetired)
  /\ Valid(DurablePostDrain) /\ Valid(DurableReappearedSnapshot)
  /\ DurablePostDrain.version = WireVersion
  /\ DurablePostDrain.members = <<ElsewhereMember>>
  /\ DurablePostDrain.retired_members = <<ParentRetired>>
  /\ DurablePostDrain.resources = <<Retired, AlternateResourceSource>>
  /\ ReappearedSnapshot.resources[1].miss = 0
  /\ ReappearedSnapshot.resources[1].observed = "again"
  /\ ReappearedSnapshot.resources[1].completed = "last-miss"
  /\ ReappearedSnapshot.members[1].miss = 2
  /\ ReappearedSnapshot.members[1].completed = "last-miss"
  /\ ReappearedSnapshot.members[2].miss = 0
  /\ ReactivatedMember.scope = ParentRetired.scope /\ ReactivatedMember.child = ParentRetired.child
  /\ ReactivatedMember.member = ParentRetired.member /\ ReactivatedMember.activated = "again"
  /\ LET timeline == Timeline(SequencePairs(Base)) IN
       /\ MembershipLiveAtRetirement(timeline, RefreshedMember, Retired)
       /\ ~MembershipLiveAtRetirement(timeline, PostDrainMember, Retired)
  /\ ParentLink(DurablePostDrain, 2, 1)
  /\ ~\E i \in DOMAIN DurablePostDrain.members : DurablePostDrain.members[i].child = 1
  /\ DurableReappearedSnapshot.resources[1].completed = Retired.completed
AcceptedEntry(entry, input) == [input |-> input, result |-> "accepted", visible |-> input] = entry
ReplayExact ==
  /\ (Len(trace) >= RecoveryAttempt =>
        /\ replay = Pack(DurablePostDrain)
        /\ AcceptedEntry(trace[InitialAttempt], Base)
        /\ AcceptedEntry(trace[DrainAttempt], DurablePostDrain)
        /\ trace[RecoveryAttempt] = [input |-> trace[DrainAttempt].visible, result |-> "recovered",
                                     visible |-> DurablePostDrain])
  /\ (Len(trace) >= ReplayAttempt =>
        LET entry == trace[ReplayAttempt] IN
          /\ AcceptedEntry(entry, DurablePostDrain)
          /\ ParentLink(entry.visible, 0, 1) /\ ParentLink(entry.visible, 0, 2)
          /\ ParentLink(entry.visible, 2, 1)
          /\ LET membership == entry.visible.retired_members[1]
                 resource == entry.visible.resources[1]
             IN /\ membership.child = resource.scope /\ membership.completed = resource.completed
                /\ membership.member /= resource.member)
ReappearanceRead == Len(trace) >= ReappearanceAttempt =>
  AcceptedEntry(trace[ReappearanceAttempt], DurableReappearedSnapshot)
EmptyRead(entry, input, code) ==
  /\ AcceptedEntry(entry, input)
  /\ LET s == entry.visible IN
       /\ s.resource_count = 0 /\ Len(s.keys) = 1 /\ Len(s.outcomes) = 1 /\ Len(s.outcomes[1]) = 1
       /\ s.members = <<>> /\ s.retired_members = <<>> /\ s.links = <<>> /\ s.resources = <<>>
       /\ LET o == s.outcomes[1][1] IN o.code = code /\ (Authorized(o) <=> code = Complete)
EmptyBoundaryRead ==
  /\ (Len(trace) >= FailedEmptyAttempt => EmptyRead(trace[FailedEmptyAttempt], FailedEmpty, Failed))
  /\ (Len(trace) >= CompleteEmptyAttempt => EmptyRead(trace[CompleteEmptyAttempt], CompleteEmpty, Complete))
EventuallyReappeared == <> (Len(trace) >= ReappearanceAttempt /\ ReappearanceRead)
OnlyDecidePublishes == [][published' /= published =>
  (phase = "write" /\ buffer = Pack(request) /\ Valid(request) /\ published' = buffer) \/
  (phase = "idle" /\ attempt = DrainAttempt /\ published' = None /\ durable # None) \/
  (phase = "recover" /\ published' = durable /\ durable' = durable)]_vars
OnlyDecidePersists == [][durable' /= durable =>
  phase = "write" /\ buffer = Pack(request) /\ Valid(request) /\ durable' = buffer]_vars
RecoverFromDurable == [][Recover => published' = durable /\ durable' = durable]_vars
RestartPreservesDurable == [][Restart => published' = None /\ durable' = durable]_vars
AttemptsDrain == <>(Len(trace) = CompleteEmptyAttempt /\ phase = "idle")
NotReachedHappy == ~(Len(trace) >= ReplayAttempt /\ ReplayExact)
RejectedIndexTrace ==
  /\ Len(trace) >= ScenarioAttempt /\ ~NotReachedHappy /\ ReappearanceRead
  /\ LET entry == trace[ScenarioAttempt] IN
       /\ entry.input \in BadLinks /\ entry.result = "rejected"
       /\ entry.visible = trace[ReappearanceAttempt].visible
NotReachedFailure == ~(phase = "read" /\ attempt = ScenarioAttempt /\ RejectedIndexTrace /\
  readback = None /\ published = Pack(trace[ReappearanceAttempt].visible) /\ durable = published)
NotReachedEdge == ~(Len(trace) = CompleteEmptyAttempt /\ RejectedIndexTrace /\ EmptyBoundaryRead)
====
