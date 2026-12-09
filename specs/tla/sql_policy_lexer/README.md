# SQL policy lexer (TLA+ model)

Model of `crates/engine/src/sql/policy.rs`: `validate()` = `validate_query_prefix()` followed by the byte-by-byte `Lexer::step` fold. The model is `SqlPolicyLexer.tla`. It checks the lexer's own invariants, and the Rust test expectations in `crates/engine/tests/sql_policy.rs`.

## Files

| File | Purpose |
|---|---|
| `SqlPolicyLexer.tla` | Model. `Mode` selects the input set. |
| `SqlPolicyLexer.cfg` | `Mode = 1`: exhaustive over all inputs of length 0..4, invariants and properties. |
| `SqlPolicyLexer_oracle.cfg` | `Mode = 2`: 76 cases transcribed from the Rust tests, each with the asserted outcome. |
| `SqlPolicyLexer_witness.cfg` | `Mode = 3`: a PostgreSQL-tokenization divergence (finding 1). Expected to fail. |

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
| `a` `b` `e` `q` `U` | letters: `a`/`b` plain (`b` only as a dollar tag), `e` is `e` or `E`, `q` is the one allowed first keyword (`SELECT`), `U` is `U` |
| `K` | a denylisted identifier, e.g. `pg_advisory_lock`, any case |

Each identifier word collapses to one symbol. Only the token-start rule, the exact-name denylist, `U&"`, `E'`, `$tag$` matching, and quote and comment nesting depend on the input, so one symbol per word preserves them. Tags use `b` so that `$tag$` is distinct from other tags.

Not modeled: NUL, the 64 KiB size bound, `\r` (treated as `nl`), `\t` and `\f` (the model has only `sp` and `nl` as whitespace), non-ASCII bytes, lowercase `u&"`, and the non-lexer parts of `sql/run.rs`. The full denylist is reduced to the single name `K`. The keyword list is reduced to `q` (SELECT); the denied keyword is any other alpha run.

## States

Lexer state `SqlLexState` (policy.rs:4-12): `Normal`, `Single`, `Escape`, `Double(start)`, `Dollar(delim)`, `LineComment`, `BlockComment(depth)`. The record also has `skip` (policy.rs:16), `ended` (policy.rs:17), and an error slot. The model adds `phase` (`prefix` / `main` / `done`) for the two passes of `validate`.

## Transitions

Source is `crates/engine/src/sql/policy.rs`. Lines are from the file as read.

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
| size | empty -> `size` | :21-25 |
| prefix | first non-whitespace, non-comment byte; its maximal alpha run must be exactly `SELECT` (the Rust list is SELECT, WITH, VALUES, EXPLAIN, TABLE, SHOW; the model reduces it to `q`); otherwise `prefix` | :304-342 |
| prefix | no candidate found -> `missing` | :324-326 |
| main | byte error -> that error, stop | :32-38 |
| end | state not Normal or LineComment -> `unterminated` | :39-41 |

## Invariants and properties

State invariants, all checked in exhaustive mode:

- `TypeOK`: phase, pos, result, lexer fields have the right types and values.
- `DepthOK`: BlockComment depth is >= 1 inside a block comment and 0 otherwise; depth never exceeds the input length (the bound on nesting).
- `SkipOK`: skip never exceeds the bytes that remain. Exception: a trailing `\` in an E-string sets skip = 1 with no following byte (policy.rs:61). The result is then `unterminated`, so this is harmless.
- `DollarOK`: a Dollar delimiter is at least `$$`, and never longer than the input (the bound on tag length).
- `SemiOK`: after an accepted `;`, the lexer is in Normal, LineComment or BlockComment. A literal or identifier state cannot be entered without an error.
- `ResultOK`: `ok` is returned only from Normal or LineComment.
- `OracleOK`: when done, the result equals the expected outcome (Modes 2 and 3).

Temporal:

- `Termination`: `<>(phase = "done")`, under weak fairness.
- `SemiOnlyFromNormal`: `ended` is set only on a transition from Normal.

## TLC results

| Config | Inputs | Result | Distinct states | Notes |
|---|---|---|---|---|
| `SqlPolicyLexer.cfg` (Mode 1) | all sequences of length 0..4 over 19 symbols (137,561) | **No error** | 320,759 | depth 10, about 4 s; all invariants and both properties |
| `SqlPolicyLexer_oracle.cfg` (Mode 2) | 76 cases from `tests/sql_policy.rs` | **No error** | 846 | depth 56; every asserted outcome matches |
| `SqlPolicyLexer_witness.cfg` (Mode 3) | 1 witness (finding 1) | **OracleOK violated** (expected) | 21 | final result `ok`; expected `control` |

I also tried MaxLen 5 in a scratch copy. TLC refused to build the input set (more than 1,000,000 elements), so that run was not done. Length 4 plus the 76 oracle cases, which include longer inputs, is the coverage.

## Findings

1. **Lexer divergence, potential bypass (PostgreSQL <= 14 tokenization; unverified on supported versions).** `token_start` (policy.rs:281-288) treats a preceding digit as part of a token. So `e'` after `1` is not an E-string start (policy.rs:149). PostgreSQL <= 14 tokenizes `1e'...'` as integer `1` followed by an E-string, where `\'` is an escaped quote. The Rust lexer uses standard-string rules, so `\'` closes the literal. Everything after that is treated as inside a literal. The witness `SELECT 1e'\'' pg_advisory_lock(14) --'` (symbols in `SqlPolicyLexer_witness.cfg`) is accepted (`ok`), but PostgreSQL would tokenize `pg_advisory_lock` as code.
   - The project targets PostgreSQL 16 to 18 (grep finds PostgreSQL 16, 17, 18 references). I believe PG 15+ rejects `1e` as trailing junk after a numeric literal, which would block this path. I could not verify that: no PostgreSQL is available here and I was not allowed to install one.
   - Even on PG <= 14, I have not established a complete statement that PG accepts and that executes the call. Treat this as a lexer-level mismatch, not an exploit. Suggested fix if it matters: treat `e'` after an alnum byte as an E-string start only where PG would, or reject `<digit><e|E>'` outright.
2. **Minor: trailing backslash in E-string sets skip with no following byte** (policy.rs:61). The result is still `unterminated`. Harmless. The model documents the exception in `SkipOK`.
3. **Outside the lexer (not a lexer bug).** The prefix check admits any statement whose first keyword is SELECT, WITH, VALUES, EXPLAIN, TABLE or SHOW, so `WITH x AS (DELETE ...)` and `EXPLAIN ANALYZE <DML>` pass validation. These are limited by `BEGIN TRANSACTION READ ONLY` (run.rs:80). The denylist is the only guard for advisory locks and `set_config`, which read-only does not block, so the lexer's correctness matters there.

## Simplifications

- One symbol per identifier word, `a` for any word that is not special. Words are not tracked as strings, so only the tag-matching tests need distinct symbols (`b`).
- A single denylisted name `K` stands for the whole denylist and for both denial categories (`control`). The messages differ in Rust, but the lexer's control flow is the same.
- The oracle cases were transcribed by hand from the Rust string literals (no automatic extraction). The 76 cases are the ones from `sql_policy.rs` that the abstraction can express. Budget, bounds, NUL, oversize, and non-ASCII cases are skipped.
- Whitespace is `sp` and `nl` only. `\r` and `\t`/`\f` behave the same as `nl`/`sp` in the code paths the model covers.
- `u&"` (lowercase) is not modeled separately from `U&"`. The Rust code handles both the same way.
