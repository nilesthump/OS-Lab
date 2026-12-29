import {art,icon,ext} from './art.js';
import {$,all,esc,cut,stamp,bytes,sum,kind,request,sortNames,dir,notify,ask,showKeys,
  Catalog,conflicts,nameField,selectName,validName,problem} from './support.js';
import {installDrag} from './drag.js';
import * as preview from './inspector.js';

const params = new URLSearchParams(location.search);
const picker = params.get('picker')==='1';
const invoke = window.__TAURI__.core.invoke;
const files = $('#files'), search=$('#search'), modal=$('#modal'), menu=$('#menu');
const tab = action => document.querySelector(`[data-action="${action}"]`);
const attribute = selected => selected?' aria-current="page"':'';
const history = [], future = [], expanded = new Set();
let catalog, current=0, results=[], query='', selection=new Set(), anchor, focus, clip;
let sort='name', reverse=false, grid=false, busy=false, initialized=false;
const trash = () => current===null;
const packed = () => current<0||catalog?.all.get(current)?.kind==='archive';
const chosen = () => [...selection].map(id=>catalog.all.get(id)).filter(Boolean);
const folderPath = id => catalog.path(id);
const cleanPath = raw => raw.trim().replaceAll('\\','/');
const target = path => {
  const parent=catalog.resolve(cleanPath(path));
  return parent===0 || (parent>0 && catalog.all.get(parent).kind==='folder')?parent:null;
};

