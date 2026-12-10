from pathlib import Path
import difflib
import sys
origin = Path(sys.argv[1]).read_text()
lines = origin.splitlines()
helper = """    fn current_queue_report(&self) -> Option<&OperationsReport> {
        self.report
            .as_ref()
            .filter(|report| report.view == self.queue_view)
    }

"""
candidate = origin.replace('let row = self.report.as_ref()?.freshness.rows.get(item_id)?;', 'let row = self.current_queue_report()?.freshness.rows.get(item_id)?;')
candidate = candidate.replace('    fn draw_queue(', helper + '    fn draw_queue(')
old = '''let rows = self
            .report
            .as_ref()
            .map_or(&[][..], |report| report.freshness.rows.as_slice());'''
if candidate.count(old) != 1 or candidate.count("self.current_queue_report()?.freshness") != 1:
    raise SystemExit("queue render or action extraction anchor changed")
candidate = candidate.replace(old, '''let rows = self
            .current_queue_report()
            .map_or(&[][..], |report| report.freshness.rows.as_slice());''')
Path('operations.patch').write_text(''.join(difflib.unified_diff(origin.splitlines(True), candidate.splitlines(True), 'a/crates/cmdb-ui/src/operations.rs', 'b/crates/cmdb-ui/src/operations.rs')))
prelude = """
#![allow(dead_code)]
struct Cx;
#[derive(Clone, Debug, PartialEq, Eq)]
struct QueueView { filter: u8, search: &'static str }
struct Row { account: String }
struct FreshnessPanel { rows: Vec<Row> }
struct OperationsReport { view: QueueView, freshness: FreshnessPanel }
enum OperationsState { Loading, Ready, Error(String) }
struct ResultEvent { request:u64, result:Result<OperationsReport,String> }
struct OperationsPanel { queue_view:QueueView, report:Option<OperationsReport>,
    in_flight:Option<u64>, loading:bool, loaded:bool, refresh_after_current:bool,
    state:OperationsState}
impl OperationsPanel {
    fn sync(&mut self, _: &mut Cx) {}
    fn refresh(&mut self, _: &mut Cx) {
        if self.loading { self.refresh_after_current=true; }
        else { self.in_flight=Some(2); self.loading=true; }
        self.state=OperationsState::Loading;
    }
"""
postlude = """
}
fn view(filter:u8,search:&'static str)->QueueView { QueueView{filter,search} }
fn report(view:QueueView,account:&str)->OperationsReport {
    OperationsReport{view,freshness:FreshnessPanel{rows:vec![Row{account: account.into()}]}}
}
fn ready()->OperationsPanel {
    OperationsPanel{queue_view:view(1,"first"),report:Some(report(view(1,"first"),"111")),
        in_flight:None,loading:false,loaded:true,refresh_after_current:false,
        state:OperationsState::Ready}
}
#[test]fn other_search_old_report_neither_visible_nor_actionable() {
    let mut p=ready();
    p.set_view(&mut Cx,view(1,"second"));
    assert_eq!(p.visible(),0);
    assert_eq!(p.clicked(0),None);
}
#[test]fn other_filter_failed_report_neither_visible_nor_actionable() {
    let mut p=ready();
    p.set_view(&mut Cx,view(2,"first"));
    p.apply_result(&mut Cx,ResultEvent{request:2,result:Err("failed".into())});
    assert!(matches!(p.state,OperationsState::Error(_)));
    assert_eq!(p.clicked(0),None);
    assert_eq!(p.visible(),0);
}
#[test]fn matching_receipt_remains_usable_and_new_success_is_visible() {
    let mut p=ready();
    assert_eq!(p.clicked(0),Some("111"));
    p.refresh(&mut Cx);
    assert_eq!(p.visible(),1);
    p.apply_result(&mut Cx,ResultEvent{request:2,result:Err("failed".into())});
    assert_eq!(p.clicked(0),Some("111"));
    p.set_view(&mut Cx, view(2,"second"));
    p.apply_result(&mut Cx,ResultEvent{request:2,result:Ok(report(view(2,"second"),"222"))});
    assert_eq!(p.clicked(0),Some("222"));
    assert_eq!(p.visible(),1);
}
"""
for name,source in [('baseline',origin),('candidate',candidate)]:
    def method(begin,end):
        return source[source.index(begin):source.index(end)]
    set_view = method('    fn set_view','    fn drain_worker')
    receipt = method('    fn apply_result','    fn status_text')
    begin = source.index('        let rows = self',source.index('    fn draw_queue'))
    end = source.index('        if rows.is_empty()',begin)
    draw = '    fn visible(&self)->usize {\n'+source[begin:end]+'rows.len()\n}\n'
    click = next(x for x in source.splitlines() if 'let row = self.' in x and 'freshness.rows.get(item_id)' in x)
    click = '    fn clicked(&self,item_id:usize)->Option<&str> {\n'+click+'\nSome(&row.account)\n}\n'
    Path(name+'.rs').write_text(prelude+set_view+receipt+(helper if name=='candidate' else '')+draw+click+postlude)
