---- MODULE SqlPolicyLexer ----
(***************************************************************************
Model of crates/engine/src/sql/policy.rs:

  validate(sql)  =  validate_query_prefix(sql)  then  lexer fold over bytes
  Lexer.step(sql, index, byte) = Step(lx, sql, i)  (1-based i here)

The input is an abstract symbol sequence (see Alphabet). One symbol stands
for one byte or for one token class (see README.md for the mapping).

Mode (CONSTANT):
  1 = exhaustive: every sequence of length 0..MaxLen; checks invariants only
  2 = oracle: inputs transcribed from crates/engine/tests/sql_policy.rs with
      the outcome that test asserts (the Rust code must agree)
  3 = witness: E-string after a digit (PostgreSQL <= 14 tokenization);
      expected outcome is the one a correct lexer must give
***************************************************************************)
EXTENDS Naturals, Sequences

CONSTANTS Mode

MaxLen == 4

\* sq ' | dq " | bs \ | dol $ | dash - | slash / | star * | nl newline
\* semi ; | sp space | amp & | dig digit | oth any other punctuation
\* a / b plain letters (b is the tag name used in Mode 2; see README on tags)
\* e e or E | q any allowed first keyword (SELECT, WITH, VALUES, EXPLAIN,
\* TABLE, SHOW); KeywordOK accepts only q | U u or U (lexer treats both alike)
\* K a denylisted identifier (e.g. pg_advisory_lock), any case
Alphabet == {"sq", "dq", "bs", "dol", "dash", "slash", "star", "nl", "semi",
             "sp", "amp", "dig", "oth", "a", "b", "e", "q", "U", "K"}

Ws == {"sp", "nl"}                              \* policy.rs:127 (is_ascii_whitespace)
Alnum == {"a", "b", "e", "q", "U", "K", "dig"}  \* ASCII alnum (no '_' in alphabet)
IdentCh == Alnum \cup {"dol"}                   \* policy.rs:181 identifier run
Alpha == {"a", "b", "e", "q", "U", "K"}         \* keyword run, policy.rs:330
States == {"Normal", "Single", "Escape", "Double", "Dollar",
           "LineComment", "BlockComment"}
ErrSet == {"", "multi", "unicode", "control"}

\* ---------------------------------------------------------------- helpers

RECURSIVE RunEnd(_, _, _), FirstAt(_, _, _), Collapse(_)

\* last index of the maximal run of symbols in S starting at j (j-1 if empty)
RunEnd(s, S, j) == IF j > Len(s) THEN j - 1
                   ELSE IF s[j] \in S THEN RunEnd(s, S, j + 1)
                   ELSE j - 1

\* first index >= j holding sym, or 0
FirstAt(s, sym, j) == IF j > Len(s) THEN 0
                      ELSE IF s[j] = sym THEN j
                      ELSE FirstAt(s, sym, j + 1)

\* quoted_bytes (policy.rs:190-199): "" collapses to one "
Collapse(t) == IF Len(t) = 0 THEN <<>>
               ELSE IF t[1] = "dq" THEN <<"dq">> \o Collapse(SubSeq(t, 3, Len(t)))
               ELSE <<t[1]>> \o Collapse(SubSeq(t, 2, Len(t)))

\* Rust: sql.get(index..).starts_with(d)  (policy.rs:68, 174-176)
StartsAt(s, i, d) == IF Len(d) = 0 THEN FALSE
                     ELSE IF i + Len(d) - 1 > Len(s) THEN FALSE
                     ELSE SubSeq(s, i, i + Len(d) - 1) = d

\* token_start (policy.rs:281-288): previous byte is not alnum, '_' or '$'
TokenStart(s, i) == IF i = 1 THEN TRUE
                    ELSE s[i - 1] \notin (Alnum \cup {"dol"})

\* dollar_delimiter (policy.rs:290-302). <<>> models None.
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

\* reject_control_name (policy.rs:235-279) reduced to the one abstract name K
IsControlName(name) == name = <<"K">>

\* ---------------------------------------------------------------- lexer