for (const el of all('[data-glyph]')) {
  el.insertAdjacentHTML('afterbegin',icon(el.dataset.glyph));
  if (el.title) el.setAttribute('aria-label',el.title);
}
if (picker) {
  document.body.classList.add('picker');
  $('#app-title').textContent='选择目标目录';
  $('#picker-bar').hidden=false;
  files.setAttribute('aria-multiselectable','false');
}
function breadcrumb() {
  const crumb = (id,text,glyph='')=>`<button data-go="${id}">${glyph?icon(glyph):''}${cut(text)}</button>`;
  $('#crumbs').innerHTML=trash()?crumb('bin','回收站','trash'):
    crumb(0,'我的文件','drive')+catalog.ancestors(current).map(it=>icon('right')+crumb(it.id,it.name)).join('');
  $('#crumbs').scrollLeft=$('#crumbs').scrollWidth;
  tab('up').disabled=!current;
  tab('back').disabled=!history.length;
  tab('forward').disabled=!future.length;
  if ($('#path').hidden) $('#path').value=trash()?'':folderPath(current);
  search.disabled=packed();
  search.placeholder=packed()?'压缩包内不可搜索':trash()?'搜索回收站':picker?'搜索文件夹':'搜索文件和文件夹';
  search.value=query;
  tab('clear').hidden=!query;
}
function sidebar() {
  $('#home').toggleAttribute('aria-current',current===0);
  $('#bin').toggleAttribute('aria-current',trash());
  $('#bin-count').textContent=catalog.bin.length||'';
  const tree=[];
  function visit(parent,depth) {
    for (const item of catalog.folders(parent)){
      if (picker&&item.kind!=='folder') continue;
      const open=expanded.has(item.id);
      const child=catalog.folders(item.id).some(it=>!picker||it.kind==='folder');
      tree.push(`<div class="branch row" style="margin-left:${depth*15}px"${attribute(current===item.id)}>
        <button class="toggle" data-toggle="${item.id}" ${child?'':'disabled'} aria-label="${open?'折叠':'展开'}">${icon(open?'down':'right')}</button>
        <button data-go="${item.id}">${art(item)}${cut(item.name)}</button></div>`);
      if (open&&child) visit(item.id,depth+1);
    }
  }
  visit(0,0);
  $('#tree').innerHTML=tree.join('')||'<p class="tree-hint">暂无文件夹</p>';
  const percentage=catalog.used/catalog.capacity*100;
  $('#ratio').textContent=percentage>0&&percentage<.1?'<0.1%':Number(percentage.toFixed(1))+'%';
  $('#usage').setAttribute('aria-valuenow',percentage.toFixed(3));
  $('#usage').classList.toggle('full',percentage>90);
  $('#usage>div').style.width=percentage+'%';
  $('#usage>div').style.minWidth=catalog.used?'3px':'0';
  $('#detail').innerHTML='已用 <strong>'+bytes(catalog.used)+'</strong> / '+bytes(catalog.capacity);
  $('.capacity').title='已用 '+catalog.used.toLocaleString('zh-CN')+' 字节，剩余 '+bytes(catalog.capacity-catalog.used);
}
function collect() {
  const q=query.toLowerCase().trim();
  let rows;
  if (trash()) rows=catalog.bin.filter(it=>it.name.toLowerCase().includes(q));
  else if (!q || packed()) rows=catalog.contents(current);
  else {
    rows=[];
    const dirs=[current];
    for (const parent of dirs) {
      for (const item of catalog.contents(parent)) {
        if (item.kind==='folder') dirs.push(item.id);
        if (item.name.toLowerCase().includes(q)) rows.push(item);
      }
    }
  }
  if (picker) rows=rows.filter(it=>it.kind==='folder');
  const value=(item)=>sort==='modified'&&trash()?item.deleted:item[sort];
  const compare=(a,b)=>sort==='kind'?sortNames(kind(a),kind(b)):sort==='name'?sortNames(a.name,b.name):value(a)-value(b);
  results=[...rows].sort((a,b)=>{
    if (sort==='name'&&a.kind!==b.kind&&(a.kind==='folder'||b.kind==='folder')) return a.kind==='folder'?-1:1;
    return (reverse?-1:1)*(compare(a,b)||sortNames(a.name,b.name));
  });
}
function check(id,label) {
  return `<label class="chk"><input type="checkbox" data-check="${id}" aria-label="${esc(label)}"></label>`;
}
function row(item) {
  const when=stamp(item.deleted??item.modified);
  const context=trash()?item.original:query?folderPath(item.parent):null;
  const prefix=context?`<small class="cutoff" title="${esc(context)}">${esc(context)}</small>`:'';
  return `<div class="item" draggable="${!picker&&!trash()&&!packed()}" role="option" id="item${item.id}" data-id="${item.id}">
    ${picker?'':check(item.id,'选择 '+item.name)}
    <div class="filename row">${art(item)}<span class="cutoff">${cut(item.name)}${prefix}</span></div>
    ${grid?'':cut(kind(item),'kind')+`<span class="date cutoff" title="${when}">${when}</span>`}
    <span class="size" title="${item.size.toLocaleString('zh-CN')} 字节">${bytes(item.size)}</span>
    ${picker?'':`<button class="icon more" data-more="${item.id}" title="更多操作">${icon('more')}</button>`}
  </div>`;
}
function labels() { return {name:'名称',kind:'类型',modified:trash()?'删除时间':'修改时间',size:'大小'}; }
function drawList() {
  collect();
  const title=query?'搜索结果':trash()?'回收站':current===0?'我的文件':catalog.all.get(current).name;
  $('#heading').textContent=title;
  $('#heading').title=title;
  $('#count').textContent=results.length+' 项';
  tab('list').setAttribute('aria-pressed',String(!grid));
  tab('grid').setAttribute('aria-pressed',String(grid));
  $('#tools').hidden=trash()||packed();
  $('#bin-tools').hidden=!trash();
  $('#archive-tools').hidden=!packed();
  files.classList.toggle('grid',grid);
  const columns=Object.entries(labels()).map(([key,text])=>
    `<button data-sort="${key}" aria-pressed="${sort===key}">${text}${sort===key?icon(reverse?'down':'up'):''}</button>`).join('');
  const head=`<div class="headings">${picker?'':check('all','全选')}${grid?'全选':columns}</div>`;
  if(results.length) files.innerHTML=(grid&&picker?'':head)+`<div class="${grid?'tiles':'rows'}">${results.map(row).join('')}</div>`;
  else {
    const title=query?'没有匹配的项目':trash()?'回收站是空的':picker?'此处没有子文件夹':'此目录为空';
    const extra=query?'<button class="link" data-action="clear">清除搜索</button>':trash()?
      '删除的项目会出现在这里':picker?'可以直接选择当前目录':packed()?'':'<button class="link" data-action="file">新建文本文件</button>';
    files.innerHTML=`<div class="empty">${query?icon('search'):trash()?icon('trash'):art({kind:'folder'})}<strong>${title}</strong>${extra}</div>`;
  }
  updateSelection();
}
function enabled(action) {
  const items=chosen(), single=items.length===1;
  if (picker) return ['open','choose','cancelPick','list','grid','up','back','forward','clear','home','refresh','sort'].includes(action);
  switch(action) {
    case 'open': return single&&!trash()&&(!packed()||items[0].kind==='folder');
    case 'rename': return single&&!trash()&&!packed();
    case 'file':case 'folder':case 'archive':case 'new': return !trash()&&!packed();
    case 'extract': return items.length&&!packed()&&!trash()&&items.every(it=>it.kind==='archive');
    case 'copy': return !trash()&&items.length;
    case 'cut':case 'compress':case 'trash':case 'shortcut': return !trash()&&!packed()&&items.length;
    case 'paste': return !!clip&&!trash()&&!packed();
    case 'restore': return trash()&&items.length;
    case 'empty': return trash()&&catalog.bin.length;
    case 'where': return !!query&&!trash()&&single;
    default: return true;
  }
}
function updateSelection() {
  const items=chosen();
  for (const el of files.querySelectorAll('.item')) {
    const id=Number(el.dataset.id), on=selection.has(id);
    el.classList.toggle('cut',!!clip?.move&&clip.ids.includes(id));
    el.classList.toggle('focused',id===focus);
    el.setAttribute('aria-selected',String(on));
    if (!picker) el.querySelector('input').checked=on;
  }
  const checkAll=$('[data-check="all"]');
  if(checkAll) {
    checkAll.checked=items.length>0&&items.length===results.length;
    checkAll.indeterminate=items.length>0&&!checkAll.checked;
  }
  files.setAttribute('aria-activedescendant',focus==null?'':'item'+focus);
  for(const button of all('.toolbar button')) button.disabled=!enabled(button.dataset.action);
  $('#selected').textContent=items.length?`已选 ${items.length} 项　·　${bytes(sum(items))}`:
    trash()?'回收站仍占用磁盘空间':`共 ${results.length} 项　·　${bytes(sum(results))}`;
  $('#clip').hidden=!clip;
  if (clip) $('#clip').innerHTML=icon(clip.move?'cut':'copy')+(clip.move?'已剪切 ':'已复制 ')+clip.ids.length+' 项'+icon('close');
  if (picker && document.activeElement!==$('#destination')) $('#destination').value=folderPath(items[0]?.id??current);
}
function details(edit=false) {
  if (!picker) preview.inspect(chosen(),catalog,trash(),edit,packed());
}
function draw(edit=false) {
  for (const entry of catalog.ancestors(current)) if (entry.id!==current) expanded.add(entry.id);
  sidebar();
  breadcrumb();
  drawList();
  details(edit);
}
function mark(ids) {
  selection=new Set(ids);
  anchor=focus=ids[0];
}
function reveal() {
  if (focus==null) return;
  const row=document.getElementById('item'+focus);
  row?.scrollIntoView({block:'nearest'});
  if (row && row.getBoundingClientRect().top<files.getBoundingClientRect().top+38) files.scrollTop-=38;
}
function navigate(id,ids=[],edit=false,direction='') {
  if (id!==null&&!catalog.live.has(id)) return notify('找不到目录');
  if (id!==current) {
    if (direction!=='back') history.push(current);
    if (direction==='back') future.push(current);
    else if (direction!=='forward') future.length=0;
  }
  current=id;
  query='';
  mark(ids);
  draw(edit);
  files.scrollTop=0;
  reveal();
}
async function go(id,ids=[],edit=false) {
  if (await preview.release()) navigate(id,ids,edit);
}
function travel(route,direction) {
  while (route.length) {
    const id=route.pop();
    if (id===null||catalog.live.has(id)) return navigate(id,[],false,direction);
  }
  breadcrumb();
}
async function select(id,add=false,range=false) {
  if (selection.has(id)&&selection.size===1&&!add&&!range) return;
  if (!await preview.release()) return updateSelection();
  if (range&&!picker&&anchor!=null) {
    const start=results.findIndex(it=>it.id===anchor), end=results.findIndex(it=>it.id===id);
    if (!add) selection.clear();
    for (const it of results.slice(Math.min(start,end),Math.max(start,end)+1)) selection.add(it.id);
  } else if (add&&!picker) {
    if (selection.has(id)) selection.delete(id);
    else selection.add(id);
    anchor=id;
  } else mark(id==null?[]:[id]);
  focus=id;
  updateSelection();
  details();
}
async function selectAll(on) {
  if (picker||!await preview.release()) return updateSelection();
  mark(on?results.map(it=>it.id):[]);
  updateSelection();
  details();
}

