import json
import math
import os
import statistics
import subprocess
import sys
from pathlib import Path


old, new, report = sys.argv[1:]
results = {}
for lanes, batch, flush_us in ((2, 1, 500), (2, 8, 500), (2, 32, 5000)):
    configuration = {}
    for pair in range(8):
        for variant, executable in ((('base', old), ('revised', new)) if pair % 2 == 0 else (('revised', new), ('base', old))):
            run = subprocess.run(
                [executable, '--ignored', '--exact', 'cases::codex_writer_lanes::measure_same_account_writer_lanes', '--nocapture'],
                check=True,
                env=dict(os.environ, WRITER_LANES=str(lanes), WRITER_BATCH_PAGES=str(batch), WRITER_FLUSH_US=str(flush_us)),
                capture_output=True,
                text=True,
                timeout=60,
            )
            found = [line.split('WRITER-LANES ', 1)[1] for line in run.stdout.splitlines() if 'WRITER-LANES ' in line]
            assert len(found) == 1, run.stdout
            sample = json.loads(found[0])
            assert sample['pages'] == len(sample['page_us']) == 64
            assert (sample['lanes'], sample['batch'], sample['flush_us']) == (lanes, batch, flush_us)
            if pair:
                configuration.setdefault(variant, []).append(sample)
    results[f'{lanes}-{batch}-{flush_us}'] = configuration

hashes = {row['sha256'] for config in results.values() for samples in config.values() for row in samples}
assert len(hashes) == 1, hashes
for config, variants in results.items():
    for variant, rows in variants.items():
        page_times = sorted(t for row in rows for t in row['page_us'])
        print(config, variant, 'median_wall_us=', statistics.median(row['wall_us'] for row in rows),
              'p95_page_us=', page_times[math.ceil(len(page_times) * .95) - 1],
              'median_batches=', statistics.median(row['batches'] for row in rows), flush=True)
print('Identical ordered committed identity/content hash across both revisions and all configurations:', hashes.pop(), flush=True)
Path(report).write_text(json.dumps(results, indent=2) + '\n')
