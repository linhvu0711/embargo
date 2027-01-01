// Puts the prototype in one fixed state, for scripts/pictures.sh.
// The address says which, as #settings/light.
'use strict'
performance.now = () => 0 // the clock stands still
addEventListener('load', () => {
  const [name, theme] = location.hash.slice(1).split('/')
  const set = (id, value) => StatePanel.set(id, value)
  const states = {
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
