# Endpoint template expander (EndpointTemplate)

TLA+ model of `crates/catalog-tool/src/endpoints/template.rs`: `expand()` folds `step()` over the
characters of an endpoint template string, then checks the final state.

Files:
- `EndpointTemplate.tla`: the model, with a recursive reference interpreter as the oracle.
- `EndpointTemplate.cfg`: `MaxLen = 6`, `MaxStr = 4`, and four invariants (the main check).
- `EndpointTemplate_len7.cfg`: the same, with `MaxLen = 7`. Needed to reach the substitution bound
  (see Findings, and the Review section).

## Source under model

| Rust | Model |
|---|---|
| `expand` (template.rs:11-23): try_fold over `chars()`, then non-Text end is a fault | `Step`, `Finish` |
| `step` (template.rs:25-36) | `Step` (one disjunct per match arm, cited in comments) |
| `substitute` (template.rs:38-48) and `name#path` split (template.rs:39) | `Lookup` (machine), `RefLookup` (oracle) |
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

The model distinguishes only `ok` from `fault`. It does not check which `Fault` variant is returned
(see Simplifications).

## Invariants

- `TypeOK`: state and buffer types.
- `BoundRespected`: `Len(out) <= MaxStr` and `Len(nm) <= MaxStr` (models `append` bounding).
- `NameWellFormed`: `nm /= <<>>` iff `st = "Name"`. In particular `"{}"` cannot yield an empty name.
- `ResultMatchesReference`: at the end, `ok` exactly when the reference interpreter succeeds and
  its output fits `MaxStr`, with equal output on success. This covers unbound names, unescaped and
  nested braces, and unterminated templates. Bound overflow is covered by the output-append path
  (`EmitChar`) at MaxLen 6, and by the substitution-append path (`Subst`) only at MaxLen 7 (see below).

The reference is a recursive descent over indices, not a copy of the DFA. Its name lookup
(`RefLookup`) is an explicit table (`"a"` -> `"x"`, `"o#k"` -> `"y"`, else failure), not the machine's
`Lookup` function. A defect in `Lookup` is therefore visible to the oracle. (Before this review the
oracle called `Lookup`, so a `Lookup` defect was invisible; see Review.) A disagreement means the DFA
transcription and the intended semantics differ.

An invariant "output never contains an unexpanded `{name}`" was deliberately not used. `{{name}}`
legitimately expands to the literal `{name}`, so that statement is false as written.

## TLC result

Run from the spec directory. Sany: clean. Deadlock checking is left at the TLC default (on). No
deadlock is reported because the `Terminated` action stutters once `res /= "run"`, so terminal states
are not deadlocks.

`tlc EndpointTemplate.tla EndpointTemplate.cfg` (MaxLen 6, MaxStr 4):

```
Model checking completed. No error has been found.
364520 states generated, 308533 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 8.
```

55 987 initial states (every input of length 0..6). All four invariants hold.

`tlc EndpointTemplate.tla EndpointTemplate_len7.cfg` (MaxLen 7, MaxStr 4):

```
Model checking completed. No error has been found.
2217424 states generated, 1881501 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 9.
```

335 923 initial states. All four invariants hold.

## Mutation checks (scratch copies, not kept)

Each mutant was run in a scratch copy to show the invariants are not vacuous and that the bound
paths are exercised.

| Mutant | Config | Result |
|---|---|---|
| Probe `NeverOk == res /= "ok"` | MaxLen 6 | Violated at 56 302 states generated: success is reachable |
| Unbound name succeeds with empty output (`IF ~r.ok THEN Adv("Text", <<>>, out)` in `Subst`) | MaxLen 6 | `ResultMatchesReference` violated |
| `EmitChar` output bound removed | MaxLen 6 | `BoundRespected` violated |
| `Subst` substitution-append bound removed | MaxLen 6 | NOT detected: 364520 / 308533 states, no error (identical to the unmutated run) |
| `Subst` substitution-append bound removed | MaxLen 7 | `BoundRespected` violated |
| `Subst` keeps `nm` on success (`Adv("Text", nm, ...)`) | MaxLen 6 | `NameWellFormed` violated |
| `Lookup` accepts `"a#k"` (`base \in {<<"o">>, <<"a">>}`), oracle using the old shared `Lookup` | MaxLen 6 | NOT detected: 364537 / 308550 states, no error |
| Same `Lookup` mutant, oracle using `RefLookup` (current spec) | MaxLen 6 | `ResultMatchesReference` violated at 313 177 states generated |

