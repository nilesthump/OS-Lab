"use strict";

// The WebView renders Rust snapshots. All commands, including reads, are
// serialised so a delayed refresh cannot undo a newer brake or reset visually.
const $ = selector => document.querySelector(selector);
const all = selector => [...document.querySelectorAll(selector)];
const icon = name => '<svg aria-hidden="true"><use href="#i-' + name + '"/></svg>';
const press = (button, on) => button.setAttribute("aria-pressed", String(on));
const level = floor => ((20.5 - floor) * 5) + "%";
const seconds = ticks => (ticks / 10).toFixed(1);
const directionText = dir => dir === "up" ? "上行" : "下行";
const put = (node, value) => {
  if (node.textContent !== String(value)) node.textContent = value;
};
const rendered = new WeakMap();
const html = (node, value) => {
  if (rendered.get(node) === value) return;
  rendered.set(node, value);
  node.innerHTML = value;
};

let state, selected = 3, tab = "calls", timer;
let pending = Promise.resolve();
let busy = 0;
function toast(text) {
  const box = $("#toast");
  put(box, text);
  box.hidden = false;
  clearTimeout(timer);
  timer = setTimeout(() => { box.hidden = true; }, 2250);
}

function command(action = null) {
  busy++;
  pending = pending.then(async () => {
    try {
      const view = await window.__TAURI__.core.invoke("control", { action });
      const previous = state;
      state = view;
      if (action || !previous || state.traffic || state.calls.length ||
          previous.calls.length || Math.floor(previous.tick / 10) !== Math.floor(view.tick / 10) ||
          previous.cars.some(c => !c.emergency && (c.direction || c.door_open))) render();
      if (action?.type === "call") {
        const match = c => c.floor === action.floor && c.direction === action.direction;
        const call = view.calls.find(match);
        const car = call ? call.car : view.recent.find(match)?.car;
        const label = action.floor + "F " + directionText(action.direction);
        toast(label + (car ? " · " + car + " 号梯" + (call ? "接单" : "已到达") : " · 等待可用电梯"));
      }
      if (action?.type === "emergency") {
        const stop = view.cars[action.car - 1].emergency;
        toast(action.car + " 号梯" + (stop ? "已紧急制动" : "已恢复运行"));
      }
      if (action?.type === "traffic") {
        toast(action.enabled ? "已开启模拟客流，乘客上梯后自动选层" : "已停止生成客流，原有任务将继续执行");
      }
    } catch (error) {
      toast(String(error));
    } finally {
      busy--;
    }
  });
  return pending;
}

function selectCar(id) {
  selected = id;
  $("#car-select").value = String(id);
  if (state) render();
}

const halls = [], keys = [], lanes = [];
for (let floor = 20; floor >= 1; floor--) {
  const row = document.createElement("div");
  row.className = "hall";
  row.innerHTML = "<b>" + floor + "F</b>";
  for (const direction of ["up", "down"]) {
    if ((floor === 20 && direction === "up") || (floor === 1 && direction === "down")) continue;
    const button = document.createElement("button");
    button.dataset.dir = direction;
    button.innerHTML = icon(direction);
    const label = floor + " 层" + directionText(direction);
    button.setAttribute("aria-label", label);
    button.onclick = () => command({ type: "call", floor, direction });
    halls.push({ button, floor, direction, label });
    row.append(button);
  }
  $("#halls").append(row);
  $("#levels").append(document.createElement("i"));
}

for (let id = 1; id <= 5; id++) {
  const lane = document.createElement("button");
  lane.className = "lane";
  lane.style.gridColumn = id + 1;
  lane.innerHTML = '<span class="lane-top"><span class="lane-name">' + id +
    ' 号梯</span><span class="lane-state"></span></span>' +
    '<span class="track"><span class="markers"></span><span class="cabin">' +
    '<span class="indicator"></span><span class="gate"></span></span></span>';
  lane.onclick = () => selectCar(id);
  $("#overview").append(lane);
  lanes.push(lane);
}
for (let first = 17; first > 0; first -= 4) {
  for (let floor = first; floor < first + 4; floor++) {
    const key = document.createElement("button");
    key.textContent = floor;
    key.setAttribute("aria-label", "选择 " + floor + " 层");
    key.onclick = () => command({ type: "select", car: selected, floor });
    $("#keypad").append(key);
    keys.push({ key, floor });
  }
}

function mode(car) {
  if (car.emergency) return "已急停";
  if (car.door_open) return "开门中";
  if (car.direction) return directionText(car.direction);
  return "待机";
}

function drawLane(car) {
  const lane = lanes[car.id - 1];
  press(lane, selected === car.id);
  lane.classList.toggle("stopped", car.emergency);
  lane.classList.toggle("open", car.door_open);
  lane.classList.toggle("moving", !!car.direction);
  const arrow = car.direction && !car.emergency ? icon(car.direction) : "";
  const label = mode(car);
  lane.setAttribute("aria-label", car.id + " 号梯，" + car.floor + " 层，" + label);
  html(lane.querySelector(".lane-state"), arrow + label);
  lane.querySelector(".track").style.setProperty("--level", level(car.position));
  html(lane.querySelector(".indicator"), car.emergency ? "STOP" : car.floor + "F");
  const mark = (floor, kind) => '<i class="marker ' + kind + '" style="top:' + level(floor) + '"></i>';
  const pickup = state.calls.filter(c => c.car === car.id).map(c => c.floor);
  html(lane.querySelector(".markers"), car.stops.map(f => mark(f, "inside")).join("") +
    [...new Set(pickup)].map(f => mark(f, "pickup")).join(""));
}

