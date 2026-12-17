---- MODULE AssessmentFact ----
EXTENDS Naturals, FiniteSets

Identities == {"rule1:v1:subject1", "rule2:v1:subject1"}
Periods == {0, 1}
Reviews == {"rule-review", "suppression-review"}
Unassessable == Reviews \cup {"uncertain"}
Envelopes == {"gross", "zero", "absent", "malformed-absent", "low-confidence"} \cup Unassessable
Keys == Identities \X Periods
Primary == <<"rule1:v1:subject1", 0>>
Adjacent == <<"rule1:v1:subject1", 1>>
Basis(e) == IF e \in Reviews \cup {"low-confidence"} THEN "gross" ELSE e
Conflict(old, new) ==
    \/ {Basis(old), Basis(new)} \in {{"gross", "zero"}, {"gross", "uncertain"}, {"zero", "uncertain"}}
    \/ (old \in Reviews /\ new \in Reviews /\ old # new)
Replace(old, new) ==
    /\ ~Conflict(old, new)
    /\ \/ (new = "absent" /\ old # "absent")
       \/ (old \in {"gross", "low-confidence"} /\ new \in Reviews)
       \/ (old = "gross" /\ new = "low-confidence")

VARIABLES log, prior, published, priorPublished, key, incoming, outcome,
          lastOutcome, lastIncoming, lastKey, step
vars == <<log, prior, published, priorPublished, key, incoming, outcome,
          lastOutcome, lastIncoming, lastKey, step>>
Empty == [k \in Keys |-> "empty"]
Seed == [k \in Keys |-> IF k = Adjacent THEN "gross" ELSE "empty"]
SeedPublication == [k \in Keys |-> k = Adjacent]
Init ==
    /\ log = Seed /\ prior = Seed
    /\ published = SeedPublication /\ priorPublished = SeedPublication
    /\ key = Primary /\ incoming = "gross"
    /\ outcome = "initial" /\ lastOutcome = "initial"
    /\ lastIncoming = "gross" /\ lastKey = Primary /\ step = 0

Record(k, e) ==
    LET old == log[k] IN
    /\ step < 3 /\ step' = step + 1
    /\ key' = k /\ incoming' = e /\ prior' = log
    /\ priorPublished' = published
    /\ lastOutcome' = outcome /\ lastIncoming' = incoming /\ lastKey' = key
    /\ outcome' = CASE e = "malformed-absent" -> "rejected-malformed-absence"
                    [] e = "absent" /\ old = "absent" -> "duplicate"
                    [] e = "absent" /\ old \in {"gross", "zero", "low-confidence"} -> "adverse-no-evidence"
                    [] e = "absent" -> "accepted-degraded-absence"
                    [] old = "empty" -> "added"
                    [] Conflict(old, e) -> "conflict"
                    [] Replace(old, e) -> "replaced"
                    [] OTHER -> "duplicate"
    /\ log' = CASE published[k] /\ (outcome' = "rejected-malformed-absence"
                       \/ (outcome' = "conflict" /\ e \in Unassessable)) ->
                     [log EXCEPT ![k] = "empty"]
                 [] outcome' \in {"added", "replaced", "accepted-degraded-absence", "adverse-no-evidence"} ->
                     [log EXCEPT ![k] = e]
                 [] OTHER -> log
    /\ published' = [published EXCEPT ![k] = (log'[k] \in {"gross", "zero", "low-confidence"})]
Next == (\E k \in Keys, e \in Envelopes : Record(k, e)) \/ (step = 3 /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ log \in [Keys -> Envelopes \cup {"empty"}]
    /\ prior \in [Keys -> Envelopes \cup {"empty"}]
    /\ published \in [Keys -> BOOLEAN]
    /\ priorPublished \in [Keys -> BOOLEAN]
    /\ key \in Keys /\ incoming \in Envelopes /\ step \in 0..3
    /\ outcome \in {"initial", "added", "conflict", "replaced", "duplicate",
                     "rejected-malformed-absence", "accepted-degraded-absence", "adverse-no-evidence"}
    /\ lastOutcome \in {"initial", "added", "conflict", "replaced", "duplicate",
                        "rejected-malformed-absence", "accepted-degraded-absence", "adverse-no-evidence"}
    /\ lastIncoming \in Envelopes /\ lastKey \in Keys
StoredKeyPresent ==
    outcome \in {"added", "replaced"} => log[key] # "empty"
ReplacedLogMatchesCur ==
    /\ outcome \in {"added", "replaced"} => log[key] = incoming
    /\ outcome = "accepted-degraded-absence" => log[key] = "absent"
    /\ outcome = "adverse-no-evidence" => log[key] = "absent"
    /\ outcome = "duplicate" => log = prior
    /\ outcome = "conflict" =>
         IF priorPublished[key] /\ incoming \in Unassessable
         THEN log[key] = "empty" /\ ~published[key]
         ELSE log = prior
DistinctPeriodsRetained ==
    \A k \in Keys \ {key} :
        /\ log[k] = prior[k]
        /\ published[k] = priorPublished[k]
MalformedAbsenceRevokesPublication ==
    outcome = "rejected-malformed-absence" =>
        /\ incoming = "malformed-absent"
        /\ log[key] = (IF priorPublished[key] THEN "empty" ELSE prior[key])
        /\ published[key] = FALSE
        /\ \A k \in Keys \ {key} :
            /\ log[k] = prior[k]
            /\ published[k] = priorPublished[k]
AcceptedDegradedAbsenceIsDistinct ==
    outcome = "accepted-degraded-absence" =>
        /\ incoming = "absent"
        /\ log[key] = "absent"
        /\ published[key] = FALSE
AbsenceReplayIsDuplicate ==
    outcome = "duplicate" /\ incoming = "absent" /\ prior[key] = "absent" =>
        /\ log[key] = prior[key]
        /\ published[key] = priorPublished[key]
        /\ ~published[key]
NoEvidenceRevokesPublication ==
    outcome = "adverse-no-evidence" =>
        /\ incoming = "absent"
        /\ prior[key] \in {"gross", "zero", "low-confidence"}
        /\ priorPublished[key]
        /\ log[key] = "absent"
        /\ ~published[key]
        /\ \A k \in Keys \ {key} :
            /\ log[k] = prior[k]
            /\ published[k] = priorPublished[k]
PublishedHasEvidence ==
    \A k \in Keys :
        published[k] <=> log[k] \in {"gross", "zero", "low-confidence"}
NotReachedHappy ==
    ~(lastOutcome = "added" /\ lastKey = key /\ lastIncoming = incoming
      /\ incoming = "gross" /\ prior[key] = incoming /\ priorPublished[key]
      /\ outcome = "duplicate" /\ log[key] = incoming /\ published[key])
NotReachedFailure ==
    ~(outcome = "adverse-no-evidence" /\ prior[key] = "zero"
      /\ incoming = "absent" /\ log[key] = "absent" /\ published[key] = FALSE
      /\ priorPublished[key])
NotReachedAbsenceReplay ==
    ~(outcome = "duplicate" /\ incoming = "absent" /\ prior[key] = "absent"
      /\ lastOutcome = "accepted-degraded-absence" /\ lastIncoming = "absent"
      /\ lastKey = key /\ log[key] = "absent" /\ published[key] = FALSE)
NotReachedEdge == ~(outcome = "added" /\ key[2] = 1 /\ log[<<key[1], 0>>] # "empty")
NotReachedMalformedAbsence ==
    ~(outcome = "rejected-malformed-absence"
      /\ key = Primary
      /\ prior[key] = "gross"
      /\ priorPublished[key]
      /\ lastOutcome = "added" /\ lastKey = key
      /\ lastIncoming = "gross"
      /\ incoming = "malformed-absent"
      /\ log[key] = "empty"
      /\ published[key] = FALSE
      /\ log[Adjacent] = "gross"
      /\ published[Adjacent])
====
