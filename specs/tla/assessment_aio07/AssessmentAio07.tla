---- MODULE AssessmentAio07 ----
EXTENDS Naturals
VARIABLES version, standard, extended, result, retried
vars == <<version, standard, extended, result, retried>>
Versions == {"1.0", "1.32", "1.65535", "1.01", "2.1", "1.65536"}
Days == {"2028-02-29", "2029-03-05"}
BadDay == "2027-02-29"
None == "absent"
Input == version \in Versions /\ standard \in (Days \cup {BadDay})
         /\ extended \in (Days \cup {BadDay, None})
Blank(reason) == [state |-> reason, minor |-> 0, standardEnd |-> None, extendedEnd |-> None]
Init == Input /\ result = Blank("pending") /\ retried = FALSE
Parse ==
    /\ result.state = "pending"
    /\ result' = IF version \notin {"1.0", "1.32", "1.65535"} THEN Blank("invalidVersion")
                  ELSE IF standard = BadDay \/ extended = BadDay THEN Blank("invalidDate")
                  ELSE [state |-> "published", minor |-> CASE version = "1.0" -> 0 [] version = "1.32" -> 32 [] OTHER -> 65535,
                        standardEnd |-> standard, extendedEnd |-> extended]
    /\ UNCHANGED <<version, standard, extended, retried>>
Retry ==
    /\ ~retried /\ result.state = "published"
    /\ version' \in Versions
    /\ standard' \in (Days \cup {BadDay})
    /\ extended' \in (Days \cup {BadDay, None})
    /\ retried' = TRUE /\ result' = Blank("pending")
Next == Parse \/ Retry \/ (result.state # "pending" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

BadVersion == version \in {"2.1", "1.01", "1.65536"}
DatesValid == standard \in Days /\ (extended = None \/ extended \in Days)
Preserved ==
    IF BadVersion THEN result = Blank("invalidVersion")
    ELSE IF ~DatesValid THEN result = Blank("invalidDate")
    ELSE /\ result \in [state : {"published"}, minor : {0,32,65535}, standardEnd : Days, extendedEnd : Days \cup {None}]
         /\ result.standardEnd = standard /\ result.extendedEnd = extended
         /\ (result.minor = 0 <=> version = "1.0") /\ (result.minor = 32 <=> version = "1.32")
TypeOK == Input /\ retried \in BOOLEAN /\ (result = Blank("pending") \/ Preserved)
NotReachedHappy == ~(result = [state |-> "published", minor |-> 32, standardEnd |-> "2028-02-29", extendedEnd |-> "2029-03-05"])
NotReachedFailure == ~(retried /\ version = "1.65536" /\ DatesValid /\ result = Blank("invalidVersion"))
NotReachedEdge == ~(result = [state |-> "published", minor |-> 0, standardEnd |-> "2028-02-29", extendedEnd |-> None])
====
