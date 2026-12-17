---- MODULE AssessmentAuthority ----
EXTENDS Naturals, Sequences, FiniteSets

Scopes == <<"root", "child", "other">>
Sweeps == <<"seen", "first-miss", "failed", "not-selected", "last-miss", "again">>
Complete == 0
Failed == 4
NoSweep == ""
WireVersion == 4

Outcome(id, code, authority, prefix, generation, confirmed) ==
  [id |-> id, code |-> code, authority |-> authority, prefix |-> prefix,
   generation |-> generation, confirmed |-> confirmed]

Root == <<Outcome("seen", Complete, TRUE, "s3/", 1, 1),
          Outcome("first-miss", Complete, TRUE, "s3/", 2, 2),
          Outcome("failed", Failed, FALSE, "", 3, 2),
          Outcome("not-selected", Complete, FALSE, "", 4, 2),
          Outcome("last-miss", Complete, TRUE, "s3/", 5, 5),
          Outcome("again", Complete, TRUE, "s3/", 6, 6)>>
Child == <<Outcome("seen", Failed, FALSE, "", 1, 0),
           Outcome("first-miss", Failed, FALSE, "", 2, 0),
           Outcome("failed", Failed, FALSE, "", 3, 0),
           Outcome("not-selected", Complete, FALSE, "", 4, 0),
           Outcome("last-miss", Complete, FALSE, "", 5, 5),
           Outcome("again", Complete, TRUE, "ec2/", 6, 6)>>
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
First == Miss(Row(0), Root[2])
ParentRetired == Miss(First, Root[5])
Retired == [ParentRetired EXCEPT !.scope = 1, !.inherited = TRUE]
Reobserved == Observe(Miss(Row(1), Root[2]), "again")
ReobservedElsewhere == [Reobserved EXCEPT !.child = 2]
LiveParentMember == [Row(1) EXCEPT !.observed = "again"]
AlternateResourceSource == [Row(1) EXCEPT !.scope = 2, !.observed = "again"]
Links == << <<0, 1>>, <<0, 2>> >>
DurableLinks == Append(Links, <<2, 1>>)
Base == [version |-> WireVersion, keys |-> Scopes, outcomes |-> <<Root, Child, Other>>,
         members |-> <<ParentRetired, ReobservedElsewhere>>, retired_members |-> <<>>,
         links |-> Links, resources |-> <<Retired, ReobservedElsewhere>>]
MultipleRetired == [Base EXCEPT !.members[2] = [ParentRetired EXCEPT !.member = 1]]
HistoricalRetired == [Retired EXCEPT !.observed = "again", !.miss = 0]
Historical == [Base EXCEPT !.members = <<ParentRetired, Reobserved>>,
               !.resources = <<HistoricalRetired, ReobservedElsewhere>>]
DurablePostDrain == [Base EXCEPT !.members = <<ReobservedElsewhere>>,
                     !.retired_members = <<ParentRetired>>,
                     !.links = DurableLinks,
                     !.resources = <<Retired, AlternateResourceSource>>]
MissingWitnessAfterDrain == [DurablePostDrain EXCEPT !.retired_members = <<>>]
DurableHistorical == [DurablePostDrain EXCEPT !.resources[1] = HistoricalRetired]
Empty(o) == [Base EXCEPT !.members = <<>>, !.retired_members = <<>>,
             !.resources = <<>>, !.outcomes[2] = <<o>>]
FailedEmpty == Empty(Child[3])
CompleteEmpty == Empty(Child[6])
BadChild == [Base EXCEPT !.links[1][2] = Len(Scopes)]
BadParent == [Base EXCEPT !.links[1][1] = Len(Scopes)]
BadMember == [Base EXCEPT !.members[1].child = Len(Scopes)]
BadResource == [Base EXCEPT !.resources[1].member = 2]
ForgedInheritance == [Base EXCEPT !.resources[1].inherited = FALSE]
WrongScope == [Base EXCEPT !.members[1].scope = 1]
SameSweepRetirement == [Base EXCEPT !.resources[1].observed = "last-miss"]
LaterObservedRetirement == [Base EXCEPT !.resources[1].observed = "again"]
LiveAlternativeRetirement == [Base EXCEPT !.members[2] = LiveParentMember]
UnlinkedLiveMember == [Row(1) EXCEPT !.scope = 2, !.observed = "again"]
UnlinkedLiveAlternativeRetirement ==
  [Base EXCEPT !.members[2] = UnlinkedLiveMember,
              !.links = << <<0, 1>>, <<0, 2>> >>]
