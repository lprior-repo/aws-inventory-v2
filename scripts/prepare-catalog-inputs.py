"""Materialize reviewed catalog sources from Git before running catalog-bootstrap.

Run from the repository root with Git LFS installed. Missing LFS objects
are fetched on demand. A shallow clone may need to fetch the revision printed on failure.
"""
import hashlib
from pathlib import Path
import subprocess


REVISION = "fabcbd702dad135aace124ae477add0685afc99e"
TREE = "6277fb72dfe8544e3f9135ee0fdf788b2af48f17"


def git(*args):
    return subprocess.check_output(["git", "--no-replace-objects", *args])


def prepare():
    try:
        entries = git("ls-tree", "-rz", TREE)
    except subprocess.CalledProcessError as error:
        raise SystemExit(f"Missing reviewed sources. Run git fetch --no-tags origin {REVISION}") from error

    pending = {}
    inputs = set(Path("crates/catalog-tool/src/catalog_inputs.txt").read_text().splitlines())
    for entry in entries.rstrip(b"\0").split(b"\0"):
        header, name = entry.decode().split("\t", 1)
        mode, kind, oid = header.split()
        relative = Path(name)
        if mode != "100644" or kind != "blob" or relative.is_absolute() or ".." in relative.parts:
            raise SystemExit(f"Unexpected catalog entry {name}")
        path = Path("catalog") / relative
        if path.is_symlink() or any(parent.is_symlink() for parent in path.parents):
            raise SystemExit(f"Refusing symlink at {path}")
        # This historical tree also contains compiler output. Bootstrap
        # publishes the current report and pins it in MANIFEST.sha256.
        if name == "aws-relations.report":
            continue
        if str(path) not in inputs:
            raise SystemExit(f"Unlisted reviewed source {path}")
        inputs.remove(str(path))
        data = git("cat-file", "blob", oid)
        if hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest() != oid:
            raise SystemExit(f"Invalid Git object for {path}")
        if data.startswith(b"version https://git-lfs.github.com/spec/v1\n"):
            _, oid_line, size = data.decode().splitlines()
            digest = oid_line.removeprefix("oid sha256:")
            # An existing source is verified even if LFS smudging is disabled.
            data = (path.read_bytes() if path.exists() else
                    subprocess.check_output(["git", "lfs", "smudge", str(path)], input=data))
            if len(data) != int(size.removeprefix("size ")) or hashlib.sha256(data).hexdigest() != digest:
                raise SystemExit(f"Missing or modified LFS input at {path}. Verify git lfs fetch origin {REVISION}")
        if path.exists():
            if path.read_bytes() != data:
                raise SystemExit(f"Local source differs from reviewed input at {path}")
        else:
            pending[path] = data

    if inputs:
        raise SystemExit(f"Reviewed tree is missing {sorted(inputs)}")
    # Complete verification before creating anything. Never overwrite local work.
    for path, data in pending.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as output:
            output.write(data)
    print(f"Verified catalog tree {TREE}, restored {len(pending)} files")


if __name__ == "__main__":
    prepare()
