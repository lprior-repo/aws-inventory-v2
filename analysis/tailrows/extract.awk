function valq(line, key,   re, v) {
  re = key "=\"([^\"]+)\""
  if (match(line, re)) { v = substr(line, RSTART + length(key) + 2, RLENGTH - length(key) - 3); return v }
  return ""
}
function valn(line, key,   re) {
  re = key "=([^\" ]+)"
  if (match(line, re)) { return substr(line, RSTART + length(key) + 1, RLENGTH - length(key) - 1) }
  return ""
}
function val(line, key) { v = valq(line, key); if (v != "") return v; return valn(line, key) }
{
  if (index($0, "inventory_timing:") == 0 && index($0, "inventory_sched:") == 0) next
  ts = substr($1, 1, 23)
  kind = val($0, "kind")
  if (kind == "call") {
    printf("%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n", ts, val($0,"trace_id"), val($0,"service"), val($0,"operation"), val($0,"region"), val($0,"start_us"), val($0,"elapsed_us"), val($0,"attempts"), val($0,"class")) > "/tmp/tailrows/calls.tsv"
  } else if (kind == "page_commit") {
    printf("%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n", ts, val($0,"service"), val($0,"operation"), val($0,"region"), val($0,"generation"), val($0,"start_us"), val($0,"elapsed_us"), val($0,"rows"), val($0,"done"), val($0,"ok")) > "/tmp/tailrows/commits.tsv"
  } else if (kind == "send_rate") {
    printf("%s\t%s\t%s\t%s\t%s\t%s\t%s\n", ts, val($0,"rate"), val($0,"verdict"), val($0,"released"), val($0,"settled"), val($0,"outstanding"), val($0,"waiting")) > "/tmp/tailrows/send_rate.tsv"
  } else if (kind == "page_ready") {
    printf("%s\t%s\t%s\t%s\t%s\t%s\t%s\n", ts, val($0,"service"), val($0,"operation"), val($0,"region"), val($0,"start_us"), val($0,"elapsed_us"), val($0,"prepare_us")) > "/tmp/tailrows/ready.tsv"
  }
}
