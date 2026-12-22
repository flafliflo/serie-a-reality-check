import type { Pair, Player, Projection, Venue } from './data'

type Matchups = Record<string, Record<string, Pair>>

/** Goals the team is expected to score and concede in this fixture. */
export function teamView(matchups: Matchups, team: string, opponent: string, venue: Venue) {
  const pair = venue === 'home' ? matchups[team][opponent] : matchups[opponent][team]
  return venue === 'home'
    ? { scored: pair.expHome, conceded: pair.expAway, cleanSheet: pair.csHome, win: pair.pHome, draw: pair.pDraw, loss: pair.pAway }
    : { scored: pair.expAway, conceded: pair.expHome, cleanSheet: pair.csAway, win: pair.pAway, draw: pair.pDraw, loss: pair.pHome }
}

/** Chance of scoring 0, 1, 2 and 3 or more, from a negative binomial with this mean and shape. */
export function goalChances(mean: number, shape: number): number[] {
  const step = mean / (shape + mean)
  const p0 = (1 + mean / shape) ** -shape
  const p1 = p0 * shape * step
  const p2 = (p1 * (shape + 1) * step) / 2
  return [p0, p1, p2, Math.max(0, 1 - p0 - p1 - p2)]
}

export const hasGoals = (p: Projection): p is Projection & Required<Pick<Projection, 'currentRate' | 'shape' | 'teamMeanLambda' | 'rateLow' | 'rateHigh'>> =>
  p?.currentRate !== undefined

export const isKeeper = (p: Player) => p.projection?.basis === 'goalkeeper'

export function matchup(matchups: Matchups, player: Player, opponent: string, venue: Venue) {
  const view = teamView(matchups, player.team, opponent, venue)
  if (isKeeper(player)) return { kind: 'keeper' as const, chance: view.cleanSheet, conceded: view.conceded, view }
  const p = player.projection
  if (!hasGoals(p)) return { kind: 'none' as const, chance: 0, view }
  const factor = view.scored / p.teamMeanLambda
  const mean = p.currentRate * factor
  const chances = goalChances(mean, p.shape)
  // Range: the same fixture at the low and high ends of the player's scoring rate.
  const at = (rate: number) => 1 - Math.exp(-rate * factor)
  return { kind: 'goals' as const, chance: 1 - chances[0], chances, mean, factor, low: at(p.rateLow), high: at(p.rateHigh), view }
}

/** Chance of scoring in an average game for the player's team. */
export const typicalChance = (p: Projection) => (hasGoals(p) ? 1 - goalChances(p.currentRate, p.shape)[0] : 0)
