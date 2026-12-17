---- MODULE AssessmentAib03 ----
EXTENDS Naturals

VARIABLES phase, raw, fresh, visible, committed, prior, accepted, rejected, calls, ledger

vars == <<phase, raw, fresh, visible, committed, prior, accepted, rejected, calls, ledger>>

NO_INPUT == [tag |-> "noInput"]
NO_RESULT == [tag |-> "noResult"]

KnownId == [tag |-> "input", service |-> "s3", resource |-> "bucket/Orders"]
CaseId == [tag |-> "input", service |-> "s3", resource |-> "bucket/orders"]
BlankId == [tag |-> "input", service |-> "s3", resource |-> ""]

Normalize(inp) ==
  IF inp.resource = ""
  THEN [tag |-> "unmatched", service |-> inp.service,
        resource |-> inp.resource, domain |-> "CUR"]
  ELSE [tag |-> "key", service |-> inp.service,
        resource |-> inp.resource, domain |-> "CUR"]

KnownKey == Normalize(KnownId)
CaseKey == Normalize(CaseId)
UnmatchedKey == Normalize(BlankId)

Inputs == {KnownId, CaseId, BlankId}
Keys == {KnownKey, CaseKey}
Results == Keys \cup {UnmatchedKey, NO_RESULT}
Phases == {"ready", "firstFresh", "firstAccepted", "repeatFresh", "stable",
           "blankFresh", "rejected", "edgeFresh", "edgeAccepted"}

Ledger == [reconciliation |-> "CUR", unallocated |-> 7, commitments |-> 5,
           netSavings |-> 2, unitCost |-> 3, aiCost |-> 1]

\* Sequence: known -> consume -> known again -> consume -> blank -> reject
\*           -> case-sensitive variant -> consume.

Init ==
  /\ phase = "ready"
  /\ raw = NO_INPUT
  /\ fresh = NO_RESULT
  /\ visible = NO_RESULT
  /\ committed = NO_RESULT
  /\ prior = NO_RESULT
  /\ accepted = 0
  /\ rejected = 0
  /\ calls = 0
  /\ ledger = Ledger

CallKnownFirst ==
  /\ phase = "ready"
  /\ phase' = "firstFresh"
  /\ raw' = KnownId
  /\ fresh' = Normalize(KnownId)
  /\ visible' = NO_RESULT
  /\ committed' = committed
  /\ prior' = prior
  /\ accepted' = accepted
  /\ rejected' = rejected
  /\ calls' = calls + 1
  /\ ledger' = ledger

ConsumeKnownFirst ==
  /\ phase = "firstFresh"
  /\ raw = KnownId
  /\ fresh = KnownKey
  /\ phase' = "firstAccepted"
  /\ raw' = raw
  /\ fresh' = fresh
  /\ visible' = fresh
  /\ committed' = fresh
  /\ prior' = prior
  /\ accepted' = accepted + 1
  /\ rejected' = rejected
  /\ calls' = calls
  /\ ledger' = ledger

CallKnownRepeat ==
  /\ phase = "firstAccepted"
  /\ phase' = "repeatFresh"
  /\ raw' = KnownId
  /\ fresh' = Normalize(KnownId)
  /\ visible' = NO_RESULT
  /\ committed' = committed
  /\ prior' = prior
  /\ accepted' = accepted
  /\ rejected' = rejected
  /\ calls' = calls + 1
  /\ ledger' = ledger

ConsumeKnownRepeat ==
  /\ phase = "repeatFresh"
  /\ raw = KnownId
  /\ fresh = KnownKey
  /\ committed = KnownKey
  /\ phase' = "stable"
  /\ raw' = raw
  /\ fresh' = fresh
  /\ visible' = fresh
  /\ committed' = fresh
  /\ prior' = committed
  /\ accepted' = accepted + 1
  /\ rejected' = rejected
  /\ calls' = calls
  /\ ledger' = ledger

CallBlankImmediate ==
  /\ phase = "stable"
  /\ committed = KnownKey
  /\ visible = KnownKey
  /\ phase' = "blankFresh"
  /\ raw' = BlankId
  /\ fresh' = Normalize(BlankId)
  /\ visible' = NO_RESULT
  /\ committed' = committed
  /\ prior' = prior
  /\ accepted' = accepted
  /\ rejected' = rejected
  /\ calls' = calls + 1
  /\ ledger' = ledger

ConsumeBlankRejected ==
  /\ phase = "blankFresh"
  /\ raw = BlankId
  /\ fresh = UnmatchedKey
  /\ committed = KnownKey
  /\ phase' = "rejected"
  /\ raw' = raw
  /\ fresh' = fresh
  /\ visible' = fresh
  /\ committed' = committed
  /\ prior' = prior
  /\ accepted' = accepted
  /\ rejected' = rejected + 1
  /\ calls' = calls
  /\ ledger' = ledger

CallCaseBoundary ==
  /\ phase = "rejected"
  /\ phase' = "edgeFresh"
  /\ raw' = CaseId
  /\ fresh' = Normalize(CaseId)
  /\ visible' = NO_RESULT
  /\ committed' = committed
  /\ prior' = prior
  /\ accepted' = accepted
  /\ rejected' = rejected
  /\ calls' = calls + 1
  /\ ledger' = ledger

ConsumeCaseBoundary ==
  /\ phase = "edgeFresh"
  /\ raw = CaseId
  /\ fresh = CaseKey
  /\ committed = KnownKey
  /\ phase' = "edgeAccepted"
  /\ raw' = raw
  /\ fresh' = fresh
  /\ visible' = fresh
  /\ committed' = fresh
  /\ prior' = committed
  /\ accepted' = accepted + 1
  /\ rejected' = rejected
  /\ calls' = calls
  /\ ledger' = ledger

