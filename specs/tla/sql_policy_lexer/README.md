# SQL policy lexer (TLA+ model)

Model of `crates/engine/src/sql/policy.rs`: `validate()` = `validate_query_prefix()` followed by the byte-by-byte `Lexer::step` fold. The model is `SqlPolicyLexer.tla`. It checks the lexer's own invariants, and the Rust test expectations in `crates/engine/tests/sql_policy.rs`.

## Files

| File | Purpose |
|---|---|
| `SqlPolicyLexer.tla` | Model. `Mode` selects the input set. |
| `SqlPolicyLexer.cfg` | `Mode = 1`: exhaustive over all inputs of length 0..4, invariants and properties. |
| `SqlPolicyLexer_oracle.cfg` | `Mode = 2`: 96 oracle entries (91 distinct abstract words) transcribed from the Rust tests, each with the asserted outcome. |
| `SqlPolicyLexer_witness.cfg` | `Mode = 3`: a PostgreSQL-tokenization disagreement (finding 1). Expected to fail. |

Run from this directory:

```
sany SqlPolicyLexer.tla
tlc SqlPolicyLexer.tla SqlPolicyLexer.cfg
tlc SqlPolicyLexer.tla SqlPolicyLexer_oracle.cfg
tlc SqlPolicyLexer.tla SqlPolicyLexer_witness.cfg
```

## Abstraction

Input is a sequence of abstract symbols, not bytes:

| Symbol | Meaning |
|---|---|
| `sq` `dq` `bs` `dol` `dash` `slash` `star` `nl` `semi` | `'` `"` `\` `$` `-` `/` `*` newline `;` |
| `sp` `amp` `dig` `oth` | space, `&`, a digit, any other punctuation |
| `a` `b` `e` `q` `U` | letters. `a` is any plain word. `b` is a second plain letter, used as the tag name in Mode 2. `e` is `e` or `E`. `q` is any allowed first keyword (SELECT, WITH, VALUES, EXPLAIN, TABLE, SHOW are all written `q`, because KeywordOK accepts only `q`). `U` is `U` or `u` (the lexer treats them alike). |
| `K` | a denylisted identifier, e.g. `pg_advisory_lock`, any case |

Each identifier word collapses to one symbol. Only the token-start rule, the exact-name denylist, `U&"`, `E'`, `$tag$` matching, and quote and comment nesting depend on the input, so one symbol per word preserves them. Keyword detection is an alpha-run rule; a digit (`dig`) breaks the run as `_` does in Rust, so `SELECT1` is `q dig`. `_` has no symbol; it behaves like a letter in the identifier rules and like a digit in the keyword rule, and both kinds are in the alphabet.

**Tags are the one place where the collapse is not faithful.** In Rust, `$x$` and `$y$` are different tags. In the model, any two plain words written `a` compare equal, so `$x$...$y$` would close in the model but not in Rust. Mode 2 uses `b` for the tag, so its outcomes are not affected. Mode 1 checks invariants only, not Rust outcomes, so it is not affected either. Do not use the model for tag-matching claims that involve two different plain words.

Not modeled: NUL, the 64 KiB size bound (`MAX_SQL_BYTES`, sql.rs:16), `\r` (treated as `nl`), `\t` and `\f` (treated as `sp`; the model has only `sp` and `nl` as whitespace), non-ASCII bytes, and the non-lexer parts of `sql/run.rs`. The full denylist is reduced to the single name `K`. The keyword list is reduced to `q`; the denied keyword is any other alpha run.

## States

Lexer state `SqlLexState` (policy.rs:4-12): `Normal`, `Single`, `Escape`, `Double(start)`, `Dollar(delim)`, `LineComment`, `BlockComment(depth)`. The record also has `skip` (policy.rs:16), `ended` (policy.rs:17), and an error slot. The model adds `phase` (`prefix` / `main` / `done`) for the two passes of `validate`.

## Transitions

Source is `crates/engine/src/sql/policy.rs`. Lines are from the file as read. Every row was re-checked against the code in review (2026-12-08).

