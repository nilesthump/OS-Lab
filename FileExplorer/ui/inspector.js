import {icon,art} from './art.js';
import {$, cut, esc, bytes, stamp, kind, sum, request, ask, notify, dir, nameField, selectName, validName} from './support.js';
import {renderText} from './render.js';

const panel=$('#preview');
let doc, opening, ticket=0, saveAction, copyAction;
export function onSaveCopy(handler) { copyAction=handler; }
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
function metadata(item) {
  const changedName=doc.item.name!==item.name;
  doc.item=item;
  if (changedName) {
    $('.identity .art').outerHTML=art(item);
    $('.identity h3').innerHTML=cut(item.name);
  }
  $('#meta').textContent=kind(item)+' · '+bytes(item.size);
  if (changedName && !doc.edit) fileBody();
}

function conflict(reason='') {
  const warning=$('#draft-notice');
  const stale=!!reason;
  doc.conflict=stale;
  warning.hidden=!stale;
  warning.querySelector('span').textContent=reason;
  $('#discard').textContent=doc.remote?.store.live.has(doc.item.id)?'载入新版':'放弃草稿';
  $('#save').innerHTML=stale?icon('copy')+'另存副本':icon('save')+'保存';
  $('#save').title=(stale?'另存副本':'保存')+'  Ctrl + S';
  stats();
}

// Keep the local version separate from live metadata. A rename changes the
// title and preview format, but never invalidates a pending text edit.
export async function sync(items,store,bin,insideArchive) {
  const selected=items.length===1?items[0]:null;
  const state={items,store,bin,insideArchive};
  if (!doc) {
    if (opening && selected?.id===opening.item.id && bin===opening.bin &&
        selected.version===opening.item.version && selected.name===opening.item.name) return;
    const edit=opening?.edit && selected?.id===opening.item.id;
    return inspect(items,store,bin,edit,insideArchive);
  }
  const active=doc;
  if (active.busy) {
    active.queued=state;
    return;
  }
  const same=selected?.id===active.item.id && bin===active.readonly;
  if (!same && !dirty()) return inspect(items,store,bin,false,insideArchive);
  const next=store.all.get(active.item.id);
  active.remote=state;
  if (!next || (!store.live.has(next.id) && !active.readonly)) {
    active.loading=null;
    conflict('原文件已被删除。当前草稿仍在此窗口，可另存为新文件。');
    return;
  }
  if (active.item.name!==next.name || active.item.size!==next.size) metadata(next);
  if (next.version===active.version) {
    active.loading=null;
    if (active.conflict) conflict();
    return;
  }
  if (dirty()) {
    conflict('其他窗口已修改此文件。草稿已保留，另存副本可保留两份内容。');
    return;
  }

  // An incoming read can finish after another edit or a second server event.
  // Check the version and draft a second time before touching the textarea.
  if (active.loading===next.version) return;
  active.loading=next.version;
  try {
    const text=await request({type:'read',id:next.id,version:next.version});
    if (doc!==active || active.loading!==next.version) return;
    if (dirty()) {
      conflict('其他窗口已修改此文件。草稿已保留，另存副本可保留两份内容。');
      return;
    }
    active.version=next.version;
    active.original=active.value=text;
    if (active.conflict) conflict();
    const textarea=$('#content textarea');
    if (textarea) {
      const {selectionStart,selectionEnd,selectionDirection,scrollTop}=textarea;
      textarea.value=text;
      textarea.setSelectionRange(selectionStart,selectionEnd,selectionDirection);
      textarea.scrollTop=scrollTop;
      stats();
    } else {
      const scroll=$('#content').scrollTop;
      fileBody();
      $('#content').scrollTop=scroll;
    }
  } catch(e) {
    if (doc===active && active.loading===next.version) notify(String(e));
  } finally {
    if (active.loading===next.version) active.loading=null;
  }
}

