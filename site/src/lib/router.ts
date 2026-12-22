import { useEffect, useState } from 'react'
import { flushSync } from 'react-dom'
import type { Venue } from './data'

export type Page = 'season' | 'forecast' | 'players' | 'matchup' | 'method' | 'team' | 'player' | 'match' | 'transfers' | 'missing'
export interface Route { page: Page; args: string[] }

export function parse(hash: string): Route {
  let parts: string[]
  try {
    parts = hash.replace(/^#?\/?/, '').split('/').filter(Boolean).map(decodeURIComponent)
  } catch {
    return { page: 'missing', args: [] }
  }
  const [page = 'season', ...args] = parts
  return ['season', 'forecast', 'players', 'matchup', 'method', 'team', 'player', 'match', 'transfers'].includes(page) ? { page: page as Page, args } : { page: 'missing', args: [] }
}

export const href = (...parts: string[]) => '#/' + parts.map(encodeURIComponent).join('/')
export const matchupHref = (player: string, opponent?: string, venue: Venue = 'home') =>
  opponent ? href('matchup', player, opponent, venue) : href('matchup', player)
export const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches

export function useRoute(): Route {
  const [route, setRoute] = useState(() => parse(location.hash))
  useEffect(() => {
    let current = parse(location.hash)
    const change = () => {
      const next = parse(location.hash)
      const newPage = next.page !== current.page || (['team', 'player', 'match'].includes(next.page) && next.args[0] !== current.args[0])
      current = next
      const apply = () => {
        flushSync(() => setRoute(next))
        if (newPage) {
          scrollTo(0, 0)
          document.querySelector<HTMLElement>('h1')?.focus({ preventScroll: true })
        }
      }
      if (newPage && document.startViewTransition && !calm()) document.startViewTransition(apply).ready.catch(() => { /* skipped, for example by a resize; the page still changes */ })
      else apply()
    }
    addEventListener('hashchange', change)
    return () => removeEventListener('hashchange', change)
  }, [])
  return route
}
