
const invoke=window.__TAURI__.core.invoke;
const $=id=>document.getElementById(id);
function setStatus(t){$('status').textContent=t||''}
function show(r){const out=[r.stdout,r.stderr].filter(Boolean).join('\n');$('output').textContent=out||('退出码 exit code: '+r.exit_code);setStatus('完成，退出码 '+r.exit_code+(r.exit_code===0?' ✅':'（非 0 请看下方说明）'))}
async function run(args){setStatus('运行中…');try{const r=await invoke('run_cli',{args});show(r);return r}catch(e){setStatus('出错：'+e);$('output').textContent=String(e);return null}}
let lang='zh';$('langBtn').onclick=()=>{lang=lang==='zh'?'en':'zh';document.documentElement.lang=lang==='zh'?'zh-CN':'en';document.querySelectorAll('[data-en]').forEach(el=>{if(!el.dataset.zh)el.dataset.zh=el.textContent;el.textContent=lang==='zh'?el.dataset.zh:el.dataset.en});$('langBtn').textContent=lang==='zh'?'English':'中文'};
if(window.__TAURI__.event){window.__TAURI__.event.listen("descfit"+'://drag-state',e=>{const z=$('dropZone');if(z)z.classList.toggle('over',!!e.payload)});window.__TAURI__.event.listen("descfit"+'://file-dropped',e=>{if(window.onDrop)window.onDrop(e.payload)})}

function args(extra){return ['check','--lang',lang,'--context',$('context').value,'--agent',$('agent').value].concat(extra||[])}
$('scanBtn').onclick=()=>run(args(['--include-defaults']));
$('pickBtn').onclick=async()=>{const d=await invoke('pick_folder',{title:'选要扫描的技能文件夹'});if(d)run(args(['--path',d]))};
window.onDrop=paths=>run(args(['--path',paths[0]]));
