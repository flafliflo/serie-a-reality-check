import { useDeferredValue, useRef, useState } from 'react'
import { goalPlayers, players, teamById, teams, type Player } from '../lib/data'
import { fold, num, percent, plural } from '../lib/format'
import { tr } from '../lib/i18n'
import { useFlip } from '../lib/motion'
import { typicalChance } from '../lib/model'
import { href } from '../lib/router'
import { Crest, Diff } from '../ui/parts'

type Sort = 'diff' | 'behind' | 'goals' | 'chance' | 'apps'
const sorts = (): [Sort, string][] => [
  ['diff', tr('Furthest ahead', 'Am weitesten darüber', 'Più sopra la previsione')], ['behind', tr('Furthest behind', 'Am weitesten darunter', 'Più sotto la previsione')],
  ['goals', tr('Most goals', 'Meiste Tore', 'Più gol')], ['chance', tr('Most likely to score', 'Höchste Torchance', 'Più probabile che segni')], ['apps', tr('Most appearances', 'Meiste Einsätze', 'Più presenze')],
]
const positions = (): Record<string, string> => ({
  FW: tr('Forward', 'Stürmer', 'Attaccante'), MF: tr('Midfielder', 'Mittelfeld', 'Centrocampista'), DF: tr('Defender', 'Verteidiger', 'Difensore'), GK: tr('Goalkeeper', 'Torhüter', 'Portiere'),
})
const value: Record<Sort, (p: Player) => number> = {
  diff: (p) => p.projection.diff ?? -99, behind: (p) => -(p.projection.diff ?? 99), goals: (p) => p.goals ?? -1,
  chance: (p) => typicalChance(p.projection), apps: (p) => p.apps ?? -1,
}

export function Players() {
  const POSITIONS = positions()
  const [query, setQuery] = useState('')
  const [team, setTeam] = useState('')
  const [position, setPosition] = useState('')
  const [sort, setSort] = useState<Sort>('diff')
  const [limit, setLimit] = useState(40)
  const search = fold(useDeferredValue(query).trim())
  const body = useRef<HTMLTableSectionElement>(null)
  const found = players
    .filter((p) => (!team || p.team === team) && (!position || p.position === position) && (!search || fold(p.name).includes(search)))
    .sort((a, b) => value[sort](b) - value[sort](a) || a.name.localeCompare(b.name))
  const shown = found.slice(0, limit)
  useFlip(body, shown.map((p) => p.id).join())
  const scorer = [...goalPlayers].sort((a, b) => b.projection.diff! - a.projection.diff!)[0]
  const wanted = Math.round(scorer.projection.expectedGoals!)
  const reset = <T,>(set: (v: T) => void) => (v: T) => { set(v); setLimit(40) }
  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1}>{tr(`${scorer.name} has ${scorer.goals} goals. We predicted ${wanted}.`, `${scorer.name} hat ${scorer.goals} Tore. Erwartet waren ${wanted}.`, `${scorer.name} ha segnato ${scorer.goals} gol. Ne prevedevamo ${wanted}.`)}</h1>
        <p className="lead">{tr('Every player at all 20 clubs, measured against what last season, position and appearances suggested. Choose one to see their career and how they match up against any opponent.', 'Alle Spieler der 20 Klubs, gemessen an dem, was Vorsaison, Position und Einsätze erwarten liessen. Wähle einen aus und sieh seine Karriere und seine Chancen gegen jeden Gegner.', 'Tutti i giocatori dei 20 club, confrontati con quanto suggerivano scorsa stagione, ruolo e presenze. Scegline uno per vedere la carriera e le sue possibilità contro ogni avversario.')}</p>
      </header>
      <section className="flush">
        <div className="controls filters">
          <label>{tr('Name', 'Name', 'Nome')}<input type="search" value={query} placeholder={tr('Search players', 'Spieler suchen', 'Cerca giocatori')} onChange={(e) => reset(setQuery)(e.target.value)} /></label>
          <label>{tr('Club', 'Klub', 'Club')}<select value={team} onChange={(e) => reset(setTeam)(e.target.value)}><option value="">{tr('All clubs', 'Alle Klubs', 'Tutti i club')}</option>{teams.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select></label>
          <label>{tr('Position', 'Position', 'Ruolo')}<select value={position} onChange={(e) => reset(setPosition)(e.target.value)}><option value="">{tr('All positions', 'Alle Positionen', 'Tutti i ruoli')}</option>{Object.entries(POSITIONS).map(([k, v]) => <option key={k} value={k}>{v}</option>)}</select></label>
          <label>{tr('Order by', 'Sortieren nach', 'Ordina per')}<select value={sort} onChange={(e) => reset(setSort)(e.target.value as Sort)}>{sorts().map(([k, v]) => <option key={k} value={k}>{v}</option>)}</select></label>
        </div>
        <p className="soft small" role="status">{plural(found.length, tr('player', 'Spieler', 'giocatore'), tr('players', 'Spieler', 'giocatori'))}</p>
        {found.length === 0 ? (
          <p className="empty">{tr('No player matches.', 'Kein Spieler passt dazu.', 'Nessun giocatore corrisponde.')} <button type="button" onClick={() => { setQuery(''); setTeam(''); setPosition('') }}>{tr('Clear the filters', 'Filter zurücksetzen', 'Azzera i filtri')}</button></p>
        ) : (
          <table className="squad players">
            <thead><tr>
              <th scope="col">{tr('Player', 'Spieler', 'Giocatore')}</th><th scope="col" className="opt">{tr('Position', 'Position', 'Ruolo')}</th><th scope="col" className="num opt">{tr('Apps', 'Einsätze', 'Presenze')}</th><th scope="col" className="num">{tr('Goals', 'Tore', 'Gol')}</th>
              <th scope="col" className="num opt">{tr('Predicted', 'Erwartet', 'Previsti')}</th><th scope="col" className="num">{tr('Difference', 'Differenz', 'Differenza')}</th><th scope="col" className="num opt">{tr('Scores in a typical game', 'Trifft im Schnittspiel', 'Segna in una gara tipo')}</th>
            </tr></thead>
            <tbody ref={body}>
              {shown.map((p) => {
                const pr = p.projection
                return (
                  <tr key={p.id} data-key={p.id}>
                    <th scope="row"><a href={href('player', p.id)}><Crest team={p.team} />{p.name}</a> <small>{teamById[p.team].name}{p.left && tr(', left', ', nicht mehr dort', ', ceduto')}</small></th>
                    <td className="opt">{p.position ? POSITIONS[p.position] : tr('Not listed', 'Keine Angabe', 'Non indicato')}</td>
                    <td className="num opt">{p.apps ?? '\u2013'}</td>
                    <td className="num">{p.apps === null ? <small>{tr('No data', 'Keine Daten', 'Nessun dato')}</small> : p.position === 'GK' ? <small>{tr(`${p.conceded ?? 0} conceded`, `${p.conceded ?? 0} Gegentore`, `${p.conceded ?? 0} subiti`)}</small> : p.goals}</td>
                    <td className="num opt">{pr.expectedGoals === undefined ? '\u2013' : num(pr.expectedGoals, 1)}</td>
                    <td className="num">{pr.diff === undefined ? '\u2013' : <Diff value={pr.diff} digits={1} />}</td>
                    <td className="num opt">{pr.currentRate === undefined ? '\u2013' : percent(typicalChance(pr))}</td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        )}
        {found.length > limit && <button type="button" onClick={() => setLimit(limit + 60)}>{tr('Show more players', 'Mehr Spieler anzeigen', 'Mostra altri giocatori')}</button>}
      </section>
    </>
  )
}
