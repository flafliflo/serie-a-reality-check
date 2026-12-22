import { useId, useRef, useState } from 'react'
import { players, teamById, type Player } from '../lib/data'
import { fold } from '../lib/format'
import { tr } from '../lib/i18n'
import { Crest } from './parts'

const pool = players.filter((p) => !p.left).sort((a, b) => (b.goals ?? 0) - (a.goals ?? 0) || a.name.localeCompare(b.name))

export function PlayerPicker({ player, onPick }: { player: Player; onPick: (id: string) => void }) {
  const [query, setQuery] = useState<string | null>(null)
  const [active, setActive] = useState(0)
  const input = useRef<HTMLInputElement>(null)
  const id = useId()
  const words = fold(query ?? '').split(/\s+/).filter(Boolean)
  const open = query !== null
  const options = open ? pool.filter((p) => words.every((w) => fold(`${p.name} ${teamById[p.team].name}`).includes(w))).slice(0, 8) : []
  const pick = (p: Player | undefined) => {
    if (!p) return
    onPick(p.id)
    setQuery(null)
    input.current?.blur()
  }
  return (
    <div className="picker">
      <label htmlFor={id}>{tr('Player', 'Spieler', 'Giocatore')}</label>
      <input
        ref={input} id={id} role="combobox" autoComplete="off" spellCheck={false} aria-expanded={open} aria-controls={`${id}-list`} aria-autocomplete="list"
        aria-activedescendant={open && options[active] ? `${id}-${active}` : undefined}
        value={query ?? player.name} placeholder={tr('Player or club', 'Spieler oder Klub', 'Giocatore o club')}
        onFocus={() => { setQuery(''); setActive(0) }} onBlur={() => setQuery(null)}
        onChange={(e) => { setQuery(e.target.value); setActive(0) }}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault()
            setActive((i) => (i + (e.key === 'ArrowDown' ? 1 : -1) + options.length) % Math.max(1, options.length))
          } else if (e.key === 'Enter') { e.preventDefault(); pick(options[active]) } else if (e.key === 'Escape') input.current?.blur()
        }}
      />
      {open && (
        <ul id={`${id}-list`} role="listbox" aria-label={tr('Players', 'Spieler', 'Giocatori')}>
          {options.map((p, i) => (
            <li key={p.id} id={`${id}-${i}`} role="option" aria-selected={i === active} onPointerDown={(e) => { e.preventDefault(); pick(p) }} onPointerEnter={() => setActive(i)}>
              <Crest team={p.team} />{p.name}<small>{teamById[p.team].name}</small>
            </li>
          ))}
          {options.length === 0 && <li className="none">{tr('No player found. Try a surname or a club.', 'Kein Spieler gefunden. Versuche es mit einem Nachnamen oder Klub.', 'Nessun giocatore trovato. Prova con un cognome o un club.')}</li>}
        </ul>
      )}
    </div>
  )
}
