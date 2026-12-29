import {notify} from './support.js';

// A native drag may cross WebView processes. Only send the single-use ticket,
// never paths, file contents, or an editable list of virtual file IDs.
const format='application/x-oslab-move', prefix='oslab-move:';
function ticket() {
  return Array.from(crypto.getRandomValues(new Uint32Array(4)),n=>n.toString(16).padStart(8,'0')).join('');
}
export function installDrag(files,{enabled,directory,start,drop}) {
  const pane=files.closest('main');
  let local=false;
  const reset=()=>pane.classList.remove('drop-target');
  files.addEventListener('dragstart',event=>{
    const row=event.target.closest('.item');
    if (!enabled()||!row) return event.preventDefault();
    local=true;
    const token=ticket();
    const {ready,count,parent}=start(Number(row.dataset.id),token);
    ready.catch(e=>notify(String(e)));
    // This optional hint avoids highlighting the source directory. The
    // backend repeats the check even when a WebView strips custom formats.
    if (parent!==null) event.dataTransfer.setData(format+'-from-'+parent,token);
    event.dataTransfer.effectAllowed='move';
    event.dataTransfer.setData(format,token);
    // Some native drag bridges retain only text/plain across windows.
    event.dataTransfer.setData('text/plain',prefix+token);
    if (count>1) {
      const badge=document.createElement('div');
      badge.className='drag-count';
      badge.textContent='移动 '+count+' 项';
      document.body.append(badge);
      event.dataTransfer.setDragImage(badge,16,18);
      setTimeout(()=>badge.remove(),0);
    }
  });
  document.addEventListener('dragend',()=>{local=false;reset();});
  function accepts(event) {
    const types=Array.from(event.dataTransfer.types);
    return !local&&enabled()&&pane.contains(event.target)&&
      (types.includes(format)||types.includes('text/plain'));
  }
  document.addEventListener('dragover',event=>{
    if (!accepts(event)) {
      reset();
      if (local||Array.from(event.dataTransfer.types).includes(format)) event.preventDefault();
      return;
    }
    event.preventDefault();
    event.dataTransfer.dropEffect='move';
    pane.classList.toggle('drop-target',!Array.from(event.dataTransfer.types).includes(format+'-from-'+directory()));
  });
  pane.addEventListener('dragleave',event=>{
    if (!pane.contains(event.relatedTarget)) reset();
  });
  document.addEventListener('drop',async event=>{
    reset();
    const data=event.dataTransfer;
    const text=data.getData('text/plain');
    const token=data.getData(format)||(text.startsWith(prefix)?text.slice(prefix.length):'');
    if (!token) return;
    event.preventDefault();
    if (!accepts(event)||!/^[a-f0-9]{32}$/.test(token)) return;
    try { await drop(token); }
    catch(e) { notify(String(e)); }
  });
}
