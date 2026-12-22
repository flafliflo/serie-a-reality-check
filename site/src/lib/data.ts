import raw from '../data/app.json'

export type Venue = 'home' | 'away'
export interface Team { id: string; name: string; colors: string[] }
export interface Match { id: string; matchday: number; date: string; home: string; away: string; homeGoals: number | null; awayGoals: number | null; goals: Goal[] }
export interface Goal { side: Venue; minute: string; player: string; kind: 'g' | 'p' | 'o' }
export type TransferKind = 'permanent' | 'bought' | 'loan' | 'loanOption' | 'loanObligation' | 'free' | 'released' | 'other'
export interface Transfer { team: string; direction: 'in' | 'out'; window: string; position: string; name: string; club: string | null; kind: TransferKind; fee: number | null; player: string | null }
export interface Career { born: string | null; clubs: { years: string; now: boolean; club: string; loan: boolean; apps: number | null; goals: number | null; conceded: number | null }[] }
export interface TeamForecast { expPoints: number; p10: number; p50: number; p90: number; expRank: number; positions: number[]; title: number; top4: number; relegation: number }
export type Metric = 'title' | 'top4' | 'relegation'
export interface Performance {
  played: number; points: number; expectedPoints: number; diff: number; tailProbability: number
  preseasonRank: number; currentRank: number; byMatchday: { matchday: number; points: number; expectedPoints: number }[]
}
export interface Fixture { id: string; pHome: number; pDraw: number; pAway: number; expHome: number; expAway: number; topScores: number[][] }
export interface Pair { expHome: number; expAway: number; pHome: number; pDraw: number; pAway: number; csHome: number; csAway: number }
export interface Projection {
  unavailable?: string; basis?: string; confidence?: 'high' | 'medium' | 'low'
  preseasonRate?: number; currentRate?: number; rateLow?: number; rateHigh?: number; shape?: number
  expectedGoals?: number; diff?: number; tailProbability?: number; teamMeanLambda?: number
}
export interface Player {
  id: string; name: string; team: string; position: string | null; left: boolean; apps: number | null; goals: number | null
  conceded: number | null; yellow: number | null; lastSeason: { competition: string; apps: number; goals: number } | null
  projection: Projection; against: Record<string, number>
}
type Scores = Record<'dc' | 'elo' | 'base', { logLoss: number; rps: number; brier: number }>
interface AppData {
  season: string; updated: string; teams: Team[]; matches: Match[]; players: Player[]; transfers: Transfer[]
  forecast: {
    basedOnMatches: number; matchday: number
    preseason: { cutoff: string; teams: Record<string, TeamForecast> }
    current: { teams: Record<string, TeamForecast> }
    snapshots: { matchday: number; teams: Record<string, Record<Metric | 'expPoints', number>> }[]
    performance: Record<string, Performance>
    fixtures: Fixture[]
    matchups: Record<string, Record<string, Pair>>
  }
  backtest: {
    evaluation: Record<string, { matches: number; scores: Scores }>
    preseason: Record<string, { dc: { maeBounds: number[] }; baseline: { maeBounds: number[] } }>
    playerCheck: { players: number; preseasonBetter: boolean }
  }
}

export const data = raw as unknown as AppData
export const { forecast, players, teams, matches, transfers } = data
export const LATEST = forecast.matchday
export const teamById = Object.fromEntries(teams.map((t) => [t.id, t])) as Record<string, Team>
export const playerById = Object.fromEntries(players.map((p) => [p.id, p])) as Record<string, Player>
export const matchById = Object.fromEntries(matches.map((m) => [m.id, m])) as Record<string, Match>
export const fixtureById = Object.fromEntries(forecast.fixtures.map((f) => [f.id, f])) as Record<string, Fixture>

export interface Row { id: string; played: number; points: number; gf: number; ga: number }

/** League table after a matchday, ordered by points, goal difference, goals scored. */
export function tableAt(matchday: number, source: Match[] = matches, ids: string[] = teams.map((t) => t.id)): Row[] {
  const rows = Object.fromEntries(ids.map((id) => [id, { id, played: 0, points: 0, gf: 0, ga: 0 }])) as Record<string, Row>
  for (const m of source) {
    if (m.matchday > matchday || m.homeGoals === null || m.awayGoals === null) continue
    for (const [id, f, a] of [[m.home, m.homeGoals, m.awayGoals], [m.away, m.awayGoals, m.homeGoals]] as const) {
      const r = rows[id]
      r.played++
      r.gf += f
      r.ga += a
      r.points += f > a ? 3 : f === a ? 1 : 0
    }
  }
  return Object.values(rows).sort((x, y) =>
    y.points - x.points || y.gf - y.ga - (x.gf - x.ga) || y.gf - x.gf || teamById[x.id]?.name.localeCompare(teamById[y.id]?.name))
}

export const table = tableAt(LATEST)
export const rankNow = Object.fromEntries(table.map((r, i) => [r.id, i + 1])) as Record<string, number>
export const predictedOrder = teams.map((t) => t.id).sort((a, b) => forecast.performance[a].preseasonRank - forecast.performance[b].preseasonRank)

/** Points minus the points predicted for the same games, after a matchday. */
export function diffAt(team: string, matchday: number): number {
  const played = matches.filter((m) => m.matchday <= matchday && m.homeGoals !== null && (m.home === team || m.away === team)).length
  const entry = forecast.performance[team].byMatchday[played - 1]
  return entry ? entry.points - entry.expectedPoints : 0
}

export function nextFixture(team: string): Match | undefined {
  return matches
    .filter((m) => m.homeGoals === null && (m.home === team || m.away === team))
    .sort((a, b) => a.date.localeCompare(b.date))[0]
}

export const goalPlayers = players.filter((p) => p.projection?.diff !== undefined)