function popup(rows,point) {
  menu.innerHTML=rows.filter(Boolean).map(row=>{
    if (row==='-') return '<hr>';
    const [action,symbol,text,key='']=row;
    const perm=enabled(action)?'':'disabled';
    return `<button role="menuitem" data-action="${action}" ${perm}>
      ${icon(symbol)}${esc(text)}<small>${esc(key)}</small></button>`;
  }).join('');
  menu.hidden=false;
  menu.style.left=Math.max(5,Math.min(point.x,innerWidth-menu.offsetWidth-8))+'px';
  menu.style.top=Math.max(5,Math.min(point.y,innerHeight-menu.offsetHeight-8))+'px';
}
function popupAt(name,rows) {
  const rect=tab(name).getBoundingClientRect();
  popup(rows,{x:rect.left,y:rect.bottom+5});
}
const creation=[['file','file','文本文件','Ctrl+N'],['folder','folderAdd','文件夹','Ctrl+Shift+N'],['archive','zip','ZIP 压缩包']];
function context(row,point) {
  const copy=['copy','copy','复制','Ctrl+C'];
  const paste=['paste','paste','粘贴','Ctrl+V'];
  const open=['open','open',chosen()[0]?.kind==='file'?'编辑原文':'打开','Enter'];
  if (trash()) return popup([['restore','restore','恢复所选'],['empty','trash','清空回收站']],point);
  if (packed()) return popup([enabled('open')&&open,copy],point);
  if (!row) return popup([...creation,'-',paste,['refresh','refresh','刷新','F5']],point);
  popup([open,!!query&&['where','folder','打开所在目录'],'-',
    ['cut','cut','剪切','Ctrl+X'],copy,paste,['shortcut','shortcut','创建快捷方式'],
    ['rename','rename','重命名','F2'],'-',['compress','zip','压缩到…'],enabled('extract')&&['extract','extract','解压到…'],
    '-', ['trash','trash','移到回收站','Delete']],point);
}
function closeMenu() { menu.hidden=true; }
function order(key) {
  if (key===sort) reverse=!reverse;
  else {sort=key;reverse=key==='size'||key==='modified';}
  drawList();
  files.scrollTop=0;
}
function localPath(id) {
  const item=catalog.all.get(id);
  return item?.kind==='shortcut'?catalog.all.get(item.target):item;
}
function open(item) {
  if (!item||trash()) return;
  if (dir(item)) {
    if (item.id<0&&item.kind==='archive') return notify('请先复制此压缩包到普通目录');
    return navigate(item.id);
  }
  if (packed()) return notify('包内文件仅可复制。请粘贴到普通目录后打开。');
  if(item.kind==='shortcut') {
    const to=localPath(item.id);
    if (!to||!catalog.live.has(to.id)) return notify('快捷方式的目标已移入回收站或不存在');
    return navigate(dir(to)?to.id:to.parent,dir(to)?[]:[to.id],to.kind==='file');
  }
  if (preview.editing()) return $('#content textarea')?.focus();
  if (preview.dirty()) preview.mode(true);
  else details(true);
}
// Listen before the initial snapshot. A wake-up can arrive before the
// originating invoke resolves, or while a previous snapshot is in flight.
let wanted=0, loading=false, pending=0;
function setCatalog(state) {
  if (catalog && state.seq<catalog.seq) return false;
  catalog=new Catalog(state);
  clip=picker?null:state.clipboard;
  return true;
}
function reconcile(state) {
  if (state.seq<=catalog.seq) return;
  const previous=catalog;
  setCatalog(state);
  if (state.revision===previous.revision) return updateSelection();
  while (!trash()&&!catalog.live.has(current)) current=previous.all.get(current)?.parent??0;
  for(const item of catalog.ancestors(current)) if(item.id!==current) expanded.add(item.id);
  collect();
  const visible=new Set(results.map(it=>it.id));
  mark([...selection].filter(id=>visible.has(id)));
  const scroll=files.scrollTop;
  sidebar();
  breadcrumb();
  drawList();
  files.scrollTop=scroll;
  if (!picker) preview.sync(chosen(),catalog,trash(),packed());
}
async function pump() {
  if (!initialized||loading||pending||wanted<=catalog.seq) return;
  loading=true;
  try {
    while (!pending&&wanted>catalog.seq) {
      const state=await request({type:'list'});
      if (!pending) reconcile(state);
    }
  } catch(e) {
    notify(String(e));
  } finally { loading=false; }
}
async function refresh(first=false) {
  if (first) {
    await window.__TAURI__.event.listen('volume-changed',({payload})=>{
      wanted=Math.max(wanted,payload);
      pump();
    });
  }
  const state=await request({type:'list'});
  if (!first) return reconcile(state);
  setCatalog(state);
  const path=params.get('path');
  if (picker) current=target(path||'/')??0;
  else if (path) current=path==='bin'?null:catalog.resolve(path)??0;
  else {
    const welcome=catalog.contents(0).find(it=>it.kind==='file'&&ext(it.name)==='md');
    if (welcome) mark([welcome.id]);
  }
  initialized=true;
  draw();
  pump();
}
// Block event reads only for the individual command. Keep other windows'
// updates flowing while a confirmation or destination picker is open.
async function command(tx,apply) {
  pending++;
  try {
    const result=await request(tx);
    if (result) apply(result);
    return result;
  } finally {
    pending--;
    queueMicrotask(pump);
  }
}
preview.onWrite(async(id,content,version)=>{
  try {
    const result=await command({type:'write',id,content,version},r=>reconcile(r.state));
    return result.state.items.find(it=>it.id===id);
  } catch(e) {
    notify(String(e));
    return null;
  }
});
preview.onSaveCopy((name,content)=>mutate({type:'saveas',parent:trash()||packed()?0:current,name,content}));

