export const $ = query => document.querySelector(query);
export const all = query => [...document.querySelectorAll(query)];
export const icon = name => '<svg aria-hidden="true"><use href="#i-' + name + '"/></svg>';
export const press = (button, active) => button.setAttribute('aria-pressed', String(active));
export function put(node, text) {
  if (node.textContent !== String(text)) node.textContent = text;
}
export function confirmChange(title, body, label, action) {
  const dialog = $('#confirm');
  put(dialog.querySelector('h2'), title);
  put(dialog.querySelector('p'), body);
  put($('#accept'), label);
  $('#accept').onclick = () => {
    dialog.close();
    action();
  };
  dialog.showModal();
}
let toastTimer;
export function report(message) {
  clearTimeout(toastTimer);
  put($('#toast'), message);
  $('#toast').hidden = false;
  toastTimer = setTimeout(() => { $('#toast').hidden = true; }, 3000);
}
