BEGIN { FS="\t"; t0=1797372960.2175 }
function hextos(h,   i,n,c) { n=length(h)/2; s=""; for(i=1;i<=n;i++){ c=strtonum("0x" substr(h,2*i-1,2)); s=s sprintf("%c",c) } return s }
function read_text(hex,   len) { len=strtonum("0x" substr(hex,pos+1,8)); pos+=8; s=hextos(substr(hex,pos+1,len*2)); pos+=len*2; return s }
function read_byte(hex) { v=strtonum("0x" substr(hex,pos+1,2)); pos+=2; return v }
FNR==NR && FILENAME ~ /rscope/ {
  # kind, account, region, id, scope_hex
  pk = $1 SUBSEP $4
  if (!(pk in parent_scope)) parent_scope[pk] = $5
  rscope_kind[$1] = 1
  next
}
FILENAME ~ /res/ {
  # kind, account, region, id, commit_s
  pk = $1 SUBSEP $4
  sh = (pk in parent_scope) ? parent_scope[pk] : ""
  if (sh == "") { rs_no++; next }
  rs_rows[sh]++
  cs = $5 - t0
  if (!(sh in rs_first) || cs < rs_first[sh]) rs_first[sh] = cs
  if (cs > rs_last[sh]) rs_last[sh] = cs
  res_kind[$1] = 1
  next
}
{
  # wq.hex: hex, early, state, gen, last_complete
  hex=$1; n=length(hex)/2; pos=0
  idx++
  acct=read_text(hex); reg=read_text(hex); svc=read_text(hex); op=read_text(hex)
  pf=read_byte(hex); pk=""; pid=""; branch=""; ctx=""
  if (pf==1) { ra=read_text(hex); rr=read_text(hex); pk=read_text(hex); pid=read_text(hex) }
  if (pos < n) {
    bf=read_byte(hex)
    if (bf==1) branch=read_text(hex)
    cf=read_byte(hex)
    if (cf==1) ctx=read_text(hex)
  }
  scope_idx[hex]=idx
  S_acct[idx]=acct; S_reg[idx]=reg; S_svc[idx]=svc; S_op[idx]=op
  S_pk[idx]=pk; S_pid[idx]=pid; S_branch[idx]=branch; S_ctx[idx]=ctx
  S_early[idx]=$2; S_state[idx]=$3; S_gen[idx]=$4; S_lc[idx]=$5
}
END {
  # resolve parent scope idx
  for (i=1;i<=idx;i++) {
    if (S_pk[i]=="") PARENT[i]=0; else { pk = S_pk[i] SUBSEP S_pid[i]; PARENT[i] = (pk in parent_scope) ? scope_idx[parent_scope[pk]] : -1 }
  }
  # depth with guard
  for (i=1;i<=idx;i++) {
    d=0; j=i; guard=0
    while (PARENT[j] > 0 && guard < 100) { d++; j=PARENT[j]; guard++ }
    if (guard >= 100) d=999
    DEPTH[i]=d
  }
  for (i=1;i<=idx;i++) {
    rows = (i in rs_rows) ? rs_rows[i] : 0
    f = (i in rs_first) ? rs_first[i] : ""
    l = (i in rs_last) ? rs_last[i] : ""
    printf("%d\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%d\t%d\t%s\t%s\n", i, S_reg[i], S_svc[i], S_op[i], S_pk[i], S_pid[i], S_branch[i], S_ctx[i], S_early[i], S_state[i], S_gen[i], S_lc[i], PARENT[i], DEPTH[i], rows, f) > "/tmp/tailrows/scopes_dec.tsv"
  }
  printf("scopes=%d rscope_no_res=%d\n", idx, rs_no+0) > "/tmp/tailrows/decode.log"
}
