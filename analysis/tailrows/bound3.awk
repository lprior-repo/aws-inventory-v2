BEGIN { FS="\t" }
FILENAME ~ /commits/ { if($8+0>0) rows3[$2"|"$3"|"$4]=1; next }
FILENAME ~ /calls/ {
  n++; svc[n]=$3; op[n]=$4; reg[n]=$5; st[n]=$6+0; el[n]=$7+0
  ord[n]=st[n]; t3[n]=svc[n]"|"op[n]"|"reg[n]
  if(t3[n] in rows3) rowcall[n]=1
  next
}
FILENAME ~ /scopes_dec/ {
  if($14+0>0 && $13+0>0){ ctrip[$1]=$3"|"$4"|"$2; ptrip[$1]=svc2[$13]"|"op2[$13]"|"reg2[$13] }
  svc2[$1]=$3; op2[$1]=$4; reg2[$1]=$5
  next
}
END {
  for(i=2;i<=n;i++){v=ord[i];j=i-1;while(j>=1&&ord[j]>v){ord[j+1]=ord[j];j--}ord[j+1]=v}
  nr=0; nc=0
  for(i=1;i<=n;i++){
    if(!rowcall[i]) continue
    isc=0
    for(s in ctrip){ if(ctrip[s]==t3[i]){ isc=1; break } }
    if(isc) children[++nc]=i; else { roots[++nr]=i; inchild[i]=1 }
  }
  for(a=1;a<=nr;a++) rk[a]=roots[a]
  for(a=2;a<=nr;a++){v=rk[a];je=el[v];b=a-1;while(b>=1&&el[rk[b]]<je){rk[b+1]=rk[b];b--}rk[b+1]=v}
  for(a=1;a<=nr;a++){ i=rk[a]; rcomp[i]=ord[a]+el[i] }
  maxr=0; mr=""
  for(a=1;a<=nr;a++){ i=rk[a]; if(rcomp[i]>maxr){maxr=rcomp[i]; mr=t3[i]" rank="a" rel="ord[a]/1e6" dur="el[i]/1e6} }
  maxc=0; mc=""; over=0
  for(a=1;a<=nc;a++){
    i=children[a]; t=t3[i]
    pt=""
    for(s in ctrip){ if(ctrip[s]==t){ pt=ptrip[s]; break } }
    pc=0; found=0
    for(j=1;j<=n;j++){
      if(t3[j]==pt && j in rcomp){ c=rcomp[j]; if(c>pc){pc=c; found=1} }
    }
    if(!found){ for(j=1;j<=n;j++){ if(t3[j]==pt){ c=st[j]+el[j]; if(c>pc) pc=c } } }
    slot=ord[nr+a]
    if(pc>slot) slot=pc
    comp=slot+el[i]
    if(comp>maxr) over++
    if(comp>maxc){maxc=comp; mc=t" parent="pt" pcomp="pc/1e6" slot="slot/1e6" dur="el[i]/1e6}
  }
  printf "roots=%d children=%d BOUND_ROOT=%.3f (%s)\n", nr, nc, maxr/1e6, mr
  printf "BOUND_CHILD=%.3f (%s)\nchildren_over_root_bound=%d\nOVERALL=%.3f\n", maxc/1e6, mc, over, (maxr>maxc?maxr:maxc)/1e6
}