function resume(active) {
  active.busy=false;
  if (active!==doc) return;
  stats();
  const state=active.queued;
  active.queued=null;
  if (state) sync(state.items,state.store,state.bin,state.insideArchive);
}
async function saveCopy() {
  const current=doc;
  current.busy=true;
  stats();
  try {
    const base=current.item.name.replace(/(\.[^.]+)$/, ' - 副本$1');
    const name=await ask({title:'另存副本',body:nameField('新文件名',base),
      accept:'另存副本',setup:()=>selectName(),check:validName});
    if (!name || doc!==current) return false;
    const textarea=$('#content textarea');
    if (textarea) textarea.readOnly=true;
    return await copyAction(name,current.value);
  } catch (e) {
    notify(String(e));
    return false;
  } finally {
    const textarea=$('#content textarea');
    if (doc===current && textarea) textarea.readOnly=false;
    resume(current);
  }
}
export async function save() {
  if (!dirty()) return true;
  if (doc.busy) return false;
  if (doc.conflict) return saveCopy();
  const current=doc, snapshot=doc.value;
  doc.busy=true;
  stats();
  try {
    const item=await saveAction(doc.item.id,snapshot,doc.version);
    if (!item || current!==doc) return false;
    doc.version=item.version;
    doc.original=snapshot;
    metadata(item);
    notify('已保存 '+item.name);
    return !dirty();
  } finally {
    resume(current);
  }
}
function discard() {
  const state=doc.remote;
  if (doc.conflict && state) {
    const same=state.items.length===1&&state.items[0].id===doc.item.id;
    return inspect(state.items,state.store,state.bin,same&&doc.edit,state.insideArchive);
  }
  doc.value=doc.original;
  fileBody();
}
async function confirmDiscard() {
  if (!doc?.conflict||doc.busy) return;
  const active=doc;
  if (await ask({title:'放弃当前草稿？',body:'<p>放弃后，未保存的内容将无法恢复。</p>',
    accept:'放弃草稿',danger:true}) && active===doc) await discard();
}
export async function release() {
  if (doc?.busy) return false;
  if (!dirty()) return true;
  const active=doc;
  const answer=await ask({title:doc.conflict?'保留当前草稿？':'保存本次更改？',
    body:'<p>「'+esc(doc.item.name)+'」有未保存的内容。'+(doc.conflict?'原文件已变更，可以另存为新文件。':'')+'</p>',
    accept:doc.conflict?'另存副本':'保存',alternate:doc.conflict?'放弃草稿':'不保存'});
  if (!answer || active!==doc) return false;
  if (answer==='alternate') {
    await discard();
    return true;
  }
  if (doc.conflict) {
    await saveCopy();
    // Saving a copy navigates to that file. Do not reapply the previous
    // operation (such as Delete) to this newly selected item.
    return false;
  }
  return save();
}
export function mode(edit) {
  if (!doc||doc.busy||doc.readonly||edit===doc.edit) return;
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
      const latest=doc.remote;
      if (latest && (doc.loading!=null || (doc.conflict&&!dirty()))) {
        sync(latest.items,latest.store,latest.bin,latest.insideArchive);
      }
    });
    textarea.addEventListener('keydown',e=>{
      if (!textarea.readOnly&&e.key==='Tab'&&!e.shiftKey) {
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
  opening=null;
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
  $('#detail-scroll').innerHTML=title+location+`
    <section class="draft-notice" id="draft-notice" role="status" hidden>
      ${icon('alert')}<div><span></span> <button id="discard"></button></div>
    </section>
    <div id="content" class="paper">正在读取…</div>`;
  panel.insertAdjacentHTML('beforeend',`<div class="info-foot row">UTF-8<span id="wordcount"></span>
    <span class="spacer"></span><button id="save" class="primary" disabled ${bin?'hidden':''} title="保存  Ctrl + S">${icon('save')}保存</button>
    ${bin?'<button class="link" data-action="restore">'+icon('restore')+'恢复此项目</button>':''}</div>`);
  $('#view').onclick=()=>mode(false);
  $('#edit').onclick=()=>mode(true);
  $('#save').onclick=save;
  $('#discard').onclick=confirmDiscard;
  opening={item,bin,edit};
  try {
    const original=await request({type:'read',id:item.id,version:item.version});
    if (current!==ticket) return;
    doc={item,version:item.version,original,value:original,edit:canEdit&&edit,readonly:bin,scroll:0,selection:[0,0]};
    fileBody();
  } catch (error) {
    if (current===ticket) $('#content').textContent=String(error);
  } finally {
    if (current===ticket) opening=null;
  }
}
