// The first window: a small program's, comfortable, with an open list to choose from.
const COPIES = [['Yesterday', '118 new files', '1.4 GB'], ['Tuesday 29', '6 new files', '48 MB'], ['Monday 28', 'The drive was unplugged', '', 'failed'], ['Sunday 27', '312 new files', '4.1 GB'], ['Saturday 26', '41 new files', '530 MB'], ['Friday 25', '1,204 new files', '12.8 GB'], ['Thursday 24', '87 new files', '960 MB'], ['Wednesday 23', '19 new files', '212 MB'], ['Tuesday 22', '3 new files', '18 MB'], ['Monday 21', '56 new files', '702 MB'], ['Sunday 20', '148 new files', '1.9 GB'], ['Saturday 19', '22 new files', '304 MB'], ['Friday 18', '9 new files', '77 MB'], ['Thursday 17', '35 new files', '418 MB']];
const copies = (count, chosen = 3) => `<div class="list" role="listbox" aria-label="Copies">${COPIES.slice(0, count).map(([day, what, size, failed], i) => `<div class="copy ${i === chosen + 1 ? 'is-hover' : ''}" role="option" tabindex="0" aria-selected="${i === chosen}"><b>${day}</b><div class="what ${failed ? 'tint' : ''}">${failed ? icon('fail') : ''}<span>${what}</span></div>${failed ? button('Copy again') : i === chosen ? button('Restore') : '<i></i>'}<span class="size">${size}</span></div>`).join('')}</div>`;

const ends = `<div class="win-ends">${[['minus', 'Minimize'], ['square', 'Maximize'], ['close', 'Close']].map(([g, t]) => `<button class="ib" aria-label="${t}">${icon(g)}</button>`).join('')}</div>`;
const items = item('folder', 'Projects', false, 'Drive not connected') + item('file', 'Documents') + item('image', 'Photos', true) + item('music', 'Music') + item('folder', 'Recipes');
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
const windowOf = (is) => `<div class="look win ${is}">${ends}<nav class="side"><h3>Backups</h3><div class="items scroll">${items}</div><div class="now">${line}<button class="ib" aria-label="Pause">${icon('pause')}</button>${meter}</div></nav><main class="work"><header class="title">${name}${find}${chief}</header><div class="list-of scroll">${copies(14)}</div></main><aside class="aside"><div class="scroll">${settings(true)}</div></aside></div>`;
