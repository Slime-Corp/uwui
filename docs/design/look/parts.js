// The parts of uwui's look, as functions that write their HTML. A model of the look, never uwui's code.
const LUCIDE = { // After Lucide's icons, https://lucide.dev: their licence is in LICENSE-lucide
  check: '<path d="M20 6 9 17l-5-5"/>', down: '<path d="m6 9 6 6 6-6"/>', close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  minus: '<path d="M5 12h14"/>', square: '<rect width="18" height="18" x="3" y="3" rx="2"/>',
  file: '<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>',
  image: '<rect width="18" height="18" x="3" y="3" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/>',
  music: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
  folder: '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>',
  drive: '<path d="M22 12H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/><path d="M6 16h.01"/><path d="M10 16h.01"/>',
  server: '<rect width="20" height="8" x="2" y="2" rx="2"/><rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6 6h.01"/><path d="M6 18h.01"/>',
  restore: '<path d="M8 4h10a2 2 0 0 1 2 2v10"/><rect width="12" height="12" x="4" y="8" rx="2"/>', lands: '<path d="m15 10 5 5-5 5"/><path d="M4 4v7a4 4 0 0 0 4 4h12"/>',
  search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
  disc: '<circle cx="12" cy="12" r="10.5" stroke="none"/><path d="M12 6.6v6.2" stroke-width="2.7"/><path d="M12 17.2h.01" stroke-width="3.1"/>',
  work: '<circle cx="12" cy="12" r="9" opacity=".25"/><path d="M12 3a9 9 0 1 1-9 9"/>',
  pause: '<rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/>',
  warn: '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>',
  right: '<path d="m9 18 6-6-6-6"/>',
  plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  'eye-off': '<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/>',
  eye: '<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>',
  sprout: '<path d="M7 20h10"/><path d="M10 20c5.5-2.5.8-6.4 3-10"/><path d="M9.5 9.4c1.1.8 1.8 2.2 2.3 3.7-2 .4-3.5.4-4.8-.3-1.2-.6-2.3-1.9-3-4.2 2.8-.5 4.4 0 5.5.8z"/><path d="M14.1 6a7 7 0 0 0-1.1 4c1.9-.1 3.3-.6 4.3-1.4 1-1 1.6-2.3 1.7-4.6-2.7.1-4 1-4.9 2z"/>',
  pointer: '<path d="M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z"/>',
  ruler: '<path d="M21.3 15.3a2.4 2.4 0 0 1 0 3.4l-2.6 2.6a2.4 2.4 0 0 1-3.4 0L2.7 8.7a2.41 2.41 0 0 1 0-3.4l2.6-2.6a2.41 2.41 0 0 1 3.4 0Z"/><path d="m14.5 12.5 2-2"/><path d="m11.5 9.5 2-2"/><path d="m8.5 6.5 2-2"/><path d="m17.5 15.5 2-2"/>',
  grid: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/><path d="M3 15h18"/><path d="M9 3v18"/><path d="M15 3v18"/>',
  path: '<circle cx="6" cy="19" r="3"/><path d="M9 19h8.5a3.5 3.5 0 0 0 0-7h-11a3.5 3.5 0 0 1 0-7H15"/><circle cx="18" cy="5" r="3"/>',
  good: '<circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/>',
  fail: '<circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/>',
  info: '<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>',
  reset: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>',
  steps: '<path d="m7 15 5 5 5-5"/><path d="m7 9 5-5 5 5"/>',
  corner: '<path d="M21 8 8 21"/><path d="M21 15l-6 6"/>',
  trash: '<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>',
};
const icon = (name, cls = '') => `<svg viewBox="0 0 24 24" aria-hidden="true" class="${cls}">${LUCIDE[name]}</svg>`;
const button = (text, cls = '', off = '') => `<button class="btn ${cls}" ${off}>${text}</button>`;
const check = (text, on, cls = '', off = '') => `<button class="check ${cls}" role="checkbox" aria-checked="${on}" aria-label="${text || 'Hidden files'}" ${off}><span class="box">${icon('check')}</span>${text}</button>`;
const toggle = (on, cls = '', off = '') => `<button class="switch ${cls}" role="switch" aria-checked="${on}" aria-label="Back up every evening" ${off}><span class="rail"><span class="knob"></span></span></button>`;
const item = (glyph, name, on = false, note = '') => `<button class="item ${note ? 'two' : ''}" ${on ? 'aria-current="true"' : ''}>${note ? icon('disc', 'disc') : icon(glyph)}<span class="name">${name}${note ? `<small>${note}</small>` : ''}</span></button>`;
const field = (value, cls = '', off = '') => `<input class="field ${cls}" value="${value}" aria-label="Name" spellcheck="false" ${off}>`;
const choice = (text, cls = '', off = '') => `<button class="choice ${cls}" aria-haspopup="listbox" ${off}>${text}${icon('down')}</button>`;
const option = (glyph, name, more = '', on = false, cls = '') => `<button class="option ${cls}" role="option" aria-selected="${on}">${icon(glyph)}<span>${name}</span><small>${more}</small>${on ? icon('check', 'tick') : '<i class="gap"></i>'}</button>`;
const set = (says, control, flat = false) => `<div class="set ${flat ? 'flat' : ''}"><div class="says">${says}</div>${control}</div>`;
const segs = (name, all, at, cls = '', off = '') => `<div class="segs" role="radiogroup" aria-label="${name}">${all.map((t, i) => `<button class="seg ${i === at ? cls : ''}" role="radio" aria-checked="${i === at}" ${off}>${t}</button>`).join('')}</div>`;
const slide = (cls = '', off = '') => `<div class="slide ${cls}" style="--at:.4"><i></i><b></b><input type="range" min="0" max="50" value="20" aria-label="Skip files over" ${off}></div>`;
const slider = slide();
const menu = `<div class="menu" role="listbox">${option('drive', 'External drive', '412 GB free', true)}${option('server', 'Home server', '1.8 TB free', false, 'is-hover')}<hr>${option('folder', 'Another folder…')}</div>`;
// The larger parts.
const ib = (glyph, name, cls = '', off = '') => `<button class="ib ${cls}" aria-label="${name}" ${off}>${icon(glyph)}</button>`;
const held = (glyph, name, on, cls = '', off = '') => `<button class="ib ${cls}" aria-label="${name}" aria-pressed="${on}" ${off}>${icon(glyph)}</button>`;
const frame = (inside, cls = '') => `<div class="field frame ${cls}">${inside}</div>`;
const number = (value, unit, name) => frame(`<input value="${value}" aria-label="${name}"><span class="unit">${unit}</span><span class="steps">${icon('steps')}</span>`);
const tab = (name, on, { glyph = '', count = '', shut = false, dot = false, cls = '' } = {}) => `<div class="tab ${cls}" role="tab" tabindex="0" aria-selected="${on}">${glyph ? icon(glyph) : ''}<span>${name}</span>${count ? `<i class="count" style="font-style:normal">${count}</i>` : ''}${dot ? '<i class="dot"></i>' : ''}${shut ? `<i class="shut">${icon('close')}</i>` : ''}</div>`;
const tabs = (all, here = false, after = '') => `<div class="tabs ${here ? 'is-here' : ''}" role="tablist">${all}<span class="rest"></span>${after}</div>`;
// `turn`: 'open', 'shut', or nothing for a row that holds no other.
const row = (name, { deep = 0, turn = '', glyph = '', more = '', on = false, cls = '', off = false } = {}) => `<div class="row ${cls}" role="treeitem" tabindex="0" aria-selected="${on}">${'<i class="deep"></i>'.repeat(deep)}${turn ? `<span class="turn">${icon(turn === 'open' ? 'down' : 'right')}</span>` : '<span class="turn none"></span>'}${glyph ? icon(glyph) : ''}<span class="name">${name}</span>${more ? `<span class="more">${more}</span>` : ''}${cls.includes('is-into') ? icon('lands') : ''}</div>`;
const fold = (title, inside, open = true, after = '', cls = '') => `<section class="fold" data-open="${open}"><div class="head"><button class="${cls}" aria-expanded="${open}">${icon('down')}${title}</button>${after}</div><div class="in">${inside}</div></section>`;
const sideBy = (name, control) => `<div class="side-by"><span>${name}</span>${control}</div>`;
// `mark`: true or false for an item that turns something on, nothing for another.
const line3 = (name, { mark, keys = '', into = false, cls = '', off = '', open = false } = {}) => `<button class="option ${cls}" role="menuitem" ${into ? `aria-expanded="${open}"` : ''} ${off}>${mark ? icon('check', 'tick') : '<i class="gap"></i>'}<span>${name}</span>${keys ? `<i class="keys" style="font-style:normal">${keys}</i>` : ''}${into ? icon('right', 'into') : ''}</button>`;
const menuOf = (lines, style = '') => `<div class="menu plain" role="menu" style="${style}">${lines}</div>`;
const chord = (keys) => `<kbd>${keys}</kbd>`;
const NOTICE = { info: ['info', 'glyph-info'], good: ['good', 'glyph-good'], wait: ['disc', 'disc'], fail: ['fail', 'glyph-bad'], work: ['work', 'glyph-work'] };
const notice = (kind, text, { acts = '', under = '' } = {}) => `<div class="float notice" role="status">${icon(...NOTICE[kind])}<p>${text}</p>${ib('close', 'Close')}${under}${acts ? `<div class="acts">${acts}</div>` : ''}</div>`;
const tip = (title, text) => `<div class="float tip" role="tooltip">${title ? `<b>${title}</b>` : ''}${text}</div>`;
const noneYet = (title, text, act = '', bad = false) => `<div class="none-yet"><b class="${bad ? 'bad' : ''}">${bad ? icon('fail') : ''}${title}</b><p>${text}</p>${act}</div>`;
const barOf = (menus, title, cls = '', more = '', whole = false) => `<header class="bar ${cls}"><div class="names">${menus}</div><div class="called">${title}${more ? `<small>${more}</small>` : ''}</div><div class="ends">${ib('minus', 'Minimize')}${whole ? ib('restore', 'Restore') : ib('square', 'Maximize')}${ib('close', 'Close')}</div></header>`;
const panel = (title, inside, cls = '', style = '') => `<div class="float panel ${cls}" style="${style}"><div class="head">${ib('down', 'Fold')}<b>${title}</b>${ib('close', 'Close')}</div>${cls.includes('is-folded') ? '' : `${inside}<span class="corner">${icon('corner')}</span>`}</div>`;

