import { useCallback, useEffect, useRef, useState } from 'react'
import { diffAt, LATEST, predictedOrder, tableAt, teams } from '../lib/data'
import { tone } from '../lib/format'
import { tr } from '../lib/i18n'
import { easeInOut } from '../lib/motion'
import { calm } from '../lib/router'
import { ClubLink, Diff } from './parts'

const ROW = 30
const HEIGHT = ROW * 20
const SECONDS = 6.5

// Rank, points and difference of every club after each matchday; 0 is the August order.
const steps = Array.from({ length: LATEST + 1 }, (_, k) => {
  const rows = k === 0 ? predictedOrder.map((id) => ({ id, points: 0 })) : tableAt(k)
  return Object.fromEntries(rows.map((r, i) => [r.id, { rank: i, points: r.points, diff: k ? diffAt(r.id, k) : 0 }]))
})
const start = Object.fromEntries(predictedOrder.map((id, i) => [id, i]))
const finalOrder = teams.map((t) => t.id).sort((a, b) => steps[LATEST][a].rank - steps[LATEST][b].rank)

const rankAt = (id: string, t: number) => {
  const k = Math.min(LATEST, Math.floor(t))
  const next = Math.min(LATEST, k + 1)
  return steps[k][id].rank + (steps[next][id].rank - steps[k][id].rank) * easeInOut(t - k)
}
const ribbon = (id: string, t: number) => {
  const a = start[id] * ROW + ROW / 2
  const b = rankAt(id, t) * ROW + ROW / 2
  return `M0 ${a}C45 ${a} 55 ${b} 100 ${b}`
}

function shouldAutoplay() {
  if (calm() || LATEST < 2) return false
  try {
    if (sessionStorage.getItem('replayed')) return false
    sessionStorage.setItem('replayed', '1')
  } catch { /* private mode: play it */ }
  return true
}

export function Replay() {
  const [auto] = useState(shouldAutoplay)
  const [matchday, setMatchday] = useState(auto ? 0 : LATEST)
  const [playing, setPlaying] = useState(false)
  const [hot, setHot] = useState<string | null>(null)
  const time = useRef(auto ? 0 : LATEST)
  const frame = useRef(0)
  const rows = useRef<Record<string, HTMLLIElement | null>>({})
  const paths = useRef<Record<string, SVGPathElement | null>>({})

  const draw = useCallback((t: number) => {
    time.current = t
    for (const { id } of teams) {
      const row = rows.current[id]
      if (row) row.style.transform = `translateY(${rankAt(id, t) * ROW}px)`
      paths.current[id]?.setAttribute('d', ribbon(id, t))
    }
    setMatchday(Math.round(t))
  }, [])

  /** Travel to a matchday. Speed is in matchdays per second. */
  const travel = useCallback((to: number, speed: number, done?: () => void) => {
    cancelAnimationFrame(frame.current)
    if (calm()) {
      draw(to)
      done?.()
      return
    }
    let last = performance.now()
    frame.current = requestAnimationFrame(function tick(now) {
      const move = (Math.max(0, Math.min(now - last, 60)) / 1000) * speed
      last = now
      const left = to - time.current
      if (Math.abs(left) <= move) {
        draw(to)
        done?.()
        return
      }
      draw(time.current + Math.sign(left) * move)
      frame.current = requestAnimationFrame(tick)
    })
  }, [draw])

  const play = useCallback(() => {
    if (time.current >= LATEST) draw(0)
    setPlaying(true)
    travel(LATEST, LATEST / SECONDS, () => setPlaying(false))
  }, [draw, travel])

  useEffect(() => {
    if (!auto) return
    const wait = setTimeout(play, 700)
    return () => clearTimeout(wait)
  }, [auto, play])
  useEffect(() => () => cancelAnimationFrame(frame.current), [])

  const seek = (k: number) => {
    setPlaying(false)
    travel(k, Math.max(8, Math.abs(k - time.current) * 4))
  }
  const point = (id: string | null) => ({ onPointerEnter: () => setHot(id), onPointerLeave: () => setHot(null), onFocus: () => setHot(id), onBlur: () => setHot(null) })
  const state = (id: string) => (hot ? (hot === id ? 'hot' : 'cold') : undefined)

  return (
    <div className="replay">
      <div className="replay-heads">
        <h2>{tr('Predicted in August', 'Prognose im August', 'Previsione di agosto')}</h2>
        <h2>{matchday === 0 ? tr('Before kick-off', 'Vor dem Start', 'Prima del via') : matchday === LATEST ? tr('Table now', 'Tabelle jetzt', 'Classifica attuale') : tr(`After matchday ${matchday}`, `Nach dem ${matchday}. Spieltag`, `Dopo la ${matchday}ª giornata`)}</h2>
        <div className="replay-cols" aria-hidden="true"><span>{tr('Points', 'Punkte', 'Punti')}</span><span title={tr('Points compared with the prediction for the same games', 'Punkte im Vergleich zur Prognose für dieselben Spiele', 'Punti rispetto alla previsione per le stesse partite')}>{tr('vs predicted', 'zur Prognose', 'vs previsti')}</span></div>
      </div>
      <div className="replay-body" style={{ height: HEIGHT }}>
        <ol className="predicted">
          {predictedOrder.map((id, i) => (
            <li key={id} data-state={state(id)} style={{ height: ROW }} {...point(id)}><span className="pos">{i + 1}</span><ClubLink team={id} short /></li>
          ))}
        </ol>
        <svg viewBox={`0 0 100 ${HEIGHT}`} style={{ height: HEIGHT }} preserveAspectRatio="none" aria-hidden="true">
          {[...teams].sort((a, b) => Math.abs(steps[LATEST][a.id].diff) - Math.abs(steps[LATEST][b.id].diff)).map(({ id }) => (
            <path key={id} ref={(el) => { paths.current[id] = el }} d={ribbon(id, auto ? 0 : LATEST)} className={tone(steps[matchday][id].diff, 1)} data-state={state(id)} {...point(id)} />
          ))}
        </svg>
        <ol className="actual">
          {finalOrder.map((id) => {
            const s = steps[matchday][id]
            return (
              <li key={id} ref={(el) => { rows.current[id] = el }} data-state={state(id)} style={{ height: ROW, transform: `translateY(${(auto ? start[id] : steps[LATEST][id].rank) * ROW}px)` }} {...point(id)}>
                <span className="pos">{s.rank + 1}</span><ClubLink team={id} /><b>{s.points}</b><Diff value={s.diff} />
              </li>
            )
          })}
        </ol>
      </div>
      <div className="replay-controls">
        <button type="button" className="primary" onClick={() => {
          if (playing) { cancelAnimationFrame(frame.current); setPlaying(false) } else play()
        }}>{playing ? tr('Pause', 'Pause', 'Pausa') : matchday > 0 && matchday < LATEST ? tr('Continue', 'Weiter', 'Continua') : tr('Replay the season', 'Saison abspielen', 'Rivivi la stagione')}</button>
        <input type="range" min={0} max={LATEST} step={1} value={matchday} aria-label={tr('Matchday', 'Spieltag', 'Giornata')} aria-valuetext={matchday === 0 ? tr('Before the season', 'Vor der Saison', 'Prima della stagione') : tr(`Matchday ${matchday}`, `${matchday}. Spieltag`, `${matchday}ª giornata`)} onChange={(e) => seek(Number(e.target.value))} />
        <output>{matchday === 0 ? tr('August', 'August', 'Agosto') : tr(`Matchday ${matchday}`, `${matchday}. Spieltag`, `${matchday}ª giornata`)}</output>
      </div>
    </div>
  )
}
