BEGIN { FS="\t" }
FILENAME ~ /commits/ { if($8+0>0){ m++; cm[$2"|"$3"|"$4]=m; crs[m]=$8+0; cts[m]=$6+0+$7+0 } ; next }
FILENAME ~ /calls/ {
  n++; st[n]=$6+0; el[n]=$7+0; ord[n]=st[n]; t3[n]=$3"|"$4"|"$5
  if(t3[n] in cm) ci[n]=cm[t3[n]]
  next
}
FILENAME ~ /scopes_dec/ {
  if($14+0>0 && $13+0>0){ ischild[ctrip2[$1]=$3"|"$4"|"$2]=1; ptrip[$3"|"$4"|"$2]=svc2[$13]"|"op2[$13]"|"reg2[$13] }
  svc2[$1]=$3; op2[$1]=$4; reg2[$1]=$5
  next
}
END {
  for(i=2;i<=n;i++){v=ord[i];j=i-1;while(j>=1&&ord[j]>v){ord[j+1]=ord[j];j--}ord[j+1]=v}
  nr=0; nc2=0
  for(i=1;i<=n;i++){
    if(!ci[i]) continue
    if(t3[i] in ischild) children[++nc2]=i; else { roots[++nr]=i }
  }
  for(a=1;a<=nr;a++) rk[a]=roots[a]
  for(a=2;a<=nr;a++){v=rk[a];je=el[v];b=a-1;while(b>=1&&el[rk[b]]<je){rk[b+1]=rk[b];b--}rk[b+1]=v}
  for(a=1;a<=nr;a++){ i=rk[a]; rcomp[i]=ord[a]+el[i] }
  for(a=1;a<=nc2;a++){
    i=children[a]; pt=ptrip[t3[i]]
    pc=0; found=0
    for(j=1;j<=n;j++){ if(t3[j]==pt && j in rcomp){ c=rcomp[j]; if(c>pc){pc=c;found=1} } }
    if(!found){ for(j=1;j<=n;j++){ if(t3[j]==pt){ c=st[j]+el[j]; if(c>pc) pc=c } } }
    slot=ord[nr+a]; if(pc>slot) slot=pc
    rcomp2[i]=slot+el[i]
  }
  k1=0; k2=0
  for(i=1;i<=n;i++){
    if(!ci[i]) continue
    r=crs[ci[i]]
    b=(i in rcomp)?rcomp[i]:rcomp2[i]
    for(z=1;z<=r;z++){ ob[++k1]=cts[ci[i]]; bd[++k2]=b }
  }
  for(x=2;x<=k1;x++){v=ob[x];j=x-1;while(j>=1&&ob[j]>v){ob[j+1]=ob[j];j--}ob[j+1]=v}
  for(x=2;x<=k2;x++){v=bd[x];j=x-1;while(j>=1&&bd[j]>v){bd[j+1]=bd[j];j--}bd[j+1]=v}
  printf "rows=%d row_calls=%d (roots=%d children=%d)\n", k1, nr+nc2, nr, nc2
  printf "OBSERVED per-row p50=%.3f p90=%.3f p99=%.3f max=%.3f\n", ob[int(k1*0.5)]/1e6, ob[int(k1*0.9)]/1e6, ob[int(k1*0.99)]/1e6, ob[k1]/1e6
  printf "BOUNDED  per-row p50=%.3f p90=%.3f p99=%.3f max=%.3f\n", bd[int(k2*0.5)]/1e6, bd[int(k2*0.9)]/1e6, bd[int(k2*0.99)]/1e6, bd[k2]/1e6
}
