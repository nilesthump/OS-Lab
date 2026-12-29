import { $, all, icon, put } from './shared.js';
import * as crossroads from './crossroads/controller.js';

const scenes = [
  { id: 'crossroads', name: '十字路口', blurb: '双向四车道 · 信号控制 · 车辆礼让行人', scene: crossroads },
  { id: 'roundabout', name: '环岛', blurb: '环形交叉口', scene: null },
];
let active;

function showLobby() {
  active = null;
  $('#lobby').hidden = false;
  $('.crumb').hidden = $('.steps').hidden = true;
  document.body.classList.remove('in-scene');
}

function restoreLobby() {
  if (active) active.leave(showLobby);
}

for (const {id, name, blurb, scene} of scenes) {
  const card = document.createElement('button');
  card.className = 'scene';
  if (!scene) card.disabled = true;
  card.innerHTML = '<div class="preview"><img src="' + id + '.svg" alt=""></div>' +
    '<div class="caption"><div><h2>' + name + '</h2><p>' + blurb + '</p></div>' +
    (scene ? '<span>进入场景' + icon('right') + '</span>' : '<span>待开放</span>') + '</div>';
  card.onclick = () => {
    if (!scene) return;
    active = scene;
    $('#lobby').hidden = true;
    $('.crumb').hidden = $('.steps').hidden = false;
    put($('#scene-name'), name);
    document.body.classList.add('in-scene');
    scene.enter();
  };
  $('#scenes').append(card);
}
$('#brand').onclick = $('#home-link').onclick = restoreLobby;
$('#help').onclick = () => $('#guide').showModal();
for (const button of all('.dismiss')) button.onclick = () => button.closest('dialog').close();
showLobby();
