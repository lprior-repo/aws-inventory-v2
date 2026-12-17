---- MODULE AssessmentAib03 ----
EXTENDS Naturals

VARIABLES phase, raw, fresh, visible, committed, prior, accepted, rejected, calls, ledger, completed

vars == <<phase, raw, fresh, visible, committed, prior, accepted, rejected, calls, ledger, completed>>

NO_INPUT == [tag |-> "noInput"]
NO_RESULT == [tag |-> "noResult"]
UnknownResult == [tag |-> "unknown"]

KnownId == [tag |-> "input", usageAccountId |-> "111111111111",
            payerAccountId |-> "999999999999", service |-> "s3",
            resource |-> "bucket/Orders"]
CaseId == [tag |-> "input", usageAccountId |-> "111111111111",
           payerAccountId |-> "999999999999", service |-> "s3",
           resource |-> "bucket/orders"]
BlankId == [tag |-> "input", usageAccountId |-> "111111111111",
            payerAccountId |-> "999999999999", service |-> "s3",
            resource |-> ""]

KnownKey == [tag |-> "key", accountId |-> "111111111111",
             service |-> "s3", resource |-> "bucket/Orders", domain |-> "CUR"]
CaseKey == [tag |-> "key", accountId |-> "111111111111",
            service |-> "s3", resource |-> "bucket/orders", domain |-> "CUR"]
UnmatchedKey == [tag |-> "unmatched", accountId |-> "111111111111",
                 service |-> "s3", resource |-> "", domain |-> "CUR"]

Normalize(inp) ==
  IF inp.resource = ""
  THEN [tag |-> "unmatched", accountId |-> inp.usageAccountId,
        service |-> inp.service, resource |-> inp.resource, domain |-> "CUR"]
  ELSE [tag |-> "key", accountId |-> inp.usageAccountId,
        service |-> inp.service, resource |-> inp.resource, domain |-> "CUR"]

Inputs == {KnownId, CaseId, BlankId}
Keys == {KnownKey, CaseKey}
Results == Keys \cup {UnmatchedKey, UnknownResult, NO_RESULT}
Phases == {"ready", "firstFresh", "firstAccepted", "repeatFresh", "stable",
           "blankFresh", "rejected", "edgeFresh", "edgeAccepted",
           "unknownOutcome"}
KnownPhases == {"firstFresh", "firstAccepted", "repeatFresh", "stable"}
BlankPhases == {"blankFresh", "rejected"}
EdgePhases == {"edgeFresh", "edgeAccepted"}
FreshPhases == {"firstFresh", "repeatFresh", "blankFresh", "edgeFresh"}
CompletePhases == {"firstAccepted", "stable", "rejected", "edgeAccepted"}

Ledger == [reconciliation |-> "CUR", usageAccountId |-> "111111111111",
           payerAccountId |-> "999999999999", unallocated |-> 7,
           commitments |-> 5, netSavings |-> 2, unitCost |-> 3, aiCost |-> 1]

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
  /\ completed = FALSE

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
  /\ completed' = FALSE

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
  /\ completed' = TRUE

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
  /\ completed' = FALSE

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
  /\ completed' = TRUE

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
  /\ completed' = FALSE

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
  /\ completed' = TRUE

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
  /\ completed' = FALSE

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
  /\ completed' = TRUE

CallUnknownOutcome ==
  /\ phase = "stable"
  /\ phase' = "unknownOutcome"
  /\ raw' = KnownId
  /\ fresh' = UnknownResult
  /\ visible' = UnknownResult
  /\ committed' = committed
  /\ prior' = prior
  /\ accepted' = accepted
  /\ rejected' = rejected
  /\ calls' = calls + 1
  /\ ledger' = ledger
  /\ completed' = FALSE

Terminal ==
  /\ phase = "edgeAccepted"
  /\ UNCHANGED vars

TerminalUnknown ==
  /\ phase = "unknownOutcome"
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
  \/ CallUnknownOutcome
  \/ Terminal
  \/ TerminalUnknown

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
  /\ completed \in BOOLEAN

