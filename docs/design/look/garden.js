// The second window: a tool for a whole day, dense, with a bar of menus, tabs, docks, a tree and a floating panel.
const BEDS = [
  ['Tomatoes', 40, 60, 210, 96, '#c0563f', 3, 9], ['Beans', 40, 176, 210, 70, '#5f8f4a', 2, 12], ['Lettuces', 280, 60, 150, 186, '#8fb35a', 6, 5],
  ['Carrots', 460, 60, 176, 82, '#d08a3c', 3, 14], ['Herbs', 460, 162, 176, 84, '#7c9a86', 2, 6], ['Squash', 40, 276, 390, 84, '#cda23a', 1, 6],
];
const plan = `<svg class="plan" viewBox="0 0 680 400" preserveAspectRatio="xMidYMid meet" style="width:100%;height:100%;stroke:none">
  <path d="M264 20V256M20 261H640M446 20V256" fill="none" stroke="var(--press)" stroke-width="10"/>
  ${BEDS.map(([name, x, y, w, h, colour, lines, each], i) => `<g><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="6" fill="${colour}" fill-opacity=".16" stroke="${i === 3 ? 'var(--main)' : colour}" stroke-width="${i === 3 ? 1.5 : 1}"/>
    ${Array.from({ length: lines * each }, (_, n) => `<circle cx="${x + (w / each) * ((n % each) + 0.5)}" cy="${y + 20 + ((h - 24) / lines) * (Math.floor(n / each) + 0.5)}" r="${name === 'Squash' ? 11 : 4}" fill="${colour}" fill-opacity=".85"/>`).join('')}
    <text x="${x + 8}" y="${y + 14}" fill="var(--text)" style="font:500 10px Geist">${name}</text></g>`).join('')}
  ${[[460, 60], [636, 60], [460, 142], [636, 142]].map(([x, y]) => `<rect x="${x - 3.5}" y="${y - 3.5}" width="7" height="7" rx="2" fill="var(--main)" stroke="var(--ground)"/>`).join('')}
</svg>`;
const beds = `<div class="rows scroll" role="tree" aria-label="Beds">
  ${row('North side', { turn: 'open', more: '3' })}${row('Tomatoes', { deep: 1, turn: 'open', glyph: 'sprout' })}${row('Black Krim', { deep: 2, more: '14' })}${row('Marmande', { deep: 2, more: '13' })}
  ${row('Beans', { deep: 1, glyph: 'sprout', more: '24' })}${row('Squash', { deep: 1, glyph: 'sprout', more: '6' })}${row('South side', { turn: 'open', more: '3' })}${row('Lettuces', { deep: 1, glyph: 'sprout', more: '30' })}
  ${row('Carrots', { deep: 1, glyph: 'sprout', more: '42', on: true })}${row('Herbs', { deep: 1, turn: 'shut', glyph: 'sprout', cls: 'is-hover' })}${row('Greenhouse', { turn: 'shut', more: '5' })}</div>`;
const tasks = `<div class="rows scroll" role="listbox" aria-label="To do">${[['Sow the second row of carrots', 'Today', true], ['Thin the lettuces', 'Today'], ['Stake the tomatoes', 'Saturday 2'], ['Order bean seeds', 'Monday 4']].map(([what, when, done]) => `<div class="row ${done ? 'is-done' : ''}">${check('', !!done).replace('Hidden files', what)}<span class="name">${what}</span><span class="more">${when}</span></div>`).join('')}</div>`;
const gardenOf = (is) => `<div class="look garden ${is}">
  ${barOf(['File', 'Edit', 'View', 'Arrange', 'Help'].map((name) => `<button aria-haspopup="menu" aria-expanded="${name === 'Arrange'}">${name}</button>`).join(''), 'Kitchen garden', '', 'Spring 2027')}
  <div class="docks">
    <aside class="dock">${tabs(tab('Beds', true) + tab('Plants', false), false, ib('plus', 'Add a bed'))}<div class="seek">${frame(`${icon('search')}<input placeholder="Find a bed" aria-label="Find a bed">`)}</div>${beds}</aside>
    <main class="dock mid">${tabs(tab('Kitchen garden', true, { shut: true }) + tab('Orchard', false, { dot: true }) + tab('Front yard', false), true, held('pointer', 'Choose', true) + held('grid', 'Draw a bed', false) + held('path', 'Draw a path', false) + held('ruler', 'Measure', false))}
      <div class="canvas">${plan}
        ${panel('Rows', `<div class="in">${sideBy('Count', number('3', '', 'Count'))}${sideBy('Apart', number('25', 'cm', 'Apart'))}${sideBy('Hold', segs('Hold', ['Start', 'Middle', 'End'], 1))}</div>`, '', 'position:absolute;inset-inline-end:14px;bottom:14px;width:310px')}
      </div>
      <div class="low">${tabs(tab('To do', true, { count: '3' }) + tab('Harvest', false))}${tasks}</div></main>
    <aside class="dock end">${tabs(tab('Bed', true) + tab('Garden', false))}<div class="scroll">
      ${fold('Crop', `${sideBy('Plant', `<div class="pick">${choice('Carrots')}</div>`)}${sideBy('Variety', field('Nantes'))}`, true)}
      ${fold('Place', `<div class="two">${number('4.60', 'm', 'From the left')}${number('0.60', 'm', 'From the top')}${number('1.76', 'm', 'Width')}${number('0.82', 'm', 'Depth')}</div>`, true, ib('reset', 'Put back'))}
      ${fold('Water', `${set('Each day<output>8 l</output>', slider)}${sideBy('When', segs('When', ['Morning', 'Evening'], 0))}`, true, toggle(true))}
      ${fold('Soil', '', false)}${fold('Notes', '', false)}</div></aside>
  </div>
  <div class="menus">${menuOf(line3('Group', { keys: 'Ctrl+G' }) + line3('Ungroup', { keys: 'Ctrl+Shift+G', off: 'disabled' }) + '<hr>' + line3('Align', { into: true, open: true }) + line3('Turn', { into: true }) + '<hr>' + line3('Hold to the grid', { mark: true, keys: 'Ctrl+Shift+;' }) + line3('Lock', { keys: 'Ctrl+L' }))}
          ${menuOf(line3('To the left', { cls: 'is-hover' }) + line3('To the middle') + line3('To the right'), 'position:absolute;inset-inline-start:calc(100% + 2px);top:67px')}</div>
  <div class="notices">${notice('info', 'Bed “Radishes” deleted', { acts: button('Undo') })}</div></div>`;
