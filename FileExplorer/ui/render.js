// Only the preview is bounded. Never round-trip editor data through this module.
const LIMIT = 65536;

function add(parent, tag, text, style) {
  const el = document.createElement(tag);
  if (style) el.className = 'fx-' + style;
  if (text !== undefined) el.textContent = text;
  parent.append(el);
  return el;
}

const languages = new Map();
function language(extensions, comment, words) {
  const keywords = new Set(words.split(' '));
  const pattern = new RegExp([
    comment,
    /"(?:[^"\\\n]|\\.)*"?|'(?:[^'\\\n]|\\.)*'?|`(?:[^`\\]|\\.)*`?/.source,
    /\b(?:0x[\da-f]+|\d+(?:\.\d+)?(?:e[+-]?\d+)?)\b/.source,
    /[a-z_$][\w$]*/.source,
  ].filter(Boolean).join('|'), 'gi');
  for (const ext of extensions.split(' ')) languages.set(ext, {pattern, keywords});
}

const slash = /\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$)/.source;
const flow = 'break case catch class const continue default else enum for false if import new null private public return static switch true try void while';
language('js ts jsx tsx mjs cjs javascript typescript', slash,
  flow + ' async await delete export extends finally from function in interface let of super this throw typeof undefined var yield');
language('rs rust', slash, 'as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while');
language('c cc h hpp cpp cxx c++ cs csharp go java kt swift dart php scala', slash,
  flow + ' abstract auto bool char double extends float func fun int interface long namespace package range short string struct this throw type using var');
language('py python rb sh bash zsh ps1 r toml yaml yml ini conf properties cfg lock env', /#[^\n]*/.source,
  flow + ' and as assert async await def do done elif end except export fi finally from function in is lambda none not or pass raise then with yield');
language('sql', /--[^\n]*|\/\*[\s\S]*?(?:\*\/|$)/.source,
  'all alter and as asc by case create delete desc distinct drop else end false from group having in index inner insert into is join key left like limit not null on or order outer primary right select set table then true union update values when where');
