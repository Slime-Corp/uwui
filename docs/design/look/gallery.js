// Every component, with its parts and its states. Three boards: what is pressed and filled, what holds, what floats.
const board = (is, title, groups) => `<section class="look board ${is}"><h1>${title}</h1><div class="groups">${groups.map(([name, inside, cls = '']) => `<div class="group ${cls}"><h2>${name}</h2>${inside}</div>`).join('')}</div></section>`;
const told = (name, inside) => `<figure><figcaption>${name}</figcaption>${inside}</figure>`;
const told3 = (...all) => `<div class="told">${all.map(([name, inside]) => told(name, inside)).join('')}</div>`;
const across = (heads, lines) => `<div class="across" style="--n:${heads.length}"><i></i>${heads.map((h) => `<em>${h}</em>`).join('')}${lines.map(([name, all]) => `<em>${name}</em>${all.map((one) => `<div>${one}</div>`).join('')}`).join('')}</div>`;
const FORCED = [['', ''], ['is-hover', ''], ['is-press', ''], ['is-ring', ''], ['', 'disabled']];
const forced = (make) => FORCED.map(([cls, off]) => make(cls, off));
const four = (make) => FORCED.slice(0, 4).map(([cls]) => make(cls));
const STATES = ['At rest', 'Pointer over', 'Pressed', 'Keyboard', 'Off'];

const controlsOf = (is) => board(is, 'What is pressed and filled', [
  ['Buttons', across(STATES, [
    ['Main', forced((c, o) => button('Back up', `chief ${c}`, o))],
    ['Ordinary', forced((c, o) => button('Pause', c, o))],
    ['Quiet', forced((c, o) => button('Details', `quiet ${c}`, o))],
    ['Destroys', forced((c, o) => button('Delete', `bad ${c}`, o))],
    ['Destroys, main', forced((c, o) => button('Delete', `chief bad ${c}`, o))],
    ['With an icon', forced((c, o) => button(`${icon('plus')}Add`, c, o))],
    ['Icon alone', forced((c, o) => ib('trash', 'Delete', c, o))],
    ['Stays pressed, a label', forced((c, o) => `<button class="btn quiet ${c}" aria-pressed="true" ${o}>Grid</button>`)],
    ['Stays pressed, on', forced((c, o) => held('grid', 'Grid', true, c, o))],
    ['Stays pressed, off', forced((c, o) => held('grid', 'Grid', false, c, o))],
  ]), 'wide'],
  ['Choices and values', across(STATES, [
    ['Check box, on', forced((c, o) => check('Trash', true, c, o))],
    ['Check box, off', forced((c, o) => check('Trash', false, c, o))],
    ['Switch, on', forced((c, o) => toggle(true, c, o))],
    ['Switch, off', forced((c, o) => toggle(false, c, o))],
    ['List to choose', forced((c, o) => choice('A month', c, o))],
    ['Segments', forced((c, o) => segs('Every', ['Week', 'Month'], 1, c, o))],
    ['Slider', forced((c, o) => slide(c, o))],
    ['Field', forced((c, o) => field('Photos', c, o))],
  ]), 'wide'],
  ['Fields', told3(
    ['Placeholder', field('').replace('value=""', 'placeholder="Name of the folder"')],
    ['Being written, part chosen', `<div class="field is-ring">Photos of <span class="picked">spring</span></div>`],
    ['Being composed', '<div class="field is-ring">写真 <span class="composed">はる</span><i class="caret"></i></div>'],
    ['Search', frame(`${icon('search')}<input value="spring" aria-label="Find">${ib('close', 'Clear')}`)],
    ['Secret', frame(`<input type="password" value="correct horse" aria-label="Password">${ib('eye', 'Show')}`)],
    ['Number', number('25', 'cm', 'Apart')],
    ['Being checked', frame(`<input value="photos-2026" aria-label="Name"><span class="glyph-work">${icon('work')}</span>`)],
    ['Refused', `<div class="refused">${field('Photos/2026', 'is-fail')}<span class="why">${icon('fail')}A name cannot hold a /</span></div>`],
    ['Refused, being written', `<div class="refused">${field('Photos/2026', 'is-fail is-ring')}<span class="why">${icon('fail')}A name cannot hold a /</span></div>`],
    ['Secret, shown', frame(`<input value="correct horse" aria-label="Password">${ib('eye-off', 'Hide')}`)],
    ['Several lines', '<div class="field lines">Taken on the way to the lake, with the old camera. Two rolls, one of them half burnt.</div>'],
  ), 'wide'],
  ['Progress', told3(
    ['With a share', meter], ['Without a share: dim and still, the words beside it say what goes on', '<div class="meter some"><i></i></div>'],
  ), 'wide'],
]);

