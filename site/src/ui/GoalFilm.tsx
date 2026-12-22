import { useEffect, useMemo, useState } from 'react'
import { scorerOf, timeline, type TimedGoal } from '../lib/analysis'
import { teamById } from '../lib/data'
import { tr } from '../lib/i18n'
import { calm } from '../lib/router'
import { useTip } from './parts'

// Where a move starts and where the shot is taken, by the scorer's position. The pitch is 100 x 64, attacking right.
const SPOTS: Record<string, [number, number]> = { FW: [90, 32], MF: [80, 32], DF: [92, 30] }
const noise = (seed: string, k: number) => {
  let h = 2166136261 ^ k
  for (const c of seed) h = Math.imul(h ^ c.charCodeAt(0), 16777619)
  return ((h >>> 0) % 1000) / 1000
}

/** A schematic move. Only the scorer's position, the side and penalties are real. */
function route(g: TimedGoal, role: string | null | undefined): [number, number][] {
  const id = g.match.id + g.minute
  const end: [number, number] = [99, 29 + noise(id, 4) * 6]
  const points: [number, number][] = g.kind === 'p' ? [[89, 32], end] : (() => {
    const [x, y] = SPOTS[role ?? 'FW'] ?? SPOTS.FW
    const wide = noise(id, 1) < 0.5 ? 9 : 55
    return [[48 + noise(id, 2) * 10, 32 + (noise(id, 3) - 0.5) * 26], [role === 'DF' ? 98 : 72 + noise(id, 5) * 14, wide], [x - noise(id, 6) * 4, y + (noise(id, 7) - 0.5) * 16], end]
  })()
  return g.ours ? points : points.map(([x, y]) => [100 - x, 64 - y])
}

export function GoalFilm({ team }: { team: string }) {
  const goals = useMemo(() => timeline(team).sort((a, b) => a.match.matchday - b.match.matchday), [team])
  const [at, setAt] = useState(goals.length - 1)
  const [playing, setPlaying] = useState(false)
  const tip = useTip()
  useEffect(() => {
    if (!playing) return
    const wait = setTimeout(() => (at >= goals.length - 1 ? setPlaying(false) : setAt(at + 1)), calm() ? 1600 : 1900)
    return () => clearTimeout(wait)
  }, [playing, at, goals.length])
  const goal = goals[at]
  if (!goal) return null
  const opponent = goal.match.home === team ? goal.match.away : goal.match.home
  const points = route(goal, scorerOf(goal.ours ? team : opponent, goal)?.position)
  const path = points.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('')
  const suffix = goal.kind === 'p' ? tr(' (penalty)', ' (Elfmeter)', ' (rigore)') : goal.kind === 'o' ? tr(' (own goal)', ' (Eigentor)', ' (autogol)') : ''
  const heading = (g: TimedGoal) => `${g.minute}′ ${g.player}`
  return (
    <div className="film">
      <svg viewBox="0 0 100 64" role="img" aria-label={`${heading(goal)}${suffix}`}>
        <rect className="lawn" width="100" height="64" rx="1" />
        <path className="chalk" d="M1 1H99V63H1ZM50 1V63M99 13H83V51H99M99 23H94V41H99M1 13H17V51H1M1 23H6V41H1" /><circle className="chalk" cx="50" cy="32" r="9" />
        <g key={at} className={goal.ours ? 'above' : 'below'}>
          <path className="move" d={path} pathLength={1} />
          {points.slice(0, -1).map(([x, y], i) => <circle key={i} className="man" cx={x} cy={y} r="1.9" style={{ animationDelay: `${i * 330}ms` }} />)}
          <circle className="ball" r="1.3" style={{ offsetPath: `path('${path}')` }} />
        </g>
      </svg>
      <p className="film-text" aria-live={playing ? 'off' : 'polite'}>
        <strong>{heading(goal)}{suffix}</strong>
        <span>{tr(`Matchday ${goal.match.matchday}`, `${goal.match.matchday}. Spieltag`, `${goal.match.matchday}ª giornata`)}, {goal.match.home === team ? tr('home to', 'zu Hause gegen', 'in casa contro') : tr('away at', 'auswärts gegen', 'in trasferta contro')} {teamById[opponent].name}, {tr('now', 'jetzt', 'ora')} {goal.us}{'\u2013'}{goal.them}</span>
      </p>
      <div className="replay-controls">
        <button type="button" className="primary" onClick={() => {
          if (playing) return setPlaying(false)
          if (at >= goals.length - 1) setAt(0)
          setPlaying(true)
        }}>{playing ? tr('Pause', 'Pause', 'Pausa') : tr('Play all goals', 'Alle Tore abspielen', 'Guarda tutti i gol')}</button>
        <input type="range" min={0} max={goals.length - 1} value={at} aria-label={tr('Goal', 'Tor', 'Gol')} aria-valuetext={heading(goal)} onChange={(e) => { setPlaying(false); setAt(Number(e.target.value)) }} />
        <output>{at + 1} / {goals.length}</output>
      </div>
      <div className="minutes" role="img" aria-label={tr('Goals by minute', 'Tore nach Minute', 'Gol per minuto')}>
        {[true, false].map((ours) => (
          <div key={String(ours)} className={ours ? 'above' : 'below'}>
            {goals.map((g, i) => g.ours === ours && <i key={i} data-now={i === at || undefined} style={{ left: `${(Math.min(90, g.base) / 90) * 100}%` }} onClick={() => { setPlaying(false); setAt(i) }} {...tip(<><strong>{heading(g)}</strong><span>{g.match.home}{'\u2013'}{g.match.away}</span></>)} />)}
          </div>
        ))}
        <p aria-hidden="true">{[0, 15, 30, 45, 60, 75, 90].map((m) => <span key={m}>{m}</span>)}</p>
      </div>
      <p className="legend"><span className="above"><i />{tr('Scored', 'Erzielt', 'Segnati')}</span><span className="below"><i />{tr('Conceded', 'Kassiert', 'Subiti')}</span></p>
      <p className="note">{tr(
        'Scorer, minute, score and penalties are real. The path of the ball is a schematic drawing based on the scorer’s position, not a copy of the actual move.',
        'Torschütze, Minute, Spielstand und Elfmeter sind echt. Der Weg des Balls ist schematisch nach der Position des Schützen gezeichnet und zeigt nicht den wirklichen Spielzug.',
        'Marcatore, minuto, punteggio e rigori sono reali. Il percorso della palla è schematico, in base al ruolo del marcatore, e non riproduce l’azione vera.',
      )}</p>
    </div>
  )
}

/** Goals for and against by quarter hour. */
export function Quarters({ scored, conceded }: { scored: number[]; conceded: number[] }) {
  const top = Math.max(1, ...scored, ...conceded)
  return (
    <div className="quarters">
      {scored.map((n, q) => (
        <div key={q}>
          <span className="pair"><span><b>{n}</b><i className="above" style={{ height: `${(n / top) * 100}px` }} /></span><span><b>{conceded[q]}</b><i className="below" style={{ height: `${(conceded[q] / top) * 100}px` }} /></span></span>
          <small>{q * 15 + 1}{'\u2013'}{q * 15 + 15}</small>
        </div>
      ))}
    </div>
  )
}
