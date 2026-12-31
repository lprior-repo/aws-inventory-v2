NF != 3 || $1 !~ /^[0-9]+(\.[0-9]+)?$/ || $3 !~ /^[0-9]+$/ { have = 0; next }
{
    if (have && $3 >= previous) {
        second = int($1 - t0)
        tx[second] += $3 - previous
        seen = 1
    }
    previous = $3
    have = 1
}
END {
    printf "tx_MB_by_second:"
    if (!seen) printf " NA"
    else for (i = 0; i <= second; i++)
        printf " %s", i in tx ? sprintf("%.1f", tx[i] / 1e6) : "NA"
    print ""
}
