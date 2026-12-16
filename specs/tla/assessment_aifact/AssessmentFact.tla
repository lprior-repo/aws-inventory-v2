---- MODULE AssessmentFact ----
EXTENDS Naturals, FiniteSets

Rules == {"idle-cpu", "undersized"}
Versions == {"1", "2"}
Subjects == {"fn-orders", "fn-billing"}
Sources == {"compute-optimizer", "cost-hub"}
Periods == {0, 1, 9223372036854775807}
MaxPeriod == 9223372036854775807
PHASES == {"arriving", "stored", "deduped", "mutated", "collapsed"}
ENVELOPES == {"fresh", "absent", "known-zero"}

IDS == [rule: Rules, version: Versions, subject: Subjects, source: Sources]
OBS == [id: IDS, period: Periods]

Key(id, per) == [id |-> id, period |-> per]

VARIABLES phase, cur_id, cur_period, cur_envelope, log

vars == <<phase, cur_id, cur_period, cur_envelope, log>>

Init ==
    /\ phase = "arriving"
    /\ cur_id \in IDS
    /\ cur_period \in Periods
    /\ cur_envelope \in ENVELOPES
    /\ log = {}

Arrive ==
    /\ phase = "arriving"
    /\ \E id \in IDS, per \in Periods, env \in ENVELOPES:
        /\ cur_id' = id
        /\ cur_period' = per
        /\ cur_envelope' = env
        /\ phase' = IF Key(id, per) \in log THEN "deduped" ELSE "stored"
        /\ log' = IF phase' = "stored" THEN log \cup {Key(id, per)} ELSE log

ArriveAgain ==
    /\ phase = "stored"
    /\ \E id \in IDS, per \in Periods, env \in ENVELOPES:
        /\ cur_id' = id
        /\ cur_period' = per
        /\ cur_envelope' = env
        /\ phase' = IF Key(id, per) \in log THEN "deduped" ELSE "stored"
        /\ log' = IF phase' = "stored" THEN log \cup {Key(id, per)} ELSE log

Mutate ==
    /\ phase = "stored"
    /\ \E env \in ENVELOPES \ {cur_envelope}:
        /\ cur_envelope' = env
        /\ phase' = "mutated"
        /\ UNCHANGED <<cur_id, cur_period, log>>

Collapse ==
    /\ phase = "stored"
    /\ \E per \in Periods \ {cur_period}:
        /\ Key(cur_id, per) \in log
        /\ phase' = "collapsed"
        /\ log' = {k \in log : k.id # cur_id \/ k.period = cur_period}
        /\ UNCHANGED <<cur_id, cur_period, cur_envelope>>

Terminal ==
    /\ phase \in {"deduped", "mutated", "collapsed"}
    /\ UNCHANGED vars

Next == (Arrive \/ ArriveAgain \/ Mutate \/ Collapse \/ Terminal)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in PHASES
    /\ cur_id \in IDS
    /\ cur_period \in Periods
    /\ cur_envelope \in ENVELOPES
    /\ log \subseteq OBS

StoredKeyPresent == phase = "stored" => Key(cur_id, cur_period) \in log
DedupOnlyWhenStored == phase = "deduped" => Key(cur_id, cur_period) \in log
EnvelopeDoesNotRekey == phase = "mutated" => Key(cur_id, cur_period) \in log
CollapsedToSinglePeriod ==
    phase = "collapsed" => Cardinality({k \in log : k.id = cur_id}) = 1

NotReachedHappy == ~(phase = "deduped" /\ cur_envelope = "absent")
NotReachedFailure == ~(phase = "collapsed" /\ cur_period = MaxPeriod)
NotReachedEdge == ~(phase = "deduped" /\ cur_period = 0 /\ Key(cur_id, 0) \in log /\ Cardinality(log) = 1)
====