---- MODULE AssessmentAis03 ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, key, hist, observedAt, published, attemptBase, sealed, status,
          reason, previousAttempt, previousReason

Accounts == {"123456789012", "123456789013"}
SharedName == "same-name"
InvalidAccount == "not-an-account"
Keys == {<<a, SharedName>> : a \in Accounts} \cup {<<InvalidAccount, SharedName>>}
Hashes == {0, 1}
Times == {0, 10}
EveryRecord ==
    {[tag |-> "record", hash |-> h, first_seen |-> f, last_changed |-> l] :
        h \in Hashes, f \in Times, l \in Times}
Records == {r \in EveryRecord : r.first_seen <= r.last_changed}
Absent == [tag |-> "absent", hash |-> "no-hash",
           first_seen |-> "no-time", last_changed |-> "no-time"]
NoStatus == "none"
NoReason == "none"
InvalidKeyReason == "invalid-key"
Reasons == {NoReason, InvalidKeyReason}
Slot == Records \cup {Absent}
Phases == {"start", "accepted", "repeated", "rejected",
           "unchanged", "advanced", "stale"}
PriorAttempts == {NoStatus} \cup (Phases \ {"start"})
vars == <<phase, key, hist, observedAt, published, attemptBase, sealed, status,
          reason, previousAttempt, previousReason>>

