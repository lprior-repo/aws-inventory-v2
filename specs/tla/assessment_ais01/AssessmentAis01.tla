---- MODULE AssessmentAis01 ----
EXTENDS Naturals
VARIABLES phase, attempt, firstEnd, secondStart, secondLength, required, present, published
vars == <<phase, attempt, firstEnd, secondStart, secondLength, required, present, published>>
Offsets == 0..3
Frame == <<firstEnd, secondStart, secondLength, required, present>>
Init ==
    /\ phase = "directory" /\ attempt = 1 /\ published = FALSE
    /\ firstEnd = 0 /\ secondStart = 0 /\ secondLength = 0
    /\ required = FALSE /\ present = FALSE
ReadDirectory ==
    /\ phase = "directory" /\ phase' = "check"
    /\ firstEnd' \in Offsets /\ secondStart' \in Offsets /\ secondLength' \in Offsets
    /\ required' \in BOOLEAN /\ present' \in BOOLEAN
    /\ UNCHANGED <<attempt, published>>
CheckDirectory ==
    /\ phase = "check"
    /\ phase' = IF (required /\ ~present) \/ (present /\ (secondStart < firstEnd \/ secondStart + secondLength > 3))
                  THEN "rejected" ELSE "first-checked"
    /\ UNCHANGED <<attempt, Frame, published>>
DecodeFirst ==
    /\ phase = "first-checked" /\ phase' = "first-decoded"
    /\ UNCHANGED <<attempt, Frame, published>>
DecodeSecond ==
    /\ phase = "first-decoded"
    /\ phase' = IF present /\ secondStart = firstEnd THEN "second-decoded" ELSE "rejected"
    /\ UNCHANGED <<attempt, Frame, published>>
Publish ==
    /\ phase = "second-decoded" /\ phase' = "accepted" /\ published' = TRUE
    /\ UNCHANGED <<attempt, Frame>>
Retry ==
    /\ phase \in {"accepted", "rejected"} /\ attempt = 1 /\ attempt' = 2
    /\ phase' = "directory" /\ published' = FALSE
    /\ firstEnd' = 0 /\ secondStart' = 0 /\ secondLength' = 0
    /\ required' = FALSE /\ present' = FALSE
TypeOK ==
    /\ phase \in {"directory", "check", "first-checked", "first-decoded", "second-decoded", "accepted", "rejected"}
    /\ attempt \in 1..2 /\ published \in BOOLEAN
    /\ firstEnd \in Offsets /\ secondStart \in Offsets /\ secondLength \in Offsets
    /\ required \in BOOLEAN /\ present \in BOOLEAN
DirectorySafety ==
    /\ (phase = "accepted" <=> published)
    /\ (published => present /\ secondStart = firstEnd /\ secondStart + secondLength <= 3)
    /\ (phase \in {"first-checked", "first-decoded", "second-decoded"} =>
           (~required \/ present) /\ (~present \/ (firstEnd <= secondStart /\ secondStart + secondLength <= 3)))
    /\ (phase = "rejected" => ~present \/ secondStart # firstEnd \/ secondStart + secondLength > 3)
NoStalePublication == phase # "accepted" => ~published
Finished == attempt = 2 /\ phase \in {"accepted", "rejected"} /\ UNCHANGED vars
Next == ReadDirectory \/ CheckDirectory \/ DecodeFirst \/ DecodeSecond \/ Publish \/ Retry \/ Finished
Spec == Init /\ [][Next]_vars
NotReachedHappy == ~(attempt = 2 /\ published /\ secondLength > 0)
NotReachedFailure == ~(attempt = 2 /\ phase = "rejected" /\ present /\ secondStart < firstEnd /\ secondLength > 0 /\ secondStart + secondLength <= 3 /\ ~published)
NotReachedOverflow == ~(attempt = 2 /\ phase = "rejected" /\ present /\ secondStart >= firstEnd /\ secondStart + secondLength > 3 /\ ~published)
NotReachedEdge == ~(attempt = 2 /\ phase = "accepted" /\ required /\ present /\ secondLength = 0)
====
