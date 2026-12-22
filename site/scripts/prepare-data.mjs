// Trims the pipeline output to what the site shows and writes one file for the build.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'

const read = (name) => JSON.parse(readFileSync(new URL(`../../data/${name}.json`, import.meta.url), 'utf8'))
const [season, players, forecast, projections, backtest, extras] = ['season', 'players', 'forecast', 'projections', 'backtest', 'extras'].map(read)
const KINDS = { goal: 'g', penalty: 'p', ownGoal: 'o' }
const plain = (name) => name.replace(/\s+\([^()]*\)$/, '')

const out = {
  season: season.season,
  updated: season.generatedAt,
  teams: season.teams.map(({ id, name, colors }) => ({ id, name, colors })),
  matches: season.matches.map((m) => ({
    id: m.id, matchday: m.matchday, date: m.date, home: m.home, away: m.away, homeGoals: m.homeGoals, awayGoals: m.awayGoals,
    goals: ['home', 'away'].flatMap((side) => (m.scorers?.[side] ?? []).map((g) => ({ side, minute: g.minute, player: plain(g.player), kind: KINDS[g.kind] }))),
  })),
  players: players.players.map((p) => ({
    id: p.id, name: p.name, team: p.teamId, position: p.position, left: p.leftClub, apps: p.apps, goals: p.goals,
    conceded: p.conceded, yellow: p.yellow, lastSeason: p.lastSeason, projection: projections.players[p.id],
    against: projections.headToHead[p.id] ?? {},
  })),
  forecast,
  transfers: extras.transfers.filter((t) => t.kind !== 'loanEnd'),
  backtest: {
    evaluation: Object.fromEntries(Object.entries(backtest.evaluation).map(([year, e]) => [year, { matches: e.matches, scores: e.scores }])),
    preseason: backtest.preseason,
    playerCheck: backtest.playerCheck,
  },
}
if (out.teams.length !== 20 || out.matches.length !== 380) throw new Error('Incomplete season data')
const dir = new URL('../src/data/', import.meta.url)
mkdirSync(dir, { recursive: true })
writeFileSync(new URL('app.json', dir), JSON.stringify(out))
writeFileSync(new URL('careers.json', dir), JSON.stringify(extras.careers))