ForgedFailed == [Base EXCEPT !.members[1].completed = "failed"]
ForgedUnselected == [Base EXCEPT !.resources[1].completed = "not-selected"]
ForgedGeneration == [Base EXCEPT !.outcomes[1][2].confirmed = 1]
BadLinks == {BadChild, BadParent}
Bad == BadLinks \cup {BadMember, BadResource, ForgedInheritance, WrongScope,
                       SameSweepRetirement, LaterObservedRetirement, LiveAlternativeRetirement,
                       UnlinkedLiveAlternativeRetirement, MissingWitnessAfterDrain,
                       ForgedFailed, ForgedUnselected, ForgedGeneration}
Good == {Base, FailedEmpty, CompleteEmpty, Historical, MultipleRetired,
         DurablePostDrain, DurableHistorical}
Inputs == Good \cup Bad

UniqueIds(history) == Cardinality({history[i].id : i \in DOMAIN history}) = Len(history)
ParentLink(s, parent, child) ==
  \E i \in DOMAIN s.links :
    s.links[i][1] = parent /\ s.links[i][2] = child
ParentRetirementWitness(s, m, r) ==
  /\ m.scope \in 0..(Len(s.keys)-1) /\ m.child = r.scope /\ r.child = m.child
  /\ m.member = r.member /\ m.completed = r.completed /\ m.miss = 2 /\ ~m.inherited
  /\ ParentLink(s, m.scope, m.child)
  /\ LET history == s.outcomes[m.scope + 1]
     IN \E seen \in DOMAIN history :
          /\ history[seen].id = m.observed
          /\ \E last \in DOMAIN history :
               /\ history[last].id = m.completed
               /\ Authorized(history[last])
               /\ seen < last
CompletedParentMembership(s, r) ==
  \/ \E i \in DOMAIN s.members : ParentRetirementWitness(s, s.members[i], r)
  \/ \E i \in DOMAIN s.retired_members : ParentRetirementWitness(s, s.retired_members[i], r)
NoCurrentLiveAlternatives(s, r) ==
  ~\E i \in DOMAIN s.members :
    LET m == s.members[i] IN m.child = r.child /\ m.miss < 2
HasCurrentLiveAlternative(s, r) == ~NoCurrentLiveAlternatives(s, r)
SweepBefore(first, second) ==
  \E i \in 1..Len(Sweeps) :
    \E j \in 1..Len(Sweeps) :
      /\ Sweeps[i] = first /\ Sweeps[j] = second /\ i < j
NoChildAuthority(s, r) ==
  IF r.child \in 0..(Len(s.keys)-1)
  THEN ~\E i \in DOMAIN s.outcomes[r.child + 1] :
         LET o == s.outcomes[r.child + 1][i] IN o.id = r.completed /\ Authorized(o)
  ELSE FALSE
ValidRow(s, r) ==
  /\ r.scope \in 0..(Len(s.keys)-1) /\ r.child \in 0..(Len(s.keys)-1)
  /\ r.member \in 0..1 /\ r.miss \in 0..2 /\ r.inherited \in BOOLEAN
  /\ LET history == s.outcomes[r.scope + 1]
     IN \E seen \in DOMAIN history :
          /\ history[seen].id = r.observed
          /\ IF r.completed = NoSweep
                THEN r.miss = 0 /\ ~r.inherited
                ELSE IF r.inherited
                        THEN /\ CompletedParentMembership(s, r)
                             /\ NoChildAuthority(s, r)
                             /\ IF r.miss = 2
                                  THEN /\ NoCurrentLiveAlternatives(s, r)
                                       /\ SweepBefore(r.observed, r.completed)
                                  ELSE IF r.miss = 0
                                         THEN SweepBefore(r.completed, r.observed)
                                         ELSE FALSE
                       ELSE \E last \in DOMAIN history :
                              /\ history[last].id = r.completed /\ Authorized(history[last])
                              /\ IF r.miss = 0 THEN last < seen ELSE seen < last
ValidRetiredMember(s, m) ==
  /\ m.miss = 2 /\ ~m.inherited
  /\ ParentLink(s, m.scope, m.child)
  /\ ValidRow(s, m)
Valid(s) ==
  /\ s.version = WireVersion
  /\ \A i \in DOMAIN s.links : \A j \in 1..2 : s.links[i][j] \in 0..(Len(s.keys)-1)
  /\ \A i \in DOMAIN s.outcomes :
       /\ UniqueIds(s.outcomes[i])
       /\ \A j \in DOMAIN s.outcomes[i] :
            LET o == s.outcomes[i][j] IN o.code \in 0..5 /\ (o.authority => Authorized(o))
  /\ \A rows \in {s.members, s.resources} :
       /\ \A i \in DOMAIN rows : ValidRow(s, rows[i])
       /\ Cardinality({<<rows[i].scope, rows[i].child, rows[i].member>> : i \in DOMAIN rows}) = Len(rows)
  /\ \A i \in DOMAIN s.retired_members : ValidRetiredMember(s, s.retired_members[i])
  /\ Cardinality({<<s.retired_members[i].scope, s.retired_members[i].child,
                    s.retired_members[i].member>> : i \in DOMAIN s.retired_members}) = Len(s.retired_members)

