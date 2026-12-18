---- MODULE AssessmentAiu02 ----
EXTENDS Naturals

Scenarios == {"idle", "override", "failed", "partial", "unobserved", "resourceCase", "keyCase", "ambiguous", "invalidConfig", "recovery"}
Results == {"pending", "override", "tagOwner", "unknown", "none", "conflict", "invalid"}
UnknownScenarios == {"failed", "partial", "unobserved", "resourceCase"}
VARIABLES scenario, result, visibleOwner, acceptedSeen, failedAfterAccepted, recovered, tagObservation
vars == <<scenario, result, visibleOwner, acceptedSeen, failedAfterAccepted, recovered, tagObservation>>

Init ==
    /\ scenario = "idle"
    /\ result = "pending"
    /\ visibleOwner = "unknown"
    /\ acceptedSeen = FALSE
    /\ failedAfterAccepted = FALSE
    /\ recovered = FALSE
    /\ tagObservation = "complete"

Submit(s) ==
    /\ (scenario = "idle" \/ result # "pending")
    /\ s \in Scenarios \ {"idle"}
    /\ scenario' = s
    /\ result' = "pending"
    /\ visibleOwner' = "unknown"
    /\ acceptedSeen' = acceptedSeen
    /\ failedAfterAccepted' = failedAfterAccepted
    /\ recovered' = FALSE
    /\ tagObservation' = CASE
        s = "failed" -> "failed"
        [] s = "partial" -> "partial"
        [] s = "recovery" -> "complete"
        [] s = "override" -> "complete"
        [] OTHER -> "unobserved"

Resolve ==
    /\ scenario \in Scenarios \ {"idle"}
    /\ result = "pending"
    /\ result' = CASE scenario = "override" -> "override"
                    [] scenario = "failed" -> "unknown"
                    [] scenario = "partial" -> "unknown"
                    [] scenario = "unobserved" -> "unknown"
                    [] scenario = "resourceCase" -> "unknown"
                    [] scenario = "keyCase" -> "none"
                    [] scenario = "ambiguous" -> "conflict"
                    [] scenario = "invalidConfig" -> "invalid"
                    [] scenario = "recovery" -> "tagOwner"
                    [] OTHER -> "invalid"
    /\ visibleOwner' = CASE scenario = "override" -> "Team-Blue"
                          [] scenario = "recovery" -> "Team-Green"
                          [] scenario = "keyCase" -> "none"
                          [] OTHER -> "unknown"
    /\ acceptedSeen' = IF scenario = "override" THEN TRUE ELSE acceptedSeen
    /\ failedAfterAccepted' = IF scenario = "failed" /\ acceptedSeen THEN TRUE ELSE failedAfterAccepted
    /\ recovered' = IF scenario = "recovery" /\ failedAfterAccepted THEN TRUE ELSE recovered
    /\ scenario' = scenario
    /\ tagObservation' = tagObservation

Next == (\E s \in Scenarios : Submit(s)) \/ Resolve
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ scenario \in Scenarios
    /\ result \in Results
    /\ visibleOwner \in {"unknown", "none", "Team-Blue", "Team-Green"}
    /\ acceptedSeen \in BOOLEAN
    /\ failedAfterAccepted \in BOOLEAN
    /\ recovered \in BOOLEAN
    /\ tagObservation \in {"complete", "partial", "failed", "unobserved"}

OverrideBeatsTag == scenario = "override" /\ result # "pending" => result = "override"
FailedTagsStayUnknown == scenario \in {"failed", "partial", "unobserved"} /\ result # "pending" => result = "unknown"
NoCaseFold == scenario = "resourceCase" /\ result # "pending" => result = "unknown"
DifferentCaseTagKeyIsNoMatch == scenario = "keyCase" /\ result # "pending" => result = "none"
AmbiguityVisible == scenario = "ambiguous" /\ result # "pending" => result = "conflict"
InvalidConfigurationRejected == scenario = "invalidConfig" /\ result # "pending" => result = "invalid"
NoStaleDuringEvaluation == result = "pending" => visibleOwner = "unknown"
RecoveryReplacesFailure == recovered => scenario = "recovery" /\ result = "tagOwner" /\ visibleOwner = "Team-Green" /\ failedAfterAccepted /\ tagObservation = "complete"
NoFailureReturnedAsOwner == scenario = "failed" /\ result # "pending" => result = "unknown" /\ visibleOwner = "unknown"

ReachedHappy == scenario = "override" /\ result = "override"
ReachedFailure == scenario = "failed" /\ result = "unknown" /\ failedAfterAccepted /\ tagObservation = "failed"
ReachedEdge == scenario = "ambiguous" /\ result = "conflict"
ReachedRecovery == recovered /\ result = "tagOwner"

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
====
