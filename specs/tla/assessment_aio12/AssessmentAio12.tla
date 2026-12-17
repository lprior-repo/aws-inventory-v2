---- MODULE AssessmentAio12 ----
VARIABLES notice, resource, effective, result, retried
vars == <<notice, resource, effective, result, retried>>
Dates == {"2028-02-29", "2030-10-01"}
Missing == "absent"
Notices == [id : {"event-a", "event-b", ""}, service : {"eks", "rds"}, feature : {"v1", "v2"}]
Input == /\ notice \in Notices /\ resource \in {Missing, "cluster-1", ""}
         /\ effective \in (Dates \cup {Missing, "2027-02-29"})
Blank(reason) == [state |-> reason, source |-> "", service |-> "", feature |-> "", target |-> Missing, date |-> Missing]
Init == Input /\ result = Blank("pending") /\ retried = FALSE
Parse ==
    /\ result.state = "pending"
    /\ result' = IF notice.id = "" \/ resource = "" THEN Blank("incomplete")
                  ELSE IF effective = Missing THEN Blank("undated")
                  ELSE IF effective \notin Dates THEN Blank("invalidDate")
                  ELSE [state |-> "published", source |-> notice.id, service |-> notice.service, feature |-> notice.feature,
                        target |-> resource, date |-> effective]
    /\ UNCHANGED <<notice, resource, effective, retried>>
Published == result.state = "published"
Retry ==
    /\ ~retried /\ Published
    /\ notice' \in Notices
    /\ resource' \in {Missing, "cluster-1", ""}
    /\ effective' \in (Dates \cup {Missing, "2027-02-29"})
    /\ retried' = TRUE /\ result' = Blank("pending")
Next == Parse \/ Retry \/ (result.state # "pending" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
ValidIdentity == notice.id # "" /\ resource # ""
Integrity ==
    IF Published THEN
        /\ ValidIdentity /\ effective \in Dates /\ result.date = effective
        /\ result.source = notice.id /\ result.service = notice.service
        /\ result.feature = notice.feature /\ result.target = resource
    ELSE IF ~ValidIdentity THEN result = Blank("incomplete")
         ELSE IF effective = Missing THEN result = Blank("undated")
         ELSE effective = "2027-02-29" /\ result = Blank("invalidDate")
TypeOK == Input /\ retried \in BOOLEAN /\ (result = Blank("pending") \/ Integrity)
NotReachedHappy == ~(Published /\ resource = "cluster-1" /\ effective = "2028-02-29" /\ notice.id = "event-a")
NotReachedFailure == ~(retried /\ ValidIdentity /\ effective = Missing /\ result = Blank("undated"))
NotReachedEdge == ~(Published /\ resource = Missing /\ effective = "2030-10-01")
====
