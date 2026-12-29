import { drawOverhead } from './overhead.js';
import { drawPerspective } from './perspective.js';
import * as ring from '../roundabout/view.js';
import { $, all, icon, put, press, report, confirmChange } from '../shared.js';

const arms = ['北', '东', '南', '西'];
const lanes = ['内侧', '外侧'];
const directions = {left:'左转', straight:'直行', right:'右转', uturn:'掉头'};
const arrows = {left:'turn-l', straight:'straight', right:'turn-r', uturn:'uturn'};
const lightNames = {red:'红灯', green:'绿灯', yellow:'黄灯'};
const empty = {
  tick:0, total:0, passed:0, cars:[], pedestrians:[],
  signals:['green','red','green','red'], walk:[false,true,false,true],
};
let view, plan, lane = 0, index = 0, mode = 'top', enlarged = null;
let showing = false, pending = Promise.resolve(), poll = 0;
let roundabout = false, ringMap, emptyRing;
const selections = new Map();
const randomSeed = () => crypto.getRandomValues(new Uint32Array(1))[0];

// Commands and reads run in order. A queued edit reads the *latest* accepted
// plan, so a double click on + appends two cars without losing the first.
function send(request, after) {
  clearTimeout(poll);
  pending = pending.then(async () => {
    const action = typeof request === 'function' ? request() : request;
    if (action === false) return;
    const old = view;
    view = await window.__TAURI__.core.invoke('intersection', {action, roundabout});
    if (view.queues) plan = view.queues;
    if (roundabout && view.map) ringMap = view.map;
    if (roundabout && view.stage === 'editing' && view.frame) {
      // Keep the initial lamps even if clearing the queues removes the engine.
      const {signals, walk, lights} = view.frame;
      emptyRing = {...empty, signals, walk, lights};
    }
    if (after) after();
    if (showing && (action || old?.frame?.tick !== view.frame?.tick)) render();
    return true;
  }).catch(error => report(String(error)));
  const last = pending;
  last.then(() => {
    if (last === pending && showing && view?.stage === 'running') {
      poll = setTimeout(() => send(null), document.hidden ? 300 : 34);
    }
  });
  return last;
}

function shuffle() {
  return send({type:'generate', seed:randomSeed()}, () => { lane = index = 0; });
}
export async function enter(isRing) {
  roundabout = isRing;
  const previous = selections.get(roundabout);
  if (previous) {
    if (!await send(null)) return false;
    [lane, index] = previous;
  } else if (!await shuffle()) return false;
  if (roundabout) ring.resetView();
  $('#overhead').setAttribute('aria-label',roundabout ? '复杂环岛俯视图' : '十字路口俯视图');
  $('[data-turn=uturn]').hidden = !roundabout;
  put($('#signals h3'),roundabout ? '入口信号' : '路口信号');
  delete $('#lanes').dataset.arm;
  showing = true;
  $('#junction').hidden = false;
  mode = 'top';
  enlarged = null;
  render();
  return true;
}
function endRun(callback) {
  if (!view || view.stage === 'editing') return callback();
  const reset = async () => {
    $('#junction').inert = true;
    await send({type:'edit'}, callback);
    $('#junction').inert = false;
  };
  if (view.stage === 'finished') reset();
  else confirmChange('结束本次观察？', '将保留原有车辆队列，清除本次观察进度和统计。', '结束观察', reset);
}
export async function leave(done) {
  if (!showing || $('#junction').inert) return;
  // Finish outstanding commands before the next scene can claim the controls.
  $('#junction').inert = true;
  await pending;
  $('#junction').inert = false;
  endRun(() => {
    selections.set(roundabout, [lane, index]);
    if (roundabout) ring.releaseView();
    showing = false;
    $('#junction').hidden = true;
    clearTimeout(poll);
    done();
  });
}

function pick(nextLane, nextIndex) {
  lane = nextLane;
  index = nextIndex;
  render();
}
function update(change, nextLane = lane, nextIndex = index) {
  send(() => {
    const queues = plan.map(q => q.map(car => ({...car})));
    if (change(queues) === false) return false;
    return {type:'replace', queues};
  }, () => {
    lane = nextLane;
    index = Math.max(0, Math.min(nextIndex, plan[lane].length - 1));
  });
}
function mutateCar(change) {
  const [l, i] = [lane, index];
  update(queues => {
    if (!queues[l][i]) return false;
    return change(queues[l], i);
  });
}