Pack(s) == <<s.version, s.keys, s.outcomes, s.members, s.retired_members, s.links, s.resources>>
Unpack(w) == [version |-> w[1], keys |-> w[2], outcomes |-> w[3], members |-> w[4], retired_members |-> w[5], links |-> w[6], resources |-> w[7]]
None == <<>>
BufferValues == {<<>>} \cup {SubSeq(Pack(s), 1, i) : s \in Inputs, i \in 1..7}
EmptyRequest == [version |-> WireVersion, keys |-> <<>>, outcomes |-> <<>>, members |-> <<>>, retired_members |-> <<>>,
                 links |-> <<>>, resources |-> <<>>]
TraceEntry == [input : Inputs,
               result : {"accepted", "rejected", "recovered"}, visible : Good]
VARIABLES phase, attempt, request, buffer, published, durable, before, result, readback, replay, trace
vars == <<phase, attempt, request, buffer, published, durable, before, result, readback, replay, trace>>
Init ==
  /\ phase = "idle" /\ attempt = 0 /\ request = Base /\ buffer = None
  /\ published = None /\ durable = None /\ before = None /\ result = "none" /\ readback = None
  /\ replay = None /\ trace = <<>>
Choices == CASE attempt = 0 -> {Base}
             [] attempt = 1 -> {DurablePostDrain}
             [] attempt = 3 -> BadLinks
             [] attempt = 4 -> {FailedEmpty}
             [] attempt = 5 -> {CompleteEmpty}
Begin ==
  /\ phase = "idle" /\ attempt < 6 /\ attempt # 2 /\ request' \in Choices
  /\ phase' = "write" /\ attempt' = attempt + 1 /\ before' = published
  /\ result' = "none" /\ buffer' = None /\ readback' = None
  /\ UNCHANGED <<published, durable, replay, trace>>
Write ==
  /\ phase = "write" /\ Len(buffer) < 7
  /\ buffer' = Append(buffer, Pack(request)[Len(buffer)+1])
  /\ UNCHANGED <<phase, attempt, request, published, durable, before, result, readback, replay, trace>>
Decide ==
  /\ phase = "write" /\ Len(buffer) = 7
  /\ LET accepted == Valid(Unpack(buffer)) IN
       /\ published' = IF accepted THEN buffer ELSE published
       /\ durable' = IF accepted THEN buffer ELSE durable
       /\ result' = IF accepted THEN "accepted" ELSE "rejected"
  /\ phase' = "decided" /\ buffer' = None
  /\ UNCHANGED <<attempt, request, before, readback, replay, trace>>
Restart ==
  /\ phase = "idle" /\ attempt = 2 /\ durable # None
  /\ phase' = "recover" /\ attempt' = 3 /\ published' = None
  /\ request' = EmptyRequest /\ buffer' = None /\ before' = None
  /\ result' = "none" /\ readback' = None /\ replay' = None
  /\ UNCHANGED <<durable, trace>>
Recover ==
  /\ phase = "recover" /\ durable # None /\ published = None
  /\ phase' = "recovered" /\ published' = durable /\ replay' = durable
  /\ result' = "recovered"
  /\ UNCHANGED <<attempt, request, buffer, durable, before, readback, trace>>
Read ==
  /\ phase \in {"decided", "recovered"} /\ phase' = "read" /\ readback' = published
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
Stop == phase = "idle" /\ attempt = 6 /\ UNCHANGED vars
Next == Begin \/ Write \/ Decide \/ Restart \/ Recover \/ Read \/ Finish \/ Stop
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
  /\ phase \in {"idle", "write", "decided", "recover", "recovered", "read"} /\ attempt \in 0..6
  /\ request \in Inputs \cup {EmptyRequest} /\ buffer \in BufferValues
  /\ trace \in Seq(TraceEntry) /\ Len(trace) <= attempt
  /\ result \in {"none", "accepted", "rejected", "recovered"}
  /\ published \in {None} \cup {Pack(s) : s \in Good}
  /\ durable \in {None} \cup {Pack(s) : s \in Good}
  /\ before \in {None} \cup {Pack(s) : s \in Good}
  /\ readback \in {None} \cup {Pack(s) : s \in Good}
  /\ replay \in {None} \cup {Pack(s) : s \in Good}
StagingPrivate == phase = "write" =>
  published = before /\ durable = before /\ buffer = SubSeq(Pack(request), 1, Len(buffer))
WholePublication == published /= None =>
  /\ Valid(Unpack(published))
  /\ Pack(Unpack(published)) = published
DurablePublication == durable /= None =>
  /\ Valid(Unpack(durable))
  /\ Pack(Unpack(durable)) = durable
