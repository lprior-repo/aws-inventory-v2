---- MODULE SqlPolicyLexer ----
EXTENDS Naturals, Sequences

CONSTANTS Mode

MaxLen == 4

Alphabet == {"sq", "dq", "bs", "dol", "dash", "slash", "star", "nl", "semi",
             "sp", "amp", "dig", "oth", "a", "b", "e", "q", "U", "K"}

Ws == {"sp", "nl"}
Alnum == {"a", "b", "e", "q", "U", "K", "dig"}
IdentCh == Alnum \cup {"dol"}
Alpha == {"a", "b", "e", "q", "U", "K"}
States == {"Normal", "Single", "Escape", "Double", "Dollar",
           "LineComment", "BlockComment"}
ErrSet == {"", "multi", "unicode", "control"}

RECURSIVE RunEnd(_, _, _), FirstAt(_, _, _), Collapse(_)

RunEnd(s, S, j) == IF j > Len(s) THEN j - 1
                   ELSE IF s[j] \in S THEN RunEnd(s, S, j + 1)
                   ELSE j - 1

FirstAt(s, sym, j) == IF j > Len(s) THEN 0
                      ELSE IF s[j] = sym THEN j
                      ELSE FirstAt(s, sym, j + 1)

Collapse(t) == IF Len(t) = 0 THEN <<>>
               ELSE IF t[1] = "dq" THEN <<"dq">> \o Collapse(SubSeq(t, 3, Len(t)))
               ELSE <<t[1]>> \o Collapse(SubSeq(t, 2, Len(t)))

StartsAt(s, i, d) == IF Len(d) = 0 THEN FALSE
                     ELSE IF i + Len(d) - 1 > Len(s) THEN FALSE
                     ELSE SubSeq(s, i, i + Len(d) - 1) = d

TokenStart(s, i) == IF i = 1 THEN TRUE
                    ELSE s[i - 1] \notin (Alnum \cup {"dol"})

DollarDelim(s, i) ==
  LET j == FirstAt(s, "dol", i + 1)
  IN IF j = 0 THEN <<>>
     ELSE LET tag == SubSeq(s, i + 1, j - 1)
          IN IF Len(tag) > 0
             THEN (IF tag[1] = "dig" THEN <<>>
                   ELSE IF \A k \in 1..Len(tag) : tag[k] \in Alnum
                        THEN SubSeq(s, i, j)
                        ELSE <<>>)
             ELSE SubSeq(s, i, j)

IsControlName(name) == name = <<"K">>

InitLx == [st |-> "Normal", ds |-> 0, dl |-> <<>>, dp |-> 0,
           sk |-> 0, en |-> FALSE, er |-> ""]

ReservedIdent(lx, s, i) ==
  IF ~TokenStart(s, i) THEN lx
  ELSE IF StartsAt(s, i, <<"U", "amp", "dq">>)
       THEN [lx EXCEPT !.er = "unicode"]
  ELSE IF SubSeq(s, i, RunEnd(s, IdentCh, i)) = <<"K">>
       THEN [lx EXCEPT !.er = "control"]
  ELSE lx

LexNormal(lx, s, i, b, nx) ==
  IF b \in Ws THEN lx
  ELSE IF b = "dash" /\ nx = "dash"
       THEN [lx EXCEPT !.st = "LineComment", !.sk = 1]
  ELSE IF b = "slash" /\ nx = "star"
       THEN [lx EXCEPT !.st = "BlockComment", !.dp = 1, !.sk = 1]
  ELSE IF lx.en
       THEN [lx EXCEPT !.er = "multi"]
  ELSE IF b = "semi"
       THEN [lx EXCEPT !.en = TRUE]
  ELSE IF b = "sq"
       THEN [lx EXCEPT !.st = "Single"]
  ELSE IF b = "dq"
       THEN [lx EXCEPT !.st = "Double", !.ds = i + 1]
  ELSE IF b = "e" /\ nx = "sq" /\ TokenStart(s, i)
       THEN [lx EXCEPT !.st = "Escape", !.sk = 1]
  ELSE IF b = "dol" /\ TokenStart(s, i) /\ DollarDelim(s, i) # <<>>
       THEN [lx EXCEPT !.st = "Dollar", !.dl = DollarDelim(s, i),
                        !.sk = Len(DollarDelim(s, i)) - 1]
  ELSE IF b = "dol" /\ TokenStart(s, i)
       THEN lx
  ELSE ReservedIdent(lx, s, i)

