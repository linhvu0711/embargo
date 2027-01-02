'use strict'

const assert = require('node:assert/strict')
const { readFileSync } = require('node:fs')
const { join } = require('node:path')
const { test } = require('node:test')
const vm = require('node:vm')

const TALK = readFileSync(join(__dirname, 'talk.js'), 'utf8')
const PAGE = '/secret'
const BEHIND = 'youtube.com\nhttps://youtube.com/'

const ok = (body, news) => ({
  ok: true,
  status: 200,
  headers: { get: (name) => (name === 'News' ? news : null) },
  json: async () => body,
  text: async () => body,
})
const failed = (status) => ({ ok: false, status })
const state = (title, access = 'blocked') => ({ title, access, blocks: [{ id: 7 }] })

/** An answer that comes when the test says so. */
const later = () => {
  let come
  const answer = new Promise((done) => (come = done))
  return { answer, come }
}

/** Every answer that has come has reached the page. */
const settled = () => new Promise(setImmediate)

/** A tab that shows the block page with the news 1, and knows what is behind
    it. `answer` gives the answers to its other requests, such as `POST act`.
    One without an answer waits for ever. `asked` has the requests after that. */
const open = async (answer) => {
  const tab = { drawn: [], asked: [], went: [] }
  const first = { 'GET state': ok(state('first'), '1'), 'GET behind': ok(BEHIND), 'POST shown': ok() }
  const page = vm.createContext({
    AbortController,
    document: { hidden: false, addEventListener() {} },
    fetch: async (address, { method = 'GET', body } = {}) => {
      const request = `${method} ${address.slice(PAGE.length + 1)}`.trim()
      tab.asked.push(body ? `${request} ${body}` : request)
      return first[request] ?? answer(request) ?? new Promise(() => {})
    },
    location: { pathname: PAGE, replace: (address) => tab.went.push(address) },
    requestAnimationFrame: (draw) => draw(),
    sessionStorage: { getItem: () => null, setItem() {} },
    setTimeout() {},
  })
  const talk = vm.runInContext(`${TALK}\ntalk`, page)
  Object.assign(tab, talk((next) => tab.drawn.push(next.title)))
  await settled()
  tab.asked.length = 0
  return tab
}

test('gives_its_address_back_after_a_restart', async () => {
  // Given
  let known = false
  const tab = await open((request) => {
    if (request === 'PUT') known = true
    if (request === 'POST act') return known ? ok(state('stopped'), '2') : failed(404)
    return request === 'PUT' ? ok() : undefined
  })

  // When
  await tab.send(7, 'Stop')

  // Then
  const press = 'POST act [7,"Stop",null]'
  assert.deepEqual(tab.asked.slice(0, 3), [press, `PUT ${BEHIND}`, press])
  assert.deepEqual(tab.drawn, ['first', 'stopped'])
})

test('never_shows_an_answer_from_before_a_press', async () => {
  for (const order of [['news', 'press'], ['press', 'news']]) {
    // Given
    const answers = { news: later(), press: later() }
    const asked = { 'GET state/1': answers.news, 'POST act': answers.press }
    const tab = await open((request) => asked[request]?.answer)
    tab.send(7, 'Stop')

    // When
    for (const name of order) {
      answers[name].come(ok(state(name), '2'))
      await settled()
    }

    // Then
    assert.deepEqual(tab.drawn, ['first', 'press'], `the order ${order}`)
  }
})

test('shows_news_and_asks_for_the_next', async () => {
  // Given
  const news = later()
  const tab = await open((request) => (request === 'GET state/1' ? news.answer : undefined))

  // When
  news.come(ok(state('second'), '2'))
  await settled()

  // Then
  assert.deepEqual([tab.drawn, tab.asked], [['first', 'second'], ['GET state/2']])
})

test('sends_what_was_pressed_and_goes_to_the_site', async () => {
  // Given
  const onBreak = { ...state('on a break', 'break'), opens: true }
  const tab = await open((request) => (request === 'POST act' ? ok(onBreak, '2') : undefined))

  // When
  await tab.send(7, { Break: 5 }, 10)

  // Then
  assert.deepEqual([tab.asked[0], tab.went], ['POST act [7,{"Break":5},10]', ['/secret/open']])
})

test('stays_as_it_is_when_a_press_cant_be_read', async () => {
  // Given
  const tab = await open((request) => (request === 'POST act' ? failed(400) : undefined))

  // When
  await tab.send(7, 'Stop')

  // Then
  const sent = tab.asked.filter((request) => !request.startsWith('GET'))
  assert.deepEqual([sent, tab.drawn], [['POST act [7,"Stop",null]'], ['first']])
})
