'use strict';

const $ = selector => document.querySelector(selector);
const small = matchMedia('(max-width: 900px)');
const chapters = [...document.querySelectorAll('#contents button')];
const player = $('#player');
const movie = $('video');
const slider = $('input[type=range]');
const cover = $('#cover');
const rail = $('.rail');
const note = $('#explanation');
let active;
let scrubbing = false;

function openMenu(open) {
  const wasOpen = document.body.classList.contains('menu-open');
  document.body.classList.toggle('menu-open', open);
  $('#open').setAttribute('aria-expanded', String(open));
  $('#backdrop').hidden = !open;
  $('main').inert = $('#mobile').inert = open;
  if (open) $('#dismiss').focus();
  else if (small.matches && wasOpen) $('#open').focus();
}

function placeChapters() {
  openMenu(false);
  const contents = $('#contents');
  if (small.matches) $('#mobile-chapters').append(contents);
  else $('#sidebar nav').after(contents);
}

$('#open').onclick = () => openMenu(true);
$('#dismiss').onclick = $('#backdrop').onclick = () => openMenu(false);
small.addEventListener('change', placeChapters);
placeChapters();

function stamp(time) {
  const value = Math.max(0, Math.round(time));
  return [Math.floor(value / 60), value % 60].map(n => String(n).padStart(2, '0')).join(':');
}

function showTime(time) {
  const duration = movie.duration || 1;
  $('#current').textContent = stamp(time);
  slider.value = time;
  slider.setAttribute('aria-valuetext', stamp(time) + ' / ' + stamp(duration));
  rail.style.setProperty('--done', (time / duration * 100) + '%');
  const section = chapters.filter(button => +button.dataset.time <= time + 0.001).pop();
  if (section && section !== active) {
    active?.removeAttribute('aria-current');
    active = section;
    active.setAttribute('aria-current', 'step');
    note.textContent = active.dataset.note;
  }
}

function buttonIcon(id, symbol, text, shortcut) {
  const button = $(id);
  button.querySelector('use').setAttribute('href', '#' + symbol);
  button.setAttribute('aria-label', text);
  button.title = text + ' (' + shortcut + ')';
}

function updatePlayback() {
  cover.hidden = !!movie.error || !movie.paused || movie.currentTime > 0 && !movie.ended;
  cover.setAttribute('aria-label', movie.ended ? '重新播放' : '播放实机演示');
  if (movie.paused) buttonIcon('#toggle', 'play', movie.ended ? '重新播放' : '播放', '空格');
  else buttonIcon('#toggle', 'pause', '暂停', '空格');
}

function metadata() {
  if (!Number.isFinite(movie.duration)) return;
  slider.max = movie.duration;
  $('#duration').textContent = stamp(movie.duration);
  rail.replaceChildren();
  for (const chapter of chapters.slice(1)) {
    const mark = document.createElement('i');
    mark.style.left = (chapter.dataset.time / movie.duration * 100) + '%';
    rail.append(mark);
  }
  showTime(movie.currentTime);
}

async function play() {
  try {
    await movie.play();
  } catch (error) {
    if (error.name !== 'AbortError') fallback();
  }
}

function toggle() {
  if (movie.paused) play();
  else movie.pause();
}

async function enlarge() {
  try {
    if (document.fullscreenElement) await document.exitFullscreen();
    else if (document.fullscreenEnabled) await player.requestFullscreen();
    else movie.webkitEnterFullscreen();
  } catch {
    note.textContent = '当前浏览器无法进入全屏，可下载视频观看。';
  }
}

function fallback() {
  $('.controls').hidden = cover.hidden = true;
  movie.controls = true;
  movie.onclick = null;
  note.textContent = '浏览器无法加载这段视频，请点击上方「下载视频」在本地播放。';
}

for (const section of chapters) {
  section.onclick = () => {
    movie.currentTime = Number(section.dataset.time);
    showTime(movie.currentTime);
    play();
    if (small.matches) player.scrollIntoView({block: 'nearest'});
  };
}

$('#toggle').onclick = movie.onclick = cover.onclick = toggle;
$('#expand').onclick = enlarge;
$('#expand').hidden = !(document.fullscreenEnabled || movie.webkitEnterFullscreen);
document.addEventListener('fullscreenchange', () => {
  if (document.fullscreenElement) buttonIcon('#expand', 'shrink', '退出全屏', 'F');
  else buttonIcon('#expand', 'fullscreen', '全屏', 'F');
});
$('#pip-mode').hidden = !document.pictureInPictureEnabled;
$('#pip-mode').onclick = async () => {
  try {
    if (document.pictureInPictureElement) await document.exitPictureInPicture();
    else await movie.requestPictureInPicture();
  } catch {
    note.textContent = '无法打开画中画，请先播放视频。';
  }
};
$('#speed select').onchange = event => {
  movie.playbackRate = Number(event.target.value);
  $('#speed span').textContent = event.target.value + '×';
};
slider.oninput = () => {
  scrubbing = true;
  movie.currentTime = Number(slider.value);
  showTime(movie.currentTime);
};
slider.onchange = slider.onblur = slider.onpointercancel = () => { scrubbing = false; };
movie.ontimeupdate = () => { if (!scrubbing) showTime(movie.currentTime); };
movie.onloadedmetadata = metadata;
movie.onplay = movie.onpause = movie.onended = movie.onseeked = updatePlayback;
document.addEventListener('keydown', e => {
  if (document.body.classList.contains('menu-open')) {
    if (e.key === 'Escape') openMenu(false);
    return;
  }
  if (e.altKey || e.ctrlKey || e.metaKey || e.target.matches('input, select')) return;
  if (e.key === ' ' && !e.target.closest('a, button')) {
    e.preventDefault();
    toggle();
  } else if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
    e.preventDefault();
    movie.currentTime = Math.max(0, Math.min(movie.duration || 0, movie.currentTime + (e.key === 'ArrowRight' ? 5 : -5)));
  } else if (e.key.toLowerCase() === 'f' && !$('#expand').hidden) enlarge();
});

movie.controls = false;
$('.controls').hidden = false;
movie.onerror = fallback;
showTime(0);
metadata();
updatePlayback();
if (movie.error) fallback();