Decodable == key[1] \in Accounts
VisibleKeys == {k \in Keys : published[k] # Absent}
VisibleAccounts == {a \in Accounts : published[<<a, SharedName>>] # Absent}

Init ==
    /\ phase = "start"
    /\ key \in Keys
    /\ hist \in Records
    /\ observedAt \in Times
    /\ published = [k \in Keys |-> Absent]
    /\ attemptBase = published
    /\ sealed = Absent
    /\ status = NoStatus
    /\ reason = NoReason
    /\ previousAttempt = NoStatus
    /\ previousReason = NoReason

\* cb05: successful decode of a decodable key. The record becomes visible at the
\* consuming boundary in the same step it is decoded; nothing is staged.
Admit(fromPhase, toPhase, existing) ==
    /\ phase = fromPhase
    /\ Decodable
    /\ published[key] = existing
    /\ phase' = toPhase
    /\ status' = "accepted"
    /\ reason' = NoReason
    /\ published' = [published EXCEPT ![key] = hist]
    /\ sealed' = hist
    /\ UNCHANGED <<key, hist, observedAt, attemptBase, previousAttempt,
                   previousReason>>

DecodeValid == Admit("start", "accepted", Absent)

\* cb01: undecodable key is refused without touching any visible record.
DecodeInvalid ==
    /\ phase = "start"
    /\ ~Decodable
    /\ phase' = "rejected"
    /\ status' = "rejected"
    /\ reason' = InvalidKeyReason
    /\ UNCHANGED <<key, hist, observedAt, published, attemptBase, sealed,
                   previousAttempt, previousReason>>

\* The accepted case is decoded again through the same boundary.
RepeatAccepted == Admit("accepted", "repeated", hist)

\* cb36: re-observation. Unchanged hash re-publishes the recorded timestamps;
\* a changed hash may move last_changed only forward to observedAt.
Observe ==
    /\ phase \in {"accepted", "repeated"}
    /\ published[key] # Absent
    /\ \E h \in Hashes :
        /\ observedAt' \in Times
        /\ phase' = IF h = published[key].hash
                    THEN "unchanged"
                    ELSE IF observedAt' >= published[key].last_changed
                         THEN "advanced"
                         ELSE "stale"
        /\ published' =
               IF h = published[key].hash
                     \/ observedAt' >= published[key].last_changed
                THEN [published EXCEPT ![key] =
                        IF h = published[key].hash
                        THEN published[key]
                        ELSE [published[key] EXCEPT
                                 !.hash = h,
                                 !.last_changed = observedAt']]
               ELSE published
        /\ sealed' =
               IF h = published[key].hash
                     \/ observedAt' >= published[key].last_changed
               THEN published'[key]
               ELSE sealed
        /\ UNCHANGED <<key, hist, status, reason, attemptBase, previousAttempt,
                       previousReason>>

NextInput ==
    /\ phase # "start"
    /\ phase' = "start"
    /\ key' \in {k \in Keys : (k[1] \notin Accounts) \/ published[k] = Absent}
    /\ hist' \in Records
    /\ observedAt' \in Times
    /\ attemptBase' = published
    /\ status' = NoStatus
    /\ reason' = NoReason
    /\ previousAttempt' = IF status # NoStatus THEN phase ELSE NoStatus
    /\ previousReason' = reason
    /\ UNCHANGED <<published, sealed>>

Decide == DecodeValid \/ DecodeInvalid
Next == Decide \/ RepeatAccepted \/ Observe \/ NextInput
Spec == Init /\ [][Next]_vars /\ WF_vars(Decide)

AttemptResolves == (phase = "start") ~> (phase \in {"accepted", "rejected"})

TypeOK ==
    /\ phase \in Phases
    /\ key \in Keys
    /\ hist \in Records
    /\ observedAt \in Times
    /\ published \in [Keys -> Slot]
    /\ attemptBase \in [Keys -> Slot]
    /\ sealed \in Slot
    /\ status \in {NoStatus, "accepted", "rejected"}
    /\ reason \in Reasons
    /\ previousAttempt \in PriorAttempts
    /\ previousReason \in Reasons

\* same name two accounts stays distinct: one consumer key per visible account.
AccountIsolation ==
    /\ Cardinality(VisibleAccounts) = Cardinality(VisibleKeys)
    /\ \A k \in VisibleKeys : k[2] = SharedName

\* invalid key fails decoding: no success status, no slot for the refused key.
RejectIsAtomic ==
    phase = "rejected" =>
        /\ status = "rejected"
        /\ reason = InvalidKeyReason
        /\ ~Decodable
        /\ published = attemptBase
        /\ published[key] = Absent

\* accepted evidence is exactly the published record for the accepted key.
AcceptedIdentity ==
    status = "accepted" =>
        /\ sealed # Absent
        /\ published[key] = sealed

PublicationPersists ==
    sealed # Absent => \E k \in VisibleKeys : published[k] = sealed

StateClosure ==
    /\ (phase = "start" => status = NoStatus /\ reason = NoReason)
    /\ (phase = "rejected" => status = "rejected" /\ reason = InvalidKeyReason)
    /\ (phase \in {"accepted", "repeated", "unchanged", "advanced", "stale"}
        => status = "accepted" /\ reason = NoReason)
    /\ (previousAttempt = NoStatus => previousReason = NoReason)
    /\ (previousAttempt = "rejected" => previousReason = InvalidKeyReason)
    /\ (previousAttempt \in {"accepted", "repeated", "unchanged", "advanced", "stale"}
        => previousReason = NoReason)

\* unchanged hash preserves both prior timestamps, at any observation time.
UnchangedKeepsTimestamps ==
    phase = "unchanged" =>
        /\ published[key] = hist
        /\ sealed = hist

\* changed hash keeps first_seen and advances last_changed to observedAt.
ChangedHashAdvances ==
    phase = "advanced" =>
        /\ published[key] = sealed
        /\ sealed.first_seen = hist.first_seen
        /\ sealed.last_changed = observedAt
        /\ sealed.last_changed >= hist.last_changed
        /\ sealed.hash # hist.hash

\* changed hash observed at an older time is refused and publishes nothing.
StaleChangeRejected ==
    phase = "stale" =>
        /\ published[key] = hist
        /\ sealed = hist
        /\ observedAt < hist.last_changed

\* success witness: the repeated decode returned the accepted record, both
\* accounts with the shared name remain distinct at the boundary.
NotReachedHappy == ~(
    /\ phase = "repeated"
    /\ status = "accepted"
    /\ sealed # Absent
    /\ sealed = hist
    /\ published[key] = hist
    /\ Cardinality(VisibleKeys) = Cardinality(Accounts)
    /\ \A a \in Accounts : published[<<a, SharedName>>] # Absent
)

\* adverse witness: an invalid-key rejection immediately follows a valid
\* acceptance, preserving the prior publication without partial effects.
NotReachedFailure == ~(
    /\ phase = "rejected"
    /\ status = "rejected"
    /\ reason = InvalidKeyReason
    /\ ~Decodable
    /\ previousAttempt = "accepted"
    /\ previousReason = NoReason
    /\ published = attemptBase
    /\ published[key] = Absent
    /\ sealed # Absent
    /\ \E k \in VisibleKeys : published[k] = sealed
)

\* Recovery after rejection is a separate witness from immediate rejection.
NotReachedRecovery == ~(
    /\ phase = "accepted"
    /\ status = "accepted"
    /\ reason = NoReason
    /\ previousAttempt = "rejected"
    /\ previousReason = InvalidKeyReason
    /\ sealed # Absent
    /\ published[key] = sealed
    /\ Cardinality(VisibleKeys) = 2
    /\ \E k \in VisibleKeys : k # key
)

\* boundary witness: unchanged hash observed strictly earlier than the
\* recorded last_changed preserved both timestamps.
NotReachedEdge == ~(
    /\ phase = "unchanged"
    /\ published[key] = hist
    /\ observedAt < hist.last_changed
    /\ hist.first_seen < hist.last_changed
)

====
