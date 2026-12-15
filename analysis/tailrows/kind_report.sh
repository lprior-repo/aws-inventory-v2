#!/bin/bash
cd /tmp/tailrows
while read k; do
  ops=$(grep -F "$k	" kind_ops.tsv | cut -f2 | paste -sd'|')
  [ -z "$ops" ] && { echo "$k|NOOPS"; continue; }
  IFS='|' read -ra OPLIST <<< "$ops"
  for op in "${OPLIST[@]}"; do
    svc=${op%%|*}; opn=${op#*|}
    # calls stats
    gawk -F'\t' -v svc="$svc" -v opn="$opn" '
      $3==svc && $4==opn {
        n++; s[n]=$6/1e6; e[n]=$7/1e6; a[n]=$8; c[$9]++
        if(n==1||$6/1e6<mn) mn=$6/1e6
        if($6/1e6>mx) mx=$6/1e6
        es+=$7; as+=$8
        regions[$5]++
      }
      END {
        if(n==0){print "NOCALLS"; next}
        # median elapsed
        for(i=1;i<=n;i++) se[i]=e[i]
        # simple insertion sort
        for(i=2;i<=n;i++){v=se[i];j=i-1;while(j>=1&&se[j]>v){se[j+1]=se[j];j--}se[j+1]=v}
        med=se[int(n/2)+ (n%2?1:0)]
        printf "n=%d send=[%.2f,%.2f] el_med=%.2f el_sum=%.2f retries=%d regions=%d", n, mn, mx, med*1000, es*1000, as-n, length(regions)
        cls=""
        for(x in c) cls=cls x":"c[x]" "
        printf " class=%s", cls
        # top regions
        best=""
        for(x in regions){ if(regions[x]>2){best=best x":"regions[x]" "} }
        printf " topreg=%s", best
      }' calls.tsv
    printf "  <== %s %s\n" "$k" "$op"
  done
done < top30.txt