| From | Input (byte, lookahead) | To | Effect | Source |
|---|---|---|---|---|
| any | `skip > 0` | same | `skip -= 1`, byte ignored | :47-50 |
| Normal | whitespace | Normal | none | :127-129 |
| Normal | `--` | LineComment | skip 1 | :130-134 |
| Normal | `/*` | BlockComment(1) | skip 1 | :135-139 |
| Normal | any token, `ended` set | error `multi` | | :140-144 |
| Normal | `;` | Normal | `ended = true` | :146 |
| Normal | `'` | Single | | :147 |
| Normal | `"` | Double(i+1) | | :148 |
| Normal | `e`/`E` + `'`, token start | Escape | skip 1 | :149-152 |
| Normal | `$` token start, valid tag | Dollar(tag) | skip len-1 | :153-158, :290-302 |
| Normal | `$` token start, no valid tag | Normal | none (no identifier check) | :153-158 |
| Normal | `U&"` token start | error `unicode` | | :172-176 |
| Normal | identifier run equals a denylisted name, token start | error `control` | | :177-187, names :235-279 |
| LineComment | `\n` or `\r` | Normal | | :54-56 |
| LineComment | other | LineComment | no-op | :74 |
| BlockComment(d) | `*/`, d = 1 | Normal | skip 1 | :80-86 |
| BlockComment(d) | `*/`, d > 1 | BlockComment(d-1) | skip 1 | :80-86 |
| BlockComment(d) | `/*` | BlockComment(d+1) | skip 1 | :87-90 |
| Single | `'` followed by `'` | Single | skip 1 | :58-60, :93-96 |
| Single | `'` otherwise | Normal | | :58-60, :97 |
| Escape | `\` | Escape | skip 1 | :61 |
| Escape | `'` followed by `'` | Escape | skip 1 | :58-60, :93-96 |
| Escape | `'` otherwise | Normal | | :58-60, :97 |
| Double(s) | `"` followed by `"` | Double(s) | skip 1 | :62-64, :108-111 |
| Double(s) | `"` otherwise | Normal, or error `control` | content `sql[s..i]` with `""` collapsed compared to `K` | :62-64, :112-117 |
| Dollar(d) | `$` where text starts with d | Normal | skip len(d)-1 | :65-73 |
| Dollar(d) | other | Dollar(d) | no-op | :74 |

`validate` (policy.rs:20-43):

| Stage | Rule | Source |
|---|---|---|
| size | empty -> `size` (NUL and oversize are not modeled) | :21-25 |
| prefix | first non-whitespace, non-comment byte; its maximal alpha run must be exactly `SELECT` (the Rust list is SELECT, WITH, VALUES, EXPLAIN, TABLE, SHOW; the model reduces it to `q`); otherwise `prefix` | :304-342 |
| prefix | no candidate found -> `missing` | :324-326 |
| main | byte error -> that error, stop | :32-38 |
| end | state not Normal or LineComment -> `unterminated` | :39-41 |

## Invariants and properties

State invariants, checked in the Mode 1 cfg (`OracleOK` is listed there too, but it is trivially true in Mode 1, see below):

