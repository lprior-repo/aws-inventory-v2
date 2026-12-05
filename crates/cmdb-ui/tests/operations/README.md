# Frame-scale operation

`frame-scale.sh` requires the GNU Coreutils `timeout` command. Each cold and
warm capture is bounded independently; the timeout runs inside the fixture
owner so PostgreSQL and fixture cleanup can finish before the operation
reports failure. Captures retain their logs and artifacts on timeout.

For slower software renderers, override the positive wall-time settings:

```sh
CMDB_FRAME_CAPTURE_TIMEOUT_S=300 \
CMDB_FRAME_CAPTURE_KILL_GRACE_S=10 \
  crates/cmdb-ui/tests/operations/frame-scale.sh
```

The default capture bound is 180 seconds with a 5-second kill grace. The
12-second frame interval remains controlled separately by `CMDB_FRAME_SECONDS`.
