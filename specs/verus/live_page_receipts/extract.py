from pathlib import Path
import sys, hashlib
base=Path(sys.argv[1])/'crates/inventory-read/src'
out=Path(sys.argv[2])
def exact(file,start):
 s=(base/file).read_text()
 i=s.index(start)
 brace=s.index('{',i)
 depth=1
 for j,ch in enumerate(s[brace+1:],brace+1):
  if ch=='{':depth+=1
  if ch=='}':
   depth-=1
   if depth==0:
    result=s[i:j+1]
    print(file,s.count('\n',0,i)+1,s.count('\n',0,j)+1,hashlib.sha256(result.encode()).hexdigest())
    return result
 raise RuntimeError(start)
live=exact('reader.rs','pub async fn live_page(')
page=exact('reader.rs','pub(crate) async fn native_page(')
finish=exact('native.rs','pub async fn finish(mut self)')
cancel=exact('error.rs','pub(crate) async fn cancel_read<T>')
if '--early' in sys.argv:
 old='cancel_read(cancel, snapshot.finish()).await?;'
 if live.count(old)!=1: raise RuntimeError('missing unique finish await')
 live=live.replace(old,'drop(snapshot);')
out.write_text(f'impl Reader {{ {live} }}\n{page}\nimpl NativeSnapshot {{ {finish} }}\n{cancel}\n')