- `TypeOK`: phase, pos, result, lexer fields have the right types and values.
- `DepthOK`: BlockComment depth is >= 1 inside a block comment and 0 otherwise; depth never exceeds the input length. This is a structural check of the depth bookkeeping; Rust uses saturating arithmetic, so there is no real bound.
- `SkipOK`: skip never exceeds the bytes that remain. Exception (tightened in review): an Escape state with skip = 1 after the last byte, i.e. a trailing `\` in an E-string (policy.rs:61). The result is then `unterminated`, so this is harmless.
- `DollarOK`: a Dollar delimiter is at least `$$`, and never longer than the input.
- `SemiOK`: after an accepted `;`, the lexer is in Normal, LineComment or BlockComment. A literal or identifier state cannot be entered without an error. Checked non-vacuous: see the mutation check below.
- `ResultOK`: `ok` is returned only from Normal or LineComment. This holds by construction of `MainFinish` (policy.rs:39-41); it is a consistency check of the model, not a finding about the Rust.
- `OracleOK`: when done, the result equals the expected outcome. In Mode 1 `want = "any"`, so this is trivially true there. It is the only check of outcomes, in Modes 2 and 3. Checked non-vacuous: see the mutation check below.

Temporal:

- `Termination`: `<>(phase = "done")`, under weak fairness. Each phase step consumes a byte or ends the pass, so it holds by construction; it was not mutation-tested.
- `SemiOnlyFromNormal`: `ended` is set only on a transition from Normal. This is structural (`ended` is set only in `LexNormal`, which runs only in Normal), so it is a weak property.

Mutation checks (review, 2026-12-08, in scratch copies that were deleted):

- Removing the `ended` check (policy.rs:140-144) in Mode 1: `SemiOK` is violated (`Error: Invariant SemiOK is violated`).
- Dropping the E-string backslash skip (policy.rs:61) in Mode 2: `OracleOK` is violated.

## TLC results

Run on 2026-12-08 after the review fixes, with `TLC_WORKERS=2`.

| Config | Inputs | Result | Distinct states | Notes |
|---|---|---|---|---|
| `SqlPolicyLexer.cfg` (Mode 1) | all sequences of length 0..4 over 19 symbols (137,561 initial states) | **No error** | 320,759 | depth 10; all invariants and both properties; about 25-35 s wall clock on a shared machine |
| `SqlPolicyLexer_oracle.cfg` (Mode 2) | 96 entries (91 distinct words) from `tests/sql_policy.rs` | **No error** | 943 | depth 56; every asserted outcome matches |
| `SqlPolicyLexer_witness.cfg` (Mode 3) | 1 witness (finding 1) | **OracleOK violated** (expected) | 21 | final result `ok`; expected `control` |

The earlier claim of a MaxLen 5 attempt (TLC refused more than 1,000,000 elements) was not re-run in review. Length 4 plus the oracle cases, which include longer inputs, is the coverage.

## Findings

1. **Lexer disagreement with PostgreSQL tokenization on PG <= 14. No executable path shown; downgraded from "potential bypass".**

   Hand trace of the Rust (confirmed in review), for `SELECT 1e'\'' pg_advisory_lock(14) --'`:
   - `validate_query_prefix`: `S` (index 0) is the candidate; the run `SELECT` is allowed (policy.rs:327-339).
   - `1` (index 7): token start (previous byte is a space). `reject_control_identifier` reads the run `1e`, which is not a control name (policy.rs:177-183).
   - `e` (index 8): the arm `b'e' if next == '\'' && token_start` fails because the previous byte `1` is ASCII alphanumeric (policy.rs:281-288). The `_` arm runs, `reject_control_identifier` sees no token start and returns Ok. State stays Normal.
   - `'` (index 9): Normal to Single (policy.rs:147).
   - `\` (index 10): Single has no arm for `\` (policy.rs:61 applies only in Escape), so no-op.
   - `'` (index 11): Single, next byte is `'` (index 12), so `close_quote` sets skip = 1 and the state stays Single (policy.rs:93-96). Index 12 is skipped.
   - Everything through the final `'` is inside Single. The final `'` has no next byte, so the state becomes Normal and the result is Ok.

   The TLC Mode 3 trace reaches `result = "ok"` at pos 18, which agrees with the hand trace.

   PostgreSQL side (from memory of `scan.l`; not verified against a server, which is not available here):
   - PG <= 14: the number rules do not absorb a following `e` unless a sign follows (`realfail` needs `[Ee][-+]`), so `1` is an integer token and the next token starts at `e'`. The E-string start rule (`xestart`, `[eE]{quote}`) does not look at the previous character. So `\'` is an escaped quote, and `pg_advisory_lock` would be a token outside the literal. Medium confidence on the exact rule names.
   - PG 15 and later: I believe 15 added "trailing junk after numeric literal" rules that reject a numeric literal directly followed by an identifier-start character, and `1e` qualifies. The witness would then fail at the scanner, before any parse. Medium confidence on the version number.
   - Grammar: `SELECT 1 E'\''` is an integer followed directly by a string constant. I know of no production in gram.y that accepts that, so on PG <= 14 the statement most likely fails with a syntax error at the E-string, before anything runs. Medium confidence, not verified.

   Conclusion: the Rust lexer does disagree with PG <= 14 tokenization, and the model's Mode 3 expectation reports that disagreement. I found no statement of this form that PG would parse and execute, so this is not shown to be a bypass. Severity low: version-limited, and no executable path found. It is not retracted, because the disagreement at the tokenizer level is real.

   Same class, not in the witness set (not modeled as separate witnesses): `1pg_advisory_lock(14)` (the `1` counts as alphanumeric, so the name is not checked; PG <= 14 splits it into integer and identifier; PG 15+ rejects it as junk). And `$$x$$pg_advisory_lock(14)` (the closing `$` counts as a continuation, so the name is not checked; PG starts a new token after the delimiter). I found no grammar path where either would execute a call. Both would need an identifier or string directly after a constant, which I expect to be a syntax error or an alias.

   Possible fix if this matters: treat a numeric literal or a dollar-quote close as a token end in `token_start`, or reject identifier characters directly after them, as PG 15+ does.

