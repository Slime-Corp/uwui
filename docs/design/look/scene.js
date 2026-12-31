// The small window and the sheet of states that each direction dresses. A model of the look, never uwui's code.
const LUCIDE = { // Lucide's icons, ISC licence, https://lucide.dev
  check: '<path d="M20 6 9 17l-5-5"/>', down: '<path d="m6 9 6 6 6-6"/>', close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  minus: '<path d="M5 12h14"/>', square: '<rect width="18" height="18" x="3" y="3" rx="2"/>',
  file: '<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>',
  image: '<rect width="18" height="18" x="3" y="3" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/>',
  music: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
  folder: '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>',
  drive: '<path d="M22 12H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/><path d="M6 16h.01"/><path d="M10 16h.01"/>',
  server: '<rect width="20" height="8" x="2" y="2" rx="2"/><rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6 6h.01"/><path d="M6 18h.01"/>',
  search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
  disc: '<circle cx="12" cy="12" r="10.5" stroke="none"/><path d="M12 6.6v6.2" stroke-width="2.7"/><path d="M12 17.2h.01" stroke-width="3.1"/>',
  work: '<circle cx="12" cy="12" r="9" opacity=".25"/><path d="M12 3a9 9 0 1 1-9 9"/>',
  pause: '<rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/>',
  warn: '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>',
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
const segs = (name, all, at) => `<div class="segs" role="radiogroup" aria-label="${name}">${all.map((t, i) => `<button class="seg" role="radio" aria-checked="${i === at}">${t}</button>`).join('')}</div>`;
const slider = `<div class="slide" style="--at:.4"><i></i><b></b><input type="range" min="0" max="50" value="20" aria-label="Skip files over"></div>`;
const menu = `<div class="menu" role="listbox">${option('drive', 'External drive', '412 GB free', true)}${option('server', 'Home server', '1.8 TB free', false, 'is-hover')}<hr>${option('folder', 'Another folder…')}</div>`;
const COPIES = [['Yesterday', '118 new files', '1.4 GB'], ['Tuesday 29', '6 new files', '48 MB'], ['Monday 28', 'The drive was unplugged', '', 'failed'], ['Sunday 27', '312 new files', '4.1 GB'], ['Saturday 26', '41 new files', '530 MB'], ['Friday 25', '1,204 new files', '12.8 GB'], ['Thursday 24', '87 new files', '960 MB'], ['Wednesday 23', '19 new files', '212 MB'], ['Tuesday 22', '3 new files', '18 MB'], ['Monday 21', '56 new files', '702 MB'], ['Sunday 20', '148 new files', '1.9 GB'], ['Saturday 19', '22 new files', '304 MB'], ['Friday 18', '9 new files', '77 MB'], ['Thursday 17', '35 new files', '418 MB']];
const copies = (count, chosen = 3) => `<div role="listbox" aria-label="Copies">${COPIES.slice(0, count).map(([day, what, size, failed], i) => `<div class="copy ${i === chosen + 1 ? 'is-hover' : ''}" role="option" tabindex="0" aria-selected="${i === chosen}"><b>${day}</b><span class="${failed ? 'tint' : ''}">${failed ? icon('close') : ''}${what}</span>${i === chosen ? button('Restore') : '<i></i>'}<span class="size">${size}</span></div>`).join('')}</div>`;

const ends = `<div class="win-ends">${[['minus', 'Minimize'], ['square', 'Maximize'], ['close', 'Close']].map(([g, t]) => `<button class="ib" aria-label="${t}">${icon(g)}</button>`).join('')}</div>`;
const items = item('file', 'Documents') + item('image', 'Photos', true) + item('music', 'Music') + item('folder', 'Projects', false, 'Drive not connected') + item('folder', 'Recipes');
const name = '<div><h1>Photos</h1><p>3,310 files, 48.2 GB</p></div>';
const find = `<div class="find">${icon('search')}<input class="field" placeholder="Find a file" aria-label="Find a file"></div>`;
const chief = button('Back up now', 'chief');
const settings = (open) => `<h2>Settings</h2>
  ${open ? set('Name', field('Photos')) : ''}
  ${set('Skip files over<output>2.0 GB</output>', slider)}
  ${set('Keep each copy', segs('Keep each copy', ['Week', 'Month', 'Year'], 1))}
  ${set('Also copy', `<div class="checks">${check('Hidden files', true)}${check('Trash', false)}</div>`)}
  ${set('Every evening<small>At 18:40, if the drive is there</small>', toggle(true), true)}
  ${set('Save to', `<div class="pick ${open ? 'open' : ''}">${choice('External drive')}${menu}</div>`)}`;
const line = `<div class="line"><span class="glyph-work">${icon('work')}</span><b>Copying Music</b><span>1,204 of 5,872 files</span></div>`;
const meter = '<div class="meter"><i></i></div>';
const ARRANGED = {
  panel: `${ends}<nav class="side"><h3>Backups</h3>${items}<div class="now">${line}<button class="ib" aria-label="Pause">${icon('pause')}</button>${meter}</div></nav><main class="work"><header class="title">${name}${find}${chief}</header>${copies(12)}</main><aside class="aside">${settings(true)}</aside>`,
  tiles: `${ends}<div class="top">Backups</div><nav class="side">${items}</nav><main class="work"><header class="title">${name}${find}${chief}</header>${copies(14)}</main><aside class="aside">${settings(true)}</aside><div class="now">${line}${meter}${button('Pause')}</div>`,
  capsule: `${ends}<nav class="side">${items}</nav><main class="work"><header class="title">${name}${find}</header>${copies(9, 0)}</main><aside class="aside">${settings(false)}</aside><div class="now"><div class="what">${line}${meter}</div>${button('Settings', 'is-press')}${chief}</div>`,
};
ARRANGED.docked = ARRANGED.panel;
const windowOf = (look, theme) => `<div class="look win ${look === 'docked' ? 'l-panel l-docked' : `l-${look}`} t-${theme}">${ARRANGED[look]}</div>`;

const FORCED = [['', ''], ['is-hover', ''], ['is-press', ''], ['is-ring', ''], ['', 'disabled']];
const statesOf = (look, theme) => {
  const states = (name, make) => `<em>${name}</em>${FORCED.map(([cls, off]) => `<div class="pair">${make(cls, off)}</div>`).join('')}`;
  return `<div class="look states l-${look} t-${theme}"><b></b><b>At rest</b><b>Pointer over</b><b>Pressed</b><b>Keyboard</b><b>Off</b>
    ${states('Main button', (c, o) => button('Back up', `chief ${c}`, o))}
    ${states('Button', (c, o) => button('Pause', c, o))}
    ${states('Choice', (c, o) => choice('A month', c, o))}
    ${states('Field', (c, o) => c === 'is-press' ? '' : field('Photos', c, o))}
    ${states('Check box', (c, o) => check('', true, c, o) + check('', false, c, o))}
    ${states('Switch', (c, o) => toggle(true, c, o) + toggle(false, c, o))}
    <em>Refused</em><div class="wide"><div class="refused">${field('Photos/2026', 'is-fail')}<span class="why">${icon('warn')}A name cannot hold a /</span></div></div>
    <em>Slider</em><div class="wide">${set('Skip files over<output>2.0 GB</output>', slider)}</div>
    <em>Segments</em><div class="wide">${segs('Keep each copy', ['Week', 'Month', 'Year'], 1)}</div>
  </div>`;
};

// The parts answer the pointer and the keys, so that their states are seen as they are used.
document.addEventListener('click', (event) => {
  const part = event.target.closest('.look button');
  document.querySelectorAll('.pick.open').forEach((pick) => { if (!pick.contains(event.target)) pick.classList.remove('open'); });
  if (!part) return;
  if (part.matches('.check, .switch')) part.setAttribute('aria-checked', part.getAttribute('aria-checked') !== 'true');
  if (part.matches('.seg')) part.parentElement.querySelectorAll('.seg').forEach((seg) => seg.setAttribute('aria-checked', seg === part));
  if (part.matches('.item')) part.parentElement.querySelectorAll('.item').forEach((other) => other === part ? other.setAttribute('aria-current', 'true') : other.removeAttribute('aria-current'));
  if (part.matches('.choice, .option')) part.closest('.pick').classList.toggle('open');
});
document.addEventListener('input', (event) => {
  if (event.target.type !== 'range') return;
  const slide = event.target.parentElement;
  slide.style.setProperty('--at', event.target.value / 50);
  slide.closest('.set').querySelector('output').textContent = `${(event.target.value / 10).toFixed(1)} GB`;
});
