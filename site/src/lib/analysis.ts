import { forecast, matches, players, teams, transfers, type Goal, type Match, type Player, type Transfer } from './data'
import { typicalChance } from './model'

export interface TimedGoal extends Goal { base: number; extra: number; ours: boolean; us: number; them: number; match: Match }

const played = matches.filter((m) => m.homeGoals !== null)
const mean = (v: number[]) => (v.length ? v.reduce((a, b) => a + b, 0) / v.length : 0)
const clock = (minute: string) => {
  const [base, extra = '0'] = minute.split('+')
  return { base: Number(base), extra: Number(extra) }
}

/** Every goal in a club's league games in order, with the running score from its side. */
export function timeline(team: string, source: Match[] = played): TimedGoal[] {
  return source.filter((m) => m.home === team || m.away === team).flatMap((match) => {
    let us = 0
    let them = 0
    return match.goals
      .map((g) => ({ ...g, ...clock(g.minute) }))
      .sort((a, b) => a.base - b.base || a.extra - b.extra)
      .map((g) => {
        const ours = (match.home === team) === (g.side === 'home')
        if (ours) us++
        else them++
        return { ...g, ours, us, them, match }
      })
  })
}

/** Quarter hours 0 to 5. Added time belongs to the half it ends. */
export const quarter = (g: { base: number }) => Math.min(5, Math.floor((g.base - 1) / 15))
const byName = new Map(players.map((p) => [`${p.team}:${p.name}`, p]))
export const scorerOf = (team: string, g: Goal) => (g.kind === 'o' ? undefined : byName.get(`${team}:${g.player}`))

export interface Profile {
  games: number; scored: number; conceded: number; late: number; early: number; dropped: number; behind: number | null
  star: number; starName: string; homePoints: number; awayPoints: number; support: number
  scoredBy: number[]; concededBy: number[]; roles: { FW: number; MF: number; DF: number; other: number }
}

export function profile(team: string): Profile {
  const own = played.filter((m) => m.home === team || m.away === team)
  const goals = timeline(team)
  const pointsOf = (m: Match) => {
    const [f, a] = m.home === team ? [m.homeGoals!, m.awayGoals!] : [m.awayGoals!, m.homeGoals!]
    return f > a ? 3 : f === a ? 1 : 0
  }
  const ours = goals.filter((g) => g.ours)
  const theirs = goals.filter((g) => !g.ours)
  const byScorer = new Map<string, number>()
  const roles = { FW: 0, MF: 0, DF: 0, other: 0 }
  for (const g of ours) {
    if (g.kind !== 'o') byScorer.set(g.player, (byScorer.get(g.player) ?? 0) + 1)
    const role = scorerOf(team, g)?.position
    roles[role === 'FW' || role === 'MF' || role === 'DF' ? role : 'other']++
  }
  const [starName, starGoals] = [...byScorer].sort((a, b) => b[1] - a[1])[0] ?? ['', 0]
  const fellBehind = own.filter((m) => goals.find((g) => g.match === m)?.ours === false)
  const led = own.filter((m) => goals.some((g) => g.match === m && g.us > g.them))
  const count = (list: TimedGoal[]) => Array.from({ length: 6 }, (_, q) => list.filter((g) => quarter(g) === q).length)
  const n = own.length || 1
  return {
    games: own.length, scored: ours.length / n, conceded: theirs.length / n,
    late: theirs.filter((g) => g.base > 75).length / n, early: theirs.filter((g) => g.base <= 30).length / n,
    dropped: led.reduce((s, m) => s + 3 - pointsOf(m), 0) / n,
    behind: fellBehind.length ? mean(fellBehind.map(pointsOf)) : null,
    star: ours.length ? starGoals / ours.length : 0, starName,
    homePoints: mean(own.filter((m) => m.home === team).map(pointsOf)), awayPoints: mean(own.filter((m) => m.away === team).map(pointsOf)),
    support: (roles.MF + roles.DF) / n,
    scoredBy: count(ours), concededBy: count(theirs), roles,
  }
}

export const profiles = Object.fromEntries(teams.map((t) => [t.id, profile(t.id)])) as Record<string, Profile>

