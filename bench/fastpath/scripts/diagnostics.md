# Scheduled arrivals and nested XML output

Run from `bench/fastpath`. Both experiments use bounded synthetic fixtures
without contacting AWS.

```bash
cargo run --locked -p bench -- arrivals
cargo run --locked -p bench -- arrivals /path/to/authorized-offsets.tsv
```

The optional input must be a local regular file readable within three seconds.
It contains only monotonic integer offsets in milliseconds,
a tab and `views` or `resources` per chain. Limits are 4096 input bytes,
64 chains and a 10 second arrival window. Each mode has a 30 second timeout.
The default offers four chains every 25 ms for four waves. The closed loop
waits for a free chain slot before offering more work. The scheduled mode
uses absolute start deadlines. Both run four chains at most, four dependent
pages per chain and 16 items per page. Each admitted chain opens one
keep-alive TCP connection to a temporary IPv4 loopback server. The generated
Resource Explorer encoder, signer, HTTP client and decoder run on every chain.
The server checks the method, path, presence of SigV4 authorization, page size
and complete token on each request. It does not verify signature correctness.

Shared burst-one quotas admit one view page per 5 ms and one resource page
per 10 ms. The first chain receives HTTP 429 with Retry-After of one second
on its second page in each arm. Other quota collisions use Retry-After of
zero seconds. The client reads the numeric HTTP header and adds deterministic
1–4 ms jitter. The server rejects early retries. Each request fits in 8 KiB
and each fixture response body in 64 KiB. A page allows 256 retries.
Results require matching client and server page, throttle, header delay and
body-byte counts. Jitter is the sum of requested offsets, and elapsed time
includes connection setup, backoff and fixture work. Both arms must complete
before either result is printed.

This is a synthetic closed-loop versus scheduled comparison on one Tokio
runtime. An optional trace supplies arrival offsets and operation names only.
It excludes WAN latency, TLS, PostgreSQL and the production sweep scheduler.

```bash
out=$(mktemp -d)
cargo run --locked -p sdkxml -- nested "$out"
psql -X -qAt -v ON_ERROR_STOP=1 "$DISPOSABLE_DATABASE_URL" -f "$out/check.sql"
```

Use a disposable database permitting schema creation. Expect six JSON lines,
one per operation and item count. Keep results only if psql exits successfully.
The nested arm starts from identical four-page XML chains capped at 4 MiB per
page and 16 MiB of binary COPY per client per chain. The generated client stages
JSON in a temporary table and SQL projects the nested fields. The SDK writes
those paths directly. Both destinations are ordinary tables of identical
shape. The check enforces fixture counts, sparse and empty values and both
directions of EXCEPT ALL before publishing the case timings. Client timing
includes request generation and decoding. Database wall times include psql
COPY and projection but exclude DDL and the comparison. These are separate
timings, with the generated path first. The existing XML run and CPU arms
still use the SDK scalar-only projection.
