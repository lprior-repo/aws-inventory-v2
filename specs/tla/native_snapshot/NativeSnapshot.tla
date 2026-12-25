---- MODULE NativeSnapshot ----
EXTENDS FiniteSets

CONSTANT CheckNonce, ReinsertOnErr, BudgetDropsHandle
ASSUME CheckNonce \in BOOLEAN /\ ReinsertOnErr \in BOOLEAN /\ BudgetDropsHandle \in BOOLEAN

Contexts == {"live", "snapshot-1", "snapshot-2"}
Filters == {"query-1", "query-2"}
Contracts == {"contract-1", "contract-2"}
Phases == {"Ready", "Borrowed", "Encode", "Exhausted", "Finishing", "Consumed"}
Ops == {"none", "page", "detail", "details"}
Outcomes == {"none", "success", "invalid", "missing", "cursor-rejected",
             "cancel-before", "cancel-in-read", "backend-error", "timeout",
             "expired", "encode-error", "finish-ok", "finish-error",
             "finish-timeout", "finish-cancel", "resource-budget"}

VARIABLES phase, inner, frame, context, filter, contract, op, outcome, accepted, expired
vars == <<phase,inner,frame,context,filter,contract,op,outcome,accepted,expired>>

NoToken == [nonce |-> "none", q |-> "none", c |-> "none", keyInFilter |-> FALSE]

(* Each initial state owns a single transaction (80-94); context "live" is
   one attempt opened by Reader::live_page, not a reusable public handle. *)
Init ==
  /\ phase = "Ready" /\ inner = TRUE /\ frame = FALSE /\ expired = FALSE
  /\ context \in Contexts /\ filter \in Filters /\ contract \in Contracts
  /\ op = "none" /\ outcome = "none" /\ accepted = NoToken

(* reader.rs:211-215 and cursor.rs:57-73. No token, ordinary match, or
   an abstract rejected key/token; checked before entering native.take. *)
Tokens == [nonce : Contexts, q : Filters, c : Contracts, keyInFilter : BOOLEAN]
TokenChecks(t) ==
  IF t = NoToken THEN TRUE
  ELSE t.q = filter /\ t.c = contract /\ t.keyInFilter
       /\ (CheckNonce => t.nonce = context)

RejectToken(t) ==
  /\ phase \in {"Ready","Exhausted"} /\ ~TokenChecks(t)
  /\ outcome' = "cursor-rejected"
  /\ UNCHANGED <<phase,inner,frame,context,filter,contract,op,accepted,expired>>

(* native.rs:149-153,168-174,201-209; error.rs:76-84. No in-flight frame. *)
BeforeTake(o) ==
  /\ phase \in {"Ready","Exhausted"}
  /\ o \in {"invalid","missing","cancel-before"}
  /\ outcome' = o
  /\ UNCHANGED <<phase,inner,frame,context,filter,contract,op,accepted,expired>>

TimePasses ==
  /\ ~expired /\ expired' = TRUE
  /\ UNCHANGED <<phase,inner,frame,context,filter,contract,op,outcome,accepted>>

(* NativeSnapshot::take checks deadline first, and an empty Option also
   yields SnapshotExpired. Expiration can sit latent in the ready handle. *)
TakeUnavailable ==
  /\ phase = "Exhausted" \/ (phase = "Ready" /\ expired)
  /\ phase' = "Exhausted" /\ inner' = FALSE /\ outcome' = "expired"
  /\ UNCHANGED <<frame,context,filter,contract,op,accepted,expired>>

