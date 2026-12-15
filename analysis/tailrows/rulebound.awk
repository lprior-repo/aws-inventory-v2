BEGIN { FS="\t" }
FILENAME ~ /commits/ { if($8+0>0) rows3[$2"|"$3"|"$4]=1; next }
FILENAME ~ /calls/ {
  n++; svc[n]=$3; op[n]=$4; reg[n]=$5; st[n]=$6+0; el[n]=$7+0
  ord[n]=st[n]
  t3[n]=$3"|"$4"|"$5
  if(t3[n] in rows3) rowcall[n]=1
  next
}
END {
  # sort ord (actual release schedule)
  for(i=2;i<=n;i++){v=ord[i];j=i-1;while(j>=1&&ord[j]>v){ord[j+1]=ord[j];j--}ord[j+1]=v}
  # rule filter passed via -v rule
  nr=0
  for(i=1;i<=n;i++){
    if(!rowcall[i]) continue
    if(rule!="" && index(rule, t3[i])!=1 && index(rule, svc[i]"|"op[i]"|")!=1 && index(rule, svc[i]"|")!=1) continue
    roots[++nr]=i
  }
  # sort by elapsed desc
  for(a=1;a<=nr;a++) rk[a]=roots[a]
  for(a=2;a<=nr;a++){v=rk[a];je=el[v];b=a-1
    while(b>=1&&el[rk[b]]<je){rk[b+1]=rk[b];b--}
    rk[b+1]=v
  }
  maxc=0; maxat=""
  for(a=1;a<=nr;a++){
    i=rk[a]; comp=ord[a]+el[i]
    if(comp>maxc){maxc=comp; maxat=t3[i]" rank="a" rel="ord[a]/1e6" dur="el[i]/1e6}
  }
  printf "rule=%s calls=%d bound=%.3fs last=(%s)\n", (rule==""?"ALL":rule), nr, maxc/1e6, maxat
}
