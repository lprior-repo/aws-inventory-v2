# CMDB UI Mesa shader cache

The CMDB UI's first frame can trigger long llvmpipe shader compilation on
managed CPU desktops. Mesa's shader cache is tied to the active driver/compiler
identity. This helper captures the database cache emitted by a local CMDB UI
frame run and installs that snapshot into a per-user writable cache on its
first launch. Later launches reuse the same Mesa cache, so its normal updates
remain writable.

Generate a cache package on the same managed desktop image and with the same
UI binary that will consume it. Regenerate after Mesa, the driver, or the UI
shader set changes. Mesa skips incompatible entries. Use a versioned user-cache
directory for the first launch with a newly generated package.

## Generate

Build the UI and harness, then generate the package on the target desktop image.

```sh
CMDB_UI_BIN=/path/to/cmdb-ui \
INVENTORY_HARNESS_BIN=/path/to/inventory-harness \
scripts/cmdb-ui-renderer-cache.sh generate /path/to/cmdb-ui-mesa-cache
```

Generation uses the existing PostgreSQL frame-scale fixture for two captures.
Each capture defaults to 12 seconds so the cold startup has time to reach the
scripted scene. Set `CMDB_RENDERER_CACHE_CAPTURE_SECONDS` to change that. The
package preserves Mesa's full `mesa_shader_cache_db` tree, including its driver
key, database partitions, and index.

## Launch

On first launch, choose a new per-user cache directory. The helper makes a
writable copy of the packaged Mesa database cache there and launches the app.

```sh
scripts/cmdb-ui-renderer-cache.sh run \
  /path/to/cmdb-ui-mesa-cache \
  "$HOME/.cache/cmdb-ui/renderer-v1" \
  -- /path/to/cmdb-ui --database-env INVENTORY_POSTGRES_URL
```

Use the same cache directory for every later launch. The helper keeps the
existing writable Mesa cache, including entries compiled since first launch.

The helper sets `MESA_DISK_CACHE_DATABASE=1` and `MESA_SHADER_CACHE_DIR` only
for the launched process. This selects the same Mesa-DB cache format used when
the package was generated and keeps cache files under the supplied user cache
directory.
