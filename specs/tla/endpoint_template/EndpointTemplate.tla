---- MODULE EndpointTemplate ----
EXTENDS Naturals, Sequences, TLC

CONSTANTS
    MaxLen,
    MaxStr

ASSUME MaxLen \in Nat /\ MaxStr \in Nat

Alphabet == {"{", "}", "a", "o", "k", "#"}
Chars    == Alphabet \cup {"x", "y"}
Inputs   == UNION { [1..n -> Alphabet] : n \in 0..MaxLen }

StateSet == {"Text", "Open", "Name", "Close"}

Ok(v) == [ok |-> TRUE,  v |-> v]
Bad   == [ok |-> FALSE, v |-> <<>>]

HasHash(nm) == \E i \in 1..Len(nm) : nm[i] = "#"

Min(S) == CHOOSE x \in S : \A y \in S : x <= y

Lookup(nm) ==
    LET p    == IF HasHash(nm) THEN Min({i \in 1..Len(nm) : nm[i] = "#"}) ELSE 0
        base == IF p = 0 THEN nm ELSE SubSeq(nm, 1, p - 1)
    IN  IF p = 0
        THEN IF base = <<"a">> THEN Ok(<<"x">>) ELSE Bad
        ELSE IF base = <<"o">> /\ SubSeq(nm, p + 1, Len(nm)) = <<"k">>
             THEN Ok(<<"y">>)
             ELSE Bad

RFail == [ok |-> FALSE, out |-> <<>>]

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
                   THEN RFail
                   ELSE IF s[i + 1] = "{"
                        THEN Ref(s, i + 2, 0, o \o <<"{">>)
                        ELSE IF s[i + 1] = "}"
                             THEN RFail
                             ELSE Ref(s, i + 2, i + 1, o)
              ELSE IF s[i] = "}"
                   THEN IF i < Len(s)
                        THEN IF s[i + 1] = "}"
                             THEN Ref(s, i + 2, 0, o \o <<"}">>)
                             ELSE RFail
                        ELSE RFail
                   ELSE Ref(s, i + 1, 0, o \o <<s[i]>>)
    ELSE IF i > Len(s)
         THEN RFail
         ELSE IF s[i] = "}"
              THEN LET r == RefLookup(SubSeq(s, ns, i - 1)) IN
                   IF r.ok THEN Ref(s, i + 1, 0, o \o r.v) ELSE RFail
              ELSE IF s[i] = "{"
                   THEN RFail
                   ELSE Ref(s, i + 1, ns, o)

Expected(s) == Ref(s, 1, 0, <<>>)

VARIABLES input, pos, st, nm, out, res

vars == <<input, pos, st, nm, out, res>>

Init ==
    /\ input \in Inputs
    /\ pos = 1
    /\ st  = "Text"
    /\ nm  = <<>>
    /\ out = <<>>
    /\ res = "run"

Adv(ns, nnm, o) ==
    /\ pos' = pos + 1
    /\ st'  = ns
    /\ nm'  = nnm
    /\ out' = o
    /\ res' = "run"

Fail ==
    /\ res' = "fault"
    /\ UNCHANGED <<pos, st, nm, out>>

EmitChar(c, ns) ==
    IF Len(out) + 1 > MaxStr
    THEN Fail
    ELSE Adv(ns, nm, out \o <<c>>)

Subst ==
    LET r == Lookup(nm) IN
    IF ~r.ok THEN Fail
    ELSE IF Len(out) + Len(r.v) > MaxStr THEN Fail
    ELSE Adv("Text", <<>>, out \o r.v)

NameChar(c) ==
    IF Len(nm) + 1 > MaxStr
    THEN Fail
    ELSE /\ pos' = pos + 1
         /\ nm'  = nm \o <<c>>
         /\ st'  = st
         /\ out' = out
         /\ res' = "run"

Step ==
    /\ res = "run"
    /\ pos <= Len(input)
    /\ LET c == input[pos] IN
       \/ (st = "Text" /\ c = "{"
            /\ Adv("Open", nm, out))
       \/ (st = "Text" /\ c = "}"
            /\ Adv("Close", nm, out))
       \/ (st = "Text" /\ c \notin {"{", "}"}
            /\ EmitChar(c, "Text"))
       \/ (st = "Open" /\ c = "{"
            /\ EmitChar("{", "Text"))
       \/ (st = "Open" /\ c = "}"
            /\ Fail)
       \/ (st = "Open" /\ c \notin {"{", "}"}
            /\ Adv("Name", <<c>>, out))
       \/ (st = "Close" /\ c = "}"
            /\ EmitChar("}", "Text"))
       \/ (st = "Close" /\ c /= "}"
            /\ Fail)
       \/ (st = "Name" /\ c = "}"
            /\ Subst)
       \/ (st = "Name" /\ c = "{"
            /\ Fail)
       \/ (st = "Name" /\ c \notin {"{", "}"}
            /\ NameChar(c))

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

TypeOK ==
    /\ pos \in 1..(Len(input) + 1)
    /\ st  \in StateSet
    /\ res \in {"run", "ok", "fault"}
    /\ nm  \in Seq(Chars)
    /\ out \in Seq(Chars)

BoundRespected ==
    /\ Len(out) <= MaxStr
    /\ Len(nm)  <= MaxStr

NameWellFormed ==
    /\ (nm /= <<>>) => (st = "Name")
    /\ (st = "Name") => (nm /= <<>>)

ResultMatchesReference ==
    LET e == Expected(input) IN
    /\ (res = "ok") => (e.ok /\ Len(e.out) <= MaxStr /\ out = e.out)
    /\ (res = "fault") => ~(e.ok /\ Len(e.out) <= MaxStr)

============================================================================
