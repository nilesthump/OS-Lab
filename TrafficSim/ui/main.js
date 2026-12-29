import { $, all, icon, put } from './shared.js';
import { enter, leave } from './crossroads/controller.js';

const scenes = [
  { id: 'crossroads', name: '十字路口', blurb: '双向四车道 · 信号控制 · 车辆礼让行人' },
  { id: 'roundabout', name: '复杂环岛', blurb: '9 处过街区域 · 29 条横道 · 掉头专用道' },
];
let active;

function showLobby() {
  active = null;
  $('#lobby').hidden = false;
  $('.crumb').hidden = $('.steps').hidden = true;
  document.body.classList.remove('in-scene');
}

function restoreLobby() {
  if (active) leave(showLobby);
}

for (const scene of scenes) {
  const {id, name, blurb} = scene;
  const card = document.createElement('button');
  card.className = 'scene';
  card.innerHTML = '<div class="preview"><img src="' + id + '.svg" alt=""></div>' +
    '<div class="caption"><div><h2>' + name + '</h2><p>' + blurb + '</p></div>' +
    '<span>进入场景' + icon('right') + '</span></div>';
  card.onclick = async () => {
    if (active || $('#scenes').inert) return;
    $('#scenes').inert = true;
    const ready = await enter(id === 'roundabout');
    $('#scenes').inert = false;
    if (!ready) return;
    active = scene;
    $('#lobby').hidden = true;
    $('.crumb').hidden = $('.steps').hidden = false;
    put($('#scene-name'), name);
    document.body.classList.add('in-scene');
  };
  $('#scenes').append(card);
}
$('#brand').onclick = $('#home-link').onclick = restoreLobby;
$('#help').onclick = () => {
  put($('#guide h2'),active ? active.name + '通行规则' : '交通仿真规则');
  for (const section of all('[data-guide]')) section.hidden = section.dataset.guide !== (active?.id ?? 'lobby');
  $('#guide').showModal();
  $('#guide').scrollTop = 0;
};
for (const button of all('.dismiss')) button.onclick = () => button.closest('dialog').close();
showLobby();