const press = (name, cls, off, open = false) => `<div class="names"><button class="${cls}" aria-expanded="${open}" ${off}>${name}</button></div>`;
const LONG = 'Photos of the summer at the lake, all of them, before sorting';
const holdersOf = (is) => board(is, 'What holds', [
  ['Window bar', told3(['In use', barOf('', 'Backups')], ['Another window is in use', barOf('', 'Backups', 'is-away')], ['It fills the screen: the button puts it back', barOf('', 'Backups', '', '', true)], ['With a bar of menus, one open', barOf(['File', 'Edit', 'View'].map((n) => `<button aria-expanded="${n === 'Edit'}">${n}</button>`).join(''), 'Kitchen garden')]), 'wide pair'],
  ['Rows, tabs and lines', across(STATES.slice(0, 4), [
    ['Tab', four((c) => tab('Plants', false, { cls: c }))],
    ['Tab, shown', four((c) => tab('Beds', true, { cls: c }))],
    ['Row', four((c) => row('Lettuces', { cls: c }))],
    ['Row, chosen', four((c) => row('Carrots', { on: true, cls: c }))],
    ['Row of a side panel', four((c) => item('image', 'Photos').replace('class="item ', `class="item ${c} `))],
    ['The same, chosen', four((c) => item('image', 'Photos', true).replace('class="item ', `class="item ${c} `))],
    ['Line of a menu', four((c) => line3('Lock', { keys: 'Ctrl+L', cls: c }))],
    ['Name in a bar of menus', four((c) => press('Edit', c, ''))],
    ['Header of a section', four((c) => fold('Soil', '', false, '', c))],
  ]), 'wide states'],
  ['Tabs', told3(
    ['The keyboard is in this stack', `<div class="edge">${tabs(tab('Beds', true) + tab('Plants', false, { cls: 'is-hover' }) + tab('Tools', false, { count: '3' }), true, ib('plus', 'Add'))}</div>`],
    ['It is in another', `<div class="edge">${tabs(tab('Beds', true) + tab('Plants', false) + tab('Tools', false, { count: '3' }))}</div>`],
    ['That close, one of them not kept yet', `<div class="edge">${tabs(tab('Kitchen garden', true, { shut: true }) + tab('Orchard', false, { dot: true }), true)}</div>`],
    ['Too many: the last ones are in the menu', `<div class="edge">${tabs(tab('Kitchen garden', true, { shut: true }) + ['Orchard', 'Front yard', 'Meadow', 'Pond', 'Balcony'].map((name) => tab(name, false)).join(''), true)}</div>`],
  ), 'two pair'],
  ['Edges', `<div class="told three">${told('Scroll bar', `<div class="scrolls">${['', 'is-hover', 'is-press'].map((c) => `<div><i class="thumb ${c}" style="top:8px;height:44px"></i></div>`).join('')}</div>`)}${told('Between two areas', `<div class="scrolls">${['', 'is-hover', 'is-press'].map((c) => `<div class="halves"><i class="split ${c}"></i></div>`).join('')}</div>`)}</div><p class="note">At rest, under the pointer, held.</p>`],
  ['Tree', `<div class="edge">${row('North side', { turn: 'open', more: '3' })}${row('Tomatoes', { deep: 1, glyph: 'sprout', more: '27', on: true, cls: 'joins' })}${row('Beans', { deep: 1, glyph: 'sprout', more: '24', on: true, cls: 'joined' })}${row('Squash', { deep: 1, glyph: 'sprout', more: '6', cls: 'is-ring' })}${row('South side', { turn: 'shut', more: '3', cls: 'is-hover' })}${row(LONG, { turn: 'shut' })}</div><p class="note">Two rows chosen together join. The ring is where the keyboard is. A long name ends with dots, its tooltip says it whole.</p>`],
  ['Moving rows', `<div class="edge">${row('Tomatoes', { deep: 1, glyph: 'sprout', cls: 'is-taken' })}${row('Beans', { deep: 1, glyph: 'sprout', cls: 'is-taken' })}${row('Squash', { deep: 1, glyph: 'sprout' })}<div class="here"></div>${row('Lettuces', { deep: 1, glyph: 'sprout' })}${row('Greenhouse', { turn: 'shut', cls: 'is-into' })}</div><div class="carried">${icon('sprout')}Tomatoes<b>2</b></div><p class="note">A line says between which rows they land, a frame says into which one. What is carried follows the pointer.</p>`],
  ['Sections', `<div class="edge">${fold('Water', sideBy('When', segs('When', ['Morning', 'Evening'], 0)), true, toggle(true))}${fold('Place', `<div class="two">${number('4.60', 'm', 'From the left')}${number('0.60', 'm', 'From the top')}</div>`, true, ib('reset', 'Put back'))}${fold('Soil', '', false)}</div>`],
  ['A list without rows', `<div class="edge">${noneYet('No copies yet', 'The first one is made this evening at 18:40.', button('Back up now'))}</div>`],
  ['Rows on their way', `<div class="edge rows">${[52, 70, 40, 61].map((w) => `<div class="row coming"><i class="shape"></i><i class="shape" style="width:${w}%"></i></div>`).join('')}</div><p class="note">After 0.2 s only, and still: nothing moves while one waits.</p>`],
  ['Rows not to be had', `<div class="edge">${noneYet('The drive does not answer', 'Your copies are safe on it. Plug it in, then try again.', button('Try again'), true)}</div>`],
]);

