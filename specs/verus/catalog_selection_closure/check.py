"""Fail-closed comparison of a finite catalog selection fixture."""
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
PINS = {
    "crates/core/src/catalog/runtime/service_selection.rs":
        "2d39c49818b54ffd4066005aa4bb48a4bd2e4d72592a03cbced08fd8fe94c0eb",
    "crates/core/src/catalog/runtime/decode/plans/context.rs":
        "30001f80a2c2c47615f1710dd8ff0196ec09ec0e3e089f536095eefb0944d93e",
}

def require(ok, message):
    if not ok:
        raise RuntimeError(message)

def command(args, cwd, expected=0, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=120, text=True)
    require(result.returncode == expected, result.stdout)
    return result.stdout

def pinned(path, digest):
    contents = path.read_bytes()
    require(sha256(contents).hexdigest() == digest, f"re-review changed input: {path}")
    return contents

def once(source, before, after):
    require(source.count(before) == 1, f"bad mutation site: {before}")
    return source.replace(before, after)

def receipts(matches):
    out = {}
    for key, value in matches:
        key, value = int(key), int(value)
        require(out.get(key, value) == value, f"ambiguous receipt for {key}")
        out[key] = value
    require(set(out) == set(range(16)), "incomplete receipts")
    return out

def main():
    root = HERE.parents[2]
    if os.environ.get("CATALOG_SOURCE_ROOT"):
        root = Path(os.environ["CATALOG_SOURCE_ROOT"]).resolve()
    a,b = (pinned(root/name, digest).decode() for name,digest in PINS.items())
    start = b.index("pub(crate) fn producers(")
    end = b.index("\nfn parent_index(", start)
    jar = Path(os.environ["TLA2TOOLS_JAR"]).resolve()
    verus = Path(os.environ["VERUS_BIN"]).resolve()
    pinned(jar, "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    pinned(verus, "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    pinned(verus.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    verus_env = dict(os.environ)
    verus_env.pop("RUSTUP_TOOLCHAIN", None)
    verus_env["RUSTUP_HOME"] = os.environ["VERUS_RUSTUP_HOME"]
    substitutions = {
        "reverse": ("connect(&mut links, child, parent)?;", "connect(&mut links, parent, child)?;"),
        "branch": (".flat_map(|branch| branch.bindings.iter()),", ".flat_map(|branch| branch.bindings.iter()).filter(|_| false),"),
        "tag": (".chain(tag_parents(plan))", ".chain(tag_parents(plan).filter(|_| false))"),
        "bootstrap": ("let roots = roots(&names, selectors)?;",
            "let mut roots = roots(&names, selectors)?; roots.extend(self.plans.iter().enumerate().filter(|(_,p)| bootstrap(p)).map(|(i,_)| i));"),
    }
    with TemporaryDirectory(prefix="catalog-closure-") as d:
        w = Path(d)
        for name in ("native.rs","closure.rs","CatalogClosure.tla"):
            shutil.copyfile(HERE/name,w/name)
        (w/"producers.rs").write_text(b[start:end])
        def native(src):
            (w/"service_selection.rs").write_text(src)
            command(["rustc","--edition=2024","-Dwarnings","native.rs","-o","native"],w)
            return command([str(w/"native")],w)
        raw = native(a)
        native_rows = receipts(re.findall(r"(?m)^(\d+),(\d+)$",raw))
        command([str(w/"native"),"--guards"],w)
        verus_log = command([str(verus),"--compile","closure.rs"],w,env=verus_env)
        require("2 verified, 0 errors" in verus_log, verus_log)
        require(raw == command([str(w/"closure")],w), "native/Verus receipt bytes differ")
        for variant in ("good", *substitutions):
            (w/"check.cfg").write_text(f'SPECIFICATION Spec\nINVARIANT Parity\nCONSTANT Fault = "{variant}"\n')
            log = command(["java","-Xmx192m","-cp",str(jar),"tlc2.TLC","-workers","1",
                           "-metadir",f"states-{variant}","-config","check.cfg","CatalogClosure"],
                          w,expected=0 if variant=="good" else 12)
            matched = re.findall(r'<<"CATALOG",\s*(\d+),\s*(\d+)>>',log)
            if variant=="good":
                require("241 states generated, 151 distinct states found" in log,log)
                require(native_rows == receipts(matched), "native/TLC receipt set differs")
            else:
                require("Invariant Parity is violated" in log,log)
                mutated_rows=receipts(re.findall(r"(?m)^(\d+),(\d+)$",native(once(a,*substitutions[variant]))))
                witnesses={(key,val) for key,val in mutated_rows.items() if native_rows[key]!=val}
                require(any((int(k),int(v)) in witnesses for k,v in matched),f"{variant}: no exact common witness")
                print(f"{variant}: {len(witnesses)} mismatches and shared TLC witness")
        spec = (w/"closure.rs").read_text()
        for label,before,after,antecedent,new_antecedent in (
            ("omit branch", "let branch = plain | (if plain & 2 != 0 { 4 } else { 0 });","let branch = plain;", "branch == plain | (if plain & 2u8 != 0 { 4u8 } else { 0u8 }),", "branch == plain,"),
            ("omit tag", "let tag = branch | (if branch & 4 != 0 { 8 } else { 0 });","let tag = branch;", "tag == branch | (if branch & 4u8 != 0 { 8u8 } else { 0u8 }),", "tag == branch,"),
            ("bootstrap in roots", "let roots = (mask & 7) | (if mask & 8 != 0 { 64 } else { 0 });","let roots = (mask & 7) | 64;", "roots == (mask & 7u8) | (if mask & 8u8 != 0 { 64u8 } else { 0u8 }),", "roots == (mask & 7u8) | 64u8,"),
        ):
            (w/"fault.rs").write_text(once(once(spec,before,after),antecedent,new_antecedent))
            log=command([str(verus),"fault.rs"],w,expected=1,env=verus_env)
            require("`bit_vector` assertion not satisfied" in log,log)
            print(f"Verus rejects {label}")
        print("16 exact native/TLC/Verus pairs; 151 distinct TLC states")
        print(f"native/Verus receipt SHA256 {sha256(raw.encode()).hexdigest()}")

if __name__ == "__main__":
    main()
