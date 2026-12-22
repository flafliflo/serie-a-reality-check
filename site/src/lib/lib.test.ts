import { expect, test } from 'vitest'
import { data, forecast, goalPlayers, LATEST, players, table, tableAt, type Match } from './data'
import { day, num, oneIn, ordinal, percent, place, signed } from './format'
import { article, setLang } from './i18n'
import { bestEleven, impact, profile, METRICS, newcomers, timeline } from './analysis'
import { goalChances, matchup } from './model'
import { parse } from './router'

test('goal chances follow the documented worked example and sum to one', () => {
  const c = goalChances((0.2 * 1.8) / 1.5, 4)
  expect(1 - c[0]).toBeCloseTo(0.2079063368, 9)
  expect(c.reduce((a, b) => a + b)).toBeCloseTo(1, 12)
})
test('table orders by points, then goal difference, and ignores unplayed games', () => {
  const m = (home: string, away: string, h: number | null, a: number | null, matchday = 1): Match => ({ id: `${home}-${away}`, home, away, homeGoals: h, awayGoals: a, matchday, date: '', goals: [] })
  const rows = tableAt(1, [m('INT', 'MIL', 3, 0), m('LAZ', 'ROM', 1, 0), m('MIL', 'INT', null, null), m('ROM', 'LAZ', 9, 0, 2)], ['MIL', 'LAZ', 'INT', 'ROM'])
  expect(rows.map((r) => r.id)).toEqual(['INT', 'LAZ', 'ROM', 'MIL'])
  expect(rows[0]).toMatchObject({ played: 1, points: 3, gf: 3, ga: 0 })
})
test('real table agrees with the model output', () => {
  for (const r of table) expect(forecast.performance[r.id]).toMatchObject({ points: r.points, played: r.played })
  expect(LATEST).toBeGreaterThan(0)
})
test('every player has a valid result against every opponent, home and away', () => {
  for (const p of players) for (const t of data.teams) for (const v of ['home', 'away'] as const) {
    if (t.id === p.team) continue
    const m = matchup(forecast.matchups, p, t.id, v)
    expect(m.chance).toBeGreaterThanOrEqual(0)
    expect(m.chance).toBeLessThan(1)
    if (m.kind === 'goals') expect(m.low <= m.high).toBe(true)
  }
  expect(goalPlayers.length).toBeGreaterThan(400)
})
test('home and away use the right side of the fixture', () => {
  const p = goalPlayers.find((x) => x.team === 'ROM')!
  const m = matchup(forecast.matchups, p, 'JUV', 'away')
  expect(m.view.scored).toBe(forecast.matchups.JUV.ROM.expAway)
  expect(m.view.cleanSheet).toBe(forecast.matchups.JUV.ROM.csAway)
})
test('formatting', () => {
  setLang('en')
  expect([1, 2, 3, 4, 11, 12, 13, 20].map(ordinal)).toEqual(['1st', '2nd', '3rd', '4th', '11th', '12th', '13th', '20th'])
  expect([0, 0.004, 0.5, 0.999].map(percent)).toEqual(['<1%', '<1%', '50%', '>99%'])
  expect([signed(3.2), signed(-3.2, 1), signed(-0.2)]).toEqual(['+3', '\u22123.2', '0'])
  expect(oneIn(0.0007)).toBe('about 1 in 1,400')
})
test('German and Italian formatting', () => {
  setLang('de')
  expect([ordinal(8), place(1), num(2.25, 1), signed(-10.4, 1), oneIn(0.0007), day('2027-01-02')]).toEqual(['8.', 'auf Platz 1', '2,3', '\u221210,4', 'etwa 1 von 1.400', '2. Januar'])
  setLang('it')
  expect([ordinal(8), place(1), place(17), num(17.4, 1), oneIn(0.0007), day('2027-01-02')]).toEqual(['8ª', 'in testa', 'in 17ª posizione', '17,4', 'circa 1 su 1.400', '2 gennaio'])
  expect([article('LAZ', 'Lazio', true), article('INT', 'Inter'), article('MIL', 'Milan')]).toEqual(['La Lazio', 'l\u2019Inter', 'il Milan'])
  setLang('en')
})
test('routes', () => {
  expect(parse('#/matchup/ROM%3ADonyell_Malen/JUV/away')).toEqual({ page: 'matchup', args: ['ROM:Donyell_Malen', 'JUV', 'away'] })
  expect(parse('').page).toBe('season')
  expect(parse('#/%E0%A4%A').page).toBe('missing')
  expect(parse('#/nope').page).toBe('missing')
})
test('timeline keeps goal order and the running score', () => {
  const m: Match = { id: 'A-B', home: 'ROM', away: 'LAZ', homeGoals: 1, awayGoals: 2, matchday: 1, date: '', goals: [
    { side: 'home', minute: '45+2', player: 'x', kind: 'g' }, { side: 'away', minute: '46', player: 'y', kind: 'g' }, { side: 'away', minute: '9', player: 'z', kind: 'p' },
  ] }
  expect(timeline('ROM', [m]).map((g) => [g.minute, g.ours, g.us, g.them])).toEqual([['9', false, 0, 1], ['45+2', true, 1, 1], ['46', false, 1, 2]])
})
test('profiles agree with the table and league goals balance', () => {
  let [f, a] = [0, 0]
  for (const r of table) {
    const p = profile(r.id)
    expect([Math.round(p.scored * p.games), Math.round(p.conceded * p.games), p.games]).toEqual([r.gf, r.ga, r.played])
    expect(p.scoredBy.reduce((x, y) => x + y)).toBe(r.gf)
    f += r.gf
    a += r.ga
  }
  expect(f).toBe(a)
  expect(Object.keys(METRICS).length).toBe(10)
})
test('every club has a valid eleven of its own current players', () => {
  for (const t of data.teams) {
    const e = bestEleven(t.id)!
    const all = e.lines.flat()
    expect(new Set(all.map((p) => p.id)).size).toBe(11)
    expect(all.every((p) => p.team === t.id && !p.left)).toBe(true)
  }
})
test('newcomers belong to the club that signed them', () => {
  expect(newcomers.length).toBeGreaterThan(150)
  for (const n of newcomers) {
    expect(n.player.team).toBe(n.move.team)
    expect(impact(n)).toBeTruthy()
  }
})