async function mutate(action) {
  const tx={revision:catalog.revision,...action};
  const type=action.type==='paste'?(clip?.move?'move':'copy'):action.type;
  function finish(answer) {
    if (!answer.state) return;
    // A long paste can finish after the user resumes typing. Update the
    // listing in place and leave their editor, caret and draft alone.
    if (type!=='saveas'&&preview.dirty()) {
      reconcile(answer.state);
      notify(type==='drop'?'已移动 '+answer.ids.length+' 项':'操作已完成，保留当前草稿');
      return;
    }
    if (setCatalog(answer.state)) showResult(action,type,answer.ids);
  }
  const answer=await command(tx,finish);
  if (!answer) return false;
  if (answer.state) return true;
  if (!await conflicts(answer.conflicts)) return false;
  return !!(await command({...tx,auto:true},finish))?.state;
}
function showResult(action,type,ids) {
  const done={create:'已创建',saveas:'已另存副本',copy:'已粘贴',move:'已移动',drop:'已移动',rename:'已重命名',shortcut:'已创建快捷方式',
    compress:'已压缩',extract:'已解压',delete:'已移入回收站',empty:'已清空回收站',restore:'已恢复'};
  const removed=type==='delete'||type==='empty'||type==='restore';
  if (removed) {
    mark([]);
    draw();
    if (type==='restore'&&ids.length) {
      const first=catalog.all.get(ids[0]);
      if (first&&catalog.live.has(first.id)) return notify('已恢复到 '+folderPath(first.parent),'打开位置',()=>go(first.parent,[first.id]));
    }
    return notify(done[type]);
  }
  const destination=(type==='rename')?catalog.all.get(ids[0])?.parent??current:
    action.path?target(action.path):action.parent;
  navigate(destination??current,ids,type==='create'&&action.kind==='file');
  const name=ids.length===1?catalog.all.get(ids[0])?.name:'';
  notify(done[type]+(name?' '+name:''));
}
async function nameDialog(kind,item) {
  const title={folder:'文件夹',file:'文本文件',archive:'ZIP 压缩包'}[kind];
  const value=item?.name??{folder:'新建文件夹',file:'新建文档.txt',archive:'新建压缩包.zip'}[kind];
  const help=kind==='file'?'<p class="hint">支持 .txt、.md、.json、.csv 等文本格式。</p>':'';
  const parent=current, revision=catalog.revision;
  const name=await ask({title:item?'重命名':'新建'+title,body:nameField('名称',value)+help,
    accept:item?'确定':'创建',setup:()=>selectName(kind==='folder'),check:validName});
  if (!name||name===item?.name) return;
  return mutate(item?{type:'rename',id:item.id,name,revision}:{type:'create',kind,parent,name,revision});
}
async function transfer(type,items) {
  const compress=type==='compress', one=items.length===1, item=items[0];
  const stem=one?(item.kind==='folder'?item.name:item.name.replace(/\.[^.]+$/,'')):'归档';
  const label=compress?'压缩':'解压';
  const data=await ask({
    title:label+'到…',accept:label,
    body:`<div class="source-line row">${art(item)}${cut(one?item.name:items.length+' 个项目')}<small>${bytes(sum(items))}</small></div>
      ${compress?nameField('压缩包名称',stem+'.zip'):''}
      <label for="target">目标目录</label>
      <div class="row target-box"><input id="target" type="text" value="${esc(folderPath(current))}" autocomplete="off" spellcheck="false" required>
        <button class="secondary" id="browse" type="button" title="打开新资源管理器选择目录">${icon('folder')}浏览…</button>
      </div><p class="hint">输入以 / 开头的目录路径，或在新窗口中选择目录。</p>`,
    setup(){
      if (compress) selectName();
      else $('#target').focus();
      const path=$('#target'), browse=$('#browse');
      browse.onclick=async()=>{
        browse.disabled=true;
        try {
          const result=await invoke('pick_folder',{path:folderPath(target(path.value)??current)});
          if (result!=null) {path.value=result; problem('');}
        } catch(e) {problem(e);}
        finally {browse.disabled=false;}
      };
    },
    check() {
      const name=compress?validName():null;
      if(compress&&!name) return;
      const dirId=target($('#target').value);
      if(dirId==null) {
        $('#target').focus();
        return problem('目录不存在，请选择分区内已有的普通文件夹。');
      }
      return {path:folderPath(dirId),...(compress?{name}:{})};
    }
  });
  if (data) return mutate({type,...data,ids:items.map(it=>it.id)});
}
async function act(action) {
  if (busy||modal.open||!initialized||!enabled(action)) return;
  closeMenu();
  if (action.startsWith('sort-')) return order(action.slice(5));
  switch(action) {
    case 'new': return popupAt('new',creation);
    case 'sort': return popupAt('sort',Object.entries(labels()).map(([k,v])=>['sort-'+k,sort===k?'check':'sort',v,sort===k?(reverse?'降序':'升序'):'']));
    case 'keys': return showKeys();
    case 'list': case 'grid': grid=action==='grid';drawList();return;
    case 'window':
      return invoke('new_window',{path:trash()?'bin':folderPath(current)}).catch(e=>notify(String(e)));
    case 'cancelClip':case 'copy':case 'cut': {
      const tx=action==='cancelClip'?{type:'cancel',token:clip?.token}:
        {type:'clip',move:action==='cut',ids:[...selection],revision:catalog.revision};
      return command(tx,reconcile).catch(e=>notify(String(e)));
    }
    case 'open': if (chosen()[0]?.kind==='file') return open(chosen()[0]);break;
  }
  const token=clip?.token;
  busy=true;
  try {
    if (!await preview.release()) return updateSelection();
    if (!enabled(action)) return;
    const items=chosen(), ids=[...selection], first=items[0], revision=catalog.revision;
    switch(action) {
      case 'home': return navigate(0);
      case 'bin': return navigate(null);
      case 'up': if (current) navigate(catalog.all.get(current).parent,[current]);return;
      case 'back':return travel(history,'back');
      case 'forward':return travel(future,'forward');
      case 'refresh':await refresh();return;
      case 'clear': query=search.value=''; mark([]); draw(); return;
      case 'where':return navigate(first.parent,[first.id]);
      case 'open':return open(first);
      case 'folder':case 'archive':case 'file': await nameDialog(action);return;
      case 'rename':await nameDialog(first.kind,first);return;
      case 'shortcut':await mutate({type:'shortcut',parent:current,ids});return;
      case 'paste':await mutate({type:'paste',parent:current,token});return;
      case 'compress':case 'extract':await transfer(action,items);return;
      case 'restore':await mutate({type:'restore',ids});return;
      case 'trash': {
        const subject=items.length===1?'「'+esc(first.name)+'」':items.length+' 个项目';
        if(await ask({title:'移到回收站？',body:'<p>'+subject+'将移入回收站，可随时恢复。</p>',accept:'移到回收站'}))
          await mutate({type:'delete',ids,revision});
        return;
      }
      case 'empty':
        if (await ask({title:'清空回收站？',body:`<p>将永久删除回收站内的 ${catalog.bin.length} 个项目及其全部内容，释放 ${bytes(sum(catalog.bin))}。此操作无法撤销。</p>`,danger:true,accept:'永久删除'}))
          await mutate({type:'empty',revision});
        return;
      case 'cancelPick':await invoke('chosen',{path:null});return;
      case 'choose':{
        const parent=target($('#destination').value);
        if (parent==null) return notify('请输入有效的目录路径');
        await invoke('chosen',{path:folderPath(parent)});
        return;
      }
    }
  } catch(e){notify(String(e));}
  finally {busy=false;}
}

