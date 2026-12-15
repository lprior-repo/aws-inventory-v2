BEGIN { FS="\t" }
FILENAME ~ /commits/ { if($8+0>0) rows3[$2"|"$3"|"$4]=1; next }
FILENAME ~ /calls/ {
  n++; svc[n]=$3; op[n]=$4; reg[n]=$5; st[n]=$6+0; el[n]=$7+0
  ord[n]=st[n]
  t3[n]=svc[n]"|"$4"|"$5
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
  printf "DBG1 ord1=%.4f ord2=%.4f\n", ord[1]/1e6, ord[2]/1e6
  nr=0; nc=0
  for(i=1;i<=n;i++){
    if(!rowcall[i]) continue
    isc=0
    for(s in ctrip){ if(ctrip[s]==t3[i]){ isc=1; break } }
    if(isc) children[++nc]=i; else { roots[++nr]=i; inchild[i]=1 }
  }
  printf "DBG1b ord1=%.4f\n", ord[1]/1e6
  for(a=1;a<=nr;a++) rk[a]=roots[a]
  for(a=2;a<=nr;a++){v=rk[a];je=el[v];b=a-1;while(b>=1&&el[rk[b]]<je){rk[b+1]=rk[b];b--}rk[b+1]=v}
  printf "DBG0 ord1=%.4f ord2=%.4f ord3=%.4f\n", ord[1]/1e6, ord[2]/1e6, ord[3]/1e6
  for(a=1;a<=5;a++) printf "DBG2 rank=%d call=%d %s el=%.4f ord=%.4f\n", a, rk[a], t3[rk[a]], el[rk[a]]/1e6, ord[a]/1e6
  for(a=1;a<=nr;a++){ i=rk[a]; rcomp[i]=ord[a]+el[i]; oc[i]=st[i]+el[i] }
  # observed completion of all row calls (roots+children)
  for(a=1;a<=nc;a++){ i=children[a]; oc[i]=st[i]+el[i] }
  # bound completion for children
  for(a=1;a<=nc;a++){
    i=children[a]; t=t3[i]; pt=""
    for(s in ctrip){ if(ctrip[s]==t){ pt=ptrip[s]; break } }
    pc=0; found=0
    for(j=1;j<=n;j++){ if(t3[j]==pt && j in rcomp){ c=rcomp[j]; if(c>pc){pc=c;found=1} } }
    if(!found){ for(j=1;j<=n;j++){ if(t3[j]==pt){ c=st[j]+el[j]; if(c>pc) pc=c } } }
    slot=ord[nr+a]; if(pc>slot) slot=pc
    rcomp2[i]=slot+el[i]
  }
  mr=0; for(a=1;a<=nr;a++){if(rcomp[rk[a]]>mr) mr=rcomp[rk[a]]}; mc2=0; for(a=1;a<=nc;a++){if(rcomp2[children[a]]>mc2) mc2=rcomp2[children[a]]}
  printf "DBG max_root_bound=%.4f max_child_bound=%.4f nr=%d nc=%d k2=%d\n", mr/1e6, mc2/1e6, nr, nc, k2
  # percentiles
  for(a=1;a<=nr;a++) ob[++k1]=oc[rk[a]]
  for(a=1;a<=nc;a++) ob[++k1]=oc[children[a]]
  for(a=1;a<=nr;a++) bd[++k2]=rcomp[rk[a]]
  for(a=1;a<=nc;a++) bd[++k2]=rcomp2[children[a]]
  for(x=2;x<=k1;x++){v=ob[x];j=x-1;while(j>=1&&ob[j]>v){ob[j+1]=ob[j];j--}ob[j+1]=v}
  for(x=2;x<=k2;x++){v=bd[x];j=x-1;while(j>=1&&bd[j]>v){bd[j+1]=bd[j];j--}bd[j+1]=v}
  printf "n=%d\n", k1
  printf "OBSERVED  p50=%.3f p90=%.3f p99=%.3f max=%.3f\n", ob[int(k1*0.5)]/1e6, ob[int(k1*0.9)]/1e6, ob[int(k1*0.99)]/1e6, ob[k1]/1e6
  printf "BOUNDED   p50=%.3f p90=%.3f p99=%.3f max=%.3f\n", bd[int(k2*0.5)]/1e6, bd[int(k2*0.9)]/1e6, bd[int(k2*0.99)]/1e6, bd[k2]/1e6
}
