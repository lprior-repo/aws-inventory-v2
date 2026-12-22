---- MODULE AssessmentAir15Html ----
EXTENDS Naturals, Sequences, FiniteSets

Sections == {"executive", "inventory", "findings", "actions"}
Payloads == {
    [resource |-> "bucket-a", rule |-> "aws.ec2.cost"],
    [resource |-> "bucket-b", rule |-> "aws.s3.lifecycle"],
    [resource |-> "<script>alert(1)</script>",
        rule |-> "\"><img src=x onerror=alert(1)>"]
}
HostilePayload == [resource |-> "<script>alert(1)</script>",
    rule |-> "\"><img src=x onerror=alert(1)>"]
Modes == {"happy", "failure", "edge", "recovery", "near-miss", "terminal-failure"}
DocumentParts == {"doctype", "styles", "sections", "anchors", "windows",
    "controls", "tail", "script", "empty-state", "header"}
ControlDimensions == {"account", "region", "service", "lifecycle"}

CONSTANTS Mode, Attempts

VARIABLES phase, attempts, selected, payload, escaped, external, linked,
    anchored, expected_actions, rendered_actions, windows, controls, document,
    published, recovery_pending, recovered
vars == <<phase, attempts, selected, payload, escaped, external, linked,
    anchored, expected_actions, rendered_actions, windows, controls, document,
    published, recovery_pending, recovered>>

Init ==
    /\ Mode \in Modes
    /\ Attempts \in 2..3
    /\ phase = "render"
    /\ attempts = 0
    /\ selected = {}
    /\ payload \in Payloads
    /\ escaped = TRUE
    /\ external = FALSE
    /\ linked = 0
    /\ anchored = 0
    /\ expected_actions = 0
    /\ rendered_actions = 0
    /\ windows = 0
    /\ controls = {}
    /\ document = {}
    /\ published = {}
    /\ recovery_pending = FALSE
    /\ recovered = FALSE

TypeOK ==
    /\ phase \in {"render", "validate", "shared", "rejected", "failed"}
    /\ attempts \in 0..Attempts
    /\ selected \subseteq Sections
    /\ payload \in Payloads
    /\ escaped \in BOOLEAN
    /\ external \in BOOLEAN
    /\ linked \in 0..3
    /\ anchored \in 0..3
    /\ expected_actions \in 0..3
    /\ rendered_actions \in 0..3
    /\ windows \in 0..3
    /\ controls \subseteq ControlDimensions
    /\ document \subseteq DocumentParts
    /\ published \subseteq DocumentParts
    /\ recovery_pending \in BOOLEAN
    /\ recovered \in BOOLEAN

Render ==
    \E selected_next \in SUBSET Sections:
    /\ IF Mode = "edge"
          THEN selected_next = {}
          ELSE IF Mode = "near-miss" /\ attempts = 0
              THEN selected_next = Sections
              ELSE TRUE
    /\ phase = "render"
    /\ attempts < Attempts
    /\ attempts' = attempts + 1
    /\ selected' = selected_next
    /\ IF Mode = "terminal-failure"
          THEN payload' = HostilePayload /\ escaped' = FALSE
          ELSE IF (Mode = "failure" \/ Mode = "recovery") /\ attempts = 0
              THEN payload' = HostilePayload /\ escaped' = FALSE
              ELSE payload' \in Payloads /\ escaped' = TRUE
    /\ IF Mode = "near-miss" /\ attempts = 0
          THEN external' = FALSE
          ELSE external' \in BOOLEAN
    /\ IF Mode = "near-miss" /\ attempts = 0
          THEN linked' = 3
          ELSE linked' \in 0..3
    /\ IF Mode = "near-miss" /\ attempts = 0
          THEN anchored' = 3
          ELSE anchored' \in 0..3
    /\ expected_actions' = IF selected_next = {} THEN 0 ELSE 3
    /\ IF Mode = "near-miss" /\ attempts = 0
          THEN rendered_actions' = 3
          ELSE rendered_actions' \in 0..3
    /\ windows' = IF selected_next = {} THEN 0 ELSE 3
    /\ controls' =
        IF Mode = "near-miss" /\ attempts = 0
            THEN {"account", "region", "service"}
            ELSE ControlDimensions
    /\ document' =
        IF selected_next = {}
            THEN {"doctype", "styles", "empty-state", "tail", "script"}
            ELSE {"doctype", "styles", "sections", "anchors", "windows",
                "controls", "tail", "script"}
    /\ phase' = "validate"
    /\ UNCHANGED <<published, recovery_pending, recovered>>

