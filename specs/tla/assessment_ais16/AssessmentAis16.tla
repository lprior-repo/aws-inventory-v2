---- MODULE AssessmentAis16 ----
EXTENDS Naturals, Sequences, TLC

CONSTANT NoPublication

ListSource == "ec2:list-instances"
DetailSource == "ec2:describe-instances"
Fields == {"name", "image", "state"}
Key == <<"aws", "account-1", "us-east-1", "instance", "i-1">>
Image == "ami-0123456789abcdef0"

Hash(fields, excluded) == [k \in DOMAIN fields \ excluded |-> fields[k]]
Observation(source, authority, priority, values, exclusions, name) ==
    [key |-> Key, source |-> source, authority |-> authority, priority |-> priority,
     fields |-> values, exclusions |-> exclusions, name |-> name,
     recorded |-> Hash(values, exclusions)]
Grant(obs, paths, complete) ==
    [key |-> obs.key, source |-> obs.source, authority |-> obs.authority,
     priority |-> obs.priority, paths |-> paths, complete |-> complete]
Facet(obs, paths, complete) == [obs |-> obs, grant |-> Grant(obs, paths, complete)]
Base == Facet(Observation(ListSource, 1, 2, [name |-> "worker", state |-> "listed"], {}, ""), Fields, FALSE)
Detail == Facet(Observation(DetailSource, 2, 8, [image |-> Image, state |-> "running"], {}, ""), Fields, FALSE)
Named == Facet(Observation(DetailSource, 24, 1, [state |-> "running"], {}, "worker"), Fields, FALSE)
Partial == Facet(Observation(DetailSource, 24, 2, [state |-> "stopped"], {}, ""), Fields, FALSE)
Empty == [k \in {} |-> ""]
Replacement == Facet(Observation(DetailSource, 24, 3, Empty, {}, ""), Fields, TRUE)
Prior == Facet(Observation(DetailSource, 27, 1, [state |-> "excluded", image |-> "ami-old"], {"state"}, ""), Fields, FALSE)
Patch == Facet(Observation(DetailSource, 27, 2, [image |-> "ami-new"], {"image"}, ""), {"image"}, FALSE)
Spoof == [obs |-> Observation(DetailSource, 2, 99, [state |-> "terminated"], {}, ""), grant |-> Detail.grant]
Foreign == [Detail EXCEPT !.obs.authority = 3]
Corrupt == [Detail EXCEPT !.obs.recorded = Base.obs.recorded]
Outside == [Detail EXCEPT !.grant.paths = {"image"}]

ValidContent(f) == f.obs.recorded = Hash(f.obs.fields, f.obs.exclusions)
Bound(f) ==
    /\ f.obs.key = Key /\ f.grant.key = f.obs.key
    /\ f.obs.source = f.grant.source /\ f.obs.priority = f.grant.priority
    /\ DOMAIN f.obs.fields \subseteq f.grant.paths
    /\ f.obs.exclusions \subseteq f.grant.paths
    /\ ValidContent(f)
Admit(f) == Bound(f) /\ f.obs.authority = f.grant.authority

Merge(a, b) ==
    LET lo == IF a.obs.priority < b.obs.priority THEN a ELSE b
        hi == IF a.obs.priority < b.obs.priority THEN b ELSE a
        replace == hi.grant.complete /\ hi.obs.source = lo.obs.source
        overwritten == IF replace THEN hi.grant.paths ELSE DOMAIN hi.obs.fields
        retained == DOMAIN lo.obs.fields \ overwritten
        values == [k \in retained \cup DOMAIN hi.obs.fields |->
                    IF k \in retained THEN lo.obs.fields[k] ELSE hi.obs.fields[k]]
        excluded == (lo.obs.exclusions \ overwritten) \cup hi.obs.exclusions
        name == IF replace \/ hi.obs.name # "" THEN hi.obs.name ELSE lo.obs.name
    IN [key |-> lo.obs.key, fields |-> values, name |-> name,
        exclusions |-> excluded, hash |-> Hash(values, excluded),
        sources |-> {lo.obs.source, hi.obs.source}]
Forward == Merge(Base, Detail)
Reverse == Merge(Detail, Base)
Expected == [name |-> "worker", state |-> "running", image |-> Image]

Attempt(a, b, persist) == [first |-> a, second |-> b, persist |-> persist]
Plan == <<Attempt(Base, Detail, TRUE), Attempt(Base, Detail, TRUE),
          Attempt(Base, Foreign, TRUE), Attempt(Detail, Spoof, TRUE),
          Attempt(Base, Corrupt, TRUE), Attempt(Base, Outside, TRUE),
          Attempt(Detail, Base, TRUE), Attempt(Named, Partial, TRUE),
          Attempt(Named, Replacement, TRUE), Attempt(Prior, Patch, TRUE),
          Attempt(Patch, Prior, TRUE), Attempt(Base, Detail, FALSE),
          Attempt(Base, Detail, TRUE)>>

