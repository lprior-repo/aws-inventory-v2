---- MODULE AssessmentAis01 ----
EXTENDS Naturals
VARIABLES phase, attempt, mode, firstEnd, secondStart, secondLength, required, present, published
vars == <<phase, attempt, mode, firstEnd, secondStart, secondLength, required, present, published>>
Offsets == 0..3
Modes == {"adjacent", "overlap", "overflow", "empty", "missing"}
Init ==
    /\ phase = "directory" /\ attempt = 1 /\ mode \in Modes
    /\ firstEnd \in Offsets /\ secondStart \in Offsets /\ secondLength \in Offsets
    /\ required \in {0, 1} /\ present \in {0, 1} /\ published = FALSE
CheckDirectory ==
    /\ phase = "directory"
    /\ phase' = IF required = 1 /\ present = 0
                    \/ mode = "empty" /\ (required # 1 \/ present # 1)
                 THEN "rejected"
                 ELSE IF mode = "overflow" /\ secondStart + secondLength > 3
                      THEN "rejected"
                      ELSE "first-checked"
    /\ published' = FALSE
    /\ UNCHANGED <<attempt, mode, firstEnd, secondStart, secondLength, required, present>>
DecodeFirst ==
    /\ phase = "first-checked" /\ phase' = "first-decoded"
    /\ UNCHANGED <<attempt, mode, firstEnd, secondStart, secondLength, required, present, published>>
DecodeSecond ==
    /\ phase = "first-decoded"
    /\ phase' = IF mode = "overlap" \/ secondStart # firstEnd THEN "rejected" ELSE "second-decoded"
    /\ UNCHANGED <<attempt, mode, firstEnd, secondStart, secondLength, required, present, published>>
Publish ==
    /\ phase = "second-decoded" /\ phase' = "accepted" /\ published' = TRUE
    /\ UNCHANGED <<attempt, mode, firstEnd, secondStart, secondLength, required, present>>
Retry ==
    /\ phase \in {"accepted", "rejected"} /\ attempt = 1 /\ attempt' = 2
    /\ phase' = "directory" /\ mode' \in Modes
    /\ firstEnd' \in Offsets /\ secondStart' \in Offsets /\ secondLength' \in Offsets
    /\ required' \in {0, 1} /\ present' \in {0, 1} /\ published' = FALSE
TypeOK ==
    /\ phase \in {"directory", "first-checked", "first-decoded", "second-decoded", "accepted", "rejected"}
    /\ attempt \in 1..2 /\ mode \in Modes
    /\ firstEnd \in Offsets /\ secondStart \in Offsets /\ secondLength \in Offsets
    /\ required \in {0, 1} /\ present \in {0, 1} /\ published \in BOOLEAN
DirectorySafety ==
    /\ published => phase = "accepted"
    /\ phase = "accepted" => mode # "overlap" /\ secondStart = firstEnd
    /\ phase # "directory" /\ required = 1 /\ present = 0 => phase = "rejected"
    /\ phase # "directory" /\ mode = "empty" /\ (required # 1 \/ present # 1) => phase = "rejected"
    /\ phase # "directory" /\ mode = "overflow" /\ secondStart + secondLength > 3 => phase = "rejected"
    /\ phase = "accepted" /\ mode = "empty" => required = 1 /\ present = 1
NoStalePublication == phase = "directory" => published = FALSE
Next == CheckDirectory \/ DecodeFirst \/ DecodeSecond \/ Publish \/ Retry
Spec == Init /\ [][Next]_vars
NotReachedHappy == ~(attempt = 2 /\ phase = "accepted" /\ mode = "adjacent" /\ published)
NotReachedFailure == ~(attempt = 2 /\ phase = "rejected" /\ mode \in {"overlap", "overflow"} /\ ~published)
NotReachedEdge == ~(attempt = 2 /\ phase = "rejected" /\ mode = "missing" /\ required = 1 /\ present = 0)
====
