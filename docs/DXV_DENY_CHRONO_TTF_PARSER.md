# aws-inventory-v2-dxv: chrono and ttf-parser deny report

Worktree: `/home/lewis/src/isoloated/relations2`, branch `fix/dxv-deny`.
Bead: `aws-inventory-v2-dxv` (Deny lane clean).

## Result

Neither crate can be removed by an in-workspace edit. No crate was changed,
`deny.toml` was not edited, and no allow, skip, or ignore was added. The
acceptance clause "cargo tree --offline -i for each crate shows it gone, or
the report names the blocking path" is satisfied by the blocking paths below.

The date crate already in the workspace is `time = "=0.3.55"`
(`Cargo.toml:29`, used throughout `crates/assessment`). It is not the
problem: no first-party crate depends on `chrono` directly.

## Method

All trees were run with `/usr/bin/cargo tree --offline --workspace -i`
in `/home/lewis/src/isoloated/relations2` (the `--workspace` flag is
required; without it, dev-dependency-only paths such as `pdf-extract`
disappear and `ttf-parser` is ambiguous).

## chrono v0.4.46

```
chrono v0.4.46
└── parquet v60.2.0
    ├── aws-inventory v0.6.0
    └── inventory-assessment v0.6.0
        ├── aws-inventory v0.6.0
        ├── cmdb-ui v0.6.0
        │   └── cmdb-bench v0.6.0
        │   [dev-dependencies]
        │   └── aws-inventory v0.6.0
        └── inventory-cost-runners v0.6.0
            └── cmdb-ui v0.6.0 (*)
```

- First-party `chrono` usage: none. `grep -rn 'chrono::\|use chrono'`
  over `*.rs` and `*.toml` (excluding `Cargo.lock`) returns 0 hits.
- `parquet` is the sole parent. Its `Cargo.toml.orig:46` declares
  `chrono = { workspace = true }` with no `optional = true` and no
  feature gate; `[features]` in the same file never gates `chrono`.
  `parquet/src/record/api.rs` uses `chrono::{TimeZone, Utc}` unconditionally.
- Our declarations are `parquet = { version = "=60.2.0",
  default-features = false, features = ["snap"] }` in `Cargo.toml:148`,
  `crates/assessment/Cargo.toml:28`, and
  `crates/assessment/fuzz/Cargo.toml:32`. `snap` does not gate `chrono`;
  turning any feature off does not remove it.
- Upstream fix: the latest published `parquet` in the crates.io index,
  `60.3.0`, demotes `chrono` to `kind = "dev"` only. No published
  `parquet >= 60.3.0` removes `chrono` from normal dependencies. A
  real fix requires an upstream `parquet` post-`60.3.0` that drops
  `chrono` (or replaces it with `time`), or dropping `parquet` from
  the workspace. Offline cache holds only `parquet-60.2.0`.

## ttf-parser v0.24.1 (makepad)

```
ttf-parser v0.24.1 (git+https://github.com/makepad/makepad?rev=15cf31c3a0f67f762acf7c382b8322554b6415d3)
├── makepad-draw v2.0.0
│   └── makepad-widgets-core v2.0.0
│       └── makepad-widgets v2.0.0
│           └── cmdb-ui v0.6.0
│               └── cmdb-bench v0.6.0
│               [dev-dependencies]
│               └── aws-inventory v0.6.0
├── makepad-font-core v1.0.0
│   ├── makepad-draw v2.0.0 (*)
│   └── makepad-hal v1.0.0
│       ├── makepad-platform v2.0.0
│       │   └── makepad-draw v2.0.0 (*)
│       └── makepad-platform-video v1.0.0
│           └── makepad-platform v2.0.0 (*)
├── makepad-widgets-core v2.0.0 (*)
└── rustybuzz v0.18.0
    ├── makepad-draw v2.0.0 (*)
    └── makepad-font-core v1.0.0 (*)
```

- First-party `ttf-parser` usage: none. `crates/cmdb-ui/Cargo.toml:15`
  pulls `makepad-widgets` (git rev `15cf31c3a0f67f762acf7c382b8322554b6415d3`,
  `default-features = false`); the parser is mandatory in
  `makepad-draw/Cargo.toml:21` and `makepad-font-core/Cargo.toml:19`
  (`ttf-parser = { version = "0.24.1", path = "../libs/ttf-parser",
  features = ["gvar-alloc"] }`, no `optional = true`).
- Upstream fix: a makepad rev after `15cf31c3a0f67f762acf7c382b8322554b6415d3`
  in which `makepad-draw` / `makepad-font-core` drop `ttf-parser`.
  The latest registry `ttf-parser` is `0.25.1`, still unmaintained.

## ttf-parser v0.25.1 (lopdf / pdf-extract)

```
ttf-parser v0.25.1
└── lopdf v0.42.0
    └── pdf-extract v0.12.1
        [dev-dependencies]
        └── inventory-assessment v0.6.0
            ├── aws-inventory v0.6.0
            ├── cmdb-ui v0.6.0
            │   └── cmdb-bench v0.6.0
            │   [dev-dependencies]
            │   └── aws-inventory v0.6.0
            └── inventory-cost-runners v0.6.0
                └── cmdb-ui v0.6.0 (*)
```

- `lopdf-0.42.0/Cargo.toml.orig:52` declares `ttf-parser = "0.25.1"`
  unconditionally. Our declaration is `pdf-extract = "0.12"` in
  `crates/assessment/Cargo.toml:55` (`[dev-dependencies]`).
- Upstream fix: `lopdf >= 0.45.0` drops `ttf-parser` but adds `chrono`,
  so it only unblocks `ttf-parser` if the `parquet` chrono path is
  fixed first. `pdf-extract 0.12.1` pins `lopdf 0.42.0`.

## What was not done

- No crate was touched, so `bin/check` was not run for a changed crate;
  no date function was changed, so the existing time-zone and
  month-end tests are unchanged.
- `deny.toml` was not edited to allow, skip, or ignore anything.
- `cargo deny --locked check` still fails on these two advisories.
  The deny lane is not clean until upstream `parquet` and `makepad`
  (and `lopdf` / `pdf-extract`) publish the versions above.