VARIABLES step, publication, durable, outcome, history
vars == <<step, publication, durable, outcome, history>>
Init ==
    /\ step = 0 /\ publication = NoPublication /\ durable = NoPublication
    /\ outcome = "initial" /\ history = <<>>
Apply ==
    /\ step < Len(Plan)
    /\ LET p == Plan[step + 1]
           admitted == Admit(p.first) /\ Admit(p.second)
           commit == admitted /\ p.persist
       IN /\ outcome' = IF ~admitted THEN "unauthorized" ELSE IF ~p.persist THEN "failed" ELSE "ok"
          /\ publication' = IF commit THEN Merge(p.first, p.second) ELSE NoPublication
          /\ durable' = IF commit THEN publication' ELSE durable
          /\ history' = Append(history, [attempt |-> outcome', result |-> publication', saved |-> durable'])
          /\ step' = step + 1
Restart ==
    /\ step = Len(Plan) /\ step' = step + 1
    /\ publication' = durable /\ outcome' = "recovered" /\ UNCHANGED <<history, durable>>
Next == Apply \/ Restart \/ (step = Len(Plan) + 1 /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

Enriched ==
    /\ Forward.fields = Expected /\ Forward.hash = Expected /\ Forward.key = Key
    /\ Forward.sources = {ListSource, DetailSource} /\ Forward.exclusions = {}
    /\ Reverse = Forward
Safety ==
    /\ step \in 0..(Len(Plan) + 1)
    /\ Len(history) = IF step <= Len(Plan) THEN step ELSE Len(Plan)
    /\ Enriched
    /\ (step \in {1, 2, 7, 13, 14} => publication = Forward /\ durable = Forward)
    /\ (step = 14 => outcome = "recovered" /\ publication = history[13].saved)
AttemptedPublicationIsolation ==
    /\ (step \in 3..6 => outcome = "unauthorized" /\ publication = NoPublication /\ durable = Forward)
    /\ (step \in {1, 2, 7, 8, 9, 10, 11, 13} => outcome = "ok" /\ publication = durable)
SameInputHashAdmission ==
    /\ ValidContent(Base) /\ ValidContent(Detail) /\ Base.obs.recorded # Detail.obs.recorded
    /\ ~ValidContent(Corrupt) /\ ~Admit(Corrupt)
    /\ (step >= 7 => history[7].result.hash = history[1].result.hash)
AuthorityOnlyRejection ==
    /\ Bound(Foreign) /\ ~Admit(Foreign) /\ ~Admit(Spoof) /\ ~Admit(Outside)
    /\ (step >= 3 => history[3].attempt = "unauthorized" /\ history[3].saved = history[2].saved)
ExclusionPrecedence ==
    /\ (step \in {10, 11} =>
         /\ publication.fields = [state |-> "excluded", image |-> "ami-new"]
         /\ publication.exclusions = {"state", "image"} /\ publication.hash = Empty)
    /\ (step >= 11 => history[10].result = history[11].result)
PartialEvidenceIsolation ==
    /\ (step >= 8 => history[8].result.name = "worker" /\ history[8].result.fields = [state |-> "stopped"])
    /\ (step >= 9 => history[9].result.name = "" /\ history[9].result.fields = Empty)
PersistenceFailureIsolation ==
    step >= 12 => /\ history[12].attempt = "failed" /\ history[12].result = NoPublication
                  /\ history[12].saved = history[11].saved /\ history[12].saved # Forward

NotReachedHappy == ~(step = 2 /\ history[1] = history[2] /\ publication.fields = Expected)
NotReachedFailure == ~(step = 6 /\ outcome = "unauthorized" /\ publication = NoPublication
                       /\ durable = history[2].saved /\ \A i \in 3..6 : history[i].attempt = "unauthorized")
NotReachedEdge == ~(step = 14 /\ history[7].result = history[1].result /\ publication = Forward
                    /\ history[7].result.hash = Expected /\ history[10].result = history[11].result)
NotReachedPartial == ~(step = 9 /\ history[8].result.name = "worker" /\ history[8].result.fields.state = "stopped"
                       /\ history[9].result.name = "" /\ history[9].result.fields = Empty)
NotReachedPersistenceFailure == ~(step = 12 /\ outcome = "failed" /\ publication = NoPublication
                                  /\ durable = history[11].saved /\ durable # Forward)
====
