import { useRef, useState } from 'react'
import { tr } from '../lib/i18n'
import { useWidth } from '../lib/motion'

export interface Series { id: string; name: string; values: number[]; look: 'strong' | 'dashed' | 'quiet' }

/** A round step that gives three to six gridlines. */
function niceStep(top: number) {
  const size = 10 ** Math.floor(Math.log10(top / 4))
  return size * ([1, 2, 5, 10].find((n) => top / (n * size) <= 5) ?? 10)
}

/** Lines over matchdays with a crosshair. Values start at matchday 0 (August). */
export function LineChart({ series, format, axis = format, label, height = 300 }: { series: Series[]; format: (n: number) => string; axis?: (n: number) => string; label: string; height?: number }) {
  const box = useRef<HTMLDivElement>(null)
  const width = useWidth(box)
  const [at, setAt] = useState<number | null>(null)
  const count = series[0].values.length
  const named = series.filter((s) => s.look !== 'quiet')
  const pad = { l: 44, r: width < 520 ? 84 : 116, t: 14, b: 28 }
  const peak = Math.max(0.02, ...series.flatMap((s) => s.values))
  const step = niceStep(peak)
  const lines = Math.ceil(peak / step)
  const top = lines * step
  const x = (i: number) => pad.l + (i / Math.max(1, count - 1)) * (width - pad.l - pad.r)
  const y = (v: number) => height - pad.b - (v / top) * (height - pad.t - pad.b)
  const line = (v: number[]) => v.map((n, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(n).toFixed(1)}`).join('')

  // End labels: keep their order, push apart when closer than one line of text.
  const ends = named.map((s) => ({ s, y: y(s.values[count - 1]) })).sort((a, b) => a.y - b.y)
  for (let i = 1; i < ends.length; i++) ends[i].y = Math.max(ends[i].y, ends[i - 1].y + 17)
  const spill = ends.length ? ends[ends.length - 1].y - (height - pad.b) : 0
  if (spill > 0) for (const [i, e] of [...ends.entries()].reverse()) e.y = Math.min(e.y, height - pad.b - (ends.length - 1 - i) * 17)

  const ticks = Array.from({ length: lines + 1 }, (_, i) => i * step)
  const every = width < 520 ? 4 : 2
  const ranked = at === null ? [] : [...named].sort((a, b) => b.values[at] - a.values[at])
  const move = (clientX: number) => {
    const r = box.current!.getBoundingClientRect()
    const i = Math.round(((clientX - r.left - pad.l) / (width - pad.l - pad.r)) * (count - 1))
    setAt(Math.min(count - 1, Math.max(0, i)))
  }
  return (
    <div
      ref={box} className="line-chart" tabIndex={0} role="group" aria-label={`${label}. ${tr('Use the left and right arrow keys to read each matchday.', 'Mit den Pfeiltasten links und rechts liest du jeden Spieltag ab.', 'Usa le frecce sinistra e destra per leggere ogni giornata.')}`}
      onPointerMove={(e) => move(e.clientX)} onPointerDown={(e) => move(e.clientX)} onPointerLeave={() => setAt(null)} onBlur={() => setAt(null)}
      onKeyDown={(e) => {
        if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
        e.preventDefault()
        setAt((v) => Math.min(count - 1, Math.max(0, (v ?? count - 1) + (e.key === 'ArrowLeft' ? -1 : 1))))
      }}
    >
      <svg width={width} height={height} aria-hidden="true">
        {ticks.map((t) => (
          <g key={t}>
            <line className="grid" x1={pad.l} x2={width - pad.r} y1={y(t)} y2={y(t)} />
            <text className="axis" x={pad.l - 8} y={y(t) + 4} textAnchor="end">{axis(t)}</text>
          </g>
        ))}
        {Array.from({ length: count }, (_, i) => i).filter((i) => i % every === 0).map((i) => (
          <text key={i} className="axis" x={x(i)} y={height - 8} textAnchor={i === 0 ? 'start' : 'middle'}>{i === 0 ? tr('Aug', 'Aug.', 'Ago') : i}</text>
        ))}
        {series.map((s) => <path key={s.id} className={`line ${s.look}`} d={line(s.values)} />)}
        {at !== null && <line className="cross" x1={x(at)} x2={x(at)} y1={pad.t} y2={height - pad.b} />}
        {at !== null && named.map((s) => <circle key={s.id} className="dot" cx={x(at)} cy={y(s.values[at])} r={4} />)}
        {ends.map(({ s, y: ly }) => (
          <text key={s.id} className="end" x={width - pad.r + 10} y={ly + 4}>{s.name}</text>
        ))}
      </svg>
      {at !== null && (
        <div className="tip in-chart" style={{ left: x(at) > width / 2 ? x(at) - 12 : x(at) + 12, transform: x(at) > width / 2 ? 'translateX(-100%)' : undefined }} aria-live="polite">
          <strong>{at === 0 ? tr('Before the season', 'Vor der Saison', 'Prima della stagione') : tr(`Matchday ${at}`, `${at}. Spieltag`, `${at}ª giornata`)}</strong>
          {ranked.map((s) => <span key={s.id} className="tip-row">{s.name}<b>{format(s.values[at])}</b></span>)}
        </div>
      )}
    </div>
  )
}