const feeds = [];
for (let a = 0; a < 4; ++a) {
  const item = document.createElement('button');
  item.className = 'feed';
  item.innerHTML = '<canvas></canvas><span><i></i>' + arms[a] + '侧入口</span><b></b>';
  item.onclick = () => {
    enlarged = enlarged === a ? null : a;
    draw();
  };
  $('#feeds').append(item);
  feeds.push(item);
  const tab = document.createElement('button');
  tab.innerHTML = arms[a] + '侧 <span></span>';
  tab.onclick = () => pick(2*a + Number(!plan[2*a].length && !!plan[2*a+1].length), 0);
  $('#approaches').append(tab);
  $('#signals tbody').insertAdjacentHTML('beforeend', '<tr><th>' + arms[a] + '侧</th><td><span></span></td><td><span></span></td><td></td></tr>');
}
function draw() {
  if (!showing || !view) return;
  const chosen = view.stage === 'editing' && plan[lane]?.[index];
  const frame = {...(view.frame || (roundabout ? emptyRing : empty))};
  if (chosen) frame.selectedCarId = plan.slice(0,lane).flat().length + index + 1;
  if (roundabout) {
    frame.map = ringMap;
    if (chosen) frame.path = ringMap.paths[lane][chosen.turn];
  }
  const top = mode === 'top';
  $('#zoom').hidden = !roundabout || !top;
  $('#route-key').hidden = !top || !frame.path;
  $('#overhead').hidden = !top;
  $('#feeds').hidden = top;
  press($('#top-view'),top);
  press($('#four-view'),!top);
  if (top) return (roundabout ? ring.drawOverhead : drawOverhead)($('#overhead'),frame);
  $('#feeds').classList.toggle('single',enlarged !== null);
  feeds.forEach((feed,a) => {
    feed.hidden = enlarged !== null && enlarged !== a;
    if (feed.hidden) return;
    feed.querySelector('i').className = frame.signals[a];
    const label = enlarged === null ? '放大' : '还原';
    if (feed.dataset.zoom !== label) {
      feed.dataset.zoom = label;
      feed.setAttribute('aria-label',label + arms[a] + '侧入口');
      feed.querySelector('b').innerHTML = icon(enlarged === null ? 'expand' : 'minimize');
    }
    const camera = roundabout ? ring.drawPerspective : drawPerspective;
    camera(feed.querySelector('canvas'),frame,a);
  });
}
$('#zoom-in').onclick = () => ring.zoomBy(1.25);
$('#zoom-out').onclick = () => ring.zoomBy(0.8);
$('#zoom-fit').onclick = () => ring.resetView();
$('#top-view').onclick = () => { mode = 'top'; enlarged = null; draw(); };
$('#four-view').onclick = () => { mode = 'four'; enlarged = null; draw(); };
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && enlarged !== null && !$('dialog[open]')) {
    enlarged = null; draw();
  }
});
new ResizeObserver(draw).observe($('#visual'));

function crossroadsHitTest(event) {
  const {width,height} = event.currentTarget.getBoundingClientRect();
  const scale = Math.min(width,height) / 60;
  const x = (event.offsetX-width/2)/scale, y = (event.offsetY-height/2)/scale;
  return view.frame.cars.find(c => {
    const dx = x-c.x, dy = y-c.y;
    return Math.abs(dx*Math.cos(c.angle)+dy*Math.sin(c.angle)) <= 2.5 &&
           Math.abs(dy*Math.cos(c.angle)-dx*Math.sin(c.angle)) <= 1.5;
  });
}
// Click a visible approach vehicle in the overhead plan to edit it directly.
$('#overhead').onclick = event => {
  if (view?.stage !== 'editing' || !view.frame) return;
  const selected = roundabout
    ? ring.hitTest(event.currentTarget, event, {...view.frame, map:ringMap})
    : crossroadsHitTest(event);
  if (selected) {
    const l = selected.approach * 2 + selected.lane;
    pick(l, selected.id - plan.slice(0,l).flat().length - 1);
  }
};

