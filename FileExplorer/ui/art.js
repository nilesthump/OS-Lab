// Each glyph is stored once. File type badges and extension labels use
// predefined glyphs and colours, never user-supplied markup.
const paths = {
  window:'M4 9q0-2 2-2h9q2 0 2 2v9q0 2-2 2H6q-2 0-2-2ZM8 4h10q2 0 2 2v10M10.5 10.5v6m-3-3h6',
  back:'M20 12H4m7-7-7 7 7 7',
  forward:'M4 12h16m-7-7 7 7-7 7',
  up:'M12 20V4m-7 7 7-7 7 7',
  refresh:'M20 11a8 8 0 0 0-14-4L3 10m0-6v6h6m-5 3a8 8 0 0 0 14 4l3-3m0 6v-6h-6',
  right:'m9 6 6 6-6 6',
  down:'m6 9 6 6 6-6',
  close:'m6 6 12 12M6 18 18 6',
  check:'m4 12 5 5L20 6',
  search:'M17 10.5a6.8 6.8 0 1 1-13.6 0 6.8 6.8 0 0 1 13.6 0ZM15 15l6 6',
  key:'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM5.5 9h.25m4.1 0h.25m4.1 0h.25m4.1 0h.25M5.5 12h.25m4.1 0h.25m4.1 0h.25m4.1 0h.25M8 15h8',
  drive:'M3 12h18m-14 4h.1m3 0h.1M5 5h14l2.5 7v6q0 2-2 2h-15q-2 0-2-2v-6Z',
  home:'M3 11 12 3l9 8v8q0 2-2 2h-4v-7H9v7H5q-2 0-2-2Z',
  folder:'M2 6q0-2 2-2h5l2 3h9q2 0 2 2v9q0 2-2 2H4q-2 0-2-2Z',
  folderAdd:'M2 6q0-2 2-2h5l2 3h9q2 0 2 2v9q0 2-2 2H4q-2 0-2-2ZM12 10.5v6m-3-3h6',
  file:'M7 3h7l5 5v11q0 2-2 2H7q-2 0-2-2V5q0-2 2-2Zm6 0v6h6M9 13h6m-6 3h4',
  trash:'M3 6h18M9 6V3h6v3M5 6l1 13q0 2 2 2h8q2 0 2-2l1-13m-9 4v7m4-7v7',
  restore:'M3 5v6h6M3 11a9 9 0 1 1 2 7m7-10v5l3 2',
  plus:'M12 5v14M5 12h14',
  copy:'M10 8h9q2 0 2 2v9q0 2-2 2h-9q-2 0-2-2v-9q0-2 2-2Zm5-3.5Q15 3 13 3H5Q3 3 3 5v8q0 2 1.5 2',
  cut:'M9 6a3 3 0 1 1-6 0 3 3 0 0 1 6 0ZM9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0ZM8.3 8 21 21M8.3 16 21 3',
  paste:'M16 5h2q2 0 2 2v12q0 2-2 2H6q-2 0-2-2V7q0-2 2-2h2m1-2h6q1 0 1 1v3H8V4q0-1 1-1Zm-1 9h8m-8 4h5',
  rename:'M14 5 6 13 4 20l7-2 8-8q2.5-2.5 0-5t-5 0Zm-1 1 5 5m-4 9h7',
  shortcut:'M14 4v4C5 8 4 13 3 20c2.5-4.5 5.5-6 11-6v4l7-7Z',
  zip:'M3 4h18v5H3Zm1.5 5v10q0 2 2 2h11q2 0 2-2V9M10 13h4',
  extract:'M4 11 2 15v4q0 2 2 2h16q2 0 2-2v-4l-2-4M3 15h5l2 2h4l2-2h5M12 12V3m-4 4 4-4 4 4',
  open:'M14 3h7v7m0-7L10 14m0-10H5q-2 0-2 2v13q0 2 2 2h13q2 0 2-2v-5',
  expand:'M3 10V4h6m6 0h6v6M3 14v6h6m6 0h6v-6',
  shrink:'M9 4v6H3m12-6v6h6M3 14h6v6m6 0v-6h6',
  list:'M4 6h.1m0 6H4m0 6h.1M9 6h11M9 12h11M9 18h11',
  grid:'M4 4h6v6H4Zm10 0h6v6h-6ZM4 14h6v6H4Zm10 0h6v6h-6Z',
  sort:'M5 6h14M5 12h10M5 18h6',
  save:'M3 5q0-2 2-2h12l4 4v12q0 2-2 2H5q-2 0-2-2ZM8 3v6h8V3M7 21v-7h10v7',
  alert:'M12 8v5m0 3h.01M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z',
  info:'M12 16v-5m0-3h.01M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z',
  doc:'M4 5h7v14H4Zm7 0h9v14h-9',
  code:'M7 7 2 12l5 5M17 7l5 5-5 5M14 4l-4 16',
  eye:'M2 12Q12-3 22 12 12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  more:'M4 12a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M11.2 12a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M18.4 12a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0',
};
const symbols = Object.entries(paths).map(([name,path]) =>
  `<symbol id="g-${name}" viewBox="0 0 24 24"><path d="${path}"/></symbol>`).join('');