2. **Minor: trailing backslash in E-string sets skip with no following byte** (policy.rs:61). The result is still `unterminated`. Harmless. The model documents the exception in `SkipOK`.
3. **Outside the lexer (not a lexer bug).** The prefix check admits any statement whose first keyword is SELECT, WITH, VALUES, EXPLAIN, TABLE or SHOW, so `WITH x AS (DELETE ...)` and `EXPLAIN ANALYZE <DML>` pass validation (`validate` is called at run.rs:17). These are limited by `BEGIN TRANSACTION READ ONLY` (run.rs:80). The denylist is the only guard for advisory locks and `set_config`, which read-only does not block, so the lexer's correctness matters there.

## Simplifications

- One symbol per identifier word, `a` for any word that is not special. The collapse is faithful except for dollar tags (see Abstraction).
- A single denylisted name `K` stands for the whole denylist and for both denial categories (`control`). The messages differ in Rust, but the lexer's control flow is the same.
- The oracle entries were transcribed by hand from the Rust test source (no automatic extraction). Every `validate()` assertion in `sql_policy.rs` is represented, either by its own entry or by an entry with an identical abstract word, except: NUL (`"SELECT \0"`), the oversize input, and the padding-to-`MAX_SQL_BYTES` case, which need the size bound. Budget and bounds tests do not call `validate`. Non-ASCII bytes (`cafépg_advisory_lock`) are modeled as an identifier character next to `K`.
- Words that collapse to the same abstract word are listed once in the Mode 2 set, so the 96 entries give 91 distinct words. Examples: `SET ROLE writer`, `DROP TABLE x`, `LOCK TABLE x` and `REINDEX TABLE x` are all `a sp a sp a`; the two `pg_terminate_backend` forms that differ only in a quoted or unquoted name are the same word when the name is `K`.
- Whitespace is `sp` and `nl` only. `\r` and `\t`/`\f` behave the same as `nl`/`sp` in the code paths the model covers.

## Review

Reviewed 2026-12-08 by an independent reviewer, against `policy.rs`, `run.rs` and `tests/sql_policy.rs`. The Rust tests were not executed (no `cargo` run); expected outcomes are taken from the test source. No PostgreSQL server was available.

**What was verified**