const floatsOf = (is) => `<section class="look board ${is}"><h1>What floats</h1><div class="columns">${[[
  ['Menu and submenu', `<div class="menus">${menuOf(line3('Group', { keys: 'Ctrl+G' }) + line3('Ungroup', { keys: 'Ctrl+Shift+G', off: 'disabled' }) + '<hr>' + line3('Align', { into: true, open: true }) + '<hr>' + line3('Hold to the grid', { mark: true }))}${menuOf(line3('To the left', { cls: 'is-hover' }) + line3('To the right'), 'position:absolute;inset-inline-start:calc(100% + 2px);top:67px')}</div>`],
  ['List to choose from, open', `<div class="pick open listed">${choice('External drive')}<div class="menu" role="listbox">${option('drive', 'External drive', '412 GB free', true)}${option('server', 'Home server', '1.8 TB free', false, 'is-hover')}${option('server', 'Office', 'not reached').replace('<button ', '<button disabled ')}</div></div>`],
  ['Notices', `<div class="stack">${notice('info', 'Bed “Radishes” deleted', { acts: button('Undo') })}${notice('good', 'The garden is on your phone')}${notice('wait', 'Frost is forecast for tonight', { acts: button('See the beds to cover') })}${notice('fail', 'The plan was not sent: the printer does not answer. It is kept here.', { acts: button('Try again') })}${notice('work', 'Sending the plan, 3 of 8 pages', { under: '<div class="meter"><i style="width:37%"></i></div>' })}${notice('work', 'Looking for the printer', { under: '<div class="meter some"><i></i></div>' })}</div>`],
  ['Tooltip', `<div class="under">${held('ruler', 'Measure', false, 'is-hover')}${tip('Measure', 'Drag from one point to another. Hold Shift for a straight line.')}</div><div class="under">${ib('plus', 'Add', 'is-hover')}${tip('', 'Add a bed')}</div>`],
  ['Floating panel', `<div class="stack">${panel('Rows', `<div class="in">${sideBy('Count', number('3', '', 'Count'))}${sideBy('Apart', number('25', 'cm', 'Apart'))}</div>`, '', 'position:relative;width:252px')}${panel('Rows', '', 'is-folded', 'position:relative;width:252px')}</div>`],
], [
  ['Palette of commands', `<div class="float palette"><div class="ask">${icon('search')}<input value="ro" aria-label="Find a command"></div><div class="found">${[['Rows of the bed…', 'Ctrl+R', 1], ['Rotate a quarter turn', 'Ctrl+]'], ['Show the rulers', ''], ['Copy the crop', 'Ctrl+Shift+C']].map(([name, keys, on]) => `<button class="option" role="option" aria-selected="${!!on}"><span>${name}</span>${keys ? `<i class="keys" style="font-style:normal">${keys}</i>` : ''}</button>`).join('')}</div></div>`],
  ['It finds nothing', `<div class="float palette"><div class="ask">${icon('search')}<input value="rotte" aria-label="Find a command"></div><p class="nothing">No command has these letters in this order</p></div>`],
  ['Dialog', `<div class="veil"><div class="float dialog" role="dialog"><h2>Delete these 14 photos for good?</h2><p>They are in no other copy. This cannot be undone.</p><div class="acts">${button('Keep them')}${button('Delete for good', 'chief bad')}</div></div></div>`],
  ['An agent asks', `<div class="float dialog agent" role="dialog"><h2>An agent asks to drive Kitchen garden</h2><dl><dt>Agent</dt><dd>“helper”</dd><dt>Through</dt><dd>“Terminal 2.1”</dd><dt>Program that connected</dt><dd><code>/usr/bin/helper</code></dd></dl><p class="note">The agent names itself: only the program that connected is the system’s.</p><div class="may" style="margin-top:14px">${segs('What the agent may do', ['Look', 'Act'], 0)}<p><b>Look</b> reads all that the program shows, and changes nothing. <b>Act</b> does what you could do in this window.</p></div><div class="acts">${button('Refuse')}${button('Allow this time')}${button('Always allow this agent')}</div></div>`],
  ['Agents attached', `<div class="float agents" role="status"><div><span class="who">Agent attached: <b>helper</b></span>${segs('What helper may do', ['Look', 'Act'], 1)}${button('Detach')}${button('Forget this agent')}</div><div><span class="who">Agent attached: <b>scribe</b></span><span class="asked">${icon('disc', 'disc')}asked to act</span>${segs('What scribe may do', ['Look', 'Act'], 0)}${button('Detach')}</div></div>`],
  ['Sheet of shortcuts', `<div class="float sheet"><h2>Shortcuts</h2><h3>Everywhere</h3>${[['Ctrl+K', 'Find a command'], ['Ctrl+Z', 'Undo'], ['F6', 'Go to the next panel']].map(([k, n]) => `<div class="line">${chord(k)}<span>${n}</span></div>`).join('')}<h3>On the plan</h3>${[['Ctrl+G', 'Group'], ['Shift+Drag', 'Move straight']].map(([k, n]) => `<div class="line">${chord(k)}<span>${n}</span></div>`).join('')}</div>`],
]].map((column) => `<div>${column.map(([name, inside]) => `<div class="group"><h2>${name}</h2>${inside}</div>`).join('')}</div>`).join('')}</div></section>`;
