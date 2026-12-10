import os
from pathlib import Path
import re
p=Path(os.environ["UI_REVISION_PROTOCOL_RS"]).read_text()
m=re.search(r"\|value\|\s*\{\s*(value\.checked_add\(1\))\s*\}", p)
n=re.search(r"\.map\(\|previous\| (previous\.saturating_add\(1\))\)",p)
if not m or not n:
    raise SystemExit("Unrecognized production operation")
template=Path("receipt.verus.template").read_text()
body=template.replace("SOURCE_CHECKED_CALLBACK",m[1]).replace("SOURCE_PREVIOUS_TO_REVISION",n[1])
Path("receipt.rs").write_text(body)
Path("receipt_mutant.rs").write_text(body.replace(m[1],"Some(value.saturating_add(1))"))
