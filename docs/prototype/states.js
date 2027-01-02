// Puts the prototype in one fixed state, for scripts/pictures.sh.
// The address says which, as #settings/light.
'use strict'
let passed = 0
performance.now = () => passed // the clock stands still
addEventListener('load', () => {
  const [name, theme] = location.hash.slice(1).split('/')
  const set = (id, value) => StatePanel.set(id, value)
  const block = (level, step = 'running') => {
    set('block', level)
    set('step', step)
  }
  // The panel has no wait for a stop, so press the button: `break` or `end`.
  const ask = (button, level, step) => {
    block(level, step)
    document.querySelector(`[data-a=${button}]`).click()
  }
  const open = (dialog, level = 'none') => {
    set('block', level)
    set('dialog', dialog)
  }
  const type = (field, words) => {
    field.value = words
    field.dispatchEvent(new Event('input', { bubbles: true }))
  }
  const search = (words) => {
    open('edit list')
    const field = document.querySelector('[data-i=q]')
    field.focus()
    type(field, words)
  }
  const many = `youtube.com x.com instagram.com facebook.com reddit.com
    tiktok.com netflix.com twitch.tv linkedin.com news.ycombinator.com
    theverge.com vnexpress.net threads.net pinterest.com stackoverflow.com
    developer.mozilla.org docs.rs the-longest-name-of-a-site-in-this-list.com bbc.com cnn.com
    nytimes.com theguardian.com medium.com substack.com imdb.com
    amazon.com ebay.com espn.com 9gag.com tumblr.com`
  const items = (sites) => {
    open('edit list')
    const remove = () => document.querySelector('[data-a=rm]')
    while (remove()) remove().click()
    for (const site of sites.split(/\s+/).reverse()) {
      type(document.querySelector('[data-i=q]'), site)
      document.querySelector(`[data-a=add][data-v="${site}"]`).click()
    }
    document.querySelector('[data-a=save-list]').click()
    document.querySelector('[data-a=edit-list][data-v=social]').click()
  }
  const times = (start, end) => {
    type(document.querySelector('[data-i=start]'), start)
    type(document.querySelector('[data-i=end]'), end)
  }
  const switchDaysOff = (days) => {
    for (const day of days) document.querySelector(`[data-a=day][data-v="${day}"]`).click()
  }
  const settings = (command) => {
    set('page', 'settings')
    set('cli', command)
  }
  const updates = (state) => {
    settings('not installed')
    set('update', state)
  }
  const first = () => set('screen', 'first run')
  // Safari is allowed from the start.
  const browsers = (answers) => {
    first()
    document.querySelector('[data-a=f-next]').click()
    for (const [browser, answer] of Object.entries(answers)) {
      document.querySelector(`[data-a=f-allow][data-v=${browser}]`).click()
      document.querySelector(`[data-a=mac-${answer}]`).click()
    }
  }
  const guide = (app) => {
    settings('not installed')
    open('connect an AI app')
    document.querySelector(`[data-a=ai][data-v="${app}"]`).click()
  }
  const menu = (level) => {
    block(level)
    set('menu', 'open')
  }
  const page = (level, step) => {
    block(level, step)
    set('screen', 'block page')
  }
  const screen = (level, step) => {
    block(level, step)
    set('screen', 'block screen')
  }
  const browserScreen = (level) => {
    screen(level)
    set('hide', 'browser we can’t read')
  }
  const waitIsOver = () => {
    passed += 30000
  }
  const states = {
    easy: () => block('easy'),
    hard: () => block('hard'),
    locked: () => block('locked'),
    'pass-used'() {
      block('locked')
      set('pass', 'used')
    },
    'wait-break': () => block('hard', 'waiting'),
    'ready-break'() {
      ask('break', 'hard', 'running')
      waitIsOver()
    },
    'wait-stop': () => ask('end', 'hard', 'running'),
    'ready-stop'() {
      ask('end', 'hard', 'running')
      waitIsOver()
    },
    'break-easy': () => block('easy', 'on a break'),
    'break-hard': () => block('hard', 'on a break'),
    'break-wait-stop': () => ask('end', 'hard', 'on a break'),
    'break-ready-stop'() {
      ask('end', 'hard', 'on a break')
      waitIsOver()
    },
    two: () => block('two'),
    three: () => block('three'),
    'rows-wait-break': () => block('three', 'waiting'),
    'rows-ready-break'() {
      ask('break', 'three', 'running')
      waitIsOver()
    },
    'rows-wait-stop': () => ask('end', 'three', 'running'),
    'rows-ready-stop'() {
      ask('end', 'three', 'running')
      waitIsOver()
    },
    'rows-break-hard': () => block('three', 'on a break'),
    'rows-break-wait-stop': () => ask('end', 'three', 'on a break'),
    'rows-break-ready-stop'() {
      ask('end', 'three', 'on a break')
      waitIsOver()
    },
    'rows-break-easy'() {
      block('two')
      document.querySelectorAll('[data-a=break]')[1].click()
    },
    'rows-pass-used'() {
      block('three')
      set('pass', 'used')
    },
    refused: () => block('hard'), // the prototype never refuses
    idle() {},
    'idle-locked'() {
      document.querySelector('[data-a=q-len][data-v="120"]').click()
      document.querySelector('[data-a=q-level][data-v=locked]').click()
    },
    nothing: () => set('data', 'empty'),
    lists() {
      set('page', 'lists')
    },
    'lists-empty'() {
      set('data', 'empty')
      set('page', 'lists')
    },
    settings: () => settings('not installed'),
    'settings-installed': () => settings('installed'),
    'settings-failed': () => settings('failed'),
    'settings-not-removed': () => settings('not removed'),
    'settings-strict'() {
      block('hard')
      settings('not installed')
    },
    'settings-stays-closed'() {
      settings('not installed')
      document.querySelector('[data-a=sw-back]').click()
    },
    'settings-login'() {
      settings('not installed')
      set('login', 'stopped by macOS')
    },
    'settings-notices'() {
      settings('not installed')
      set('notifications', 'refused')
    },
    'settings-browser'() {
      settings('not installed')
      set('browsers', 'not asked')
    },
    'settings-browser-refused'() {
      settings('not installed')
      set('browsers', 'refused')
    },
    'first-list': first,
    'first-none'() {
      first()
      const ticked = () => document.querySelector('.pick[aria-checked=true]')
      while (ticked()) ticked().click()
    },
    'first-no-name'() {
      first()
      type(document.querySelector('[data-i=first]'), '')
    },
    'first-search'() {
      first()
      type(document.querySelector('.find input'), 'vn')
    },
    'first-added'() {
      first()
      type(document.querySelector('.find input'), 'vn')
      document.querySelector('.find [data-a=add]').click()
    },
    'first-browsers': () => browsers({}),
    'first-browsers-allowed': () => browsers({ brave: 'yes', helium: 'yes' }),
    'first-browsers-refused': () => browsers({ brave: 'no' }),
    guide: () => guide('Claude Code'),
    'guide-codex': () => guide('Codex'),
    'guide-other': () => guide('Other'),
    'guide-copied'() {
      guide('Claude Code')
      window.setTimeout = () => 0 // the check stays
      document.querySelector('.how [data-a=copy]').click()
    },
    'updates-checking': () => updates('checking'),
    'updates-waiting'() {
      block('hard')
      updates('waits for block')
    },
    'updates-failed': () => updates('failed'),
    // The prototype has no picture of these two. The nearest ones:
    'updates-ready': () => updates('waits for block'),
    'updates-unknown': () => settings('not installed'),
    start: () => open('start'),
    'start-other': () => document.querySelector('[data-a=q-other]').click(),
    'start-bad-length'() {
      document.querySelector('[data-a=q-other]').click()
      type(document.querySelector('[data-i=h]'), '25')
    },
    'start-no-lists'() {
      set('data', 'empty')
      open('start')
    },
    'list-menu'() {
      open('start')
      document.querySelector('.sheet [data-a=pop]').click()
    },
    'block-new': () => open('new block'),
    'block-new-no-lists'() {
      set('data', 'empty')
      open('new block')
    },
    'block-edit': () => open('edit block'),
    'block-edit-held': () => open('edit block', 'hard'),
    'block-bad-time'() {
      open('edit block')
      times('25:00', '12:00')
    },
    'block-same-time'() {
      open('edit block')
      times('09:00', '9')
    },
    'block-sooner'() {
      open('edit block', 'hard')
      times('13:00', '16:30')
    },
    'block-later'() {
      open('edit block', 'hard')
      times('13:30', '17:00')
    },
    'block-night'() {
      open('edit block')
      times('22:00', '07:00')
      switchDaysOff([1, 2, 3, 4])
    },
    'block-no-day'() {
      open('edit block')
      switchDaysOff([0, 1, 2, 3, 4])
    },
    'list-new': () => open('new list'),
    'list-edit': () => open('edit list'),
    'list-one': () => items('youtube.com'),
    'list-many': () => items(many),
    'list-edit-held': () => open('edit list', 'hard'),
    search: () => search('ne'),
    'search-site': () => search('https://github.com/rust'),
    'search-had': () => search('zalo'),
    'search-nothing': () => search('qq'),
    'search-never': () => search('finder'),
    'apps-loading'() {
      set('apps', 'loading')
      search('')
    },
    pass: () => open('emergency pass', 'locked'),
    discard: () => open('discard changes'),
    'delete-block': () => open('delete block'),
    'delete-list': () => open('delete list'),
    'list-in-use': () => open('list in use'),
    'list-in-use-once'() {
      set('page', 'lists')
      document.querySelector('[data-a=edit-list][data-v=evenings]').click()
      document.querySelector('[data-a=del-list]').click()
    },
    'menu-idle': () => menu('none'),
    'menu-one': () => menu('hard'),
    'menu-many': () => menu('three'),
    'menu-form'() {
      menu('hard')
      document.querySelector('[data-a=menu-form]').click()
    },
    'menu-pass'() {
      menu('locked')
      document.querySelector('#menu [data-a=pass]').click()
    },
    'menu-empty'() {
      set('data', 'empty')
      menu('none')
    },
    'menu-locked': () => menu('locked'),
    'page-easy': () => page('easy'),
    'page-hard': () => page('hard'),
    'page-locked': () => page('locked'),
    'page-wait': () => page('hard', 'waiting'),
    'page-ready'() {
      page('hard')
      document.querySelector('[data-a=break]').click()
      waitIsOver()
    },
    'page-two': () => page('two'),
    'page-break': () => page('hard', 'on a break'),
    'screen-easy': () => screen('easy'),
    'screen-hard': () => screen('hard'),
    'screen-locked': () => screen('locked'),
    'screen-wait': () => screen('hard', 'waiting'),
    'screen-ready'() {
      screen('hard')
      document.querySelector('.bscreen [data-a=break]').click()
      waitIsOver()
    },
    'screen-two': () => browserScreen('two'),
    'screen-three': () => browserScreen('three'),
    'screen-over'() {
      screen('hard')
      set('block', 'none')
    },
    'screen-cover'() {
      screen('hard')
      set('hide', 'would not hide')
    },
    'screen-browser': () => browserScreen('hard'),
  }
  set('theme', theme)
  set('block', 'none')
  states[name]()
  document.getElementById('sp-root').remove()
  // The window, the menu, the block page or the block screen alone, at the top left.
  const style = document.createElement('style')
  style.textContent = '#bar{display:none}body #desk{inset:0 auto auto 0;width:1280px;height:814px'
  style.textContent += name.startsWith('menu')
    ? ';background:#808080}#front{display:none}#desk #menu{left:60px!important;top:5px}'
    : '}#desk .win{left:0;top:0;transform:none;box-shadow:none}'
  if (name.startsWith('page')) style.textContent += '.tabs,.url{display:none!important}#desk .win{border-radius:0}'
  if (name.startsWith('screen')) {
    style.textContent += 'body #desk{width:920px;height:760px;background:#808080}.bscreen{top:50%!important}'
    style.textContent += name === 'screen-cover'
      ? '#desk .win{border-radius:0;box-shadow:none;width:100%!important;height:100%!important}.cover{border-radius:20px}'
      : '#desk .win{visibility:hidden}'
  }
  document.head.append(style)
})
