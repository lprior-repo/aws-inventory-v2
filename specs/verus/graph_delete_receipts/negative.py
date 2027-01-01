import subprocess, sys, tempfile
from pathlib import Path
from shutil import copyfile

native = [
    ('bypass-finish', '        snapshot.finish().await?;\n        return client.delete_node', '        return client.delete_node'),
    ('premature-ack', '        client.delete_node(key).await.map_err(entry_graph_error)?;', '        store.ack_projection(ProjectionAck::new(key.clone(), entry.revision)?).await?;\n        client.delete_node(key).await.map_err(entry_graph_error)?;'),
    ('tombstone-opens', '    if entry.deleted {\n        client.delete_node', '    if entry.deleted {\n        let _snapshot = store.begin_projection_snapshot().await?;\n        client.delete_node'),
]
verus = [
    ('bypass-finish', 'Phase::Read => State { phase: if outcome == Receipt::Ok { Phase::Finish }', 'Phase::Read => State { phase: if outcome == Receipt::Ok { Phase::Delete }'),
    ('premature-ack', 'Receipt::Failed => State { phase: Phase::Failed, ..s },', 'Receipt::Failed => State { phase: Phase::Failed, ack_attempt: true, ..s },'),
    ('tombstone-opens', 'opened: false, finished: false, applied: false', 'opened: tombstone, finished: false, applied: false'),
]
def mutate(text, old, new):
    if text.count(old) != 1:
        raise SystemExit("mutation must have exactly one target")
    return text.replace(old, new)

if len(sys.argv) != 3:
    raise SystemExit("usage: negative.py VERUS RUSTC")
if not Path(__file__).with_name("pinned_inputs.py").is_file():
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins
exe = Path(sys.argv[1]).resolve()
env = pins.verus_env(exe)
for name, old, new in native:
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        copyfile('native.rs', tmp/'native.rs')
        (tmp/'extracted.inc').write_text(mutate(Path('extracted.inc').read_text(), old, new))
        compiler = subprocess.run([sys.argv[2], '--edition=2024', '-Dwarnings', 'native.rs', '-o', 'native'],
                                  cwd=tmp, capture_output=True, text=True, timeout=60)
        if compiler.returncode:
            raise SystemExit(f'{name} native compilation failed: {compiler.stdout}{compiler.stderr}')
        r=subprocess.run(['./native'], cwd=tmp, capture_output=True, text=True, timeout=30)
        if r.returncode != 101 or 'assertion `left == right` failed' not in r.stderr:
            raise SystemExit(f'{name} native negative control failed {r.stderr}')
        print(f'native {name}: trace oracle rejected')
for name, old, new in verus:
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        (tmp/'adapter_verus.rs').write_text(mutate(Path('adapter_verus.rs').read_text(), old, new))
        r=subprocess.run([str(exe), 'adapter_verus.rs'], cwd=tmp, env=env, capture_output=True, text=True, timeout=30)
        if r.returncode != 1 or 'postcondition not satisfied' not in r.stderr:
            raise SystemExit(f'{name} Verus negative control failed {r.stderr} {r.stdout}')
        print(f'Verus {name}: inductive postcondition rejected')
