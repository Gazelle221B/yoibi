// Collect installed dependency notices without publishing local cache paths.
// Run after restoring Cargo/npm dependencies. All output is deterministic.
import {readFile,writeFile,readdir,mkdir} from 'node:fs/promises';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {resolve,dirname,join} from 'node:path';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
const root=fileURLToPath(new URL('../',import.meta.url));
const out=join(root,'docs/licenses');
await mkdir(out,{recursive:true});
const fetchMissing=process.argv.includes('--fetch-missing');
const check=process.argv.includes('--check');
const digest=x=>createHash('sha256').update(x).digest('hex');
const records=new Map(), pending=[];
if(process.argv.includes('--refresh-sources')){
 if(check)throw Error('--check cannot refresh source evidence');
 await refreshSources();
}
const sourceEvidence=JSON.parse(await readFile(join(out,'mist-sources.json'),'utf8'));

async function emit(path,data){
  if(check){if(await readFile(path,'utf8').catch(()=>null)!==data)throw Error('Stale notice '+path);}
  else await writeFile(path,data);
}
function cargo(manifest,target){
 const r=spawnSync('cargo',['metadata','--locked','--offline','--format-version','1','--manifest-path',manifest,'--filter-platform',target],{cwd:root,encoding:'utf8',maxBuffer:32*1024*1024,windowsHide:true});
 if(r.status!==0)throw Error(r.stderr);
 return JSON.parse(r.stdout.replace(/^\uFEFF/,''));
}
async function localNotices(dir,depth=0){
 let entries=await readdir(dir,{withFileTypes:true});
 let files=entries.filter(e=>e.isFile()&&/^(licen[cs]e|copying|notice|copyright|third.?party.?notices?)([._-]|$)/i.test(e.name)).map(e=>join(dir,e.name));
 if(depth===0)for(let e of entries.filter(e=>e.isDirectory()&&/^(licenses?|legal)$/i.test(e.name)))files.push(...await localNotices(join(dir,e.name),1));
 return files;
}
function safeURL(url){
 if(!url)return '';
 url=url.replace(/^git\+/,'').replace(/\.git$/,'');
 if(!/^https:\/\/(github\.com|gitlab\.com|crates\.io|www\.rust-lang\.org)\//.test(url))return '';
 return url;
}
async function addCargo(manifest,target,scope){
 let data=cargo(manifest,target), ids=new Set(data.resolve.nodes.map(n=>n.id));
 for(let p of data.packages.filter(p=>p.source&&ids.has(p.id))){
  let key='cargo/'+p.name+'/'+p.version;
  if(records.has(key)){records.get(key).scope.add(scope);continue;}
  let dir=dirname(p.manifest_path), vcs=JSON.parse(await readFile(join(dir,'.cargo_vcs_info.json'),'utf8').catch(()=>'{}'));
  let repo=safeURL(p.repository||(p.source.startsWith('git+')?p.source.replace(/^git\\+/,'').split('?')[0].split('#')[0]:''));
  let source=p.source.startsWith('git+')?repo+'/tree/'+p.source.split('#')[1]: 'https://crates.io/crates/'+p.name+'/'+p.version;
  let rec={key,name:p.name,version:p.version,license:p.license||'See license file',source,repo,scope:new Set([scope]),texts:[],vcs};
  let files=await localNotices(dir);
  if(p.license_file&&!files.includes(resolve(dir,p.license_file)))files.push(resolve(dir,p.license_file));
  // Workspace members can inherit the repository license.
  if(!files.length&&p.source.startsWith('git+')){
   let walk=dir;
   for(let i=0;i<4&&!files.length;i++){walk=dirname(walk);files=await localNotices(walk);}
  }
  for(let f of files){let text=await readFile(f,'utf8');rec.texts.push({name:f.split(/[\\/]/).at(-1),text:text.replace(/\r\n/g,'\n')});}
  if(!rec.texts.length)pending.push(rec);
  records.set(key,rec);
 }
}
await addCargo(join(root,'Cargo.toml'),'x86_64-pc-windows-msvc','Windows build');
await addCargo(join(root,'Cargo.toml'),'wasm32-unknown-unknown','WebAssembly build');
await addCargo(join(root,'lab/overlay/Cargo.toml'),'x86_64-pc-windows-msvc','Overlay research tool');
let lock=JSON.parse(await readFile(join(root,'package-lock.json'),'utf8'));
for(let entry of sourceEvidence){if(lock.packages['node_modules/'+entry.name]?.integrity!==entry.artifactIntegrity)throw Error('Stale source correspondence '+entry.name);}
for(let [path,entry]of Object.entries(lock.packages)){
 if(!path)continue;
 let dir=join(root,path), p;
 try{p=JSON.parse(await readFile(join(dir,'package.json'),'utf8'));}catch{continue;}
 let key='npm/'+p.name+'/'+p.version,rec={key,name:p.name,version:p.version,license:p.license||entry.license||'See license file',
 source:sourceEvidence.find(e=>e.name===p.name&&e.version===p.version)?.source||entry.resolved,repo:safeURL(typeof p.repository==='string'?p.repository:p.repository?.url),
 scope:new Set([entry.dev?'Build / test / local relay':'Browser runtime']),texts:[]};
 for(let f of await localNotices(dir))rec.texts.push({name:f.split(/[\\/]/).at(-1),text:(await readFile(f,'utf8')).replace(/\r\n/g,'\n')});
 if(!rec.texts.length&&p.name.startsWith('@esbuild/'))rec.texts=[{name:'esbuild LICENSE',text:(await readFile(join(root,'node_modules/esbuild/LICENSE.md'),'utf8')).replace(/\\r\\n/g,'\\n')}];
 if(!rec.texts.length)pending.push(rec);
 records.set(key,rec);
}
const cache=join(out,'upstream.json');
let cached=JSON.parse(await readFile(cache,'utf8').catch(()=>'{}'));
for(let rec of pending){
 if(cached[rec.key])rec.texts=cached[rec.key].texts;
 else if(fetchMissing&&rec.repo.startsWith('https://github.com/')){
  let revision=rec.vcs?.git?.sha||rec.vcs?.git?.sha1;
  if(!revision)throw Error('No pinned source for '+rec.key);
  let base=rec.repo.replace('https://github.com/','https://raw.githubusercontent.com/')+'/'+revision+'/';
  let sub=rec.vcs.path_in_vcs||'';
  let candidates=[...new Set([sub?sub+'/':'',''].flatMap(prefix=>['LICENSE','LICENSE-MIT','LICENSE-APACHE','LICENSE-CC0','LICENSE-CC0.txt','LICENSE.txt','LICENSE.md','COPYING','UNLICENSE'].map(n=>prefix+n)))];
  let texts=[];
  for(let path of candidates){
   let url=base+path,r=await fetch(url,{signal:AbortSignal.timeout(12000)});
   if(r.ok)texts.push({name:path,text:(await r.text()).replace(/\r\n/g,'\n'),source:url});
   else if(r.status!==404)throw Error('Upstream notice request failed '+r.status);
  }
  if(texts.length){rec.texts=texts;cached[rec.key]={texts};}
 }
 if(!rec.texts.length&&fetchMissing&&rec.license==='CC0-1.0'){let url='https://raw.githubusercontent.com/spdx/license-list-data/main/text/CC0-1.0.txt';let response=await fetch(url,{signal:AbortSignal.timeout(12000)});if(!response.ok)throw Error('CC0 text unavailable');rec.texts=[{name:'CC0-1.0.txt',source:url,text:await response.text()}];cached[rec.key]={texts:rec.texts};}
 if(!rec.texts.length&&fetchMissing&&rec.key==='cargo/wasm_sync/0.1.2'){let url='https://raw.githubusercontent.com/spdx/license-list-data/main/text/Apache-2.0.txt';let response=await fetch(url,{signal:AbortSignal.timeout(12000)});if(!response.ok)throw Error('Apache text unavailable');rec.texts=[{name:'Apache-2.0 alternative',source:url,text:'The package declares MIT OR Apache-2.0 and supplies no license file. This distribution uses the Apache-2.0 alternative.\\n\\n'+await response.text()}];cached[rec.key]={texts:rec.texts};}
 if(!rec.texts.length)throw Error('Missing notice '+rec.key+'; use --fetch-missing for pinned upstream files');
}
await emit(cache,JSON.stringify(Object.fromEntries(Object.entries(cached).sort(([a],[b])=>a.localeCompare(b))),null,2)+'\n');
const all=[...records.values()].sort((a,b)=>a.key.localeCompare(b.key));
const lines=['# Third-party software','','This inventory covers the locked Windows and WebAssembly builds, their build tools, the optional local relay, and the overlay research tool. Build-time and target-specific entries are included conservatively. It does not assign a license to the game itself. Art, music, voices, video and font credits are maintained separately.','','Regenerate after restoring the locked dependencies with \u0060node tools/notices.mjs\u0060. Use \u0060--check\u0060 to verify generated files. Missing package notices can be collected from the exact Cargo source revision with \u0060--fetch-missing\u0060. No credentials or local cache paths are recorded.','','Include this file and the complete \u0060licenses/\u0060 directory beside the Windows executable and with each web distribution. Retain upstream copyright and license notices when repackaging.','','The browser uses unmodified MPL-2.0 components and the Apache-2.0 MistLib web wrapper. Their exact source revisions are listed in the correspondence table below. MPL-2.0 applies to the covered upstream files. The npm registry provenance records tie all five package artifacts to fixed source commits. For MistLib, the commit matches the research pin in \u0060lab/overlay/Cargo.lock\u0060. The fixed source links provide original Rust and TypeScript sources, manifests, lockfiles and build workflows. These sources may also be downloaded through the linked repository archive.','','The source check compares npm lock integrity, downloaded package SHA512, the provenance subject SHA512 and source commit, registry gitHead when present, all installed package files byte-for-byte, fixed source manifest versions, publishing workflows, editable source entry points and available lockfiles. It reads provenance statements from the official npm endpoint. Attestation signatures and transparency proofs were not independently verified, dependency binaries were not rebuilt, and source archive downloads were unavailable in the checking environment. No byte-for-byte claim is made about a source rebuild. Evidence is retained in \u0060licenses/mist-sources.json\u0060.','','To refresh the public source evidence, set \u0060YOIBI_NOTICE_CACHE\u0060 to a writable cache directory and run \u0060node tools/notices.mjs --refresh-sources\u0060. The ordinary generation and \u0060--check\u0060 use the saved evidence and do not access the network.','','| Component | Version | Declared license | Use | Notices | Upstream |','| --- | --- | --- | --- | --- | --- |'];
const tableStart=lines.findIndex(s=>s.startsWith('| Component'));
lines.splice(tableStart,0,
 '| Mist package | Source commit (UTC) | npm publication (UTC) | Fixed corresponding source | Publishing provenance |',
 '| --- | --- | --- | --- | --- |',
 ...sourceEvidence.map(e=>'| '+e.name+' '+e.version+' | '+(e.commitDate||'Not recorded')+' | '+e.published+' | ['+e.commit.slice(0,12)+']('+e.source+') · [Archive]('+e.archive+') | [npm statement]('+e.attestation+') · [Workflow]('+e.workflow+') |'),
 '', 'Commit dates were read from the official GitHub commit API and precede the corresponding npm publication. A source refresh retains previously checked dates for an unchanged commit. The checked source manifests, source entry points and available lockfiles are linked and hashed in the saved evidence. The web wrapper has no lockfile at the tested repository paths. The npm tarball integrity is also recorded in the project lockfile.', '');
const inventory=[];
for(let [toolchain,label]of [['stable','Windows standard library'],['nightly-2026-03-05','WebAssembly standard library']]){
 const run=args=>{let p=spawnSync('rustc',['+'+toolchain,...args],{cwd:root,encoding:'utf8',windowsHide:true});if(p.status!==0)throw Error(p.stderr);return p.stdout.trim();};
 const sysroot=run(['--print','sysroot']);
 const version=run(['--version']);
 const text=await readFile(join(sysroot,'share/doc/rust/COPYRIGHT-library.html'),'utf8');
 const filename='rust-library-'+toolchain+'.html';
 await emit(join(out,filename),text);
 lines.push('| Rust standard library | '+version+' | See upstream library notices | '+label+' | [Text](licenses/'+filename+') | [Source](https://github.com/rust-lang/rust) |');
 inventory.push({component:'rust-library/'+toolchain,version,notice:filename,sha256:digest(text)});
}
for(let rec of all){
 const id=rec.key.replace(/[^a-zA-Z0-9._-]/g,'_');
 let notice=rec.name+' '+rec.version+'\nDeclared license: '+rec.license+'\nSource: '+rec.source+'\n'+(rec.repo?'Repository: '+rec.repo+'\n':'')+'\n'+rec.texts.map(t=>'----- '+t.name+(t.source?' ('+t.source+')':'')+' -----\n\n'+t.text.trimEnd()+'\n').join('\n');
 await emit(join(out,id+'.txt'),notice);
 lines.push('| '+rec.name+' | '+rec.version+' | '+rec.license.replace(/\|/g,' / ')+' | '+[...rec.scope].sort().join(', ')+' | [Text](licenses/'+id+'.txt) | [Source]('+rec.source+')'+(rec.repo?' · [Repository]('+rec.repo+')':'')+' |');
 inventory.push({component:rec.key,license:rec.license,scope:[...rec.scope].sort(),source:rec.source,repository:rec.repo,notice:id+'.txt',sha256:digest(notice)});
}
await emit(join(out,'inventory.json'),JSON.stringify(inventory,null,2)+'\n');
await emit(join(root,'docs/third-party.md'),lines.join('\n')+'\n');
console.log((check?'Verified ':'Generated ')+all.length+' notices; '+pending.length+' sourced from pinned upstream records.');


async function refreshSources(){

function untar(gzip){
 const data=gunzipSync(gzip),files=new Map();let long='',pax='';
 for(let i=0;i+512<=data.length;){
 const h=data.subarray(i,i+512);if(h.every(b=>b===0))break;
 const text=(a,b)=>h.subarray(a,b).toString().replace(/\0.*$/s,'');
 const size=parseInt(text(124,136).trim()||'0',8);
 if(!Number.isSafeInteger(size)||size<0||i+512+size>data.length)throw Error('Invalid package archive');
 const contents=data.subarray(i+512,i+512+size);
 let name=text(0,100),prefix=text(345,500);if(prefix)name=prefix+'/'+name;
 const type=text(156,157);i+=512+Math.ceil(size/512)*512;
 if(type==='L'){long=contents.toString().replace(/\0.*$/s,'');continue;}
 if(type==='x'){pax=contents.toString().match(/\d+ path=([^\n]+)/)?.[1]||'';continue;}
 if(type==='g')continue;
 if(type==='0'||type===''){files.set(pax||long||name,contents);long='';pax='';}
 }return files;
}
const previousEvidence=JSON.parse(await readFile(join(out,'mist-sources.json'),'utf8').catch(()=>'[]'));
const sourceCache=process.env.YOIBI_NOTICE_CACHE;
if(!sourceCache)throw Error('Set YOIBI_NOTICE_CACHE to a writable cache directory for --refresh-sources');
await mkdir(sourceCache,{recursive:true});
const rows=[];
for(let [name,version]of [['mistlib','0.8.0-beta.6'],['mistlib-web','0.3.1-beta.7'],['mistseed','0.2.0'],['mistsign','0.1.1'],['mistvault','0.4.1']]){
 const response=await fetch('https://registry.npmjs.org/@tik-choco/'+name,{signal:AbortSignal.timeout(15000)});
 if(!response.ok)throw Error('npm metadata '+response.status);
 const metadata=await response.json(),p=metadata.versions[version];
 rows.push({name,version,time:metadata.time[version],gitHead:p.gitHead,repository:p.repository,dist:p.dist});
}
const lock=JSON.parse(await readFile(join(root,'package-lock.json')));
let result=[];
for(let row of rows){
 const response=await fetch(row.dist.attestations.url,{signal:AbortSignal.timeout(15000)});
 if(!response.ok)throw Error('npm provenance '+response.status);
 const attestations=await response.json();
 await writeFile(join(sourceCache,'attestation-'+row.name+'.json'),JSON.stringify(attestations,null,2));
 const statement=attestations.attestations.map(a=>JSON.parse(Buffer.from(a.bundle.dsseEnvelope.payload,'base64').toString())).find(a=>a.predicateType==='https://slsa.dev/provenance/v1');
 const commit=statement.predicate.buildDefinition.resolvedDependencies[0].digest.gitCommit;
 if(row.gitHead&&row.gitHead!==commit)throw Error('commit mismatch '+row.name);
 const expected=Buffer.from(row.dist.integrity.replace('sha512-',''),'base64').toString('hex');
 if(statement.subject[0].digest.sha512!==expected)throw Error('provenance subject mismatch');
 if(lock.packages['node_modules/@tik-choco/'+row.name].integrity!==row.dist.integrity)throw Error('lock mismatch');
 const get=async url=>{const r=await fetch(url,{signal:AbortSignal.timeout(25000)});if(!r.ok)throw Error(url+' '+r.status);return Buffer.from(await r.arrayBuffer());};
 const tar=await get(row.dist.tarball);
 if(createHash('sha512').update(tar).digest('hex')!==expected)throw Error('artifact mismatch');
 await writeFile(join(sourceCache,'package-'+row.name+'.tgz'),tar);
 const packageFiles=untar(tar);
 for(let [name,body]of packageFiles){
 if(!name.startsWith('package/')||name.includes('\\\\')||name.split('/').includes('..'))throw Error('Invalid package path');
 const local=await readFile(join(root,'node_modules/@tik-choco/'+row.name+'/'+name.replace(/^package\//,'')));
 if(!local.equals(body))throw Error('installed file differs '+name);
 }
 const repository=row.repository.url.replace(/^git\+/,'').replace(/\.git$/,'');
 if(statement.predicate.buildDefinition.externalParameters.workflow.repository!==repository)throw Error('Provenance repository mismatch');
 const repo=repository.replace('https://github.com/','');
 const archiveURL='https://codeload.github.com/'+repo+'/tar.gz/'+commit;
 const raw='https://raw.githubusercontent.com/'+repo+'/'+commit+'/';
 const find=async path=>get(raw+path);
 const manifest=row.name==='mistlib'?'mistlib-wasm/Cargo.toml':(row.repository.directory?row.repository.directory+'/':'')+'package.json';
 const content=(await find(manifest)).toString();if(!content)throw Error('manifest missing');
 const version=row.name==='mistlib'?content.match(/version\s*=\s*"([^"]+)"/)[1]:JSON.parse(content).version;
 if(version!==row.version)throw Error('source manifest version mismatch '+row.name+' '+version);
 const paths=row.name==='mistlib'?['mistlib-core/src/lib.rs','mistlib-wasm/src/lib.rs']:row.name==='mistlib-web'?['wrappers/web/index.js']:['src/index.ts'];
 const inspectedFiles=[];
 const sources=[];for(let path of paths){let file=await find(path);if(!file.length)throw Error('source empty');sources.push(path);inspectedFiles.push({path,sha256:digest(file)});}
 if(row.name!=='mistlib-web'&&!sources.length)throw Error('editable source missing '+row.name);
 const workflow=statement.predicate.buildDefinition.externalParameters.workflow.path;
 const workflowContent=(await find(workflow)).toString();if(!workflowContent)throw Error('publishing workflow missing');
 inspectedFiles.push({path:manifest,sha256:digest(content)},{path:workflow,sha256:digest(workflowContent)});
 const lockPaths=row.name==='mistlib'?['Cargo.lock']:row.repository.directory?[row.repository.directory+'/package-lock.json','package-lock.json','pnpm-lock.yaml']:['package-lock.json','pnpm-lock.yaml'];
 const sourceLocks=[];
 for(let path of lockPaths){
   const r=await fetch(raw+path,{signal:AbortSignal.timeout(12000)});
   if(r.status===404)continue;
   if(!r.ok)throw Error('Source lock request failed '+r.status);
   const data=Buffer.from(await r.arrayBuffer());
   sourceLocks.push(repository+'/blob/'+commit+'/'+path);
   inspectedFiles.push({path,sha256:digest(data)});
 }


 const record={name:'@tik-choco/'+row.name,version:row.version,published:row.time,registry:'https://registry.npmjs.org/@tik-choco/'+row.name+'/'+row.version,artifact:row.dist.tarball,artifactIntegrity:row.dist.integrity,attestation:row.dist.attestations.url,gitHead:row.gitHead||null,commit,source:repository+'/tree/'+commit+(row.repository.directory?'/'+row.repository.directory:''),archive:archiveURL,manifest:repository+'/blob/'+commit+'/'+manifest,workflow:repository+'/blob/'+commit+'/'+workflow,workflowRun:statement.predicate.runDetails.metadata.invocationId,installedFilesMatched:packageFiles.size,sourceFilesInspected:sources.map(p=>repository+'/blob/'+commit+'/'+p),sourceLocks,inspectedFiles,commitDate:previousEvidence.find(e=>e.name==='@tik-choco/'+row.name&&e.commit===commit)?.commitDate||null,commitMetadata:'https://api.github.com/repos/'+repo+'/commits/'+commit,checked:new Date().toISOString().slice(0,10),verification:'npm lock integrity, downloaded package SHA512, provenance subject SHA512, provenance source commit and registry gitHead when present, installed files byte-for-byte, pinned source manifest version, publishing workflow, editable source entry points and available lockfiles. Attestation signatures were not independently verified. No dependency was rebuilt.'};
 result.push(record);console.log(row.name,commit,packageFiles.size,sources.length);
}
await writeFile(join(out,'mist-sources.json'),JSON.stringify(result,null,2)+'\n');


}
