#!/usr/bin/env python3
"""Convert a private samply JSON profile to sanitized perf-script stack lines."""
import argparse
from collections import Counter, defaultdict
import gzip
import json
from pathlib import Path
import re
import subprocess
import sys


ADDR2LINE_BATCH = 512
CONTROL = re.compile(r"[\x00-\x1f\x7f]+")


def safe_symbol(value):
    if not isinstance(value, str):
        return ""
    return " ".join(CONTROL.sub(" ", value).split())


def allowed_libraries(profile, binary_arg):
    binary = Path(binary_arg).resolve(strict=True)
    if not binary.is_file():
        raise ValueError("explicit binary must be a regular file")
    usr_lib = Path("/usr/lib").resolve(strict=True)
    allowed = {}
    skipped = 0
    for index, library in enumerate(profile.get("libs", [])):
        raw_path = library.get("path") if isinstance(library, dict) else None
        if not isinstance(raw_path, str) or not raw_path:
            skipped += 1
            continue
        candidate = Path(raw_path)
        try:
            resolved = candidate.resolve(strict=True)
        except (OSError, RuntimeError):
            skipped += 1
            continue
        permitted = resolved == binary
        if candidate.is_absolute():
            try:
                resolved.relative_to(usr_lib)
                permitted = permitted or resolved.is_file()
            except ValueError:
                pass
        if not permitted or not resolved.is_file():
            skipped += 1
            continue
        basename = safe_symbol(resolved.name)
        if not basename or "/" in basename or "\\" in basename:
            skipped += 1
            continue
        allowed[index] = (resolved, basename)
    return binary, allowed, skipped


def library_for_frame(thread, frame_index, libraries):
    frame_table = thread["frameTable"]
    function_index = frame_table["func"][frame_index]
    function_table = thread["funcTable"]
    if not isinstance(function_index, int) or not 0 <= function_index < function_table["length"]:
        return None
    resource_index = function_table["resource"][function_index]
    resources = thread["resourceTable"]
    if not isinstance(resource_index, int) or not 0 <= resource_index < resources["length"]:
        return None
    library_index = resources["lib"][resource_index]
    if not isinstance(library_index, int):
        return None
    return libraries.get(library_index)


def resolve_addresses(objects):
    """Return (object path, address) -> demangled symbol; never emit tool output."""
    symbols = {}
    for object_path, addresses in objects.items():
        ordered = sorted(addresses)
        for start in range(0, len(ordered), ADDR2LINE_BATCH):
            batch = ordered[start : start + ADDR2LINE_BATCH]
            try:
                result = subprocess.run(
                    ["addr2line", "-f", "-C", "-e", str(object_path),
                     *(f"0x{address:x}" for address in batch)],
                    text=True,
                    capture_output=True,
                    check=False,
                    timeout=30,
                )
            except (OSError, subprocess.SubprocessError):
                continue
            lines = result.stdout.splitlines()
            for offset, address in enumerate(batch):
                symbol = safe_symbol(lines[offset * 2]) if offset * 2 < len(lines) else ""
                if result.returncode == 0 and symbol and symbol != "??":
                    symbols[(object_path, address)] = symbol
    return symbols


def convert(profile, libraries):
    objects = defaultdict(set)
    pending = []
    skipped_frames = 0
    js_frames = {}

    for thread_index, thread in enumerate(profile.get("threads", [])):
        frames = thread.get("frameTable", {})
        functions = thread.get("funcTable", {})
        strings = thread.get("stringArray", [])
        for frame_index in range(frames.get("length", 0)):
            function_index = frames["func"][frame_index]
            if not isinstance(function_index, int) or not 0 <= function_index < functions.get("length", 0):
                skipped_frames += 1
                continue
            if functions["isJS"][function_index]:
                name_index = functions["name"][function_index]
                name = strings[name_index] if isinstance(name_index, int) and name_index < len(strings) else ""
                name = safe_symbol(name)
                if "/" in name or "\\" in name or "://" in name:
                    name = "[javascript]"
                if name:
                    js_frames[(thread_index, frame_index)] = name
                else:
                    skipped_frames += 1
                continue
            library = library_for_frame(thread, frame_index, libraries)
            if library is None:
                # Exclude anonymous and non-allowlisted mappings without exposing their paths.
                skipped_frames += 1
                continue
            address = frames.get("address", [None] * frames["length"])[frame_index]
            if not isinstance(address, int) or address < 0:
                skipped_frames += 1
                continue
            object_path, basename = library
            objects[object_path].add(address)
            pending.append((thread_index, frame_index, object_path, address, basename))

    resolved = resolve_addresses(objects)
    names = dict(js_frames)
    dsos = {key: "javascript" for key in js_frames}
    unknown = 0
    symbolized = 0
    for thread_index, frame_index, object_path, address, basename in pending:
        key = (thread_index, frame_index)
        symbol = resolved.get((object_path, address))
        if symbol:
            names[key] = symbol
            symbolized += 1
        else:
            names[key] = "[unknown]"
            unknown += 1
        dsos[key] = basename

    stacks = Counter()
    max_depth = 0
    skipped_samples = 0
    input_samples = 0
    for thread_index, thread in enumerate(profile.get("threads", [])):
        samples = thread.get("samples", {})
        input_samples += samples.get("length", 0)
        table = thread.get("stackTable", {})
        prefix = table.get("prefix", [])
        frame_ids = table.get("frame", [])
        for leaf in samples.get("stack", []):
            chain = []
            seen = set()
            current = leaf
            while isinstance(current, int) and 0 <= current < table.get("length", 0) and current not in seen:
                seen.add(current)
                frame_index = frame_ids[current]
                key = (thread_index, frame_index)
                if key in names:
                    chain.append((names[key], dsos[key]))
                current = prefix[current]
            if not chain:
                skipped_samples += 1
                continue
            stacks[tuple(chain)] += 1
            max_depth = max(max_depth, len(chain))

    for stack, count in stacks.items():
        for _ in range(count):
            # flamegraph.py counts unindented perf-script sample headers.
            print("sample:")
            for index, (symbol, basename) in enumerate(stack):
                # A synthetic address satisfies flamegraph.py's parser; no sampled IP is emitted.
                print(f"    {index:x} {symbol} ({basename})")
            print()

    stats = dict(input_samples=input_samples, emitted_samples=sum(stacks.values()),
                 distinct_stacks=len(stacks), max_depth=max_depth,
                 skipped_samples=skipped_samples, skipped_frames=skipped_frames,
                 symbolized_frames=symbolized, unknown_frames=unknown,
                 allowlisted_objects=len(objects))
    print(json.dumps(stats, separators=(",", ":")), file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path)
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    try:
        with gzip.open(args.profile, "rt", encoding="utf-8") as stream:
            profile = json.load(stream)
        _, libraries, skipped_libraries = allowed_libraries(profile, args.binary)
        convert(profile, libraries)
        # Keep diagnostics aggregate-only; never print profile paths or raw rows.
        print(json.dumps({"skipped_libraries": skipped_libraries}, separators=(",", ":")), file=sys.stderr)
    except (OSError, ValueError, KeyError, TypeError, IndexError, json.JSONDecodeError):
        print("profile conversion failed; check input, binary, and object allowlist", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