\* canonical record: dp only in BlockComment, ds only in Double, dl only in Dollar
InitLx == [st |-> "Normal", ds |-> 0, dl |-> <<>>, dp |-> 0,
           sk |-> 0, en |-> FALSE, er |-> ""]

\* reject_control_identifier (policy.rs:165-188)
ReservedIdent(lx, s, i) ==
  IF ~TokenStart(s, i) THEN lx                                    \* :166-168
  ELSE IF StartsAt(s, i, <<"U", "amp", "dq">>)                    \* :172-176
       THEN [lx EXCEPT !.er = "unicode"]
  ELSE IF SubSeq(s, i, RunEnd(s, IdentCh, i)) = <<"K">>           \* :177-187
       THEN [lx EXCEPT !.er = "control"]
  ELSE lx

\* lex_normal (policy.rs:120-162)
LexNormal(lx, s, i, b, nx) ==
  IF b \in Ws THEN lx                                             \* :127-129
  ELSE IF b = "dash" /\ nx = "dash"                               \* :130-134
       THEN [lx EXCEPT !.st = "LineComment", !.sk = 1]
  ELSE IF b = "slash" /\ nx = "star"                              \* :135-139
       THEN [lx EXCEPT !.st = "BlockComment", !.dp = 1, !.sk = 1]
  ELSE IF lx.en                                                   \* :140-144
       THEN [lx EXCEPT !.er = "multi"]
  ELSE IF b = "semi"                                              \* :146
       THEN [lx EXCEPT !.en = TRUE]
  ELSE IF b = "sq"                                                \* :147
       THEN [lx EXCEPT !.st = "Single"]
  ELSE IF b = "dq"                                                \* :148
       THEN [lx EXCEPT !.st = "Double", !.ds = i + 1]
  ELSE IF b = "e" /\ nx = "sq" /\ TokenStart(s, i)                \* :149-152
       THEN [lx EXCEPT !.st = "Escape", !.sk = 1]
  ELSE IF b = "dol" /\ TokenStart(s, i) /\ DollarDelim(s, i) # <<>>   \* :153-158
       THEN [lx EXCEPT !.st = "Dollar", !.dl = DollarDelim(s, i),
                        !.sk = Len(DollarDelim(s, i)) - 1]
  ELSE IF b = "dol" /\ TokenStart(s, i)                           \* :153, guard true, no delimiter
       THEN lx
  ELSE ReservedIdent(lx, s, i)                                    \* :159

\* policy.rs:79-91
Comment(lx, b, nx) ==
  IF b = "star" /\ nx = "slash"                                   \* :80
  THEN IF lx.dp = 1                                               \* :81
       THEN [lx EXCEPT !.st = "Normal", !.dp = 0, !.sk = 1]       \* :82, :86
       ELSE [lx EXCEPT !.dp = @ - 1, !.sk = 1]                    \* :84, :86
  ELSE IF b = "slash" /\ nx = "star"                              \* :87
       THEN [lx EXCEPT !.dp = @ + 1, !.sk = 1]                    \* :88-89
       ELSE lx

\* policy.rs:93-99
CloseQuote(lx, nx) ==
  IF nx = "sq" THEN [lx EXCEPT !.sk = 1]                          \* :94-95
  ELSE [lx EXCEPT !.st = "Normal"]                                \* :97

\* policy.rs:101-118
CloseIdent(lx, s, i, nx) ==
  IF nx = "dq" THEN [lx EXCEPT !.sk = 1]                          \* :108-110
  ELSE IF IsControlName(Collapse(SubSeq(s, lx.ds, i - 1)))        \* :112-115
       THEN [lx EXCEPT !.er = "control"]
       ELSE [lx EXCEPT !.st = "Normal", !.ds = 0]                 \* :116

