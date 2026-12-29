import {icon, ext} from './art.js';

export const $ = sel => document.querySelector(sel);
export const all = sel => Array.from(document.querySelectorAll(sel));
export const esc = value => String(value).replace(/[&<>"']/g,c => ({
  '&':'&amp;', '<':'&lt;', '>':'&gt;', '"':'&quot;', "'":'&#39;'
}[c]));
export function cut(value,cls='') {
  return `<span class="cutoff ${cls}" title="${esc(value)}">${esc(value)}</span>`;
}
export const request = action => window.__TAURI__.core.invoke('explore', {action});
export function bytes(b) {
  if (b<1024) return b+' B';
  const n=b>=1048576?1048576:1024;
  return Number((b/n).toFixed(2)) + (n===1024?' KB':' MB');
}
export function stamp(ms) {
  const date = new Date(ms);
  const pad = n => String(n).padStart(2, '0');
  return date.getFullYear()+'-'+pad(date.getMonth()+1)+'-'+pad(date.getDate())+' '+pad(date.getHours())+':'+pad(date.getMinutes());
}
export function kind(item) {
  if (item.kind==='folder') return '文件夹';
  if (item.kind==='archive') return 'ZIP 压缩包';
  if (item.kind==='shortcut') return '快捷方式';
  switch (ext(item.name)){
    case 'md': case 'markdown': return 'Markdown';
    case 'csv': case 'tsv': return ext(item.name).toUpperCase()+' 表格';
    case 'txt': case '': return '文本文档';
    default: return ext(item.name).toUpperCase()+' 文件';
  }
}
export const sum = items => items.reduce((n,it)=>n+it.size,0);
export const sortNames = new Intl.Collator('zh-CN',{numeric:true,sensitivity:'base'}).compare;
export const dir = it=>it?.kind==='folder'||it?.kind==='archive';
export function asc(a,b){
  return Number(b.kind==='folder')-Number(a.kind==='folder')||sortNames(a.name,b.name);
}

// The trash is a collection of tombstones. A deleted directory keeps its
// descendants, but live lookups never visit that branch of the tree.
export class Catalog {
  constructor(state) {
    Object.assign(this,state);
    this.all=new Map(state.items.map(item=>[item.id,item]));
    this.bin=[];
    this.children=new Map();
    this.live=new Set([0]);
    for (const item of state.items) {
      if (item.deleted!=null) this.bin.push(item);
      else {
        if (!this.children.has(item.parent)) this.children.set(item.parent,[]);
        this.children.get(item.parent).push(item);
      }
    }
    for (const row of this.children.values()) row.sort(asc);
    for (const id of this.live) {
      for (const item of this.contents(id)) this.live.add(item.id);
    }
  }
  contents(id) { return this.children.get(id)||[]; }
  folders(id) { return this.contents(id).filter(it=>dir(it)&&!(it.id<0&&it.kind==='archive')); }
  ancestors(id) {
    const parts=[];
    while (id && this.live.has(id)) {
      const item=this.all.get(id);
      parts.push(item);
      id=item.parent;
    }
    return parts.reverse();
  }
  path(id) { return '/'+this.ancestors(id).map(it=>it.name).join('/'); }
  resolve(path) {
    if (!path.startsWith('/')) return null;
    let at=0;
    for (const name of path.split('/').filter(Boolean)) {
      const entry=this.folders(at).find(it=>it.name.toLowerCase()===name.toLowerCase());
      if (!entry) return null;
      at=entry.id;
    }
    return at;
  }
}

let timer;
export function notify(text, action, callback) {
  clearTimeout(timer);
  const bar=$('#notice');
  bar.innerHTML=icon('info')+cut(text)+(action?`<button>${esc(action)}</button>`:'');
  if (action) bar.querySelector('button').onclick=()=>{bar.hidden=true;callback();};
  bar.hidden=false;
  timer=setTimeout(()=>bar.hidden=true,action?5800:3700);
}
export function problem(message) { $('#problem').textContent=String(message); }
export function ask({title,body='',accept='确定',danger=false,alternate='',cancel='取消',setup,check}) {
  const modal=$('#modal');
  if (modal.open) return Promise.resolve(null);
  $('#notice').hidden=true;
  $('#question').textContent=title;
  $('#fields').innerHTML=body;
  $('#ok').textContent=accept;
  $('#ok').classList.toggle('danger',danger);
  $('#alternate').hidden=!alternate;
  $('#alternate').textContent=alternate;
  $('#cancel').hidden=!cancel;
  $('#cancel').textContent=cancel;
  problem('');
  return new Promise(resolve=>{
    let result=null;
    const end=value=>{result=value;modal.close();};
    modal.onclose=()=>resolve(result);
    modal.querySelector('.icon').onclick=$('#cancel').onclick=()=>end(null);
    $('#alternate').onclick=()=>end('alternate');
    $('#form').onsubmit=e=>{
      e.preventDefault();
      const value=check?check():true;
      if (value!=null) end(value);
    };
    modal.showModal();
    if (setup) setup();
    else $(danger?'#cancel':'#ok').focus();
  });
}
export function nameField(label,value) {
  return `<label for="name">${label}</label><input id="name" type="text" value="${esc(value)}" spellcheck="false" autocomplete="off" required>`;
}
export function selectName(folder=false) {
  const el=$('#name'), dot=el.value.lastIndexOf('.');
  el.focus();
  el.setSelectionRange(0,folder||dot<=0?el.value.length:dot);
}
export function validName() {
  const name=$('#name').value.trim();
  if (name && !/[\\/]/.test(name)) return name;
  problem('请输入有效的名称，不能包含路径分隔符。');
  $('#name').focus();
  return null;
}
export function conflicts(list) {
  return ask({title:'存在同名项目',body:
    '<p>目标目录中已有同名项目。保留两者将自动添加编号。</p><div class="warn-list">'+
    list.map(c=>`<div class="row">${cut(c.from)}${icon('forward')}${cut(c.to)}</div>`).join('')+'</div>',
    accept:'保留两者'});
}
const shortcuts=[
  ['新窗口','Ctrl + Alt + N'],['跨窗口移动','拖到另一窗口的文件区'],
  ['新建文本文件','Ctrl + N'],['新建文件夹','Ctrl + Shift + N'],
  ['搜索当前目录及子目录','Ctrl + F'],['输入路径','Ctrl + L'],
  ['连续多选','Shift + 单击'],['单独多选','Ctrl + 单击'],
  ['全选','Ctrl + A'],['复制 / 剪切 / 粘贴','Ctrl + C / X / V'],
  ['重命名','F2'],['移到回收站','Delete'],['打开 / 编辑','Enter'],
  ['保存原文','Ctrl + S'],['取消选择 / 退出编辑','Esc'],['刷新','F5']
];
export function showKeys() {
  return ask({title:'常用快捷键',body:'<div class="keys">'+shortcuts.map(([name,key])=>
    `<div class="row">${name}<kbd>${key}</kbd></div>`).join('')+'</div>',cancel:'',accept:'知道了'});
}
