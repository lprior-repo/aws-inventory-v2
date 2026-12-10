# Across-page normalized PostgreSQL authority receipts

D12 follow-up pinned to AWS Inventory main `81e736a3376f11e06fa77967969cee9bdac4772c`.
Two distinct native-encoded raw discovery contexts, sharing parent, branch and
bindings, normalize to one ownership key. The actual `WORK` SQL returns 999
unrelated scopes then those aliases at positions 1,000 and 1,001. The production
Rust staging loop decodes and normalizes both, reduces each page, then upserts
both page results before resource/member miss accounting. The global marker is
separate and does not consult the combined prefix. Both actual root-selection
queries consume the scoped misses.

The 32-case bidirectional projection compares actual staged PostgreSQL receipts,
the TLC state machine and a compiled Verus classifier. The fixture varies the
two aliases' completion and prefix receipts and the unrelated scope's outcome.
A missing outcome on page one must survive a complete page two: replacing the
cross-page AND with overwrite falsely increments both misses and nominates the
resource. It fails in real native PostgreSQL, TLC and Verus. PG always rolls
back and removes its own loopback cluster; this is not an account-level
collector, deletion, crash, transaction commit, or complete native store proof.

Run `moon run :formal-pg-authority-pages` locally with Rust 1.100.0,
`PG18_ROOT` pointing at verified PostgreSQL 18.7, `TLA2TOOLS_JAR` for official
TLC 1.8.0, `VERUS_BIN` for the pinned Verus executable, and isolated
`VERUS_RUSTUP_HOME` containing Rust 1.100.1. The runner uses verified TLS
loopback only, validates exact source hashes and registry lock subset, and
runs its Rust build offline. Disk and run dependencies are equivalent to the
scoped SQLx fixture, not the CLI workspace. No AWS credentials needed.