\* Lexer.step (policy.rs:46-77)
Step(lx, s, i) ==
  IF lx.sk > 0
  THEN [lx EXCEPT !.sk = @ - 1]                                   \* policy.rs:47-50
  ELSE LET b == s[i]
           nx == IF i + 1 <= Len(s) THEN s[i + 1] ELSE "none"
       IN IF lx.st = "Normal" THEN LexNormal(lx, s, i, b, nx)     \* :53
          ELSE IF lx.st = "LineComment"                           \* :54-56
               THEN IF b = "nl" THEN [lx EXCEPT !.st = "Normal"] ELSE lx
          ELSE IF lx.st = "BlockComment"                          \* :57
               THEN Comment(lx, b, nx)
          ELSE IF lx.st \in {"Single", "Escape"} /\ b = "sq"      \* :58-60
               THEN CloseQuote(lx, nx)
          ELSE IF lx.st = "Escape" /\ b = "bs"                    \* :61
               THEN [lx EXCEPT !.sk = 1]
          ELSE IF lx.st = "Double" /\ b = "dq"                    \* :62-64
               THEN CloseIdent(lx, s, i, nx)
          ELSE IF lx.st = "Dollar" /\ b = "dol" /\ StartsAt(s, i, lx.dl)  \* :65-73
               THEN [lx EXCEPT !.st = "Normal", !.dl = <<>>, !.ds = 0,
                                !.sk = Len(lx.dl) - 1]
          ELSE lx                                                 \* :74 no-op

\* ---------------------------------------------------------------- prefix

NextIs(s, i, c) == IF i + 1 > Len(s) THEN FALSE ELSE s[i + 1] = c

\* validate_query_prefix find_map predicate (policy.rs:310-323)
PrefixCand(l, s, i) ==
  IF l.sk # 0 THEN FALSE
  ELSE IF l.st # "Normal" THEN FALSE
  ELSE IF s[i] \in Ws THEN FALSE
  ELSE IF s[i] = "dash" /\ NextIs(s, i, "dash") THEN FALSE
  ELSE IF s[i] = "slash" /\ NextIs(s, i, "star") THEN FALSE
  ELSE TRUE

\* policy.rs:327-339: maximal ASCII-alpha run must be exactly SELECT
KeywordOK(s, i) == SubSeq(s, i, RunEnd(s, Alpha, i)) = <<"q">>

\* ---------------------------------------------------------------- inputs

AllWords == {<<>>} \cup UNION {[1 .. n -> Alphabet] : n \in 1 .. MaxLen}

ExhaustiveCases == {[word |-> w, want |-> "any"] : w \in AllWords}