const folder = `<path fill="#df9225" d="M4 10Q4 6 8 6h10l5 5h17q4 0 4 4v21q0 5-5 5H9q-5 0-5-5Z"/>
<path fill="#ffb938" d="M4 11q0-4 4-4h10l5 5h17q4 0 4 4v18H4Z"/>
<rect fill="#fff9dc" x="7" y="14" width="34" height="11" rx="2"/>
<path fill="url(#gold) #ffbe43" d="M2.5 21q-.2-3 3-3h37q3.2 0 3 3l-1.6 16q-.4 4-5 4H9q-4.5 0-5-4Z"/>`;
const zipped = `<path fill="#e38f19" d="M6 14h36v23q0 4-4 4H10q-4 0-4-4Z"/>
<path fill="url(#gold) #ffbe43" d="M6 17h36v19q0 4-4 4H10q-4 0-4-4Z"/>
<path fill="#dc8e2f" d="M6 13h36v7H6Z"/>
<rect x="4" y="7" width="40" height="11" rx="3" fill="#ffca58"/>
<path fill="#fff0c4" d="M19 7h10v25H19Z"/>
<path fill="#99563b" d="M21 7h3v4h-3zm3 4h3v4h-3zm-3 4h3v4h-3zm3 4h3v4h-3zm-4 5h8v8h-8z"/>
<path fill="#fff4d1" d="M22 27h4v2h-4Z"/>`;
const types = {
  md:['#3869dd','#c5d9ff','MD'],
  csv:['#11866c','#bcead9','CSV'],
  json:['#d57326','#ffe0bb','{ }'],
  html:['#c75340','#ffd0c7','< >'],
  txt:['#4974ac','#cfdef0','TXT'],
  code:['#8052cd','#e0d3ff','</>'],
};
const sheets = Object.entries(types).map(([key,[ink,tint,badge]]) =>
  `<symbol id="a-${key}" viewBox="0 0 48 48">
  <path fill="${ink}" d="M13 3h15l11 11v26q0 5-5 5H13q-5 0-5-5V8q0-5 5-5Z"/>
  <path fill="${tint}" d="M13 3h15l11 11v25q0 5-5 5H13q-5 0-5-5V8q0-5 5-5Z"/>
  <path fill="${ink}" opacity=".55" d="M27 3v9q0 4 4 4h8v-2L28 3Z"/>
  <rect x="5" y="22" width="32" height="16" rx="3" fill="${ink}"/>
  <text x="21" y="34" font-weight="700" font-size="11.5" text-anchor="middle" font-family="Arial, sans-serif" fill="white">${badge.replace('<','&lt;')}</text></symbol>`).join('');
document.body.insertAdjacentHTML('afterbegin', `<svg class="sprites" aria-hidden="true" xmlns="http://www.w3.org/2000/svg">
<defs>
  <linearGradient id="gold" x1="0" y1="0" x2=".12" y2="1"><stop stop-color="#ffda67"/><stop offset="1" stop-color="#ffb438"/></linearGradient>
  <linearGradient id="brand" x1=".2" y1="0" x2=".9" y2="1"><stop stop-color="#817cff"/><stop offset="1" stop-color="#483ec9"/></linearGradient>
  <symbol id="a-logo" viewBox="0 0 48 48">
    <rect width="48" height="48" rx="13" fill="url(#brand) #5a54df"/>
    <path d="M9 14q0-3 3-3h9l4 4h10q3 0 3 3v13H9Z" fill="#ffb438"/>
    <path d="M12 18h23v10H12Z" fill="#fffbea"/>
    <path d="M8 23q0-2 3-2h26q3 0 3 2l-2 11q-.4 3-3 3H13q-2.5 0-3-3Z" fill="url(#gold) #ffbe43"/>
    <path d="M16 28h10" stroke="#fff4c7" stroke-width="2.6" stroke-linecap="round"/>
  </symbol>
  <symbol id="a-folder" viewBox="0 0 48 48">${folder}</symbol>
  <symbol id="a-archive" viewBox="0 0 48 48">${zipped}</symbol>
  <symbol id="a-shortcut" viewBox="0 0 48 48">
    <rect x="6" y="6" width="36" height="36" rx="10" fill="#e1ddff"/>
    <path d="M26 11v7Q11 18 11 35q4-10 15-9v7l11-11Z" fill="#695cdd"/>
  </symbol>
  ${sheets}${symbols}
</defs></svg>`);

export function icon(name) {
  return `<svg class="glyph" aria-hidden="true"><use href="#g-${name}"/></svg>`;
}
export function ext(name) {
  const dot=name.lastIndexOf('.');
  return dot>0 ? name.slice(dot+1).toLowerCase() : '';
}
function badge(item) {
  if (item.kind!=='file') return item.kind;
  switch (ext(item.name)){
    case 'md': case 'markdown': return 'md';
    case 'tsv': case 'csv': return 'csv';
    case 'json': return 'json';
    case 'html': case 'htm': case 'xml': return 'html';
    case 'txt': case 'log': case 'text': case '': return 'txt';
    default: return 'code';
  }
}
export function art(item) {
  return `<svg class="art" aria-hidden="true"><use href="#a-${badge(item)}"/></svg>`;
}