TakeRead(k,t) ==
  /\ phase = "Ready" /\ ~expired
  /\ k \in {"page","detail","details"}
  /\ TokenChecks(t) /\ (k # "page" => t = NoToken)
  /\ phase' = "Borrowed" /\ inner' = FALSE /\ frame' = TRUE
  /\ op' = k /\ accepted' = t /\ outcome' = "none"
  /\ UNCHANGED <<context,filter,contract,expired>>

(* Success reinserts synchronously before native output returns. Cursor
   serialization is afterwards and contains no interior suspension point. *)
NativeReadOk ==
  /\ phase = "Borrowed"
  /\ phase' = IF op = "page" THEN "Encode" ELSE "Ready"
  /\ inner' = TRUE /\ frame' = FALSE /\ outcome' = IF op = "page" THEN "none" ELSE "success"
  /\ UNCHANGED <<context,filter,contract,op,accepted,expired>>

Encode(o) ==
  /\ phase = "Encode" /\ o \in {"encode-error","success"}
  /\ phase' = "Ready" /\ outcome' = o
  /\ UNCHANGED <<inner,frame,context,filter,contract,op,accepted,expired>>

(* backend error exits at the inner ?; deadline timeout exits at the
   outer ?; select cancellation drops the native future. All three
   drop its owning frame, leaving the caller's Option empty. *)
ReadExit(o) ==
  /\ phase = "Borrowed"
  /\ o \in {"backend-error","timeout","cancel-in-read"}
  /\ (o = "timeout" => expired)
  /\ phase' = IF ReinsertOnErr /\ o = "backend-error" THEN "Ready" ELSE "Exhausted"
  /\ inner' = (phase' = "Ready") /\ frame' = FALSE /\ outcome' = o
  /\ UNCHANGED <<context,filter,contract,op,accepted,expired>>

(* native.rs:269-276. A details/detail read can fail with ResourceBudget
   after the handle is taken; finish_read restores it, so the snapshot
   stays usable. BudgetDropsHandle is the regression switch: TRUE drops
   the handle instead. *)
ResourceBudgetExit ==
  /\ phase = "Borrowed"
  /\ op \in {"detail","details"}
  /\ phase' = IF BudgetDropsHandle THEN "Exhausted" ELSE "Ready"
  /\ inner' = ~BudgetDropsHandle
  /\ frame' = FALSE /\ outcome' = "resource-budget"
  /\ UNCHANGED <<context,filter,contract,op,accepted,expired>>

(* finish(self) consumes the public handle even if its wrapper doesn't
   poll native.finish. No commit/rollback outcome is inferred from cancel. *)
BeginFinish ==
  /\ phase = "Ready" /\ ~expired
  /\ phase' = "Finishing" /\ inner' = FALSE /\ frame' = TRUE /\ outcome' = "none"
  /\ UNCHANGED <<context,filter,contract,op,accepted,expired>>
FinishBefore(o) ==
  /\ phase \in {"Ready","Exhausted"}
  /\ o = "finish-cancel" \/ (o = "expired" /\ (expired \/ phase = "Exhausted"))
  /\ phase' = "Consumed" /\ inner' = FALSE /\ outcome' = o
  /\ UNCHANGED <<frame,context,filter,contract,op,accepted,expired>>
FinishExit(o) ==
  /\ phase = "Finishing"
  /\ o \in {"finish-ok","finish-error","finish-timeout","finish-cancel"}
  /\ (o = "finish-timeout" => expired)
  /\ phase' = "Consumed" /\ frame' = FALSE /\ outcome' = o
  /\ UNCHANGED <<inner,context,filter,contract,op,accepted,expired>>

Next ==
  \/ \E t \in Tokens : RejectToken(t)
  \/ \E o \in Outcomes : BeforeTake(o)
  \/ TimePasses \/ TakeUnavailable
  \/ \E k \in Ops, t \in Tokens \cup {NoToken} : TakeRead(k,t)
  \/ NativeReadOk \/ \E o \in Outcomes : Encode(o) \/ ReadExit(o)
  \/ ResourceBudgetExit
  \/ BeginFinish \/ \E o \in Outcomes : FinishBefore(o) \/ FinishExit(o)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases /\ inner \in BOOLEAN /\ frame \in BOOLEAN
  /\ context \in Contexts /\ filter \in Filters /\ contract \in Contracts
  /\ op \in Ops /\ outcome \in Outcomes /\ accepted \in Tokens \cup {NoToken}
  /\ expired \in BOOLEAN
SingleOwner ==
  /\ inner <=> phase \in {"Ready","Encode"}
  /\ frame <=> phase \in {"Borrowed","Finishing"}
CursorBinding ==
  IF accepted = NoToken THEN TRUE
  ELSE accepted.nonce = context /\ accepted.q = filter /\ accepted.c = contract /\ accepted.keyInFilter
PostTakeErrorExhausts ==
  outcome \in {"backend-error","timeout","cancel-in-read"} => phase = "Exhausted"
EncodeErrorKeepsHandle == outcome = "encode-error" => inner
ResourceBudgetKeepsHandle == outcome = "resource-budget" => phase = "Ready" /\ inner
BeforeTakePreserves ==
  [][(/\ phase \in {"Ready","Exhausted"}
      /\ outcome' \in {"cancel-before","invalid","missing","cursor-rejected"}
      /\ phase' # "Consumed") => UNCHANGED <<phase,inner,frame>>]_vars
ConsumedIsTerminal == [][phase = "Consumed" => phase' = "Consumed"]_vars
=============================================================================
