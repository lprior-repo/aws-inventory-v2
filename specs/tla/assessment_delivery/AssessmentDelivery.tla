---- MODULE AssessmentDelivery ----
EXTENDS Naturals
CONSTANT MaxAttempts
VARIABLES phase, attempts, message_id, outbox, receiver_seen, effect_count, ack_lost_seen, duplicate_received, outcome
vars == <<phase, attempts, message_id, outbox, receiver_seen, effect_count, ack_lost_seen, duplicate_received, outcome>>
Init ==
  /\ phase = "scheduled"
  /\ attempts = 0
  /\ message_id = "none"
  /\ outbox = {}
  /\ receiver_seen = FALSE
  /\ effect_count = 0
  /\ ack_lost_seen = FALSE
  /\ duplicate_received = FALSE
  /\ outcome = "none"
Enqueue ==
  /\ phase = "scheduled"
  /\ phase' = "queued"
  /\ message_id' = "r1"
  /\ outbox' = {"r1"}
  /\ UNCHANGED <<attempts, receiver_seen, effect_count, ack_lost_seen, duplicate_received, outcome>>
Send ==
  /\ phase = "queued"
  /\ attempts < MaxAttempts
  /\ phase' = "sending"
  /\ attempts' = attempts + 1
  /\ UNCHANGED <<message_id, outbox, receiver_seen, effect_count, ack_lost_seen, duplicate_received, outcome>>
DeliverAck ==
  /\ phase = "sending"
  /\ phase' = "delivered"
  /\ outbox' = {}
  /\ outcome' = "delivered"
  /\ duplicate_received' = (duplicate_received \/ receiver_seen)
  /\ receiver_seen' = TRUE
  /\ effect_count' = (IF receiver_seen THEN effect_count ELSE effect_count + 1)
  /\ UNCHANGED <<attempts, message_id, ack_lost_seen>>
LostAck ==
  /\ phase = "sending"
  /\ ack_lost_seen' = TRUE
  /\ duplicate_received' = (duplicate_received \/ receiver_seen)
  /\ receiver_seen' = TRUE
  /\ effect_count' = (IF receiver_seen THEN effect_count ELSE effect_count + 1)
  /\ \/ /\ attempts < MaxAttempts
        /\ phase' = "queued"
        /\ outcome' = "none"
        /\ outbox' = {"r1"}
     \/ /\ attempts = MaxAttempts
        /\ phase' = "failed"
        /\ outcome' = "failed"
        /\ outbox' = {}
  /\ UNCHANGED <<attempts, message_id>>
FailAttempt ==
  /\ phase = "sending"
  /\ \/ /\ attempts < MaxAttempts
        /\ phase' = "queued"
        /\ outcome' = "none"
        /\ outbox' = {"r1"}
     \/ /\ attempts = MaxAttempts
        /\ phase' = "failed"
        /\ outcome' = "failed"
        /\ outbox' = {}
  /\ UNCHANGED <<attempts, message_id, receiver_seen, effect_count, ack_lost_seen, duplicate_received>>
Terminal ==
  /\ phase \in {"delivered", "failed"}
  /\ UNCHANGED vars
Next ==
  \/ Enqueue
  \/ Send
  \/ DeliverAck
  \/ LostAck
  \/ FailAttempt
  \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"scheduled", "queued", "sending", "delivered", "failed"}
  /\ attempts \in 0..MaxAttempts
  /\ message_id \in {"none", "r1"}
  /\ outbox \in SUBSET {"r1"}
  /\ receiver_seen \in BOOLEAN
  /\ effect_count \in 0..1
  /\ ack_lost_seen \in BOOLEAN
  /\ duplicate_received \in BOOLEAN
  /\ outcome \in {"none", "delivered", "failed"}
NoDuplicateReceiverEffect ==
  /\ effect_count <= 1
  /\ (receiver_seen <=> effect_count = 1)
StableReportIdentity ==
  /\ (outbox = {} /\ attempts = 0) => message_id = "none"
  /\ message_id = "r1" => phase # "scheduled"
  /\ (receiver_seen \/ duplicate_received) => message_id = "r1"
DrainMatchesOutcome ==
  /\ (phase = "scheduled" => outbox = {} /\ outcome = "none" /\ attempts = 0 /\ message_id = "none")
  /\ (phase = "queued" => outbox = {"r1"} /\ outcome = "none" /\ message_id = "r1")
  /\ (phase = "sending" => outbox = {"r1"} /\ outcome = "none" /\ attempts >= 1 /\ message_id = "r1")
  /\ (phase = "delivered" => outbox = {} /\ outcome = "delivered" /\ attempts >= 1 /\ message_id = "r1")
  /\ (phase = "failed" => outbox = {} /\ outcome = "failed" /\ attempts = MaxAttempts /\ message_id = "r1")
RetryOnlyWithinBound ==
  /\ (phase = "queued" => attempts < MaxAttempts)
  /\ (attempts = MaxAttempts => phase \in {"sending", "failed", "delivered"})
HistoryConsistent ==
  /\ ack_lost_seen => receiver_seen
  /\ duplicate_received => ack_lost_seen /\ receiver_seen /\ effect_count = 1
ReachedHappy ==
  /\ phase = "delivered"
  /\ outbox = {}
  /\ outcome = "delivered"
  /\ effect_count = 1
  /\ attempts = 1
  /\ ~ack_lost_seen
  /\ ~duplicate_received
ReachedFailure ==
  /\ phase = "delivered"
  /\ outcome = "delivered"
  /\ ack_lost_seen
  /\ duplicate_received
  /\ receiver_seen
  /\ effect_count = 1
  /\ attempts = MaxAttempts
  /\ message_id = "r1"
ReachedEdge ==
  /\ phase = "failed"
  /\ outbox = {}
  /\ outcome = "failed"
  /\ attempts = MaxAttempts
  /\ message_id = "r1"
  /\ ~ack_lost_seen
  /\ ~duplicate_received

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
