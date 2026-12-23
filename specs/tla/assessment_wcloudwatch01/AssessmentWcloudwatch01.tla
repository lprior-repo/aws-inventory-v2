Scenarios == {    "positive", "near-miss", "insufficient", "protected", "recovery", "window-end-mismatch"}
    "stale-window-end-mismatch",
    \/ (check = StaleCheck /\ evidence \in {"stale-positive-byte", "stale-no-stored-bytes"})
IsInsufficient == (check = StaleCheck /\ (coverage = "Partial" \/ evidence \in {"stale-missing-day", "stale-window-end-mismatch"}))
    [] Scenario = "window-end-mismatch" -> "stale-window-end-mismatch"
WindowEndMismatchNeverQualifies ==
    check = StaleCheck /\ evidence = "stale-window-end-mismatch" => disposition = "NotAssessed"
    assessed /\ disposition = "Finding" /\ check = StaleCheck => coverage = "Complete" /\ IsStalePositive /\ evidence # "stale-window-end-mismatch"
NotReachedWindowEndMismatch == Scenario = "window-end-mismatch" => ~InsufficientWitness