function turnsFor(l) {
  // Draw the lane options from exactly the same routes as the map preview.
  if (roundabout) return Object.keys(directions).filter(turn => ringMap.paths[l][turn]);
  return l % 2 ? ['straight', 'right'] : ['left', 'straight'];
}

function renderLane(l) {
  const queue = plan[l];
  const turns = turnsFor(l);
  const label = turns.map(turn => directions[turn]).join(' / ') + (turns.length === 1 ? ' · 汇入东向' : '');
  const panel = document.createElement('div');
  panel.className = 'lane';
  panel.innerHTML = '<div class="row"><h3>' + lanes[l % 2] + '车道 <small>' + queue.length +
    ' 辆</small></h3><span>' + label +
    '</span></div><div class="lane-body"><div class="strip"></div><button class="add">' + icon('plus') + '</button></div>';
  const strip = panel.querySelector('.strip');
  strip.onwheel = event => {
    if (strip.scrollWidth > strip.clientWidth && Math.abs(event.deltaY) > Math.abs(event.deltaX)) {
      event.preventDefault();
      strip.scrollLeft += event.deltaY;
    }
  };
  queue.forEach((car,i) => {
    const b = document.createElement('button');
    const name = (car.special ? '特种车' : '普通车') + ' · ' + directions[car.turn];
    b.setAttribute('aria-label',lanes[l%2] + '第' + (i+1) + '辆 · ' + name);
    b.title = name;
    b.innerHTML = icon(arrows[car.turn]) + '<small>' + (i+1) + '</small>';
    b.className = car.special ? 'unit emergency' : 'unit';
    press(b, l === lane && i === index);
    b.onclick = () => pick(l,i);
    strip.append(b);
  });
  if (!queue.length) strip.innerHTML = '<span>暂无车辆</span>';
  const add = panel.querySelector('.add');
  add.disabled = queue.length >= 24;
  add.title = add.disabled ? '每条车道最多 24 辆' : '添加至' + lanes[l%2] + '车道';
  add.setAttribute('aria-label',add.title);
  add.onclick = () => update(q => {
    if (q[l].length >= 24) return false;
    q[l].push({turn:turns.includes('straight') ? 'straight' : turns[0], special:false});
  },l,Infinity);
  return panel;
}
function editor() {
  const arm = Math.floor(lane / 2);
  all('#approaches button').forEach((tab, a) => {
    press(tab,a === arm);
    put(tab.querySelector('span'),plan[a*2].length + plan[a*2+1].length);
  });
  const positions = all('.strip').map(strip => strip.scrollLeft);
  const host = $('#lanes');
  host.replaceChildren(renderLane(2*arm),renderLane(2*arm+1));
  all('.strip').forEach((strip,i) => {
    strip.scrollLeft = Number(host.dataset.arm) === arm ? positions[i] || 0 : 0;
    const picked = strip.querySelector('[aria-pressed=true]');
    if (picked) {
      const bounds = strip.getBoundingClientRect(), rect = picked.getBoundingClientRect();
      if (rect.right > bounds.right) strip.scrollLeft += rect.right - bounds.right + 1;
      if (rect.left < bounds.left) strip.scrollLeft -= bounds.left - rect.left + 1;
    }
  });
  host.dataset.arm = arm;
  const selected = plan[lane][index];
  $('#vehicle-edit').hidden = !selected;
  $('#empty').hidden = !!selected;
  if (selected) {
    put($('#car-title'),lanes[lane%2] + ' · 第 ' + (index+1) + ' 辆');
    $('#earlier').disabled = index === 0;
    $('#later').disabled = index === plan[lane].length-1;
    for (const b of all('[data-special]')) press(b,String(selected.special) === b.dataset.special);
    const turns = turnsFor(lane);
    for (const b of all('[data-turn]')) {
      const turn = b.dataset.turn;
      b.disabled = !turns.includes(turn);
      b.title = !b.disabled ? '' : turn === 'uturn' ? '请在东侧入口的内侧车道掉头'
        : turns.length === 1 ? '南侧两条车道均汇入东向道路'
        : turn === 'left' ? '左转请使用内侧车道' : '右转请使用外侧车道';
      press(b,selected.turn === turn);
    }
  }
  const total = plan.flat();
  put($('#total'),total.length);
  put($('#special-total'),total.filter(c => c.special).length);
  $('#clear').disabled = $('#start').disabled = !total.length;
}