- Every transition row above and every `Step`/`LexNormal`/`Comment`/`CloseQuote`/`CloseIdent`/`ReservedIdent`/`DollarDelim`/`TokenStart`/prefix definition in the TLA, against the cited `policy.rs` lines. Citations were correct except the prefix predicate range (fixed). Byte-class conditions and effects matched. No missing code transition and no impossible spec transition was found. Tests of `run.rs`: `validate` is called at run.rs:17, and `BEGIN TRANSACTION READ ONLY` is at run.rs:80.
- Oracle spot check: every oracle entry was re-read against the test source, and at least 20 were checked in detail (the ten in `given_postgres_quotes`, the two `a$$` cases, the hostile-statement and unterminated lists, the first-keyword and backend-control lists, and the quoted, unicode, and sql-text entry points). The mistranscriptions listed below were found this way.
- Invariants: all in the Mode 1 cfg. Mutation checks show `SemiOK` and `OracleOK` can fail (see Invariants). `Termination` and `SemiOnlyFromNormal` are structural.
- Finding 1: the Rust trace above matches the TLC trace.

**What was changed** (all in `SqlPolicyLexer.tla`, plus this README)

1. Oracle transcription errors:
   - the unqualified `pg_terminate_backend(pg_backend_pid())` case (TLA line ~232) and the quoted version (~246) were each missing one `oth` (the `)`);
   - the `query_to_xml('SELECT pg_advisory_lock(14)', ...)` case (~270) was missing the closing `'` and the comma after it;
   - the `pg_catalog.ts_rewrite('a', 'SELECT 1')` (~275) and `dblink_send_query('connection', 'SELECT 1')` (~277) cases were missing the comma between the arguments;
   - the `my_pg_cancel_backend, pg_cancel_backend_suffix, cafépg_advisory_lock FROM resources` case (~242) was missing a comma and the `cafépg_advisory_lock` identifier (now `a K`, with `K` not at token start);
   - the unicode cases (`U&"pg_\0061dvisory..."`, `U&"d\0061ta"`) had one digit where Rust has four.
2. Coverage: 14 asserted cases added (`EXPLAIN SELECT 1`, nine prefix errors, the qualified `pg_terminate_backend`, `U&"pg_!0061..." UESCAPE '!'`, `cursor_to_xml`, `database_to_xml`). The old README said the 76 cases covered everything the abstraction could express; that was false. Now: 96 entries, 91 distinct words.
3. `SkipOK` exception tightened: it now applies only to an Escape state with skip = 1 and all bytes consumed (it was any Escape state).
4. Alphabet comments and this README: `U` is `U` or `u`; `q` covers all allowed keywords; `b` is the Mode 2 tag letter; the tag-collapse limitation is documented.
5. The witness expectation comment (TLA, Mode 3 block) is qualified: `control` is the policy expectation if the PG tokenization is reachable by the grammar.
6. Finding 1 downgraded (see above). The old "about 4 s" timing was wrong; the Mode 1 run takes 23-34 s wall clock here.
7. The `prefix` predicate citation (TLA line ~171) was changed from policy.rs:310-318 to 310-323.

**Final TLC results** (after the changes; 2026-12-08, `TLC_WORKERS=2`)

| Config | Result | Distinct states | Depth |
|---|---|---|---|
| `sany SqlPolicyLexer.tla` | parses and lints clean | | |
| `SqlPolicyLexer.cfg` (Mode 1) | No error has been found | 320,759 | 10 |
| `SqlPolicyLexer_oracle.cfg` (Mode 2) | No error has been found | 943 (91 initial) | 56 |
| `SqlPolicyLexer_witness.cfg` (Mode 3) | Invariant OracleOK is violated (expected); final result `ok` | 21 | 21 |

**Not verified:** the Rust tests (no `cargo` run); the PostgreSQL behavior in finding 1 (no server; the statements above are from memory); the Termination property was not mutation-tested; the MaxLen 5 attempt was not re-run.

## Deployment note (2026-12-08)

Production runs PostgreSQL 18. PostgreSQL 15+ rejects numeric literals followed by
identifier characters ("trailing junk after numeric literal"), so the `1e'...'` witness
is a syntax error on the deployed server. Finding 1 is a lexer/PG-14 disagreement only,
not an exploitable bypass on PG 18.