Comment(lx, b, nx) ==
  IF b = "star" /\ nx = "slash"
  THEN IF lx.dp = 1
       THEN [lx EXCEPT !.st = "Normal", !.dp = 0, !.sk = 1]
       ELSE [lx EXCEPT !.dp = @ - 1, !.sk = 1]
  ELSE IF b = "slash" /\ nx = "star"
       THEN [lx EXCEPT !.dp = @ + 1, !.sk = 1]
       ELSE lx

CloseQuote(lx, nx) ==
  IF nx = "sq" THEN [lx EXCEPT !.sk = 1]
  ELSE [lx EXCEPT !.st = "Normal"]

CloseIdent(lx, s, i, nx) ==
  IF nx = "dq" THEN [lx EXCEPT !.sk = 1]
  ELSE IF IsControlName(Collapse(SubSeq(s, lx.ds, i - 1)))
       THEN [lx EXCEPT !.er = "control"]
       ELSE [lx EXCEPT !.st = "Normal", !.ds = 0]

Step(lx, s, i) ==
  IF lx.sk > 0
  THEN [lx EXCEPT !.sk = @ - 1]
  ELSE LET b == s[i]
           nx == IF i + 1 <= Len(s) THEN s[i + 1] ELSE "none"
       IN IF lx.st = "Normal" THEN LexNormal(lx, s, i, b, nx)
          ELSE IF lx.st = "LineComment"
               THEN IF b = "nl" THEN [lx EXCEPT !.st = "Normal"] ELSE lx
          ELSE IF lx.st = "BlockComment"
               THEN Comment(lx, b, nx)
          ELSE IF lx.st \in {"Single", "Escape"} /\ b = "sq"
               THEN CloseQuote(lx, nx)
          ELSE IF lx.st = "Escape" /\ b = "bs"
               THEN [lx EXCEPT !.sk = 1]
          ELSE IF lx.st = "Double" /\ b = "dq"
               THEN CloseIdent(lx, s, i, nx)
          ELSE IF lx.st = "Dollar" /\ b = "dol" /\ StartsAt(s, i, lx.dl)
               THEN [lx EXCEPT !.st = "Normal", !.dl = <<>>, !.ds = 0,
                                !.sk = Len(lx.dl) - 1]
          ELSE lx

NextIs(s, i, c) == IF i + 1 > Len(s) THEN FALSE ELSE s[i + 1] = c

PrefixCand(l, s, i) ==
  IF l.sk # 0 THEN FALSE
  ELSE IF l.st # "Normal" THEN FALSE
  ELSE IF s[i] \in Ws THEN FALSE
  ELSE IF s[i] = "dash" /\ NextIs(s, i, "dash") THEN FALSE
  ELSE IF s[i] = "slash" /\ NextIs(s, i, "star") THEN FALSE
  ELSE TRUE

KeywordOK(s, i) == SubSeq(s, i, RunEnd(s, Alpha, i)) = <<"q">>

AllWords == {<<>>} \cup UNION {[1 .. n -> Alphabet] : n \in 1 .. MaxLen}

ExhaustiveCases == {[word |-> w, want |-> "any"] : w \in AllWords}

