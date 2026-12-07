# AWS Inventory v2: local draft PR helper

This standalone Rust helper runs quick local preflight, then optionally pushes
the exact commit it checked and opens a draft PR. It does not change any GitHub
workflow, skip required GitHub jobs, or run the optimized release build.

## Set up once

From the repository root, use Git and the repository's pinned
Rust toolchain. To publish, also install GitHub CLI and sign
in locally with an account that can push to the repository.

```sh
rustc --edition 2024 scripts/inventory-pr.rs -o "$HOME/inventory-pr"
```

## Every PR

Commit your changes on a feature branch based on current origin/main. Run:

```sh
"$HOME/inventory-pr" --open
```

Without `--open`, it only fetches main and checks the branch; it never pushes or
opens a PR. The default Rust check is scoped to `inventory-core`. For changes
in a different package, name it explicitly. Add `--test` only when you want that
package's tests in addition to the check:

```sh
"$HOME/inventory-pr" --package inventory-read --test --open
```

The helper checks Git whitespace and runs a locked Cargo check for the selected
package, then refuses publication if the working tree or head
changed. It pushes normally (no force), opens a draft with a title and body from
the branch commits, or prints the existing open PR. It never commits, rebases,
merges, or installs tools. It does not gate your PR on workspace-wide rustfmt (which also
visits generated SDK code). A first Cargo run may still download dependencies.
Tests for packages requiring generated models/catalogs need the repo's normal
setup first. A passing preflight is not a native Windows/Linux/macOS release
receipt or an AWS Emulator test.