function drawConsole(car) {
  const stopped = car.emergency;
  $(".console").classList.toggle("braked", stopped);
  put($("#mode"), mode(car));
  put($("#floor"), car.floor);
  const current = Number.isInteger(car.position) ? "停在 " + car.floor + "F" :
    Math.floor(car.position) + "F 与 " + Math.ceil(car.position) + "F 之间";
  const next = car.next ? "下一站 " + car.next + "F" : "";
  const door = car.door_open ? seconds(car.door_ticks) + " 秒后关门" : "";
  put($("#next"), stopped ? current : [next, door].filter(Boolean).join(" · ") || "暂无停靠任务");
  put($("#count"), car.stops.length ? "已选 " + car.stops.length + " 层" : "");
  for (const { key, floor } of keys) {
    key.disabled = stopped;
    press(key, car.stops.includes(floor));
  }
  $("#open").disabled = stopped || !Number.isInteger(car.position);
  $("#close").disabled = stopped || !car.door_open;
  $("#open").title = $("#open").disabled ? "仅在平层且未急停时可开门" : "打开梯门或延长开门时间";
  const brake = $("#emergency");
  html(brake, stopped ? icon("play") + "恢复运行" : icon("brake") + "紧急制动");
  brake.setAttribute("aria-label", selected + " 号梯" + (stopped ? "恢复运行" : "紧急制动"));
}

function drawRecords() {
  const records = state[tab];
  const rows = records.map(call => "<tr><td>" + call.floor + "F</td><td>" +
    directionText(call.direction) + "</td><td>" + (call.car ? call.car + " 号梯" : "待分配") +
    "</td><td>" + seconds(call.wait_ticks) + " 秒</td></tr>").join("");
  const isQueue = tab === "calls";
  html($("#records tbody"), rows || '<tr><td colspan="4">' +
    (isQueue ? "当前没有等待中的外呼" : "暂无响应记录") + "</td></tr>");
  put($("#records .footnote"), isQueue ? "按已等待时间从长到短排列，同层同向外呼合并。" :
      "最近 30 次响应 · 历史最长等待 " + seconds(state.stats.max_wait_ticks) + " 秒");
}

function render() {
  const { cars, calls, stats, paused, speed, traffic, tick } = state;
  const time = Math.floor(tick / 10);
  const stamp = [Math.floor(time / 3600), Math.floor(time / 60) % 60, time % 60];
  put($("#clock"), stamp.map(n => String(n).padStart(2, "0")).join(":"));
  document.body.classList.toggle("paused", paused);
  const online = cars.filter(c => !c.emergency).length;
  $("#online").classList.toggle("warn", !online || paused);
  put($("#online"), paused ? "模拟已暂停" : online ? online + " 台在线" : "全部急停");
  const pause = $("#pause");
  pause.title = paused ? "继续模拟" : "暂停模拟";
  pause.setAttribute("aria-label", pause.title);
  html(pause, icon(paused ? "play" : "pause"));
  for (const b of all("[data-speed]")) press(b, Number(b.dataset.speed) === speed);
  press($("#traffic"), traffic);
  put($("#traffic span"), traffic ? "停止客流" : "模拟客流");
  for (const { button, floor, direction, label } of halls) {
    const call = calls.find(c => c.floor === floor && c.direction === direction);
    press(button, !!call);
    button.title = label + (call ? (call.car ? " · " + call.car + " 号梯" : " · 待分配") +
      " · 已等待 " + seconds(call.wait_ticks) + " 秒" : "");
  }
  cars.forEach(drawLane);
  drawConsole(cars[selected - 1]);
  put($("#waiting"), calls.length);
  put($("#served"), stats.completed);
  put($("#average"), stats.completed ? seconds(stats.total_wait_ticks / stats.completed) : "—");
  if ($("#records").open) drawRecords();
}

$("#car-select").onchange = event => selectCar(Number(event.target.value));
$("#open").onclick = () => command({ type: "door", car: selected, open: true });
$("#close").onclick = () => command({ type: "door", car: selected, open: false });
$("#emergency").onclick = () => command({ type: "emergency", car: selected });
$("#pause").onclick = () => state && command({ type: "pause", paused: !state.paused });
$("#traffic").onclick = () => state && command({ type: "traffic", enabled: !state.traffic });
for (const b of all("[data-speed]")) {
  b.onclick = () => command({ type: "speed", speed: Number(b.dataset.speed) });
}
$("#reset").onclick = () => $("#confirm-reset").showModal();
$("#reset-yes").onclick = () => {
  $("#confirm-reset").close();
  $("#toast").hidden = true;
  selectCar(3);
  command({ type: "reset" });
};
$("#help").onclick = () => $("#guide").showModal();
$("#history").onclick = () => {
  if (!state) return;
  drawRecords();
  $("#records").showModal();
};
for (const b of all("[data-tab]")) {
  b.onclick = () => {
    tab = b.dataset.tab;
    for (const item of all("[data-tab]")) press(item, item === b);
    $(".table-wrap").scrollTop = 0;
    drawRecords();
  };
}
for (const b of all(".dismiss")) b.onclick = () => b.closest("dialog").close();
function refresh() {
  const idle = state && !state.traffic && !state.calls.length &&
    state.cars.every(car => car.emergency || (!car.door_open && !car.direction));
  if (!busy && !document.hidden && !state?.paused) command();
  setTimeout(refresh, idle || document.hidden ? 250 : 70);
}
refresh();
