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
  // The panel has no wait for a stop, so press the button for it.
  const askToStop = (step) => {
    block('hard', step)
    document.querySelector('[data-a=end]').click()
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
    'ready-break': () => block('hard', 'ready'),
    'wait-stop': () => askToStop('running'),
    'ready-stop'() {
      askToStop('running')
      waitIsOver()
    },
    'break-easy': () => block('easy', 'on a break'),
    'break-hard': () => block('hard', 'on a break'),
    'break-wait-stop': () => askToStop('on a break'),
    'break-ready-stop'() {
      askToStop('on a break')
      waitIsOver()
    },
    lists() {
      set('page', 'lists')
    },
    'lists-empty'() {
      set('data', 'empty')
      set('page', 'lists')
    },
    settings() {
      set('page', 'settings')
    },
  }
  set('theme', theme)
  set('block', 'none')
  states[name]()
  document.getElementById('sp-root').remove()
  // The window alone, at the top left.
  const style = document.createElement('style')
  style.textContent =
    'body #desk{inset:0 auto auto 0;width:1280px;height:814px}#bar{display:none}#desk .win{left:0;top:0;transform:none;box-shadow:none}'
  document.head.append(style)
})
