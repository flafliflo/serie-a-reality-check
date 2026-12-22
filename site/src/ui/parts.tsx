import { createContext, useContext, useEffect, useMemo, useState, type CSSProperties, type FocusEvent, type PointerEvent, type ReactNode } from 'react'
import { fixtureById, matchById, teamById, type Fixture } from '../lib/data'
import { percent, signed, tone } from '../lib/format'
import { tr } from '../lib/i18n'
import { useTween } from '../lib/motion'
import { href } from '../lib/router'

// Freely licensed files only, see public/logos/SOURCES.md. Other clubs get a plain shield in their colours.
const LOGOS = new Set(['ATA', 'BOL', 'COM', 'FIO', 'INT', 'JUV', 'LAZ', 'MIL', 'MON', 'NAP', 'PAR', 'UDI'])

export function Crest({ team }: { team: string }) {
  if (LOGOS.has(team)) return <span className="crest" aria-hidden="true"><img src={`./logos/${team}.png`} alt="" /></span>
  const [a, b] = teamById[team].colors
  return <span className="crest" aria-hidden="true"><i style={{ '--a': a, '--b': b } as CSSProperties} /></span>
}

/** Club name that carries itself into the club page's heading. */
export function ClubLink({ team, short }: { team: string; short?: boolean }) {
  return (
    <a
      className="club"
      href={href('team', team)}
      onClick={(e) => {
        document.querySelectorAll<HTMLElement>('[data-carry]').forEach((el) => (el.style.viewTransitionName = 'none'))
        e.currentTarget.dataset.carry = ''
        e.currentTarget.style.viewTransitionName = 'club'
      }}
    >
      <Crest team={team} />
      <span className={short ? 'name wide' : 'name'}>{teamById[team].name}</span>
      {short && <abbr className="code" title={teamById[team].name}>{team}</abbr>}
    </a>
  )
}

export function Diff({ value, digits = 0, neutral = 0.5 }: { value: number; digits?: number; neutral?: number }) {
  return <span className={`diff ${tone(value, neutral)}`}>{signed(value, digits)}</span>
}

export function Rolling({ value, format = percent }: { value: number; format?: (n: number) => string }) {
  const shown = useTween(value)
  return (
    <>
      <span aria-hidden="true">{format(shown)}</span>
      <span className="sr">{format(value)}</span>
    </>
  )
}

export function Choice<T extends string>({ label, options, value, onChange }: { label: string; options: [T, string][]; value: T; onChange: (v: T) => void }) {
  return (
    <div className="choice" role="group" aria-label={label}>
      {options.map(([id, text]) => (
        <button key={id} type="button" aria-pressed={id === value} onClick={() => onChange(id)}>{text}</button>
      ))}
    </div>
  )
}

type Tip = { x: number; y: number; body: ReactNode } | null
const TipContext = createContext<(t: Tip) => void>(() => {})

export function TipProvider({ children }: { children: ReactNode }) {
  const [tip, setTip] = useState<Tip>(null)
  useEffect(() => {
    // The mark may leave without a pointer event when the page changes or scrolls.
    const hide = () => setTip(null)
    addEventListener('hashchange', hide)
    addEventListener('scroll', hide, { passive: true })
    return () => {
      removeEventListener('hashchange', hide)
      removeEventListener('scroll', hide)
    }
  }, [])
  const flip = tip && tip.x > innerWidth - 240
  return (
    <TipContext value={setTip}>
      {children}
      {tip && (
        <div className="tip" role="presentation" style={{ left: tip.x + (flip ? -14 : 14), top: Math.max(8, tip.y - 14), transform: flip ? 'translateX(-100%)' : undefined }}>
          {tip.body}
        </div>
      )}
    </TipContext>
  )
}

/** Pointer and keyboard handlers that show a tooltip for a mark. */
export function useTip() {
  const set = useContext(TipContext)
  return useMemo(() => {
    const hide = () => set(null)
    return (body: ReactNode) => ({
      onPointerEnter: (e: PointerEvent) => set({ x: e.clientX, y: e.clientY, body }),
      onPointerMove: (e: PointerEvent) => set({ x: e.clientX, y: e.clientY, body }),
      onPointerLeave: hide,
      onFocus: (e: FocusEvent<Element>) => {
        const r = e.currentTarget.getBoundingClientRect()
        set({ x: r.left + r.width / 2, y: r.top, body })
      },
      onBlur: hide,
    })
  }, [set])
}

export function Outlook({ fixture, plain }: { fixture: Fixture; plain?: boolean }) {
  const m = matchById[fixture.id]
  const [h, a, p] = fixture.topScores[0]
  const win = tr('win', 'Sieg', 'vittoria')
  return (
    <li className="outlook">
      <ClubLink team={m.home} />
      <ClubLink team={m.away} />
      <div className="split" aria-hidden="true">
        <i className="s-home" style={{ flexGrow: fixture.pHome }} />
        <i className="s-draw" style={{ flexGrow: fixture.pDraw }} />
        <i className="s-away" style={{ flexGrow: fixture.pAway }} />
      </div>
      <div className="split-text">
        <span>{percent(fixture.pHome)} <small>{win}</small></span>
        <span>{percent(fixture.pDraw)} <small>{tr('draw', 'Remis', 'pareggio')}</small></span>
        <span>{percent(fixture.pAway)} <small>{win}</small></span>
      </div>
      <p className="soft small">{tr(`Likeliest score ${h}\u2013${a}, a ${percent(p)} chance`, `Wahrscheinlichstes Ergebnis ${h}:${a}, Chance ${percent(p)}`, `Risultato più probabile ${h}-${a}, al ${percent(p)}`)}</p>
      {!plain && <p className="small"><a href={href('match', fixture.id)}>{tr('Line-ups and preview', 'Aufstellungen und Vorschau', 'Formazioni e anteprima')}</a></p>}
    </li>
  )
}

export const fixturesOf = (ids: string[]) => ids.map((id) => fixtureById[id]).filter(Boolean)
