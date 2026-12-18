import re, sys

def strip(path_in, path_out):
    with open(path_in) as f:
        lines = f.readlines()
    out = []
    i = 0
    n = len(lines)
    while i < n:
        line = lines[i]
        s = line.strip()
        # drop `use thiserror::Error;`
        if s == "use thiserror::Error;":
            i += 1
            continue
        # drop #[error(...)] attribute, possibly multi-line
        if s.startswith("#[error("):
            # consume until a line ending with )]
            j = i
            while j < n:
                t = lines[j].strip()
                if t.endswith(")]"):
                    break
                j += 1
            i = j + 1
            continue
        # derive list: remove ", Error"
        line = re.sub(r", Error\)", ")", line)
        line = re.sub(r"#\[derive\(Error, ", "#[derive(", line)
        # inline #[from] attr
        line = line.replace("#[from] ", "")
        out.append(line)
        i += 1
    with open(path_out, "w") as f:
        f.writelines(out)
    print(f"wrote {path_out}: {n} -> {len(out)} lines")

strip("crates/assessment/src/finance/bill.rs", "proof_bill.rs")
strip("crates/assessment/src/finance/cur2_adapter.rs", "proof_cur2_adapter.rs")