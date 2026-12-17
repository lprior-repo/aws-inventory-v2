---- MODULE AssessmentFrames ----
EXTENDS Integers

VARIABLES phase, firstLength, secondLength, gap, streamLength, kind, required,
          digestOk, skipped, published

vars == <<phase, firstLength, secondLength, gap, streamLength, kind, required,
          digestOk, skipped, published>>
Phases == {"ready", "checked", "accepted", "rejected", "truncated"}
Kinds == {"known", "optional", "required"}
FirstLengths == 0..2
SecondLengths == 0..3
Gaps == -1..1
StreamLengths == 0..6
SecondEnd == firstLength + gap + secondLength

Init ==
    /\ phase = "ready"
    /\ firstLength = 0
    /\ secondLength = 0
    /\ gap = 0
    /\ streamLength = 0
    /\ kind = "known"
    /\ required = TRUE
    /\ digestOk = TRUE
    /\ skipped = FALSE
    /\ published = FALSE

IsShapeOK ==
    /\ firstLength <= streamLength
    /\ firstLength + gap >= firstLength
    /\ SecondEnd <= streamLength
    /\ digestOk
    /\ (kind /= "required")
    /\ (kind /= "optional" \/ (secondLength <= 2 /\ ~required))
    /\ (kind /= "known" \/ required)

Load ==
    /\ phase = "ready"
    /\ phase' = "checked"
    /\ firstLength' \in FirstLengths
    /\ secondLength' \in SecondLengths
    /\ gap' \in Gaps
    /\ streamLength' \in StreamLengths
    /\ kind' \in Kinds
    /\ required' \in BOOLEAN
    /\ digestOk' \in BOOLEAN
    /\ skipped' = FALSE
    /\ published' = FALSE

Validate ==
    /\ phase = "checked"
    /\ phase' = IF IsShapeOK THEN "accepted" ELSE "rejected"
    /\ published' = IsShapeOK
    /\ skipped' = (IsShapeOK /\ kind = "optional")
    /\ UNCHANGED <<firstLength, secondLength, gap, streamLength, kind, required, digestOk>>

TruncateAfterSuccess ==
    /\ phase = "accepted" /\ published /\ secondLength > 0
    /\ streamLength' = SecondEnd - 1
    /\ phase' = "truncated"
    /\ published' = FALSE
    /\ skipped' = FALSE
    /\ UNCHANGED <<firstLength, secondLength, gap, kind, required, digestOk>>

Reset ==
    /\ phase \in {"accepted", "rejected", "truncated"}
    /\ phase' = "ready"
    /\ firstLength' = 0
    /\ secondLength' = 0
    /\ gap' = 0
    /\ streamLength' = 0
    /\ kind' = "known"
    /\ required' = TRUE
    /\ digestOk' = TRUE
    /\ skipped' = FALSE
    /\ published' = FALSE

Finished ==
    /\ phase \in {"accepted", "rejected"}
    /\ UNCHANGED vars

Next == Load \/ Validate \/ TruncateAfterSuccess \/ Reset \/ Finished
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ firstLength \in FirstLengths
    /\ secondLength \in SecondLengths
    /\ gap \in Gaps
    /\ streamLength \in StreamLengths
    /\ kind \in Kinds
    /\ required \in BOOLEAN
    /\ digestOk \in BOOLEAN
    /\ skipped \in BOOLEAN
    /\ published \in BOOLEAN
AcceptedAdmitted == phase = "accepted" => IsShapeOK
RejectedNotAdmitted == phase = "rejected" => ~IsShapeOK
NoStalePublication == (phase = "accepted") <=> published
SkippedOnlyOptional == skipped => (phase = "accepted" /\ kind = "optional" /\ ~required)
ExtensionBounded == (phase = "accepted" /\ kind = "optional") => secondLength <= 2
NoPartialPublication == published => (phase = "accepted" /\ gap >= 0 /\ SecondEnd <= streamLength /\ digestOk)
TruncatedFailsClosed == phase = "truncated" => (~published /\ ~skipped /\ streamLength < SecondEnd /\ ~IsShapeOK)
RequiredUnknownRejected == phase = "accepted" => kind /= "required"
NotReachedHappy == ~(phase = "accepted" /\ published /\ kind = "known" /\ digestOk /\ IsShapeOK)
NotReachedFailure == ~(phase = "truncated" /\ ~published /\ streamLength < SecondEnd)
NotReachedEdge == ~(phase = "accepted" /\ published /\ kind = "optional" /\ skipped /\ ~required)

====