\* crates/engine/tests/sql_policy.rs, transcribed. Letters are collapsed to one
\* symbol per identifier word (see README). Tags use "b" so that $tag$ does
\* not match a different tag.
OracleCases == {
  \* given_postgres_quotes_when_validating_then_semicolons_remain_data (l.6-22)
  [word |-> <<"q","sp","sq","semi","sq">>, want |-> "ok"],                       \* "SELECT ';'"
  [word |-> <<"q","sp","sq","a","sq","sq","semi","a","sq">>, want |-> "ok"],     \* "SELECT 'a'';b'"
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","semi","a","dq">>, want |-> "ok"],  \* SELECT 1 AS "a"";b"
  [word |-> <<"q","sp","dol","dol","a","sq","semi","a","dol","dol">>, want |-> "ok"],             \* $$a';b$$
  [word |-> <<"q","sp","dol","b","dol","a","semi","dol","dol","a","dol","b","dol">>, want |-> "ok"], \* $tag$a;$$b$tag$
  [word |-> <<"q","sp","e","sq","a","bs","sq","semi","a","sq">>, want |-> "ok"],  \* E'a\';b'
  [word |-> <<"q","sp","e","sq","a","bs","bs","sq","semi","sp","dash","dash","sp","a">>, want |-> "ok"], \* e'a\\'; -- tail
  [word |-> <<"slash","star","sp","a","sp","slash","star","sp","a","sp","semi","sp","star","slash","sp","a","sp","a","sp","star","slash","sp","q","sp","dig","semi","sp","dash","dash","sp","a">>, want |-> "ok"], \* nested comment
  [word |-> <<"q","sp","a","oth","dig","oth","dig","oth","semi">>, want |-> "ok"], \* SELECT ARRAY[1,2];
  [word |-> <<"q","sp","dig","sp","slash","star","sp","semi","sp","star","slash","semi","sp","slash","star","sp","a","sp","star","slash">>, want |-> "ok"], \* SELECT 1 /* ; */; /* tail */
  [word |-> <<"q","sp","a","dol","dol">>, want |-> "ok"],                         \* SELECT a$$ (l.25-27)
  [word |-> <<"q","sp","a","dol","dol","semi","sp","q","sp","dig">>, want |-> "multi"], \* SELECT a$$; SELECT 1 (l.28-34)
  \* given_first_keywords (l.43-83)
  [word |-> <<"q","sp","dig">>, want |-> "ok"],
  [word |-> <<"q","sp","a","sp","a","sp","oth","q","sp","dig","oth","sp","q","sp","oth","sp","a","sp","a">>, want |-> "ok"],
  [word |-> <<"q","sp","oth","dig","oth">>, want |-> "ok"],                 \* VALUES (1)
  [word |-> <<"q","sp","a">>, want |-> "ok"],                               \* TABLE resources / SHOW x
  [word |-> <<"a","sp","a","sp","a","sp","q","sp","oth","dig","oth">>, want |-> "prefix"], \* INSERT INTO x VALUES (1)
  [word |-> <<"a","sp","dig">>, want |-> "prefix"],                          \* SELECTED 1
  [word |-> <<"a","sp","a","sp","a","sp","a","sp","sq","a","sq">>, want |-> "prefix"],     \* COPY x TO PROGRAM 'true'
  [word |-> <<"a","sp","dol","dol","a","sp","a","dol","dol">>, want |-> "prefix"],        \* DO $$BEGIN END$$
  [word |-> <<"a","sp","a","oth","a","oth">>, want |-> "prefix"],           \* PRAGMA table_info(x)
  \* given_hostile_statements (l.86-131)
  [word |-> <<"q","sp","dig","semi","sp","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","sq","a","bs","sq","semi","sp","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","dig","semi","sp","slash","star","sp","a","sp","star","slash","sp","a","sp","a","sp","a">>, want |-> "multi"],
  [word |-> <<"q","sp","dig","semi","sp","dash","dash","sp","a","nl","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","dol","dol","semi","dol","dol","semi","sp","q","sp","dig">>, want |-> "multi"],
  [word |-> <<"q","sp","dig","semi","semi">>, want |-> "multi"],
  [word |-> <<"q","sp","dol","b","dol","a">>, want |-> "unterminated"],       \* SELECT $tag$open
  [word |-> <<"q","sp","e","sq","a","bs","sq">>, want |-> "unterminated"],   \* SELECT E'open\'
  [word |-> <<"q","sp","slash","star","sp","a">>, want |-> "unterminated"],  \* SELECT /* open
  [word |-> <<"q","sp","dq","a">>, want |-> "unterminated"],                 \* SELECT "open
  [word |-> <<>>, want |-> "size"],                                          \* ""
  \* given_backend_control_identifiers (l.249-277)
  [word |-> <<"q","sp","K","oth","dig","dig","oth">>, want |-> "control"],   \* pg_advisory_xact_lock(14)
  [word |-> <<"q","sp","a","oth","K","oth","dig","dig","oth">>, want |-> "control"], \* pg_catalog.PG_ADVISORY_LOCK_SHARED(14)
  [word |-> <<"q","sp","K","oth","oth">>, want |-> "control"],               \* pg_advisory_unlock_all()
  [word |-> <<"q","sp","K","oth","a","oth","oth","oth">>, want |-> "control"],     \* pg_terminate_backend(pg_backend_pid())
  [word |-> <<"q","sp","K","oth","dig","dig","oth">>, want |-> "control"],   \* Pg_Cancel_Backend(42)
  [word |-> <<"q","sp","a","sp","a","sp","oth","q","sp","K","oth","dig","dig","oth","oth","sp","q","sp","oth","sp","a","sp","a">>, want |-> "control"], \* WITH x AS (SELECT pg_cancel_backend(42)) SELECT * FROM x
  [word |-> <<"q","sp","sq","K","oth","dig","dig","oth","sq">>, want |-> "ok"],          \* 'pg_advisory_lock(14)' (string)
  [word |-> <<"q","sp","e","sq","K","oth","dig","dig","oth","sq">>, want |-> "ok"],      \* E'pg_cancel_backend(42)'
  [word |-> <<"q","sp","dol","dol","K","oth","dig","dig","oth","dol","dol">>, want |-> "ok"], \* $$pg_terminate_backend(42)$$
  [word |-> <<"q","sp","dol","b","dol","K","oth","dig","dig","oth","dol","b","dol">>, want |-> "ok"], \* $tag$pg_advisory_xact_lock(14)$tag$
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq">>, want |-> "ok"],          \* AS "harmless_alias"
  [word |-> <<"q","sp","dig","sp","dash","dash","sp","K","oth","dig","dig","oth">>, want |-> "ok"], \* -- pg_advisory_lock(14)
  [word |-> <<"q","sp","slash","star","sp","K","oth","dig","dig","oth","sp","star","slash","sp","dig">>, want |-> "ok"], \* /* pg_terminate_backend(42) */ 1
  [word |-> <<"q","sp","a","oth","sp","a","oth","sp","a","K","sp","a","sp","a">>, want |-> "ok"], \* my_pg_cancel_backend, pg_cancel_backend_suffix, cafepg_advisory_lock FROM resources (the non-ASCII byte is an identifier char, so K is not at token start)
  \* given_quoted_control_names (l.280-309)
  [word |-> <<"q","sp","dq","K","dq","oth","dig","dig","oth">>, want |-> "control"],          \* "pg_advisory_xact_lock"(14)
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","dig","dig","oth">>, want |-> "control"], \* pg_catalog."pg_advisory_xact_lock"(14)
  [word |-> <<"q","sp","dq","K","dq","oth","a","oth","oth","oth">>, want |-> "control"],            \* "pg_terminate_backend"(pg_backend_pid())
  [word |-> <<"q","sp","dig","sp","a","sp","dq","K","dq">>, want |-> "control"],              \* AS "pg_cancel_backend"
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq">>, want |-> "ok"],                   \* AS "pg_advisory_alias"
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","a","dq">>, want |-> "ok"],     \* AS "pg_advisory""suffix"
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","K","dq">>, want |-> "ok"],     \* AS "harmless""pg_cancel_backend"
  [word |-> <<"q","sp","dig","sp","a","sp","dq","a","dq","dq","a","dq">>, want |-> "ok"],     \* AS "pg_advis""ory_lock"
  [word |-> <<"q","sp","dig","sp","a","sp","dq","K","dq","dq","a","dq">>, want |-> "ok"],     \* AS "pg_cancel_backend""suffix"
  [word |-> <<"q","sp","a","sp","a","sp","a">>, want |-> "ok"],                             \* pg_advisory_note FROM resources
  [word |-> <<"q","sp","dq","a","dq","sp","a","sp","a">>, want |-> "ok"],                    \* "pg_advisory_note" FROM resources
  \* given_unicode_identifiers (l.311-331) and given_unicode_strings (l.333-338)
  [word |-> <<"q","sp","U","amp","dq","a","bs","dig","dig","dig","dig","a","dq","oth","dig","dig","oth">>, want |-> "unicode"], \* U&"pg_\0061dvisory_xact_lock"(14)
  [word |-> <<"q","sp","U","amp","dq","a","bs","dig","dig","dig","dig","a","dq","sp","a","sp","a">>, want |-> "unicode"], \* U&"d\0061ta" FROM resources
  [word |-> <<"q","sp","U","amp","dq","a","oth","dig","dig","dig","dig","a","dq","oth","dig","dig","oth","sp","a","sp","sq","oth","sq">>, want |-> "unicode"], \* U&"pg_!0061dvisory_xact_lock"(14) UESCAPE '!'
  [word |-> <<"q","sp","U","amp","sq","K","semi","sp","bs","dig","dig","dig","dig","sq","sq","K","sq">>, want |-> "ok"],
  [word |-> <<"q","sp","U","amp","sq","K","semi","sp","bs","dig","dig","dig","dig","sq","sp","a","sp","sq","oth","sq">>, want |-> "ok"],
  \* given_spaced_unicode_prefix (l.340-345)
  [word |-> <<"q","sp","U","sp","amp","sp","dq","a","dq","sp","a","sp","a">>, want |-> "ok"],
  \* given_empty_prefixes (l.347-362)
  [word |-> <<"sp">>, want |-> "missing"],
  [word |-> <<"dash","dash","sp","a","sp","a">>, want |-> "missing"],
  [word |-> <<"slash","star","sp","a","sp","star","slash">>, want |-> "missing"],
  [word |-> <<"slash","star","sp","a">>, want |-> "missing"],
  \* given_advisory_named_columns (l.364-371)
  [word |-> <<"q","sp","dq","a","dq","sp","a">>, want |-> "ok"],
  \* given_sql_text_entry_points (l.374-402)
  [word |-> <<"q","sp","K","oth","sq","q","sp","K","oth","dig","dig","oth","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "control"], \* query_to_xml('SELECT pg_advisory_lock(14)', false, false, '')
  [word |-> <<"q","sp","a","oth","K","oth","sq","q","sp","dig","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "control"], \* pg_catalog.QUERY_TO_XMLSCHEMA(...)
  [word |-> <<"q","sp","dq","K","dq","oth","sq","q","sp","dig","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "control"], \* "query_to_xml_and_xmlschema"(...)
  [word |-> <<"q","sp","dq","K","dq","oth","sq","q","sp","dig","sq","oth">>, want |-> "control"],          \* "ts_stat"('SELECT 1')
  [word |-> <<"q","sp","a","oth","K","oth","sq","a","sq","oth","sp","sq","q","sp","dig","sq","oth">>, want |-> "control"], \* pg_catalog.ts_rewrite('a', 'SELECT 1')
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","sq","q","sp","dig","sq","oth">>, want |-> "control"],          \* public."crosstab"('SELECT 1')
  [word |-> <<"q","sp","K","oth","sq","a","sq","oth","sp","sq","q","sp","dig","sq","oth">>, want |-> "control"],          \* dblink_send_query('connection', 'SELECT 1')
  [word |-> <<"q","sp","sq","K","sq","oth","sp","e","sq","K","sq","oth","sp","dol","dol","K","dol","dol">>, want |-> "ok"], \* 'query_to_xml', E'ts_stat', $$dblink_exec$$
  [word |-> <<"q","sp","dig","sp","slash","star","sp","K","oth","sq","q","sp","dig","sq","oth","sp","star","slash">>, want |-> "ok"], \* /* query_to_xmlschema('SELECT 1') */
  [word |-> <<"q","sp","a","oth","sp","a","sp","a","sp","a">>, want |-> "ok"],   \* harmless_query_to_xml, query_to_xml_suffix FROM resources
  [word |-> <<"q","sp","a","oth","sq","a","sq","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "ok"], \* table_to_xml('resources', false, false, '')
  \* given_config_and_notification_functions (l.404-438)
  [word |-> <<"q","sp","K","oth","oth">>, want |-> "control"],                     \* set_config()
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","oth">>, want |-> "control"], \* pg_catalog."pg_notify"()
  [word |-> <<"q","sp","sq","K","sq","oth","sp","dol","dol","K","dol","dol">>, want |-> "ok"], \* 'set_config', $$pg_notify$$
  [word |-> <<"q","sp","a","oth","sp","a","sp","a","sp","a">>, want |-> "ok"],   \* set_config_suffix, harmless_pg_notify FROM resources
  \* added in review (2026-12-08): asserted Rust cases that were not transcribed.
  \* Cases that collapse to an identical abstract word (e.g. SET ROLE, DROP TABLE,
  \* LOCK TABLE, REINDEX TABLE = "a sp a sp a") are listed once.
  [word |-> <<"q","sp","q","sp","dig">>, want |-> "ok"],                          \* EXPLAIN SELECT 1
  [word |-> <<"a","sp","a","sp","a","sp","a","oth","dig">>, want |-> "prefix"],   \* UPDATE x SET n=1
  [word |-> <<"a","sp","a","sp","a">>, want |-> "prefix"],                        \* DELETE FROM x (also SET ROLE writer, DROP TABLE x, LOCK TABLE x, REINDEX TABLE x)
  [word |-> <<"a","sp","a","sp","a","oth","a","sp","a","oth">>, want |-> "prefix"], \* CREATE TABLE x(n int)
  [word |-> <<"a","sp","a","oth","oth">>, want |-> "prefix"],                     \* CALL procedure()
  [word |-> <<"a","sp","a","sp","a","sp","a","sp","a","sp","a">>, want |-> "prefix"], \* ALTER TABLE x ADD n int
  [word |-> <<"a","sp","a">>, want |-> "prefix"],                                 \* VACUUM x
  [word |-> <<"a","sp","a","sp","sq","a","sq","sp","a","sp","a">>, want |-> "prefix"], \* ATTACH DATABASE 'other' AS other
  [word |-> <<"a","sp","q","sp","a","sp","a","sp","a","sp","a">>, want |-> "prefix"], \* GRANT SELECT ON x TO reader
  [word |-> <<"a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a","sp","a">>, want |-> "prefix"], \* MERGE INTO x USING y ON false WHEN MATCHED THEN DELETE
  [word |-> <<"q","sp","a","oth","dq","K","dq","oth","a","oth","oth","oth">>, want |-> "control"], \* pg_catalog."pg_terminate_backend"(pg_backend_pid())
  [word |-> <<"q","sp","a","oth","sq","a","sq","oth","sp","dig","oth","sp","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "ok"], \* cursor_to_xml('named_cursor', 1, false, false, '')
  [word |-> <<"q","sp","a","oth","a","oth","sp","a","oth","sp","sq","sq","oth">>, want |-> "ok"] \* database_to_xml(false, false, '')
}

\* Witness: SELECT 1e'\'' pg_advisory_lock(14) --'  (see README, finding 1).
\* PostgreSQL <= 14 tokenizes "1e'" as integer 1 followed by an E-string, so
\* the K after the literal is code. The expectation "control" is the policy
\* choice if that tokenization is reachable by the grammar; README finding 1
\* explains why no executable path has been shown (the grammar may reject it).
WitnessCases == {[word |-> <<"q","sp","dig","e","sq","bs","sq","sq","sp",
                             "K","oth","dig","dig","oth","sp","dash","dash","sq">>,
                   want |-> "control"]}

Cases == IF Mode = 1 THEN ExhaustiveCases
         ELSE IF Mode = 2 THEN OracleCases
         ELSE WitnessCases

\* ---------------------------------------------------------------- spec

VARIABLES inp, want, phase, pos, pl, lx, result

vars == <<inp, want, phase, pos, pl, lx, result>>

Init ==
  /\ \E c \in Cases : inp = c.word /\ want = c.want
  /\ phase = IF Len(inp) = 0 THEN "done" ELSE "prefix"
  /\ result = IF Len(inp) = 0 THEN "size" ELSE ""                 \* policy.rs:21-25
  /\ pos = 0
  /\ pl = InitLx
  /\ lx = InitLx

\* validate_query_prefix: consume a byte that is not a candidate (policy.rs:310-323)
PrefixAdvance ==
  /\ phase = "prefix" /\ pos < Len(inp)
  /\ ~PrefixCand(pl, inp, pos + 1)
  /\ Step(pl, inp, pos + 1).er = ""
  /\ pl' = Step(pl, inp, pos + 1)
  /\ pos' = pos + 1
  /\ UNCHANGED <<inp, want, phase, lx, result>>

\* first candidate (or a lexer error) found: keyword check (policy.rs:327-342)
PrefixDecide ==
  /\ phase = "prefix" /\ pos < Len(inp)
  /\ (PrefixCand(pl, inp, pos + 1) \/ Step(pl, inp, pos + 1).er # "")
  /\ IF KeywordOK(inp, pos + 1)
     THEN /\ phase' = "main" /\ pos' = 0 /\ result' = result
     ELSE /\ phase' = "done" /\ result' = "prefix" /\ pos' = pos
  /\ UNCHANGED <<inp, want, pl, lx>>

PrefixMissing ==                                                  \* policy.rs:324-326
  /\ phase = "prefix" /\ pos = Len(inp)
  /\ phase' = "done" /\ result' = "missing"
  /\ UNCHANGED <<inp, want, pos, pl, lx>>

\* main fold, byte accepted (policy.rs:32-38)
MainStepOK ==
  /\ phase = "main" /\ pos < Len(inp)
  /\ Step(lx, inp, pos + 1).er = ""
  /\ lx' = Step(lx, inp, pos + 1)
  /\ pos' = pos + 1
  /\ UNCHANGED <<inp, want, phase, pl, result>>

\* main fold, byte rejected: try_fold short-circuits (policy.rs:35-36)
MainStepErr ==
  /\ phase = "main" /\ pos < Len(inp)
  /\ Step(lx, inp, pos + 1).er # ""
  /\ lx' = Step(lx, inp, pos + 1)
  /\ result' = Step(lx, inp, pos + 1).er
  /\ pos' = pos + 1
  /\ phase' = "done"
  /\ UNCHANGED <<inp, want, pl>>

\* policy.rs:39-41
MainFinish ==
  /\ phase = "main" /\ pos = Len(inp)
  /\ result' = IF lx.st \in {"Normal", "LineComment"} THEN "ok" ELSE "unterminated"
  /\ phase' = "done"
  /\ UNCHANGED <<inp, want, pos, pl, lx>>

DoneStep == phase = "done" /\ UNCHANGED vars

Next == PrefixAdvance \/ PrefixDecide \/ PrefixMissing
        \/ MainStepOK \/ MainStepErr \/ MainFinish \/ DoneStep

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

\* ---------------------------------------------------------------- invariants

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

\* the lexer whose bytes are being consumed right now
Current == IF phase = "prefix" THEN pl ELSE lx

\* BlockComment depth is >= 1 inside a block comment and 0 elsewhere
\* (policy.rs:81-85: depth never reaches 0 while in BlockComment)
DepthOK ==
  /\ (Current.st = "BlockComment") => (Current.dp >= 1)
  /\ (Current.st # "BlockComment") => (Current.dp = 0)
  /\ Current.dp <= Len(inp)

\* skip counter is bounded by the bytes that remain (policy.rs:47-50)
\* exception: a backslash as the last byte of an E-string sets skip=1 with no
\* following byte (policy.rs:61); the literal is then unterminated (rejected).
\* The exception is limited to exactly that case (Escape, skip=1, all consumed).
SkipOK ==
  (phase # "done") => ((Current.sk <= Len(inp) - pos)
                       \/ (Current.st = "Escape" /\ Current.sk = 1 /\ pos = Len(inp)))

\* dollar tag length: an open tag is at least "$$"; no tag longer than input
DollarOK ==
  /\ (Current.st = "Dollar") => (Len(Current.dl) >= 2)
  /\ (Current.st # "Dollar") => (Len(Current.dl) = 0)
  /\ Len(Current.dl) <= Len(inp)

\* ';' ends the statement: after it, no literal or identifier state can be
\* entered without an error (policy.rs:140-146)
SemiOK ==
  (lx.en /\ lx.er = "") => (lx.st \in {"Normal", "LineComment", "BlockComment"})

\* ok is only returned from the Normal or LineComment state (policy.rs:39)
ResultOK == (phase = "done" /\ result = "ok") => (lx.st \in {"Normal", "LineComment"})

\* the outcome matches what the Rust tests assert (Mode 2) or the witness
\* expectation (Mode 3). Mode 1 has no expectation.
OracleOK == (phase = "done") => (want = "any" \/ result = want)

\* ';' is only recorded from the Normal state (policy.rs:146 is reached only
\* from Normal, policy.rs:53)
SemiOnlyFromNormal == [][ (~lx.en /\ lx'.en) => lx.st = "Normal" ]_vars

Termination == <>(phase = "done")

=============================================================================