Terminal ==
  /\ phase = "edgeAccepted"
  /\ UNCHANGED vars

Next ==
  \/ CallKnownFirst
  \/ ConsumeKnownFirst
  \/ CallKnownRepeat
  \/ ConsumeKnownRepeat
  \/ CallBlankImmediate
  \/ ConsumeBlankRejected
  \/ CallCaseBoundary
  \/ ConsumeCaseBoundary
  \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ raw \in Inputs \cup {NO_INPUT}
  /\ fresh \in Results
  /\ visible \in Results
  /\ committed \in Keys \cup {NO_RESULT}
  /\ prior \in Keys \cup {NO_RESULT}
  /\ accepted \in 0..3
  /\ rejected \in 0..1
  /\ calls \in 0..4
  /\ accepted + rejected <= calls
  /\ ledger \in {Ledger}

RetentionOK ==
  /\ (phase = "firstAccepted" => committed = KnownKey /\ prior = NO_RESULT)
  /\ (phase = "repeatFresh" => committed = KnownKey /\ prior = NO_RESULT)
  /\ (phase \in {"stable", "blankFresh", "rejected", "edgeFresh"} =>
        committed = KnownKey /\ prior = KnownKey)
  /\ (phase = "edgeAccepted" => committed = CaseKey /\ prior = KnownKey)

RejectionOK ==
  /\ (phase = "blankFresh" =>
       /\ raw = BlankId
       /\ fresh = UnmatchedKey
       /\ visible = NO_RESULT
       /\ committed = KnownKey
       /\ prior = KnownKey
       /\ accepted = 2
       /\ rejected = 0
       /\ calls = 3)
  /\ (phase = "rejected" =>
       /\ raw = BlankId
       /\ fresh = UnmatchedKey
       /\ visible = UnmatchedKey
       /\ committed = KnownKey
       /\ prior = KnownKey
       /\ accepted = 2
       /\ rejected = 1
       /\ calls = 3)

NoStaleOK ==
  /\ visible = NO_RESULT \/ visible = fresh
  /\ (phase \in {"blankFresh", "rejected"} => fresh = UnmatchedKey)
  /\ (phase = "rejected" => visible = UnmatchedKey)

BoundsOK ==
  /\ calls <= 4
  /\ accepted <= 3
  /\ rejected <= 1
  /\ accepted + rejected <= calls
  /\ (phase = "rejected" => calls = 3 /\ accepted = 2 /\ rejected = 1)
  /\ (phase = "edgeAccepted" => calls = 4 /\ accepted = 3 /\ rejected = 1)

OriginOK ==
  /\ (IF fresh.tag = "key"
      THEN /\ raw /= NO_INPUT
           /\ fresh.service = raw.service
           /\ fresh.resource = raw.resource
           /\ fresh.domain = "CUR"
      ELSE TRUE)
  /\ (IF visible.tag = "key"
      THEN /\ raw /= NO_INPUT
           /\ visible = fresh
           /\ visible.service = raw.service
           /\ visible.resource = raw.resource
           /\ visible.domain = "CUR"
      ELSE TRUE)

BoundaryPreserved ==
  /\ (IF phase \in {"edgeFresh", "edgeAccepted"}
      THEN /\ raw = CaseId
           /\ fresh = CaseKey
           /\ fresh.service = CaseId.service
           /\ fresh.resource = CaseId.resource
           /\ fresh.resource /= KnownKey.resource
      ELSE TRUE)
  /\ (phase = "edgeAccepted" => visible = CaseKey)

FinancePreserved == ledger = Ledger

Safety ==
  /\ TypeOK
  /\ RetentionOK
  /\ RejectionOK
  /\ NoStaleOK
  /\ BoundsOK
  /\ OriginOK
  /\ BoundaryPreserved
  /\ FinancePreserved

ReachedHappy ==
  /\ phase = "stable"
  /\ raw = KnownId
  /\ fresh = KnownKey
  /\ visible = KnownKey
  /\ committed = KnownKey
  /\ prior = KnownKey
  /\ accepted = 2
  /\ rejected = 0
  /\ calls = 2

ReachedFailure ==
  /\ phase = "rejected"
  /\ raw = BlankId
  /\ fresh = UnmatchedKey
  /\ visible = UnmatchedKey
  /\ committed = KnownKey
  /\ prior = KnownKey
  /\ accepted = 2
  /\ rejected = 1
  /\ calls = 3

ReachedEdge ==
  /\ phase = "edgeAccepted"
  /\ raw = CaseId
  /\ fresh = CaseKey
  /\ visible = CaseKey
  /\ committed = CaseKey
  /\ prior = KnownKey
  /\ accepted = 3
  /\ rejected = 1
  /\ calls = 4

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

\* FINDINGS/LIMITATIONS:
\* - The exact reachable witnesses are ReachedHappy at "stable",
\*   ReachedFailure at "rejected", and ReachedEdge at "edgeAccepted".
\*   NotReachedHappy/NotReachedFailure/NotReachedEdge are exact complements;
\*   a TLC counterexample to each is the corresponding witness.
\* - The boundary models the default service rule: case is preserved. An explicit
\*   service-specific case-folding override is not modeled because none is supplied.
\* - Identifiers are finite structured CUR fixtures, not parsed raw strings.
\* - ledger is an opaque finite fixture for reconciliation, unallocated amounts,
\*   commitments, net realized savings, unit cost, and AI cost; every transition
\*   leaves it unchanged. No Rust, API execution, or TLC run claim is made here.

====