// The parts answer the pointer and the keys, so that their states are seen as they are used.
document.addEventListener('click', (event) => {
  const part = event.target.closest('.look button');
  document.querySelectorAll('.pick.open').forEach((pick) => { if (!pick.contains(event.target)) pick.classList.remove('open'); });
  if (!part) return;
  if (part.matches('.check, .switch')) part.setAttribute('aria-checked', part.getAttribute('aria-checked') !== 'true');
  if (part.matches('.seg')) part.parentElement.querySelectorAll('.seg').forEach((seg) => seg.setAttribute('aria-checked', seg === part));
  if (part.matches('.item')) part.parentElement.querySelectorAll('.item').forEach((other) => other === part ? other.setAttribute('aria-current', 'true') : other.removeAttribute('aria-current'));
  if (part.matches('.choice, .option')) part.closest('.pick')?.classList.toggle('open');
  if (part.matches('[aria-pressed]')) part.setAttribute('aria-pressed', part.getAttribute('aria-pressed') !== 'true');
  if (part.matches('.fold > .head > button:first-child')) part.closest('.fold').dataset.open = part.closest('.fold').dataset.open !== 'true';
});
document.addEventListener('input', (event) => {
  if (event.target.type !== 'range') return;
  const slide = event.target.parentElement;
  slide.style.setProperty('--at', event.target.value / 50);
  slide.closest('.set').querySelector('output').textContent = `${(event.target.value / 10).toFixed(1)} GB`;
});