OracleCases == {
  [word |-> <<"q","sp","sq","semi","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","sq","a","sq","sq","semi","a","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","semi","a","dq">>, want |-> "ok"],
  [word |-> <<"q","sp","dol","dol","a","sq","semi","a","dol","dol">>, want |-> "ok"],
  [word |-> <<"q","sp","dol","b","dol","a","semi","dol","dol","a","dol","b","dol">>, want |-> "ok"],
  [word |-> <<"q","sp","e","sq","a","bs","sq","semi","a","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","e","sq","a","bs","bs","sq","semi","sp","dash","dash","sp","a">>, want |-> "ok"],
  [word |-> <<"slash","star","sp","a","sp","slash","star","sp","a","sp","semi","sp","star","slash","sp","a","sp","a","sp","star","slash","sp","q","sp","dig","semi","sp","dash","dash","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","a","oth","dig","oth","dig","oth","semi">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","slash","star","sp","semi","sp","star","slash","semi","sp","slash","star","sp","a","sp","star","slash">>, want |-> "ok"],
  [word |-> <<"q","sp","a","dol","dol">>, want |-> "ok"],
  [word |-> <<"q","sp","a","dol","dol","semi","sp","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","dig">>, want |-> "ok"],
  [word |-> <<"q","sp","a","sp","a","sp","oth","q","sp","dig","oth","sp","q","sp","oth","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","oth","dig","oth">>, want |-> "ok"],
  [word |-> <<"q","sp","a">>, want |-> "ok"],
  [word |-> <<"a","sp","a","sp","a","sp","q","sp","oth","dig","oth">>, want |-> "prefix"],
  [word |-> <<"a","sp","dig">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","sp","a","sp","a","sp","sq","a","sq">>, want |-> "prefix"],
  [word |-> <<"a","sp","dol","dol","a","sp","a","dol","dol">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","oth","a","oth">>, want |-> "prefix"],
  [word |-> <<"q","sp","dig","semi","sp","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","sq","a","bs","sq","semi","sp","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","dig","semi","sp","slash","star","sp","a","sp","star","slash","sp","a","sp","a","sp","a">>, want |-> "multi"],
  [word |-> <<"q","sp","dig","semi","sp","dash","dash","sp","a","nl","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","dol","dol","semi","dol","dol","semi","sp","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","dig","semi","semi">>, want |-> "multi"],
  [word |-> <<"q","sp","dol","b","dol","a">>, want |-> "unterminated"],
  [word |-> <<"q","sp","e","sq","a","bs","sq">>, want |-> "unterminated"],
  [word |-> <<"q","sp","slash","star","sp","a">>, want |-> "unterminated"],
  [word |-> <<"q","sp","dq","a">>, want |-> "unterminated"],
  [word |-> <<>>, want |-> "size"],
  [word |-> <<"q","sp","K","oth","dig","dig","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","oth","K","oth","dig","dig","oth">>, want |-> "control"],
  [word |-> <<"q","sp","K","oth","oth">>, want |-> "control"],
  [word |-> <<"q","sp","K","oth","a","oth","oth","oth">>, want |-> "control"],
  [word |-> <<"q","sp","K","oth","dig","dig","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","sp","a","sp","oth","q","sp","K","oth","dig","dig","oth","oth","sp","q","sp","oth","sp","a","sp","a">>, want |-> "control"],
  [word |-> <<"q","sp","sq","K","oth","dig","dig","oth","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","e","sq","K","oth","dig","dig","oth","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","dol","dol","K","oth","dig","dig","oth","dol","dol">>, want |-> "ok"],
  [word |-> <<"q","sp","dol","b","dol","K","oth","dig","dig","oth","dol","b","dol">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","dash","dash","sp","K","oth","dig","dig","oth">>, want |-> "ok"],
  [word |-> <<"q","sp","slash","star","sp","K","oth","dig","dig","oth","sp","star","slash","sp","dig">>, want |-> "ok"],
  [word |-> <<"q","sp","a","oth","sp","a","oth","sp","a","K","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","dq","K","dq","oth","dig","dig","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","dig","dig","oth">>, want |-> "control"],
  [word |-> <<"q","sp","dq","K","dq","oth","a","oth","oth","oth">>, want |-> "control"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","K","dq">>, want |-> "control"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","a","dq">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","K","dq">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","a","dq">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","a","sp","dq","K","dq","dq","a","dq">>, want |-> "ok"],
  [word |-> <<"q","sp","a","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","dq","a","dq","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","U","amp","dq","a","bs","dig","dig","dig","dig","a","dq","oth","dig","dig","oth">>, want |-> "unicode"],
  [word |-> <<"q","sp","U","amp","dq","a","bs","dig","dig","dig","dig","a","dq","sp","a","sp","a">>, want |-> "unicode"],
  [word |-> <<"q","sp","U","amp","dq","a","oth","dig","dig","dig","dig","a","dq","oth","dig","dig","oth","sp","a","sp","sq","oth","sq">>, want |-> "unicode"],
  [word |-> <<"q","sp","U","amp","sq","K","semi","sp","bs","dig","dig","dig","dig","sq","sq","K","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","U","amp","sq","K","semi","sp","bs","dig","dig","dig","dig","sq","sp","a","sp","sq","oth","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","U","sp","amp","sp","dq","a","dq","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"sp">>, want |-> "missing"],
  [word |-> <<"dash","dash","sp","a","sp","a">>, want |-> "missing"],
  [word |-> <<"slash","star","sp","a","sp","star","slash">>, want |-> "missing"],
  [word |-> <<"slash","star","sp","a">>, want |-> "missing"],
  [word |-> <<"q","sp","dq","a","dq","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","K","oth","sq","q","sp","K","oth","dig","dig","oth","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","oth","K","oth","sq","q","sp","dig","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "control"],
  [word |-> <<"q","sp","dq","K","dq","oth","sq","q","sp","dig","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "control"],
  [word |-> <<"q","sp","dq","K","dq","oth","sq","q","sp","dig","sq","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","oth","K","oth","sq","a","sq","oth","sp","sq","q","sp","dig","sq","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","sq","q","sp","dig","sq","oth">>, want |-> "control"],
  [word |-> <<"q","sp","K","oth","sq","a","sq","oth","sp","sq","q","sp","dig","sq","oth">>, want |-> "control"],
  [word |-> <<"q","sp","sq","K","sq","oth","sp","e","sq","K","sq","oth","sp","dol","dol","K","dol","dol">>, want |-> "ok"],
  [word |-> <<"q","sp","dig","sp","slash","star","sp","K","oth","sq","q","sp","dig","sq","oth","sp","star","slash">>, want |-> "ok"],
  [word |-> <<"q","sp","a","oth","sp","a","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","a","oth","sq","a","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "ok"],
  [word |-> <<"q","sp","K","oth","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","oth">>, want |-> "control"],
  [word |-> <<"q","sp","sq","K","sq","oth","sp","dol","dol","K","dol","dol">>, want |-> "ok"],
  [word |-> <<"q","sp","a","oth","sp","a","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","q","sp","dig">>, want |-> "ok"],
  [word |-> <<"a","sp","a","sp","a","sp","a","oth","dig">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","sp","a">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","sp","a","oth","a","sp","a","oth">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","oth","oth">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","sp","a","sp","a","sp","a","sp","a">>, want |-> "prefix"],
  [word |-> <<"a","sp","a">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","sp","sq","a","sq","sp","a","sp","a">>, want |-> "prefix"],
  [word |-> <<"a","sp","q","sp","a","sp","a","sp","a","sp","a">>, want |-> "prefix"],
  [word |-> <<"a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a">>, want |-> "prefix"],
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","a","oth","oth","oth">>, want |-> "control"],
  [word |-> <<"q","sp","a","oth","sq","a","sq","oth","sp","dig","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "ok"],
  [word |-> <<"q","sp","a","oth","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "ok"]
}

WitnessCases == {[word |-> <<"q","sp","dig","e","sq","bs","sq","sq","sp",
                             "K","oth","dig","dig","oth","sp","dash","dash","sq">>,
                   want |-> "control"]}

Cases == IF Mode = 1 THEN ExhaustiveCases
         ELSE IF Mode = 2 THEN OracleCases
         ELSE WitnessCases

VARIABLES inp, want, phase, pos, pl, lx, result

vars == <<inp, want, phase, pos, pl, lx, result>>

Init ==
  /\ \E c \in Cases : inp = c.word /\ want = c.want
  /\ phase = IF Len(inp) = 0 THEN "done" ELSE "prefix"
  /\ result = IF Len(inp) = 0 THEN "size" ELSE ""
  /\ pos = 0
  /\ pl = InitLx
  /\ lx = InitLx

PrefixAdvance ==
  /\ phase = "prefix" /\ pos < Len(inp)
  /\ ~PrefixCand(pl, inp, pos + 1)
  /\ Step(pl, inp, pos + 1).er = ""
  /\ pl' = Step(pl, inp, pos + 1)
  /\ pos' = pos + 1
  /\ UNCHANGED <<inp, want, phase, lx, result>>

PrefixDecide ==
  /\ phase = "prefix" /\ pos < Len(inp)
  /\ (PrefixCand(pl, inp, pos + 1) \/ Step(pl, inp, pos + 1).er # "")
  /\ IF KeywordOK(inp, pos + 1)
     THEN /\ phase' = "main" /\ pos' = 0 /\ result' = result
     ELSE /\ phase' = "done" /\ result' = "prefix" /\ pos' = pos
  /\ UNCHANGED <<inp, want, pl, lx>>

PrefixMissing ==
  /\ phase = "prefix" /\ pos = Len(inp)
  /\ phase' = "done" /\ result' = "missing"
  /\ UNCHANGED <<inp, want, pos, pl, lx>>

MainStepOK ==
  /\ phase = "main" /\ pos < Len(inp)
  /\ Step(lx, inp, pos + 1).er = ""
  /\ lx' = Step(lx, inp, pos + 1)
  /\ pos' = pos + 1
  /\ UNCHANGED <<inp, want, phase, pl, result>>

MainStepErr ==
  /\ phase = "main" /\ pos < Len(inp)
  /\ Step(lx, inp, pos + 1).er # ""
  /\ lx' = Step(lx, inp, pos + 1)
  /\ result' = Step(lx, inp, pos + 1).er
  /\ pos' = pos + 1
  /\ phase' = "done"
  /\ UNCHANGED <<inp, want, pl>>

MainFinish ==
  /\ phase = "main" /\ pos = Len(inp)
  /\ result' = IF lx.st \in {"Normal", "LineComment"} THEN "ok" ELSE "unterminated"
  /\ phase' = "done"
  /\ UNCHANGED <<inp, want, pos, pl, lx>>

DoneStep == phase = "done" /\ UNCHANGED vars

Next == PrefixAdvance \/ PrefixDecide \/ PrefixMissing
        \/ MainStepOK \/ MainStepErr \/ MainFinish \/ DoneStep

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
  /\ phase \in {"prefix", "main", "done"}
  /\ pos \in Nat
  /\ result \in {"", "ok", "multi", "prefix", "missing", "unterminated",
                 "control", "unicode", "size"}
  /\ pl.st \in States /\ lx.st \in States
  /\ pl.sk \in Nat /\ lx.sk \in Nat
  /\ pl.dp \in Nat /\ lx.dp \in Nat
  /\ pl.ds \in Nat /\ lx.ds \in Nat
  /\ pl.en \in BOOLEAN /\ lx.en \in BOOLEAN
  /\ pl.er \in ErrSet /\ lx.er \in ErrSet

Current == IF phase = "prefix" THEN pl ELSE lx

DepthOK ==
  /\ (Current.st = "BlockComment") => (Current.dp >= 1)
  /\ (Current.st # "BlockComment") => (Current.dp = 0)
  /\ Current.dp <= Len(inp)

SkipOK ==
  (phase # "done") => ((Current.sk <= Len(inp) - pos)
                       \/ (Current.st = "Escape" /\ Current.sk = 1 /\ pos = Len(inp)))

DollarOK ==
  /\ (Current.st = "Dollar") => (Len(Current.dl) >= 2)
  /\ (Current.st # "Dollar") => (Len(Current.dl) = 0)
  /\ Len(Current.dl) <= Len(inp)

SemiOK ==
  (lx.en /\ lx.er = "") => (lx.st \in {"Normal", "LineComment", "BlockComment"})

ResultOK == (phase = "done" /\ result = "ok") => (lx.st \in {"Normal", "LineComment"})

OracleOK == (phase = "done") => (want = "any" \/ result = want)

SemiOnlyFromNormal == [][ (~lx.en /\ lx'.en) => lx.st = "Normal" ]_vars

Termination == <>(phase = "done")

=============================================================================