export type MetricId = 'scored' | 'conceded' | 'late' | 'early' | 'dropped' | 'behind' | 'star' | 'homePoints' | 'awayPoints' | 'support'
/** Whether a high value is good (+1) or bad (-1). */
export const METRICS: Record<MetricId, 1 | -1> = {
  scored: 1, conceded: -1, late: -1, early: -1, dropped: -1, behind: 1, star: -1, homePoints: 1, awayPoints: 1, support: 1,
}
export interface Finding { id: MetricId; value: number; league: number; rank: number; score: number }

/** Each measure compared with the league, best first. A score is in standard deviations; positive is good. */
export function findings(team: string): Finding[] {
  return (Object.keys(METRICS) as MetricId[]).flatMap((id) => {
    const value = profiles[team][id]
    if (value === null) return []
    const all = Object.values(profiles).flatMap((p) => (p[id] === null ? [] : [p[id] as number]))
    const league = mean(all)
    const spread = Math.sqrt(mean(all.map((v) => (v - league) ** 2)))
    const good = METRICS[id]
    return [{ id, value, league, rank: 1 + all.filter((v) => (v - value) * good > 0).length, score: spread ? ((value - league) / spread) * good : 0 }]
  }).sort((a, b) => b.score - a.score)
}
export const weaknesses = (team: string) => findings(team).filter((f) => f.score < -0.5).reverse().slice(0, 3)
export const strengths = (team: string) => findings(team).filter((f) => f.score > 0.5).slice(0, 3)

/** Scorers from clubs expected to finish lower. Numbers only: price and willingness are unknown. */
export function targets(team: string, roles: string[]): Player[] {
  const rank = forecast.current.teams
  return players
    .filter((p) => !p.left && p.team !== team && roles.includes(p.position ?? '') && (p.apps ?? 0) >= 8 && rank[p.team].expRank > rank[team].expRank)
    .sort((a, b) => typicalChance(b.projection) - typicalChance(a.projection)).slice(0, 3)
}

const ALL_SHAPES = [3, 4, 5].flatMap((d) => [2, 3, 4, 5].flatMap((m) => [1, 2, 3].map((f) => [d, m, f]))).filter(([d, m, f]) => d + m + f === 10)
export interface Eleven { shape: number[]; lines: Player[][]; games: number }

/** The most used eleven that forms a normal shape. Knows nothing about injuries, suspensions or tactics. */
export function bestEleven(team: string): Eleven | null {
  const squad = players.filter((p) => p.team === team && !p.left && (p.apps ?? 0) > 0)
  const role = (r: string) => squad.filter((p) => p.position === r).sort((a, b) => b.apps! - a.apps! || (b.goals ?? 0) - (a.goals ?? 0) || a.name.localeCompare(b.name))
  const [gk, df, mf, fw] = ['GK', 'DF', 'MF', 'FW'].map(role)
  const uses = (list: Player[], n: number) => list.slice(0, n).reduce((s, p) => s + p.apps!, 0)
  const [shape] = ALL_SHAPES.filter(([d, m, f]) => df.length >= d && mf.length >= m && fw.length >= f)
    .sort((a, b) => uses(df, b[0]) + uses(mf, b[1]) + uses(fw, b[2]) - uses(df, a[0]) - uses(mf, a[1]) - uses(fw, a[2]))
  if (!shape || !gk.length) return null
  return { shape, lines: [gk.slice(0, 1), df.slice(0, shape[0]), mf.slice(0, shape[1]), fw.slice(0, shape[2])], games: profiles[team].games }
}
/** Serie A bans a player after 5, 10, 14, 17 and 19 yellow cards. */
export const oneFromBan = (p: Player) => [4, 9, 13, 16, 18].includes(p.yellow ?? 0)

const squadById = new Map(players.map((p) => [p.id, p]))
export const newcomers = transfers.filter((t): t is Transfer & { player: string } => t.direction === 'in' && t.player !== null && squadById.has(t.player))
  .map((move) => ({ move, player: squadById.get(move.player)! }))
export type Newcomer = (typeof newcomers)[number]
export type Impact = 'hit' | 'regular' | 'rotation' | 'fringe' | 'behind'

/** A plain reading of a signing: goals against the prediction first, then how often he plays. */
export function impact({ player }: Newcomer): Impact {
  const share = (player.apps ?? 0) / Math.max(1, profiles[player.team].games)
  const diff = player.projection.diff ?? 0
  if (diff >= 2) return 'hit'
  if (diff <= -1.5) return 'behind'
  return share >= 0.7 ? 'regular' : share >= 0.3 ? 'rotation' : 'fringe'
}