## Findings

No bug found in `template.rs`. Each `step` arm (template.rs:27-34), the `Finish` check
(template.rs:19-21), the append bounds (template.rs:50-67, 88-96) and the `name#path` lookup
(template.rs:38-48) match the model and the reference over the modelled alphabet. Confidence and its
limits are in the Review section.

Observations, none confirmed as bugs:

1. **No unit tests in `template.rs`.** The file has no `#[cfg(test)]` module. Behaviour is covered
   by integration tests instead:
   - `tests/endpoints_errors.rs:141-171` (not 141-175): `"{"`, `"}"`, `"{}"`, `"{missing}"`,
     `"{p#supportsFIPS}"` and `"{{{unclosed"` must all be `Fault::Template`. The model also faults on
     all of these. Only `"{"`, `"}"` and `"{}"` are within MaxLen 6; the other three are 9, 16 and 11
     characters. Those tests bind `p` through `aws.partition`, while the model's env does not bind `p`,
     so the agreement is about the faulting input shape, not a shared environment.
   - `tests/endpoints_binding_bounds.rs:46-73`: exact-byte limit and one-more-byte overflow.
   - `tests/endpoints_attributes.rs`: `#` attribute paths and `{Region}` substitution.
2. **`exceptions.rs:248-261` (`expanded_matches`) is a second, partial template implementation.** It
   splits on `"{region}"` only and does not handle `{{`/`}}` escapes or other placeholders. It is
   used only to check derived endpoints against case data (`exceptions.rs:235-243`). Its input is
   `url_template` from `derive.rs`. When both probe URLs are equal, that is the raw `a.url` with no
   placeholder (`derive.rs:159-160`). A placeholder appears only via `regional_template`
   (`derive.rs:162`, `derive.rs:173-175`). So the template contains at most `{region}`, and literal
   braces would appear only if the evaluated URL contained them. The runtime does not rely on this
   code path alone: `substitute_region` (`crates/core/src/catalog/runtime/types/plan.rs:79-89`) also
   performs a plain `str::replace("{region}", region)` and rejects any `{` or `}` in the result, so a
   literal brace becomes a runtime error rather than a silent divergence. `sweep/src/execution/discovery.rs:199`
   does the same replacement.
3. **Retracted: placeholder-name mismatch.** The earlier concern was that the derived `{region}`
   (lowercase, `derive.rs:174`) would be expanded by `template.rs` with the rule-set env, where the
   binding is `Region` (`derive.rs:74`), and would fault as unbound. That does not happen. The derived
   `url_template` is never passed through `template::expand`. The runtime consumes it through
   `substitute_region` (plan.rs:83), which matches the lowercase `{region}` produced by `derive.rs`.
   The expander is entered only from rule-set strings: `template::expand` at `eval.rs:112`, and
   `template::expand_properties` at `eval.rs:171`.
   The capital/lowercase difference is a non-issue.

## Simplifications

- Alphabet is 6 characters. `.` is omitted, so multi-segment attribute paths are not exercised. Names
  containing `#` and `[`/`]` indexing are not modelled. `attr` on a string value always fails
  (functions.rs:62-70), which the model reflects.
- `MAX_STRING` is 4 characters rather than 16 384 bytes. Rust counts bytes. The model counts
  characters, which is equivalent for ASCII and the only inputs modelled. Multibyte UTF-8 is not
  modelled.