language('json jsonl', '', 'true false null');
language('jsonc css scss less', slash, 'true false null import media important inherit none auto');
language('lua', /--[^\n]*/.source, 'and break do else elseif end false for function if in local nil not or repeat return then true until while');
language('bat', '', 'call do echo else endlocal exit for goto if in not off on pause rem set setlocal');
language('s', /[#;][^\n]*/.source, 'add and call cmp dec div inc je jg jl jmp jne lea mov mul or pop push ret shl shr sub test xor');
// SVG and XML remain code, never elements in the document.
const markup = {pattern: /<!--[\s\S]*?(?:-->|$)|<\/?[\w:.-]+|[\w:.-]+|"[^"]*"?|'[^']*'?/g};
for (const ext of ['svg', 'xml', 'xhtml', 'vue']) languages.set(ext, markup);

function code(parent, source, ext) {
  const pre = add(parent, 'pre', undefined, 'code');
  const lang = languages.get(ext);
  if (!lang) {
    pre.textContent = source;
    return;
  }
  let offset = 0;
  for (const match of source.matchAll(lang.pattern)) {
    const token = match[0];
    let style;
    if (lang === markup) {
      if (token.startsWith('<!--')) style = 'comment';
      else if (token[0] === '<') style = 'keyword';
      else if (/^["']/.test(token)) style = 'string';
      else if (/^\s*=/.test(source.slice(match.index + token.length, match.index + token.length + 80))) style = 'key';
      else continue;
    } else if (/^[#;/-]/.test(token)) style = 'comment';
    else if (/^["'`]/.test(token)) {
      style = /^\s*:/.test(source.slice(match.index + token.length, match.index + token.length + 80)) ? 'key' : 'string';
    } else if (/^\d/.test(token)) style = 'number';
    else if (lang.keywords.has(token.toLowerCase())) style = 'keyword';
    else continue;
    if (match.index > offset) pre.append(source.slice(offset, match.index));
    add(pre, 'span', token, style);
    offset = match.index + token.length;
    if (pre.childElementCount >= 3000) break;
  }
  pre.append(source.slice(offset));
}

function prettyJson(source) {
  JSON.parse(source); // Validate, then reindent raw tokens to preserve large integers and key order.
  let out = '', depth = 0, prev = '';
  const newline = () => '\n' + '  '.repeat(depth);
  for (const [token] of source.matchAll(/"(?:[^"\\]|\\.)*"|[^\s{}[\],:"]+|\S/g)) {
    const closing = token === '}' || token === ']';
    const opened = prev === '{' || prev === '[';
    if (closing) depth--;
    if (prev === ',' || opened !== closing) out += newline();
    if (token === '{' || token === '[') depth++;
    out += token === ':' ? ': ' : token;
    if (out.length > LIMIT * 2 || depth > 64) return source;
    prev = token;
  }
  return out;
}

// Treat doubled quotes and record separators inside a quoted field as data.
function delimited(parent, source, delimiter) {
  const table = add(add(parent, 'div', undefined, 'scroll'), 'table');
  const head = add(table, 'thead'), body = add(table, 'tbody');
  let row = add(head, 'tr'), begin = 0, quoted = false, closed = false, cells = 0;
  for (let i = 0; i <= source.length; i++) {
    const ch = source[i];
    if (quoted) {
      if (ch === '"') {
        if (source[i + 1] === '"') i++;
        else { quoted = false; closed = true; }
      }
      continue;
    }
    if (ch === '"') {
      if (begin !== i) throw new SyntaxError();
      quoted = true;
    } else if (ch === delimiter || ch === '\n' || i === source.length) {
      const raw = source.slice(begin, i);
      const text = closed ? raw.slice(1, -1).replaceAll('""', '"') : raw;
      add(row, row.parentNode === head ? 'th' : 'td', text);
      cells++;
      if ((cells >= 3000 && i + 1 < source.length) ||
          (row.childElementCount >= 80 && ch === delimiter) ||
          (body.childElementCount >= 250 && ch === '\n' && i + 1 < source.length)) {
        add(parent, 'p', '表格较大，仅预览部分内容。', 'note');
        return;
      }
      if (ch === '\n') {
        if (i + 1 === source.length) return;
        row = add(body, 'tr');
      }
      closed = false;
      begin = i + 1;
    } else if (closed) throw new SyntaxError();
  }
  if (quoted) throw new SyntaxError();
}

// Markdown links show their label only. File contents never become URLs.
function inline(el, line) {
  const parts = /(`[^`]+`|\*\*[^*]+\*\*|__[^_]+__|~~[^~]+~~|\*[^*]+\*|!?\[[^\]]*\]\([^)]*\))/g;
  if (line.length > 4096) { el.textContent = line; return; }
  let offset = 0;
  for (const m of line.matchAll(parts)) {
    const t = m[0];
    if (m.index > offset) el.append(line.slice(offset, m.index));
    if (t.endsWith(')')) add(el, 'span', t.slice(t.indexOf('[') + 1, t.indexOf(']')), 'label');
    else if (t[0] === '`') add(el, 'code', t.slice(1, -1));
    else if (t[1] === t[0]) add(el, t[0] === '~' ? 'del' : 'strong', t.slice(2, -2));
    else add(el, 'em', t.slice(1, -1));
    offset = m.index + t.length;
  }
  el.append(line.slice(offset));
}

function markdown(parent, source) {
  const lines = source.split('\n');
  const splitRow = line => line.replace(/^\||\|$/g, '').split('|').map(value => value.trim());
  let run;
  const group = tag => {
    if (run?.localName !== tag) run = add(parent, tag);
    return run;
  };
  for (let i = 0; i < lines.length; i++) {
    if (i >= 2000) {
      add(parent, 'p', '预览仅显示前 2,000 行。', 'note');
      break;
    }
    const line = lines[i].trim();
    if (!line) { run = null; continue; }
    const fence = line.match(/^(```|~~~)(\S*)/);
    const heading = line.match(/^(#{1,6})\s+(.+)/);
    const item = line.match(/^([-+*]|\d+\.)\s+(.+)/);
    if (fence) {
      const begin = ++i;
      while (i < lines.length && !lines[i].trimStart().startsWith(fence[1])) i++;
      code(parent, lines.slice(begin, i).join('\n'), fence[2].toLowerCase());
    } else if (heading) {
      inline(add(parent, 'h' + heading[1].length), heading[2]);
    } else if (/^(?:-{3,}|\*{3,}|_{3,})$/.test(line)) {
      add(parent, 'hr');
    } else if (line.includes('|') && lines[i+1]?.includes('|') &&
               splitRow(lines[i+1].trim()).every(cell => /^:?-{3,}:?$/.test(cell))) {
      const table = add(add(parent, 'div', undefined, 'scroll'), 'table');
      let cells = 0;
      const row = (section, kind, values) => {
        const tr = add(section, 'tr');
        const columns = splitRow(values);
        cells += columns.length;
        if (columns.length > 80 || cells > 3000) throw new RangeError();
        for (const value of columns) inline(add(tr, kind), value);
      };
      row(add(table, 'thead'), 'th', line);
      i++;
      const body = add(table, 'tbody');
      while (lines[i+1]?.includes('|')) row(body, 'td', lines[++i].trim());
    } else if (item) {
      const li = add(group(item[1].endsWith('.') ? 'ol' : 'ul'), 'li');
      const task = item[2].match(/^\[([ xX])\]\s+/);
      if (task) {
        li.className = 'fx-task';
        add(li, 'span', task[1] === ' ' ? '' : '✓', 'box');
      }
      inline(li, item[2].slice(task?.[0].length || 0));
      continue;
    } else {
      const quote = line.startsWith('>');
      const el = group(quote ? 'blockquote' : 'p');
      if (el.hasChildNodes()) add(el, 'br');
      inline(el, quote ? line.slice(1).trimStart() : line);
      continue;
    }
    run = null;
  }
}

const allowed = new Set('h1 h2 h3 h4 h5 h6 p div section article header main footer blockquote strong b i em del s mark code pre br hr ul ol li dl dt dd table thead tbody tfoot tr th td caption small sub sup u kbd'.split(' '));
const blocked = new Set('head title script style noscript template iframe object embed video audio canvas link meta'.split(' '));

function html(parent, source) {
  // The template's inert document does not fetch resources. Never insert a
  // parsed node or copy attributes, even for permitted formatting tags.
  const template = document.createElement('template');
  template.innerHTML = source;
  function copy(from, to, depth) {
    if (depth > 60) throw new RangeError();
    for (const node of from.childNodes) {
      if (node.nodeType === Node.TEXT_NODE) { to.append(node.data); continue; }
      if (node.namespaceURI !== 'http://www.w3.org/1999/xhtml') continue;
      const tag = node.localName;
      if (blocked.has(tag) || node.hidden) continue;
      if (tag === 'img') { if (node.alt) to.append(node.alt); continue; }
      if (tag === 'a') copy(node, add(to, 'span', undefined, 'label'), depth + 1);
      else if (tag === 'table') copy(node, add(add(to, 'div', undefined, 'scroll'), tag), depth + 1);
      else copy(node, allowed.has(tag) ? add(to, tag) : to, depth + 1);
    }
  }
  copy(template.content, parent, 0);
  if (!parent.textContent.trim()) add(parent, 'p', '没有可预览的文本，双击文件可查看原文。', 'note');
}

export function renderText(container, name, content) {
  const root = document.createElement('div');
  root.className = 'fx-render';
  const ext = name.split('.').pop().toLowerCase();
  const cut = content.length > LIMIT;
  const end = cut && /[\uD800-\uDBFF]/.test(content[LIMIT - 1]) ? LIMIT - 1 : LIMIT;
  const source = content.slice(0, end).replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n');
  try {
    if (!source) add(root, 'p', '空文件', 'note');
    else if (ext === 'md' || ext === 'markdown') markdown(root, source);
    else if (ext === 'htm' || ext === 'html') html(root, source);
    else if (ext === 'csv' || ext === 'tsv') delimited(root, source, ext === 'csv' ? ',' : '\t');
    else if (ext === 'json' && !cut) code(root, prettyJson(source), ext);
    else if (languages.has(ext)) code(root, source, ext);
    else add(root, 'pre', source, 'plain');
  } catch {
    root.replaceChildren();
    if (!cut) add(root, 'p', '无法按文件格式预览，已显示原文。', 'note');
    add(root, 'pre', source, 'plain');
  }
  if (cut) add(root, 'p', '仅预览开头部分，双击文件可查看完整原文。', 'note');
  container.replaceChildren(root);
  container.scrollTop = 0;
}