ExactRead == phase = "read" => readback = published /\ trace[attempt].visible = Unpack(published)
AcceptedRead == result = "accepted" => request \in Good /\ published = Pack(request)
RejectedRead == result = "rejected" => request \in Bad /\ published = before /\ published /= Pack(request)
Admission == \A s \in Inputs : Valid(s) <=> s \in Good
Authority ==
  /\ First.miss = 1 /\ First.completed = "first-miss"
  /\ Miss(First, Root[2]) = First /\ Miss(First, Root[3]) = First /\ Miss(First, Root[4]) = First
  /\ Retired.miss = 2 /\ Retired.observed = "seen" /\ Retired.completed = "last-miss"
  /\ Retired.inherited /\ ~Authorized(Child[5])
  /\ ParentRetired.miss = 2 /\ ParentRetired.completed = "last-miss" /\ ~ParentRetired.inherited
  /\ Reobserved.miss = 0 /\ Reobserved.observed = "again" /\ Reobserved.completed = "first-miss"
  /\ (published = Pack(Base) => Unpack(published).members = <<ParentRetired, ReobservedElsewhere>> /\
        Unpack(published).resources = <<Retired, ReobservedElsewhere>>)
InheritanceAuthority ==
  /\ Valid(Base) /\ ~Valid(ForgedInheritance)
  /\ ~Valid(SameSweepRetirement) /\ ~Valid(LaterObservedRetirement)
  /\ ~Valid(LiveAlternativeRetirement) /\ ~Valid(UnlinkedLiveAlternativeRetirement)
  /\ ~Valid(MissingWitnessAfterDrain)
  /\ Valid(Historical) /\ Valid(MultipleRetired)
  /\ Valid(DurablePostDrain) /\ Valid(DurableHistorical)
  /\ DurablePostDrain.version = WireVersion
  /\ DurablePostDrain.members = <<ReobservedElsewhere>>
  /\ DurablePostDrain.retired_members = <<ParentRetired>>
  /\ DurablePostDrain.resources = <<Retired, AlternateResourceSource>>
  /\ Historical.resources[1].miss = 0
  /\ Historical.resources[1].completed = Retired.completed
  /\ HasCurrentLiveAlternative(Historical, Historical.resources[1])
  /\ DurablePostDrain.version = WireVersion
  /\ ParentLink(DurablePostDrain, 2, 1)
  /\ ~\E i \in DOMAIN DurablePostDrain.members : DurablePostDrain.members[i].child = 1
  /\ DurableHistorical.resources[1].completed = Retired.completed
ReplayExact == Len(trace) >= 3 =>
  /\ replay = Pack(DurablePostDrain)
  /\ trace[1].result = "accepted" /\ trace[1].visible = Base
  /\ trace[2].input = DurablePostDrain /\ trace[2].result = "accepted" /\ trace[2].visible = DurablePostDrain
  /\ trace[3].input = trace[2].visible /\ trace[3].result = "recovered" /\ trace[3].visible = DurablePostDrain
OnlyDecidePublishes == [][published' /= published =>
  (phase = "write" /\ Len(buffer) = 7 /\ Valid(request) /\ published' = buffer) \/
  (phase = "idle" /\ attempt = 2 /\ published' = None /\ durable # None) \/
  (phase = "recover" /\ published' = durable /\ durable' = durable)]_vars
OnlyDecidePersists == [][durable' /= durable =>
  phase = "write" /\ Len(buffer) = 7 /\ Valid(request) /\ durable' = buffer]_vars
RecoverFromDurable == [][Recover => published' = durable /\ durable' = durable]_vars
RestartPreservesDurable == [][Restart => published' = None /\ durable' = durable]_vars
AttemptsDrain == <>(Len(trace) = 6 /\ phase = "idle")
NotReachedHappy == ~(Len(trace) >= 3 /\ replay = Pack(DurablePostDrain) /\
  trace[1].result = "accepted" /\ trace[1].visible = Base /\
  trace[2].input = DurablePostDrain /\ trace[2].result = "accepted" /\ trace[2].visible = DurablePostDrain /\
  trace[3].input = trace[2].visible /\ trace[3].result = "recovered" /\ trace[3].visible = DurablePostDrain)
NotReachedFailure == ~(Len(trace) >= 4 /\ ~NotReachedHappy /\ trace[4].input \in BadLinks /\
  trace[4].result = "rejected" /\ trace[4].visible = trace[3].visible)
NotReachedEdge == ~(Len(trace) = 6 /\ ~NotReachedFailure /\ trace[5].result = "accepted" /\
  trace[6].result = "accepted" /\ trace[5].visible = FailedEmpty /\ trace[6].visible = CompleteEmpty /\
  trace[5].visible.outcomes[2][1].code = Failed /\ trace[6].visible.outcomes[2][1].code = Complete)
====