- Bound paths. The output-append bound (`EmitChar`) is reachable at MaxLen 6. The substitution-append
  bound (`Subst`) needs an output of at least 4 characters before a placeholder whose name is at
  least 3 characters, which is 7 input characters, so it is reachable only at MaxLen 7
  (`EndpointTemplate_len7.cfg`). The name-buffer bound (`NameChar`) never fires for any input that
  can succeed, since the only resolvable names are `a` and `o#k`.
- Fault kinds are not modelled. The machine and oracle distinguish only `ok` from `fault`, so a
  wrong `Fault` variant (for example `Bound` instead of `Template`) would not be caught. The `try_reserve`
  allocation failure (`Bound("allocation")`, template.rs:59-60) is not modelled.
- The env is fixed: one string, one object with one field, one unbound name. The model does not
  enumerate env shapes.
- Liveness is not checked. The machine always terminates, since each step consumes one character.

## Review

Reviewed 2026-12-08 by an independent reviewer. The README and model were checked against the Rust
source; the Rust source was not modified.

What was verified:
- Every `Step` disjunct against the match arms at template.rs:27-34 (guard, effect, and that each
  disjunct has exactly one target). The `Finish` check (template.rs:19-21), `Subst` (template.rs:38-48),
  `EmitChar`/`NameChar` (template.rs:50-67, 88-96) and `Lookup` against functions.rs:62-70 and
  eval.rs. No Rust transition is missing from the model and none in the model is impossible in Rust,
  within the modelled alphabet.
- Every citation in the model and README. Only one was wrong: the test range (now 141-171). Other
  citations (template.rs ranges, endpoints.rs:32, exceptions.rs:248-261, derive.rs:74/159-175,
  functions.rs:62-70) are correct.
- The oracle `Ref`: structurally independent of the DFA, but it shared `Lookup` with the machine.
  Fixed by adding `RefLookup` (an explicit table). Also replaced a `/\` whose second conjunct indexes
  `s[i+1]` out of range when `i = Len(s)` with a nested `IF`. Neither change alters the reachable
  state space of the main config: the distinct-state count is unchanged at 308533.
- Each cfg was run and its result recorded above. The main cfg's count is unchanged.
- Non-vacuity: all invariants were checked with mutants (table above). Found that `Subst`'s
  substitution-append bound was never reached at MaxLen 6 (removing it left the state space identical),
  so the MaxLen 7 cfg was added.
- The three findings were checked against the runtime. Finding 3 was retracted. Finding 2 was
  refined. The runtime substitution path (`substitute_region`) was found to be a second partial
  implementation.

What was changed:
- `EndpointTemplate.tla`: added `RefLookup` and used it in `Ref`; rewrote the `}`-at-`i < Len(s)`
  guard as nested `IF`. Comments updated.
- `EndpointTemplate_len7.cfg`: new config, `MaxLen = 7`.
- `README.md`: corrected the test range; the claim about the out-of-domain test inputs; the
  bound-path claim (substitution bound only at MaxLen 7); the mutation-check numbers (the earlier
  `NeverOk` value of 61 854 states was not reproduced; the measured value is 56 302); the earlier
  mutant description ("`IF FALSE THEN Fail`") replaced with the mutant actually run; retracted
  Finding 3; refined Finding 2; added the fault-kind, deadlock and oracle notes; added the len7 result.

Final TLC results after the fixes:
- `sany EndpointTemplate.tla`: no errors.
- `EndpointTemplate.cfg` (MaxLen 6, MaxStr 4): "Model checking completed. No error has been found."
  364520 states generated, 308533 distinct, depth 8. All four invariants hold.
- `EndpointTemplate_len7.cfg` (MaxLen 7, MaxStr 4): "Model checking completed. No error has been found."
  2217424 states generated, 1881501 distinct, depth 9. All four invariants hold.

Confidence that the model matches the code: high for the modelled behaviour (every match arm, the
final check, the append bounds and the lookup form were checked line by line, and the oracle now
has an independent lookup). Limits: the alphabet omits `.`, `[`/`]` and multibyte characters; the
fault variant is not checked; the env is fixed to one shape. Within those limits I expect no
divergence from template.rs.