document.addEventListener('click',async e=>{
  if (busy||!initialized||modal.open) return;
  const node=e.target.closest('button');
  if (!node||node.disabled) return;
  const d=node.dataset;
  if (d.action) return act(d.action);
  if (d.sort) return order(d.sort);
  if (d.go) return go(d.go==='bin'?null:Number(d.go));
  if (d.jump) {
    const entry=catalog.all.get(Number(d.jump));
    if (!entry) return;
    if (entry.id<0&&entry.kind!=='folder') return go(entry.parent,[entry.id]);
    if (dir(entry)) return go(entry.id);
    return go(entry.parent,[entry.id]);
  }
  if (d.toggle) {
    const id=Number(d.toggle);
    if (expanded.has(id)) expanded.delete(id);
    else expanded.add(id);
    sidebar();
  }
});
function modifiers(e) {return e.metaKey||e.ctrlKey;}
files.addEventListener('click',async e=>{
  if (busy||modal.open) return;
  const node=e.target.closest('.item');
  const checkbox=e.target.closest('[data-check]');
  if (checkbox?.dataset.check==='all') return selectAll(checkbox.checked);
  if (!node) {
    if (!e.target.closest('.headings,button,.chk')) await select(null);
    return;
  }
  const id=Number(node.dataset.id);
  if (e.target.closest('[data-more]')) {
    if (!selection.has(id)) await select(id);
    if (selection.has(id)) context(node,{x:e.clientX,y:e.clientY});
    return;
  }
  if (e.target.closest('label')&&!checkbox) return;
  if (e.detail>=2&&!checkbox) return;
  files.focus({preventScroll:true});
  await select(id,!!checkbox||modifiers(e),e.shiftKey);
});
files.addEventListener('dblclick',e=>{
  if(e.target.closest('button,label')||modifiers(e)||e.shiftKey) return;
  const row=e.target.closest('.item');
  if (row&&selection.has(Number(row.dataset.id))) act('open');
});
files.addEventListener('contextmenu',async e=>{
  e.preventDefault();
  if(picker||busy||modal.open) return;
  const row=e.target.closest('.item');
  if (row&&!selection.has(Number(row.dataset.id))) {
    await select(Number(row.dataset.id));
    if(!selection.has(Number(row.dataset.id)))return;
  }
  context(row,{x:e.clientX,y:e.clientY});
});
document.addEventListener('pointerdown',e=>{
  if(!menu.contains(e.target)) closeMenu();
});
document.addEventListener('contextmenu',e=>{
  if(!e.target.closest('input,textarea,#content')) e.preventDefault();
});
files.addEventListener('scroll',closeMenu);
window.addEventListener('resize',closeMenu);
window.addEventListener('blur',closeMenu);

