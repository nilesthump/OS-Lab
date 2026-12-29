import {icon,art} from './art.js';
import {$, cut, esc, bytes, stamp, kind, sum, request, ask, notify, dir} from './support.js';
import {renderText} from './render.js';

const panel=$('#preview');
let doc, ticket=0, saveAction;
export function onWrite(handler) { saveAction=handler; }
export function dirty() { return !!doc && doc.value!==doc.original; }
export function editing() { return !!doc?.edit; }
export function sizeUp() {
  const wide=document.body.classList.toggle('wide');
  $('#resize').innerHTML=icon(wide?'shrink':'expand');
  $('#resize').title=wide?'还原视窗':'放大视窗';
}
function stats() {
  const changed=dirty();
  $('#changed').hidden=!changed;
  $('#save').disabled=!changed||doc.busy;
  $('#wordcount').textContent=doc.value.length.toLocaleString('zh-CN')+' 字符';
}
export async function save() {
  if (!dirty()) return true;
  if (doc.busy) return false;
  const current=doc, snapshot=doc.value;
  doc.busy=true;
  stats();
  try {
    const item=await saveAction(doc.item.id,snapshot);
    if (!item || current!==doc) return false;
    doc.item=item;
    doc.original=snapshot;
    $('#meta').textContent=kind(item)+' · '+bytes(item.size);
    notify('已保存 '+item.name);
    return !dirty();
  } finally {
    current.busy=false;
    if (doc===current) stats();
  }
}
export async function release() {
  if (doc?.busy) return false;
  if (!dirty()) return true;
  const answer=await ask({title:'保存本次更改？',
    body:'<p>「'+esc(doc.item.name)+'」有未保存的内容。</p>',
    accept:'保存',alternate:'不保存'});
  if (answer==='alternate') {
    doc.value=doc.original;
    fileBody();
    return true;
  }
  return answer?save():false;
}
export function mode(edit) {
  if (!doc||doc.readonly||edit===doc.edit) return;
  doc.edit=edit;
  fileBody();
}
function fileBody() {
  const content=$('#content');
  content.classList.toggle('source',doc.edit);
  $('#view').setAttribute('aria-pressed',String(!doc.edit));
  $('#edit').setAttribute('aria-pressed',String(doc.edit));
  if (doc.edit){
    const textarea=document.createElement('textarea');
    textarea.value=doc.value;
    textarea.spellcheck=false;
    textarea.setAttribute('aria-label','编辑原始内容');
    textarea.placeholder='输入文本…';
    textarea.addEventListener('input',()=>{
      doc.value=textarea.value;
      stats();
    });
    textarea.addEventListener('keydown',e=>{
      if (e.key==='Tab'&&!e.shiftKey) {
        e.preventDefault();
        textarea.setRangeText('  ',textarea.selectionStart,textarea.selectionEnd,'end');
        textarea.dispatchEvent(new Event('input'));
      }
    });
    content.replaceChildren(textarea);
    textarea.focus();
    textarea.setSelectionRange(...doc.selection);
    textarea.scrollTop=doc.scroll;
    textarea.onblur=()=>{
      if (doc) {
        doc.selection=[textarea.selectionStart,textarea.selectionEnd];
        doc.scroll=textarea.scrollTop;
      }
    };
  } else {
    if (!doc.value) content.innerHTML='<p class="muted">文件内容为空</p>';
    else renderText(content,doc.item.name,doc.value);
    content.scrollTop=0;
  }
  stats();
}
function summary(items) {
  const amount=sum(items);
  $('#detail-scroll').innerHTML=`<section class="multi">
    <div class="stack">${items.slice(0,3).reverse().map(art).join('')}</div>
    <h3>已选中 ${items.length} 项</h3><p>合计 ${bytes(amount)}</p></section>
    <div class="entries">${items.map(item=>`<div class="row">${art(item)}${cut(item.name)}<small>${bytes(item.size)}</small></div>`).join('')}</div>`;
}
export async function inspect(items,store,bin,edit=false,insideArchive=false) {
  const current=++ticket;
  doc=null;
  const single=items.length===1, item=items[0], file=single&&item.kind==='file';
  const packed=single&&item.id<0;
  if (!file||packed) document.body.classList.remove('wide');
  const canEdit=file&&!bin&&!packed;
  panel.innerHTML=`<div class="inspect-top row">
      <button id="view" class="tab" aria-pressed="true">${icon('eye')}预览</button>
      <button id="edit" class="tab" aria-pressed="false" ${canEdit?'':'hidden'}>${icon('code')}编辑原文</button>
      <span class="spacer"></span>
      <button id="resize" class="icon" title="${document.body.classList.contains('wide')?'还原':'放大'}视窗" ${file&&!packed?'':'hidden'}>${icon(document.body.classList.contains('wide')?'shrink':'expand')}</button>
    </div><div id="detail-scroll"></div>`;
  if (!items.length) {
    $('#detail-scroll').innerHTML=`<div class="empty"><div class="illustration">${art({kind:'folder'})}${art({kind:'file',name:'n.md'})}</div>
      <strong>选择项目以预览</strong><p>${insideArchive?'将项目复制到普通目录后即可编辑':bin?'恢复后可以继续编辑':'双击文本文件即可编辑原文'}</p></div>`;
    return;
  }
  if (!single) return summary(items);
  const title=`<div class="identity row">${art(item)}<div class="id-text">
    <h3>${cut(item.name)}</h3><div id="meta">${esc(kind(item))} · ${bytes(item.size)}</div></div>
    <span id="changed" title="内容尚未保存" hidden></span></div>`;
  const location=bin?`<div class="location">原位置　${esc(item.original)}<br>删除时间　${stamp(item.deleted)}</div>`:'';
  const footer=`<div class="info-foot row">${bin?
    '<button class="link" data-action="restore">'+icon('restore')+'恢复此项目</button>':
    '修改于 '+stamp(item.modified)+'<span class="spacer"></span><button class="link" data-action="open">'+icon('open')+'打开</button>'}</div>`;
  if (packed && item.kind!=="folder") {
    $("#detail-scroll").innerHTML=title+'<div class="location">压缩包内的项目仅可复制。粘贴到普通目录后即可打开和编辑。</div>';
    panel.insertAdjacentHTML("beforeend",'<div class="info-foot row"><button class="link" data-action="copy">'+icon("copy")+'复制此项目</button></div>');
    return;
  }
  if (!file) {
    if (dir(item)){
      const children=store.contents(item.id);
      $('#detail-scroll').innerHTML=title+location+`
        <div class="section-name row">目录内容<span>${children.length} 项</span></div>
        <div class="entries">${children.map(child=>
          `<button class="row" data-jump="${child.id}" ${bin?'disabled':''}>${art(child)}${cut(child.name)}<small>${bytes(child.size)}</small></button>`).join('')}
        ${children.length?'':'<p class="muted">此目录为空</p>'}</div>`+
        (item.kind==='archive'&&!bin?'<button class="link archive-action" data-action="extract">'+icon('extract')+'解压到…</button>':'');
    } else {
      const target=store.live.has(item.target) && store.all.get(item.target);
      $('#detail-scroll').innerHTML=title+location+'<div class="section-name">快捷方式目标</div>'+
        (target?`<div class="entries"><div class="row">${art(target)}${cut(target.name)}<small>${bytes(target.size)}</small></div></div>
        <div class="location">${esc(store.path(target.id))}</div>`:'<p class="location">目标已移入回收站或不存在</p>');
    }
    panel.insertAdjacentHTML('beforeend',footer);
    return;
  }
  $('#resize').onclick=sizeUp;
  $('#detail-scroll').innerHTML=title+location+'<div id="content" class="paper">正在读取…</div>';
  panel.insertAdjacentHTML('beforeend',`<div class="info-foot row">UTF-8<span id="wordcount"></span>
    <span class="spacer"></span><button id="save" class="primary" disabled ${bin?'hidden':''} title="保存  Ctrl + S">${icon('save')}保存</button>
    ${bin?'<button class="link" data-action="restore">'+icon('restore')+'恢复此项目</button>':''}</div>`);
  $('#view').onclick=()=>mode(false);
  $('#edit').onclick=()=>mode(true);
  $('#save').onclick=save;
  try {
    const original=await request({type:'read',id:item.id});
    if (current!==ticket) return;
    doc={item,original,value:original,edit:canEdit&&edit,readonly:bin,scroll:0,selection:[0,0]};
    fileBody();
  } catch (error) {
    if (current===ticket) $('#content').textContent=String(error);
  }
}
