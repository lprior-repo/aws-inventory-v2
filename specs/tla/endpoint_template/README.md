# Endpoint template expander (EndpointTemplate)

TLA+ model of `crates/catalog-tool/src/endpoints/template.rs`: `expand()` folds `step()` over the
characters of an endpoint template string, then checks the final state.

Files:
- `EndpointTemplate.tla`: the model, with a recursive reference interpreter as the oracle.
- `EndpointTemplate.cfg`: `MaxLen = 6`, `MaxStr = 4`, and four invariants.

## Source under model

| Rust | Model |
|---|---|
| `expand` (template.rs:11-23): try_fold over `chars()`, then non-Text end is a fault | `Step`, `Finish` |
| `step` (template.rs:25-36) | `Step` (one disjunct per match arm, cited in comments) |
| `substitute` (template.rs:38-48) and `name#path` split (template.rs:39) | `Lookup` |
| `append` / `character` bounds (template.rs:50-67) | `EmitChar`, `Subst`, `NameChar`, `BoundRespected` |
| env / attr semantics (functions.rs:62-70) | fixed env: `"a"` string, `"o"` object `{k: "y"}`, `"k"` unbound |
| `MAX_STRING` (endpoints.rs:32, 16 384 bytes) | `MaxStr = 4` (see simplifications) |

## States

`st` in `{Text, Open, Name, Close}` plus a name buffer `nm` (meaningful only in `Name`).
`res` is `run`, `ok`, or `fault`. Input is `input`, a sequence of length 0..MaxLen over
`{"{", "}", "a", "o", "k", "#"}`, with `pos` as the next index.

## Transitions (per character)

| From | Input | To | Effect | Source |
|---|---|---|---|---|
| Text | `{` | Open | none | template.rs:27 |
| Text | `}` | Close | none | template.rs:28 |
| Text | other `c` | Text | write `c` | template.rs:29 (first alt) |
| Open | `{` | Text | write `{` (escape) | template.rs:29 |
| Open | `}` | FAULT `Template("unescaped brace")` | | template.rs:30 |
| Open | other `c` | Name(`c`) | start name | template.rs:31 |
| Name(n) | `}` | Text | substitute n, append value | template.rs:32, 38-48 |
| Name(n) | `{` | FAULT `Template("nested brace")` | | template.rs:33 |
| Name(n) | other `c` | Name(n+`c`) | grow name (bounded) | template.rs:34, 93-96 |
| Close | `}` | Text | write `}` (escape) | template.rs:29 |
| Close | other (incl. `{`) | FAULT `Template("unescaped brace")` | | template.rs:30 |
| any | append over MAX_STRING | FAULT `Bound("expanded string bytes")` | | template.rs:50-57 |
| end of input | st != Text | FAULT `Template(input)` | | template.rs:19-21 |
| Name | unbound or non-string value | FAULT `Template(name)` | | template.rs:44-46 |

## Invariants

- `TypeOK`: state and buffer types.
- `BoundRespected`: `Len(out) <= MaxStr` and `Len(nm) <= MaxStr` (models `append` bounding).
- `NameWellFormed`: `nm /= <<>>` iff `st = "Name"`. In particular `"{}"` cannot yield an empty name.
- `ResultMatchesReference`: at the end, `ok` exactly when the reference interpreter succeeds and
  its output fits `MaxStr`, with equal output on success. This covers unbound names, unescaped and
  nested braces, unterminated templates, and bound overflow.

The reference (`Ref`) is a recursive descent over indices, not a copy of the DFA. A disagreement
means the DFA transcription and the intended semantics differ.

An invariant "output never contains an unexpanded `{name}`" was deliberately not used. `{{name}}`
legitimately expands to the literal `{name}`, so that statement is false as written.

## TLC result

`tlc EndpointTemplate.tla EndpointTemplate.cfg` (run from the spec directory):

```
Model checking completed. No error has been found.
364520 states generated, 308533 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 8.
Finished in 01s
```

55 987 initial states (every input of length 0..6). All four invariants hold.

Mutation checks in a scratch copy, to show the model is not vacuous:
- Probe `NeverOk == res /= "ok"`: violated after 61 854 states, so success is reachable.
- Replacing the unbound-name fault with plain success (`IF FALSE THEN Fail`): violates
  `ResultMatchesReference`.

## Findings

No bug found in `template.rs`. Every (state, char class) pair in `step` matches the reference over
all inputs of length <= 6 with the alphabet above.

Observations, none confirmed as bugs:

1. **No unit tests in `template.rs`.** The file has no `#[cfg(test)]` module. Behaviour is covered
   by integration tests instead:
   - `tests/endpoints_errors.rs:141-175`: `"{"`, `"}"`, `"{}"`, `"{missing}"`, `"{p#supportsFIPS}"`
     and `"{{{unclosed"` must all be `Fault::Template`. The model agrees on all of these; the last
     one is 11 characters, longer than MaxLen, so it is covered by the same logic but not
     exhaustively.
   - `tests/endpoints_binding_bounds.rs:46+`: exact-byte limit and one-more-byte overflow.
   - `tests/endpoints_attributes.rs`: `#` attribute paths and `{Region}` substitution.
2. **`exceptions.rs:248-261` (`expanded_matches`) is a second, partial template implementation.** It
   splits on `"{region}"` only and does not handle `{{`/`}}` escapes or other placeholders. It is
   consistent today because derived templates contain only `{region}` (`derive.rs:174`). It would
   silently diverge if a template ever contained other braces.
3. **Placeholder-name mismatch to check.** `derive.rs:174` emits a lowercase `{region}`, while the
   env bound in `derive.rs:74` is `Region` (capitalised). If the derived `url_template`
   (`runtime_catalog/plans.rs:128`) is expanded with the rule-set env, `{region}` would be an
   unbound fault. I did not trace the runtime consumer, so this is an open question.

## Simplifications

- Alphabet is 6 characters. `.` is omitted, so multi-segment attribute paths are not exercised. Names
  containing `#` and `[`/`]` indexing are not modelled. `attr` on a string value always fails
  (functions.rs:62-70), which the model reflects.
- `MAX_STRING` is 4 characters rather than 16 384 bytes. Rust counts bytes. The model counts
  characters, which is equivalent for ASCII and the only inputs modelled. The bound path is exercised,
  since output can exceed 4 characters. Multibyte UTF-8 is not modelled.
- The env is fixed: one string, one object with one field, one unbound name. The model does not
  enumerate env shapes.
- The Rust name buffer is bounded by the same `append` path. The model bounds it too, but with
  inputs of length <= 6 the name bound never fires at MaxStr = 4.
- Liveness is not checked. The machine always terminates, since each step consumes one character.
