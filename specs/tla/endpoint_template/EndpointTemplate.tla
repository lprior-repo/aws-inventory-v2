---- MODULE EndpointTemplate ----
(***************************************************************************)
(* Model of crates/catalog-tool/src/endpoints/template.rs                  *)
(*                                                                         *)
(*   expand(input, env) = input.chars().try_fold(step) then a final check   *)
(*                        that the state is Text (template.rs:11-23).      *)
(*   step(state, ch)    = 4 states Text | Open | Name(s) | Close           *)
(*                        (template.rs:25-36).                             *)
(*                                                                         *)
(* The machine is one character per step. The input is a nondeterministic  *)
(* sequence of length <= MaxLen over a small alphabet. Oracle: a recursive *)
(* reference interpreter (Ref), written as recursive descent over indices,  *)
(* not as the DFA. At every state the machine's outcome must agree with it. *)
(***************************************************************************)
EXTENDS Naturals, Sequences, TLC

CONSTANTS
    MaxLen,   \* maximum input length; inputs range over lengths 0..MaxLen
    MaxStr    \* model of MAX_STRING (endpoints.rs:32, 16_384 in Rust)

ASSUME MaxLen \in Nat /\ MaxStr \in Nat

(***************************************************************************)
(* Alphabet. "{" and "}" are the structural characters. "a", "o", "k" are   *)
(* name characters. "#" is the attribute separator (template.rs:39).       *)
(* "k" is also an unbound name. "." is omitted (see README simplifications).*)
(***************************************************************************)
Alphabet == {"{", "}", "a", "o", "k", "#"}
Chars    == Alphabet \cup {"x", "y"}          \* "x","y" come from env values
Inputs   == UNION { [1..n -> Alphabet] : n \in 0..MaxLen }

StateSet == {"Text", "Open", "Name", "Close"}

(***************************************************************************)
(* Environment (eval.rs Bindings, consumed at template.rs:38-47):          *)
(*   "a" -> string "x"                                                     *)
(*   "o" -> object { "k": string "y" }   (not a string at top level)       *)
(*   "k" -> unbound                                                        *)
(* Lookup handles the "name#path" form (template.rs:39-43). attr() on a    *)
(* string value always yields None, since serde Value::get on a string is  *)
(* None (functions.rs:62-70).                                              *)
(***************************************************************************)
Ok(v) == [ok |-> TRUE,  v |-> v]
Bad   == [ok |-> FALSE, v |-> <<>>]

HasHash(nm) == \E i \in 1..Len(nm) : nm[i] = "#"

Min(S) == CHOOSE x \in S : \A y \in S : x <= y

\* template.rs:38-47 substitute(): the string value, or a failure.
Lookup(nm) ==
    LET p    == IF HasHash(nm) THEN Min({i \in 1..Len(nm) : nm[i] = "#"}) ELSE 0
        base == IF p = 0 THEN nm ELSE SubSeq(nm, 1, p - 1)
    IN  IF p = 0
        THEN IF base = <<"a">> THEN Ok(<<"x">>) ELSE Bad
        ELSE IF base = <<"o">> /\ SubSeq(nm, p + 1, Len(nm)) = <<"k">>
             THEN Ok(<<"y">>)
             ELSE Bad

(***************************************************************************)
(* Reference interpreter, independent of the DFA.                          *)
(*   ns = 0 : not inside a placeholder                                     *)
(*   ns > 0 : inside a placeholder whose name starts at index ns           *)
(* Returns [ok, out]. Every failure returns ok = FALSE.                    *)
(***************************************************************************)
RFail == [ok |-> FALSE, out |-> <<>>]

\* Oracle lookup, written as an explicit table of the intended environment semantics
\* and NOT shared with Lookup (so a defect in Lookup is not hidden by the oracle):
\*   "a"   -> "x";   "o#k" -> "y";   every other name (unbound, non-string, or an
\*   attribute path on a string value) -> failure.
RefLookup(nm) ==
    IF nm = <<"a">> THEN Ok(<<"x">>)
    ELSE IF nm = <<"o", "#", "k">> THEN Ok(<<"y">>)
    ELSE Bad

RECURSIVE Ref(_, _, _, _)
Ref(s, i, ns, o) ==
    IF ns = 0
    THEN IF i > Len(s)
         THEN [ok |-> TRUE, out |-> o]
         ELSE IF s[i] = "{"
              THEN IF i = Len(s)
                   THEN RFail                                  \* "{" at end
                   ELSE IF s[i + 1] = "{"
                        THEN Ref(s, i + 2, 0, o \o <<"{">>)   \* "{{" escape
                        ELSE IF s[i + 1] = "}"
                             THEN RFail                        \* "{}" empty name
                             ELSE Ref(s, i + 2, i + 1, o)     \* name starts at i+1
              ELSE IF s[i] = "}"
                   THEN IF i < Len(s)
                        THEN IF s[i + 1] = "}"
                             THEN Ref(s, i + 2, 0, o \o <<"}">>)   \* "}}" escape
                             ELSE RFail                        \* "}" then non-"}"
                        ELSE RFail                            \* lone "}" at end
                   ELSE Ref(s, i + 1, 0, o \o <<s[i]>>)
    ELSE IF i > Len(s)
         THEN RFail                                           \* unterminated name
         ELSE IF s[i] = "}"
              THEN LET r == RefLookup(SubSeq(s, ns, i - 1)) IN
                   IF r.ok THEN Ref(s, i + 1, 0, o \o r.v) ELSE RFail
              ELSE IF s[i] = "{"
                   THEN RFail                                 \* nested brace
                   ELSE Ref(s, i + 1, ns, o)

Expected(s) == Ref(s, 1, 0, <<>>)

(***************************************************************************)
(* Machine state. input is fixed per behaviour; pos is the next char index. *)
(*   st : DFA state (Text | Open | Name | Close)                            *)
(*   nm : accumulated name chars (meaningful only in Name)                 *)
(*   out: output buffer                                                    *)
(*   res: "run" while folding; "ok" or "fault" at the end                  *)
(***************************************************************************)
VARIABLES input, pos, st, nm, out, res

vars == <<input, pos, st, nm, out, res>>

Init ==
    /\ input \in Inputs
    /\ pos = 1
    /\ st  = "Text"
    /\ nm  = <<>>
    /\ out = <<>>
    /\ res = "run"

\* Advance to the next char with the given new DFA state, name and output.
Adv(ns, nnm, o) ==
    /\ pos' = pos + 1
    /\ st'  = ns
    /\ nm'  = nnm
    /\ out' = o
    /\ res' = "run"

\* Any Err(...) return from step() (template.rs: Fault::Template or Bound).
Fail ==
    /\ res' = "fault"
    /\ UNCHANGED <<pos, st, nm, out>>

\* written() / character(): output append, bounded by MAX_STRING (template.rs:65-67, 88-91).
EmitChar(c, ns) ==
    IF Len(out) + 1 > MaxStr
    THEN Fail
    ELSE Adv(ns, nm, out \o <<c>>)

\* substitute() + append() (template.rs:38-63, arm at line 32).
Subst ==
    LET r == Lookup(nm) IN
    IF ~r.ok THEN Fail
    ELSE IF Len(out) + Len(r.v) > MaxStr THEN Fail
    ELSE Adv("Text", <<>>, out \o r.v)

\* named() (template.rs:93-96): name grows; the name buffer is bounded too (template.rs:94).
NameChar(c) ==
    IF Len(nm) + 1 > MaxStr
    THEN Fail
    ELSE /\ pos' = pos + 1
         /\ nm'  = nm \o <<c>>
         /\ st'  = st
         /\ out' = out
         /\ res' = "run"

\* One call of step() on input[pos]. Each disjunct maps to one match arm.
Step ==
    /\ res = "run"
    /\ pos <= Len(input)
    /\ LET c == input[pos] IN
       \/ (st = "Text" /\ c = "{"                     \* template.rs:27  Text,'{'  -> Open
            /\ Adv("Open", nm, out))
       \/ (st = "Text" /\ c = "}"                     \* template.rs:28  Text,'}'  -> Close
            /\ Adv("Close", nm, out))
       \/ (st = "Text" /\ c \notin {"{", "}"}         \* template.rs:29  Text,c    -> Text (write c)
            /\ EmitChar(c, "Text"))
       \/ (st = "Open" /\ c = "{"                     \* template.rs:29  Open,'{'  -> Text (write "{")
            /\ EmitChar("{", "Text"))
       \/ (st = "Open" /\ c = "}"                     \* template.rs:30  Open,'}'  -> FAULT (unescaped)
            /\ Fail)
       \/ (st = "Open" /\ c \notin {"{", "}"}         \* template.rs:31  Open,c    -> Name(c)
            /\ Adv("Name", <<c>>, out))
       \/ (st = "Close" /\ c = "}"                    \* template.rs:29  Close,'}' -> Text (write "}")
            /\ EmitChar("}", "Text"))
       \/ (st = "Close" /\ c /= "}"                   \* template.rs:30  Close,_   -> FAULT (unescaped)
            /\ Fail)                                  \*   includes Close,'{'
       \/ (st = "Name" /\ c = "}"                     \* template.rs:32  Name,'}'  -> substitute, Text
            /\ Subst)
       \/ (st = "Name" /\ c = "{"                     \* template.rs:33  Name,'{'  -> FAULT (nested)
            /\ Fail)
       \/ (st = "Name" /\ c \notin {"{", "}"}         \* template.rs:34  Name,c    -> Name(name+c)
            /\ NameChar(c))

\* Final check, template.rs:19-21: a non-Text state at the end is a fault.
Finish ==
    /\ res = "run"
    /\ pos > Len(input)
    /\ res' = IF st = "Text" THEN "ok" ELSE "fault"
    /\ UNCHANGED <<pos, st, nm, out>>

Terminated == res /= "run" /\ UNCHANGED vars

Next ==
    \/ /\ input' = input
       /\ (Step \/ Finish)
    \/ Terminated

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Invariants                                                              *)
(***************************************************************************)
TypeOK ==
    /\ pos \in 1..(Len(input) + 1)
    /\ st  \in StateSet
    /\ res \in {"run", "ok", "fault"}
    /\ nm  \in Seq(Chars)
    /\ out \in Seq(Chars)

\* MAX_STRING is respected by every buffer. Output and name buffers never exceed it.
BoundRespected ==
    /\ Len(out) <= MaxStr
    /\ Len(nm)  <= MaxStr

\* The name buffer is non-empty only inside Name, and Name always has at least one char
\* (Open,c -> Name(c) at template.rs:31; so "{}" can never produce an empty name).
NameWellFormed ==
    /\ (nm /= <<>>) => (st = "Name")
    /\ (st = "Name") => (nm /= <<>>)

\* Unbound names, unescaped braces, nested braces, unterminated templates, and bound
\* overflow all fault. Clean successes produce exactly the reference output.
\* Derived from the reference: the machine succeeds iff Ref succeeds and the output
\* fits MaxStr.
ResultMatchesReference ==
    LET e == Expected(input) IN
    /\ (res = "ok") => (e.ok /\ Len(e.out) <= MaxStr /\ out = e.out)
    /\ (res = "fault") => ~(e.ok /\ Len(e.out) <= MaxStr)

============================================================================
