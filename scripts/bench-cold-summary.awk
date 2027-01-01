# Summarize sampled rows without confusing missing observations with zero.
function seconds(value, seen) {
    return seen ? sprintf("%.1f", value) : "NA"
}
NF != 3 || $1 !~ /^[0-9]+(\.[0-9]+)?$/ || $2 !~ /^[0-9]+$/ { next }
{
    t = $1 - t0
    n = $2 + 0
    if (t <= 12) {
        at12 = n
        seen_at12 = 1
    }
    if (!seen_first && n > 0) {
        first = t
        seen_first = 1
    }
    # A zero final population has no positive completion threshold.
    if (final > 0) {
        if (!seen_h && n >= final * 0.5) {
            h = t
            seen_h = 1
        }
        if (!seen_n9 && n >= final * 0.9) {
            n9 = t
            seen_n9 = 1
        }
        if (!seen_n99 && n >= final * 0.99) {
            n99 = t
            seen_n99 = 1
        }
        if (!seen_all && n >= final) {
            all = t
            seen_all = 1
        }
    }
}
END {
    printf "first_row_s=%s rows_at_12s=%s p50_s=%s p90_s=%s p99_s=%s all_rows_s=%s\n", \
        seconds(first, seen_first), seen_at12 ? sprintf("%d", at12) : "NA", \
        seconds(h, seen_h), seconds(n9, seen_n9), seconds(n99, seen_n99), seconds(all, seen_all)
}
