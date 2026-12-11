# Production export byte budget
Verus and Flux check the real helper called by the serializer's byte-limited
writer. The compiled Rust body keeps the original std saturating addition.
Flux's pinned standard-library model specifies the intrinsic; the project
function itself is checked, not trusted or ignored. The Moon gate also checks
2,744 independent native boundary tuples and requires both verifiers to reject
strict inequality at the exact fit and wrapping accumulation.

Use ordinary Rust 1.100.0 and Moon 2.6.6. Set VERUS_BIN to official Verus
0.2026.12.06.d8ac11a, VERUS_RUSTUP_HOME to isolated Rust 1.100.1, and
FLUX_SYSROOT to the verified official Linux x86-64 Flux archive for commit
6f28665babc3ee1b37868e40e410e635985060ba (archive SHA-256
535326fa79a56de829225cb5c44456d82cde39279e6ce2734e6553400aca41f7).
Set FLUX_RUSTUP_HOME to a separate home with nightly-2026-11-23.

    PYTHONOPTIMIZE=2 moon run :formal-export-byte-budget --force

This verifies the arithmetic predicate, not JSON serialization, storage, or
crash durability. Native Writer tests separately check final exact LF, row
and byte counters, hash, and same file after rejected writes.