for (const b of all('[data-special]')) b.onclick = () => mutateCar((q,i) => { q[i].special = b.dataset.special === 'true'; });
for (const b of all('[data-turn]')) b.onclick = () => mutateCar((q,i) => { q[i].turn = b.dataset.turn; });
function move(delta) {
  const [l,i] = [lane,index], j = i+delta;
  update(q => {
    if (!q[l][i] || !q[l][j]) return false;
    [q[l][i],q[l][j]] = [q[l][j],q[l][i]];
  },l,j);
}
$('#earlier').onclick = () => move(-1);
$('#later').onclick = () => move(1);
$('#remove').onclick = () => {
  const [l,i] = [lane,index];
  update(q => { q[l].splice(i,1); }, plan[l].length === 1 ? l ^ 1 : l, i);
};
$('#clear').onclick = () => confirmChange('清空所有车辆？', '四个方向的队列都会清空，可逐辆添加或重新生成。', '清空队列',
  () => update(q => q.forEach(row => { row.length = 0; }),lane,0));
$('#shuffle').onclick = shuffle;
$('#start').onclick = () => send({type:'start'});
$('#edit').onclick = () => endRun(() => {});
$('#step').onclick = () => send({type:'step'});
$('#toggle').onclick = () => send(() => ({type:({running:'pause', paused:'resume', finished:'start'})[view.stage]}));
for (const b of all('[data-speed]')) b.onclick = () => send({type:'speed',speed:Number(b.dataset.speed)});

function light(node,color) {
  node.className = color;
  put(node,lightNames[color]);
}
function observe() {
  const f = view.frame, done = f.finished;
  put($('#progress-title'),done ? '全部车辆已通过' : '通行进度');
  const ratio = f.passed / f.total * 100;
  put($('#percent'),Math.floor(ratio) + '%');
  $('#fill').style.width = ratio + '%';
  put($('#passed'),f.passed);
  put($('#fleet'),f.total);
  put($('#elapsed'),done ? '用时 ' + (f.tick/20).toFixed(2) + ' 秒' : '剩余 ' + (f.total-f.passed) + ' 辆');
  put($('#remaining'),done ? '观察结束' : roundabout
    ? ringMap.nodes.length + ' 处 · ' + f.lights.length + ' 条横道'
    : '本相位剩余 ' + f.remaining.toFixed(1) + ' 秒');
  const counts = [0,0,0,0];
  for (const c of f.cars) counts[c.approach]++;
  all('#signals tbody tr').forEach((row,a) => {
    light(row.cells[1].firstChild, f.signals[a]);
    light(row.cells[2].firstChild, f.walk[a] ? 'green' : 'red');
    put(row.cells[3], counts[a]);
  });
  for (const key of ['walkers','jaywalkers','yields']) put($('#' + key),f[key]);
  $('#speed-row').hidden = done;
  $('#step').hidden = view.stage !== 'paused';
  for (const b of all('[data-speed]')) press(b,Number(b.dataset.speed) === view.speed);
  const toggle = $('#toggle');
  if (toggle.dataset.stage !== view.stage) {
    toggle.dataset.stage = view.stage;
    toggle.innerHTML = done ? icon('refresh') + '再次观察' :
      view.stage === 'running' ? icon('pause') + '暂停' : icon('play') + '继续';
  }
}
function render() {
  const editing = view.stage === 'editing';
  $('#setup').hidden = !editing;
  $('#observe').hidden = editing;
  $('#junction').dataset.stage = view.stage;
  put($('#status'),{editing:'配置预览',running:'观察中',paused:'已暂停',finished:'已完成'}[view.stage]);
  $('#timer').hidden = editing;
  if (!editing) {
    const ticks = view.frame.tick;
    const minutes = String(Math.floor(ticks / 1200)).padStart(2, '0');
    const seconds = ((ticks % 1200) / 20).toFixed(2).padStart(5, '0');
    put($('#timer'), minutes + ':' + seconds);
  }
  $('#edit-step').classList.toggle('active',editing);
  $('#run-step').classList.toggle('active',!editing);
  if (editing) editor();
  else observe();
  draw();
}