function pathEdit(edit) {
  if (edit&&trash()) return;
  $('#crumbs').hidden=edit;
  $('#path').hidden=!edit;
  if (edit) {
    $('#path').value=folderPath(current);
    $('#path').focus();
    $('#path').select();
  }
}
$('#address').addEventListener('click',e=>{
  if (!busy&&!e.target.closest('input,button')) pathEdit(true);
});
$('#path').addEventListener('blur',()=>pathEdit(false));
$('#path').addEventListener('keydown',e=>{
  if (e.key==='Escape') pathEdit(false);
  if (e.key==='Enter') {
    const path=cleanPath(e.target.value);
    const id=picker?target(path):catalog.resolve(path);
    if (id==null||id<0&&catalog.all.get(id).kind==='archive') return notify('目录不存在，请输入以 / 开头的有效路径');
    pathEdit(false);
    go(id);
  }
});
$('#destination').addEventListener('keydown',e=>{if(e.key==='Enter') act('choose');});
search.addEventListener('input',async()=>{
  if (busy||modal.open||packed()||!await preview.release()) { search.value=query;return; }
  query=search.value;
  tab('clear').hidden=!query;
  mark([]);
  drawList();
  files.scrollTop=0;
  details();
});
document.addEventListener('keydown',async e=>{
  if (modal.open||e.isComposing||!initialized) return;
  const input=e.target.matches('input:not([type=checkbox]),textarea');
  const ctrl=modifiers(e), key=e.key.toLowerCase();
  const consume=()=>{e.preventDefault();e.stopPropagation();};
  if (key==='escape') {
    if (!menu.hidden) return closeMenu();
    if (preview.editing()) {preview.mode(false);return;}
    if (document.body.classList.contains('wide')) return preview.sizeUp();
    if (query) return act('clear');
    if (!input) return select(null);
  }
  if (ctrl&&e.altKey&&key==='n') {consume();return act('window');}
  if (ctrl && key==='s') {consume();if (!busy) await preview.save();return;}
  if (ctrl && key==='l') {consume();pathEdit(true);return;}
  if (ctrl && key==='f') {consume();if (!search.disabled) {search.focus();search.select();}return;}
  if(input||busy) return;
  if (ctrl&&key==='c'&&window.getSelection()?.toString()) return;
  const arrows={arrowup:'up',arrowleft:'back',arrowright:'forward'};
  const action=ctrl?{n:e.shiftKey?'folder':'file',c:'copy',x:'cut',v:'paste',a:'all'}[key]:
    e.altKey?arrows[key]:{f2:'rename',f5:'refresh',delete:'trash',backspace:'up'}[key];
  if (action) {
    consume();
    if (action==='all') return selectAll(true);
    return act(action);
  }
  if (e.target.matches('button')) return;
  if(key==='enter') { consume(); return act('open'); }
  if (!results.length) return;
  let i=results.findIndex(it=>it.id===focus);
  const width=grid?Math.max(1,Math.floor((files.clientWidth+8)/128)):1;
  const move={arrowup:-width,arrowdown:width,arrowleft:-1,arrowright:1,home:-results.length,end:results.length}[key];
  if (move!=null) {
    consume();
    i=Math.min(results.length-1,Math.max(0,i+move));
    files.focus({preventScroll:true});
    await select(results[i].id,false,e.shiftKey);
    reveal();
  }
});
if (!picker) {
  installDrag(files,{
    enabled:()=>initialized&&!busy&&!modal.open&&!trash()&&!packed(),
    directory:()=>current,
    start:(id,token)=>{
      const ids=selection.has(id)?[...selection]:[id];
      const parents=new Set(ids.map(key=>catalog.all.get(key).parent));
      const ready=request({type:'drag',ids,token,revision:catalog.revision});
      return {ready,count:ids.length,parent:parents.size===1?[...parents][0]:null};
    },
    async drop(token) {
      busy=true;
      try { await mutate({type:'drop',token,parent:current}); }
      finally { busy=false; }
    }
  });
  window.__TAURI__.window.getCurrentWindow().onCloseRequested(async event=>{
    if (!preview.dirty()) return;
    event.preventDefault();
    if (!modal.open&&await preview.release()) await window.__TAURI__.window.getCurrentWindow().destroy();
  }).catch(e=>notify(String(e)));
}
refresh(true).catch(error=>{
  files.innerHTML=`<div class="empty">${icon('alert')}<strong>无法打开磁盘</strong><p>${esc(error)}</p></div>`;
});
