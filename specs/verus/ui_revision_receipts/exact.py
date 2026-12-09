import os
from pathlib import Path
import hashlib
src=Path(os.environ["UI_REVISION_PROTOCOL_RS"]).read_bytes()
Path("origin.sha").write_text(hashlib.sha256(src).hexdigest())
if hashlib.sha256(src).hexdigest() != "67350d7320b6dfc91ec3287c79072424f2ce58c97d352de061f1ffbe3a4b3eea":
    raise SystemExit("CMDB protocol source changed; re-review extraction")
source=src.split(b"#[cfg(test)]",1)[0].decode()
head="""#![allow(dead_code)]
#[derive(Debug)] struct Filter;
#[derive(Debug)] struct GraphNode;
#[derive(Debug)] enum WorkerEvent { Snapshot{}, PageMore{}, Estate{}, GraphStatus{}, Graph{}, HarnessGraph{} }
mod protocol {
"""
tail="""
pub(super) fn emit() {
    let translate = |i| u64::MAX - 3 + i;
    for s in 0..=3 {
        for p in 0..=s {
            for (kind, refresh) in [("refresh",true),("expand",false),("invalidate",false)] {
                let state = Revisions { serial: AtomicU64::new(translate(s)),
                                        page: AtomicU64::new(translate(p)),
                                        graph: AtomicU64::new(translate(s)) };
                let result = if refresh { state.refresh() } else { state.expand() };
                if let Ok(revision) = &result {
                    assert_eq!(*revision, state.serial.load(Ordering::Acquire));
                }
                if let Err(error) = &result {
                    assert_eq!(error, "inventory request revision exhausted");
                }
                let output = state.serial.load(Ordering::Acquire);
                let page = state.page();
                let graph = state.graph.load(Ordering::Acquire);
                let scaled = |raw: u64| i128::from(raw) - i128::from(translate(0));
                println!("{kind}|{s}|{p}|{s}|{}|{}|{}|{}", usize::from(result.is_ok()), scaled(output), scaled(page), scaled(graph));
                for next in 0..=3 {
                    let rev = translate(next);
                    assert_eq!(state.accepts_command(&Command::Refresh {revision:rev,filter:Filter}), page==rev);
                    assert_eq!(state.accepts_command(&Command::PageMore {revision:rev,filter:Filter}), page==rev);
                    assert_eq!(state.accepts_command(&Command::Expand {revision:rev,node:GraphNode}), graph==rev);
                }
                assert!(!state.accepts_command(&Command::Stop));
            }
        }
    }
}
}
fn main() { protocol::emit(); }
"""
Path("exact.rs").write_text(head+source+tail)
needle=".checked_add(1)"
if source.count(needle) != 1:
    raise SystemExit("Expected exactly one production checked increment")
Path("mutant.rs").write_text(head+source.replace(needle,".saturating_add(1).into()")+tail)