RetentionOK ==
  /\ (phase = "firstAccepted" => committed = KnownKey /\ prior = NO_RESULT)
  /\ (phase = "repeatFresh" => committed = KnownKey /\ prior = NO_RESULT)
  /\ (phase \in {"stable", "blankFresh", "rejected", "edgeFresh"} =>
        committed = KnownKey /\ prior = KnownKey)
  /\ (phase = "edgeAccepted" => committed = CaseKey /\ prior = KnownKey)
  /\ (phase = "unknownOutcome" => committed = KnownKey /\ prior = KnownKey)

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
  /\ (visible = NO_RESULT \/ visible = fresh)
  /\ (phase \in {"blankFresh", "rejected"} => fresh = UnmatchedKey)
  /\ (phase = "rejected" => visible = UnmatchedKey)

BoundsOK ==
  /\ calls <= 4
  /\ accepted <= 3
  /\ rejected <= 1
  /\ accepted + rejected <= calls
  /\ (phase = "rejected" => calls = 3 /\ accepted = 2 /\ rejected = 1)
  /\ (phase = "edgeAccepted" => calls = 4 /\ accepted = 3 /\ rejected = 1)
  /\ (phase = "unknownOutcome" => calls = 3 /\ accepted = 2 /\ rejected = 0)

OriginOK ==
  /\ (IF fresh.tag = "key"
      THEN /\ raw /= NO_INPUT
           /\ fresh.accountId = raw.usageAccountId
           /\ fresh.service = raw.service
           /\ fresh.resource = raw.resource
           /\ fresh.domain = "CUR"
      ELSE TRUE)
  /\ (IF visible.tag = "key"
      THEN /\ raw /= NO_INPUT
           /\ visible = fresh
           /\ visible.accountId = raw.usageAccountId
           /\ visible.service = raw.service
           /\ visible.resource = raw.resource
           /\ visible.domain = "CUR"
      ELSE TRUE)

IdentityOracleOK ==
  /\ KnownKey = [tag |-> "key", accountId |-> "111111111111",
                 service |-> "s3", resource |-> "bucket/Orders", domain |-> "CUR"]
  /\ CaseKey = [tag |-> "key", accountId |-> "111111111111",
                service |-> "s3", resource |-> "bucket/orders", domain |-> "CUR"]
  /\ KnownKey.accountId = KnownId.usageAccountId
  /\ KnownKey.accountId /= KnownId.payerAccountId
  /\ CaseKey.accountId = CaseId.usageAccountId
  /\ CaseKey.accountId /= CaseId.payerAccountId
  /\ (phase \in KnownPhases => raw = KnownId /\ fresh = KnownKey)
  /\ (phase \in BlankPhases => raw = BlankId /\ fresh = UnmatchedKey)
  /\ (phase \in EdgePhases => raw = CaseId /\ fresh = CaseKey)
  /\ (phase = "unknownOutcome" => raw = KnownId /\ fresh = UnknownResult)

BoundaryPreserved ==
  /\ (IF phase \in {"edgeFresh", "edgeAccepted"}
      THEN /\ raw = CaseId
           /\ fresh = CaseKey
           /\ fresh.accountId = CaseId.usageAccountId
           /\ fresh.accountId /= CaseId.payerAccountId
           /\ fresh.resource = CaseId.resource
           /\ fresh.resource /= KnownKey.resource
      ELSE TRUE)
  /\ (phase = "edgeAccepted" => visible = CaseKey)

CompletionOK ==
  /\ (phase \in CompletePhases => completed = TRUE)
  /\ (phase \in FreshPhases => completed = FALSE)
  /\ (phase = "ready" => completed = FALSE)
  /\ (phase = "unknownOutcome" => completed = FALSE)

UnknownOutcomeOK ==
  /\ (phase = "unknownOutcome" =>
       /\ raw = KnownId
       /\ fresh = UnknownResult
       /\ visible = UnknownResult
       /\ committed = KnownKey
       /\ prior = KnownKey
       /\ accepted = 2
       /\ rejected = 0
       /\ calls = 3
       /\ ledger = Ledger
       /\ completed = FALSE)

FinancePreserved == ledger = Ledger

Safety ==
  /\ TypeOK
  /\ RetentionOK
  /\ RejectionOK
  /\ NoStaleOK
  /\ BoundsOK
  /\ OriginOK
  /\ IdentityOracleOK
  /\ BoundaryPreserved
  /\ CompletionOK
  /\ UnknownOutcomeOK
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
  /\ completed = TRUE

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
  /\ completed = TRUE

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
  /\ completed = TRUE

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
