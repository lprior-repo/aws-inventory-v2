# Control report stream receipt

Pinned source: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`; client blob
`1c9476a875fb0275168f0de14e45d200f8ce05d8`. This models the client-side
delivery part of backlog #25, not server authorization, persisted job status,
or the inventory snapshot exporter.

| Model action or field | Exact source |
| --- | --- |
| Header | `crates/control/src/client.rs:106–118`: connect, send report request, decode report header and check declared byte budget before receiving |
| ReadData, read | `client.rs:135–147`: obtain a nonempty data frame, checked increment under declared length, then hash received data |
| AcceptWrite, written | `client.rs:148–149`: await write of that frame to the caller-provided sink before reading the next frame |
| VerifyEnd, verified | `client.rs:150–156`: exact byte count reached, then verify End, empty end body, and final digest together; `server.rs:125–140` is the nominal report sender |
| AcceptFlush, flushed | `client.rs:157–158,118–119`: flush the sink before returning the successful declared-length/digest receipt |
| Fail | `client.rs:98–105,112–116,118–125,138–157`: caller owns publication; errors, timeout and biased cancellation can leave already accepted sink bytes |
| Terminal | Returned Result, no further operations in this invocation; no claim that a retry rewinds or that flush is fsync |

A tiny two-byte, two-frame bounded check distinguishes accepted sink bytes from
successful client delivery. It does not model digest algorithm correctness,
wire encoding, exact time/race ordering, filesystem durability, a second
invocation, or whether the caller actually publishes its output. No source
code changed and no runtime test or live service was run.

TLC 1.8.0, one worker, 192 MiB maximum heap, official jar SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`:

| Config | Distinct | Result |
| --- | ---: | --- |
| Source | 14 | Type/prefix/verified-receipt invariants pass |
| EarlyReceipt | 9 | Expected ReceiptVerified violation after all bytes but before End validation |
| SkipFlush | 12 | Expected ReceiptVerified violation after End validation but before sink flush |
| FailurePrefix | 7 | Expected NoFailurePrefix violation; verified error does not mean zero accepted bytes |
| SuccessReach | 13 | Expected NoSuccessfulReceipt violation; a valid receipt is reachable |