// Tabs that lack the room go to a menu at the end of their bar, the last ones first, never the one shown.
const fitTabs = (within) => within.querySelectorAll('.tabs').forEach((bar) => {
  const all = [...bar.querySelectorAll('.tab')];
  let away = 0;
  bar.classList.add('is-measured');
  const more = document.createElement('button');
  more.className = 'btn quiet small';
  for (const last of all.reverse()) {
    if (bar.scrollWidth <= bar.clientWidth) break;
    if (last.getAttribute('aria-selected') === 'true') continue;
    last.hidden = true;
    away += 1;
    more.innerHTML = `${away} more${icon('down')}`;
    if (away === 1) bar.querySelector('.rest').before(more);
  }
  bar.classList.remove('is-measured');
});

// The bar of each area that scrolls, over its end: the look's own, in the browser's place.
const showBars = (within) => within.querySelectorAll('.scroll').forEach((area) => {
  if (area.scrollHeight <= area.clientHeight + 1) return;
  const thumb = document.createElement('i');
  thumb.className = 'thumb';
  const holder = area.parentElement;
  holder.style.position = 'relative';
  holder.append(thumb);
  const place = () => {
    const share = area.clientHeight / area.scrollHeight;
    thumb.style.height = `${Math.max(24, area.clientHeight * share - 6)}px`;
    thumb.style.top = `${area.offsetTop + 3 + area.scrollTop * share}px`;
  };
  area.addEventListener('scroll', place);
  place();
});