ExecutableMarkupLeaked == payload = HostilePayload /\ ~escaped

Validate ==
    /\ phase = "validate"
    /\ UNCHANGED <<attempts, selected, payload, escaped, external, linked,
        anchored, expected_actions, rendered_actions, windows, controls, document>>
    /\ IF ~escaped \/ external \/
            (selected # {} /\ (linked # anchored \/ anchored = 0)) \/
            (selected # {} /\ (windows # 3 \/ controls # ControlDimensions \/ linked # 3)) \/
            expected_actions # rendered_actions
          THEN phase' = "rejected"
               /\ published' = {}
               /\ recovery_pending' = TRUE
               /\ recovered' = FALSE
          ELSE phase' = "shared"
               /\ published' = document
               /\ recovery_pending' = FALSE
               /\ recovered' = recovery_pending

Retry ==
    /\ phase = "rejected"
    /\ attempts < Attempts
    /\ phase' = "render"
    /\ UNCHANGED <<attempts, selected, payload, escaped, external, linked,
        anchored, expected_actions, rendered_actions, windows, controls, published,
        recovery_pending, recovered>>
    /\ document' = {}

Failed ==
    /\ phase = "rejected"
    /\ attempts = Attempts
    /\ phase' = "failed"
    /\ published' = {}
    /\ UNCHANGED <<attempts, selected, payload, escaped, external, linked,
        anchored, expected_actions, rendered_actions, windows, controls, document,
        recovery_pending, recovered>>

Next ==
    \/ Render
    \/ Validate
    \/ Retry
    \/ Failed
    \/ (phase \in {"shared", "failed"} /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

PublishedSelfContained ==
    phase = "shared" =>
        /\ published # {}
        /\ {"doctype", "styles", "tail", "script"} \subseteq published
        /\ external = FALSE
        /\ escaped = TRUE
        /\ (selected = {} \/ (linked = anchored /\ anchored >= 1))
        /\ expected_actions = rendered_actions
        /\ (selected # {} <=> "sections" \in published)
        /\ (selected = {} <=> "empty-state" \in published)
        /\ (selected # {} => {"anchors", "windows", "controls"} \subseteq published)

NoExecutableMarkup == ~(phase = "shared" /\ ExecutableMarkupLeaked)
NoUnverifiedSuccess == phase \in {"rejected", "failed"} => published = {}
RejectedCandidateIsCleared == phase = "rejected" => published = {}
RecoveryIsFresh == recovered => phase = "shared" /\ published = document
ActionRowsComplete == phase = "shared" => expected_actions = rendered_actions
ControlsComplete == phase = "shared" /\ selected # {} => controls = ControlDimensions
NoExternalAssetReferences == phase = "shared" => external = FALSE

ReachedHappy == phase = "shared" /\ selected # {} /\ published # {}
ReachedRejectedHostile == phase = "rejected" /\ ExecutableMarkupLeaked /\ published = {}
ReachedEmptyShared == phase = "shared" /\ selected = {} /\ "empty-state" \in published
ReachedNearMissRejection == phase = "rejected" /\ selected # {} /\ controls # ControlDimensions /\ published = {}
ReachedRecovery == recovered /\ phase = "shared" /\ attempts = 2
ReachedTerminalFailure == phase = "failed" /\ attempts = Attempts /\ published = {}
NotReachedHappy == ~ReachedHappy
NotReachedRejectedHostile == ~ReachedRejectedHostile
NotReachedEmptyShared == ~ReachedEmptyShared
NotReachedRecovery == ~ReachedRecovery
NotReachedNearMissRejection == ~ReachedNearMissRejection
NotReachedTerminalFailure == ~ReachedTerminalFailure
====
