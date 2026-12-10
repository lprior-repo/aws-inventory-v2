# Verus fleet settled-work receipt

This is the normalized executable decision function for the TLA+ receipt
model at ../../tla/fleet_account_deadline. Its contract proves cancellation
priority, timeout without caller cancellation, interrupted ambiguity
preservation, and unchanged uninterrupted receipts. It is not a proof of
the surrounding async driver or PostgreSQL. See the TLA+ README for the
production source pin, input classes and native copy-minimized oracle.

Verus tool pin: official 0.2026.12.06.d8ac11a, release archive SHA-256
48b15010f46aa5a8f9bf3452dd8729643db2b99bd536dc74367310e15a156d0e,
isolated Rust toolchain 1.100.1. Compile the verifier in a scratch directory
with verus --compile settlement.rs. Its executable prints the same normalized
tuple format as TLC. Compare all 116 rows, not only the Verus summary.

Pinned run: 1 verified, 0 errors; 116 executable rows byte-identical to
the extracted production oracle, with the same tuple set as TLC. A negative
control replacing (expected,k) in the k == 3 branch with (expected,code)
failed verification (0 verified, 1 error).
