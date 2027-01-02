'use strict'

/** What the block page says to Embargo and hears from it. It starts at once,
    and calls `draw` with each state that the page has to show. */
const talk = (draw) => {
  const address = location.pathname
  /** The state that the page shows. */
  let drawn

  const go = () => location.replace(`${address}/open`)

  let opened = false
  /** Once no block has the site, the page goes to it. A tab behind another one
      waits until a person sees it, so that no video plays out of sight. */
  const show = (next) => {
    if (next.access !== 'over') {
      drawn = next
      return draw(next)
    }
    if (document.hidden || opened) return
    opened = true
    go()
  }

  /** What Embargo needs to know this page again after a restart. The tab's own
      storage keeps it through a reload, and throws where a person blocks cookies. */
  let behind
  try {
    behind = sessionStorage.getItem(address)
  } catch {}
  const keepBehind = async () => {
    try {
      const answer = await fetch(`${address}/behind`)
      if (!answer.ok) return
      behind = await answer.text()
      sessionStorage.setItem(address, behind)
    } catch {}
  }

  /** The state, and the number of the news it has. Embargo may have quit. Then
      there is none, and the page stays as it is. */
  const ask = async (path, options) => {
    try {
      let answer = await fetch(`${address}/${path}`, options)
      if (answer.status === 404 && behind) {
        await fetch(address, { method: 'PUT', body: behind })
        answer = await fetch(`${address}/${path}`, options)
      }
      return answer.ok ? [await answer.json(), answer.headers.get('News')] : []
    } catch {
      return []
    }
  }

  /** An older answer must not hide what a press changed. */
  let asked = 0
  /** Gives the number of the news. Embargo answers `state` at once, and
      `state/<number>` when there is newer news. */
  const look = async (path, signal) => {
    const mine = ++asked
    const [next, news] = await ask(path, { signal })
    if (!next || mine !== asked) return
    // Why the last press did nothing stays there until the next one.
    for (const block of next.blocks) block.refused = drawn?.blocks.find((old) => old.id === block.id)?.refused
    show(next)
    return news
  }

  /** Ends the request that waits for news. */
  let waiting
  const stop = () => {
    waiting?.abort()
    waiting = undefined
  }
  /** Waits for news after this one, for as long as a person sees the page. */
  const follow = async (news) => {
    stop()
    if (document.hidden) return
    const mine = (waiting = new AbortController())
    while (mine === waiting) {
      news = await look(news ? `state/${news}` : 'state', mine.signal)
      // A lost request is tried again.
      if (!news) await new Promise((done) => setTimeout(done, 1000))
    }
  }

  /** `press` is the one that came with the button, and `minutes` the slider's. */
  const send = async (block, press, minutes) => {
    stop()
    const mine = ++asked
    const [next, news] = await ask('act', { method: 'POST', body: JSON.stringify([block, press, minutes]) })
    if (mine !== asked) return
    if (next) {
      show(next)
      if (next.opens) go()
    }
    follow(news)
  }

  /** Goes to the site. Asking first gives this page back to an Embargo that has
      restarted. */
  const open = async () => {
    const [known] = await ask('state')
    if (known) go()
  }

  const start = async () => {
    follow(await look('state'))
    // The second frame starts once the first one is painted.
    requestAnimationFrame(() =>
      // Embargo may have quit. Then nobody needs to know that the page is shown.
      requestAnimationFrame(() => fetch(`${address}/shown`, { method: 'POST' }).catch(() => {})),
    )
    if (!behind) keepBehind()
  }
  start()
  document.addEventListener('visibilitychange', () => (document.hidden ? stop() : follow()))

  return { send, open }
}
