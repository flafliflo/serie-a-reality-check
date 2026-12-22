import { useEffect, useState } from 'react'
import { profiles } from '../lib/analysis'
import { matches, playerById, teamById, transfers, type Career } from '../lib/data'
import { day, num, percent, plural } from '../lib/format'
import { tr } from '../lib/i18n'
import { typicalChance } from '../lib/model'
import { matchupHref } from '../lib/router'
import { age, clubName, deal, positionName } from '../lib/words'
import { ClubLink, Crest, Diff } from '../ui/parts'
import { Missing } from './Missing'

let cache: Promise<Record<string, Career>> | undefined
const loadCareers = () => (cache ??= import('../data/careers.json').then((m) => m.default as unknown as Record<string, Career>))

export function PlayerPage({ id }: { id: string }) {
  const [careers, setCareers] = useState<Record<string, Career> | null | 'failed'>(null)
  useEffect(() => { loadCareers().then(setCareers, () => { cache = undefined; setCareers('failed') }) }, [])
  const p = playerById[id]
  if (!p) return <Missing />
  const career = careers && careers !== 'failed' ? careers[id] : undefined
  const club = teamById[p.team].name
  const keeper = p.position === 'GK'
  const goals = matches.flatMap((m) => {
    const side = m.home === p.team ? 'home' : m.away === p.team ? 'away' : null
    return m.goals.filter((g) => g.side === side && g.player === p.name && g.kind !== 'o').map((g) => ({ g, m }))
  })
  const moves = transfers.filter((t) => t.player === id)
  const most = Math.max(1, ...(career?.clubs ?? []).map((c) => c.apps ?? 0))
  const sum = (k: 'apps' | 'goals') => (career?.clubs ?? []).reduce((s, c) => s + (c[k] ?? 0), 0)
  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1}>{p.name}</h1>
        <p className="lead player-line"><ClubLink team={p.team} /><span>{positionName(p.position)}</span>{career?.born && <span>{tr(`${age(career.born)} years old`, `${age(career.born)} Jahre alt`, `${age(career.born)} anni`)}</span>}{p.left && <span>{tr('has left the club', 'nicht mehr im Klub', 'ceduto')}</span>}</p>
        {p.apps === null ? <p className="lead">{tr('There are no clear statistics for this season.', 'Für diese Saison gibt es keine klaren Statistiken.', 'Non ci sono statistiche chiare per questa stagione.')}</p> : (
          <dl className="facts">
            <div><dt>{tr(`Games out of ${profiles[p.team].games}`, `Spiele von ${profiles[p.team].games}`, `Partite su ${profiles[p.team].games}`)}</dt><dd>{p.apps}</dd></div>
            {keeper ? <div><dt>{tr('Conceded', 'Gegentore', 'Gol subiti')}</dt><dd>{p.conceded ?? 0}</dd></div> : <div><dt>{tr('Goals', 'Tore', 'Gol')}</dt><dd>{p.goals}</dd></div>}
            {p.projection.expectedGoals !== undefined && <div><dt>{tr('Predicted goals', 'Erwartete Tore', 'Gol previsti')}</dt><dd>{num(p.projection.expectedGoals, 1)}</dd></div>}
            {p.projection.diff !== undefined && <div><dt>{tr('Difference', 'Differenz', 'Differenza')}</dt><dd><Diff value={p.projection.diff} digits={1} /></dd></div>}
            {p.projection.currentRate !== undefined && <div><dt>{tr('Scores in a typical game', 'Trifft im Schnittspiel', 'Segna in una gara tipo')}</dt><dd>{percent(typicalChance(p.projection))}</dd></div>}
            <div><dt>{tr('Yellow cards', 'Gelbe Karten', 'Ammonizioni')}</dt><dd>{p.yellow ?? 0}</dd></div>
          </dl>
        )}
        <p className="act"><a className="button" href={matchupHref(id)}>{tr('Test against any opponent', 'Gegen jeden Gegner testen', 'Prova contro ogni avversario')}</a></p>
      </header>
      <section className="flush">
        <h2>{tr('Career', 'Karriere', 'Carriera')}</h2>
        {careers === null && <p className="soft">{tr('Loading the career.', 'Karriere wird geladen.', 'Caricamento della carriera.')}</p>}
        {careers === 'failed' && <p className="soft">{tr('The career could not be loaded. Reload the page to try again.', 'Die Karriere konnte nicht geladen werden. Lade die Seite neu.', 'Impossibile caricare la carriera. Ricarica la pagina.')}</p>}
        {careers && careers !== 'failed' && !career && <p className="soft">{tr('Wikipedia has no readable career table for this player.', 'Wikipedia hat für diesen Spieler keine auswertbare Karrieretabelle.', 'Wikipedia non ha una tabella della carriera leggibile per questo giocatore.')}</p>}
        {career && (
          <>
            <p className="intro">{keeper
              ? tr(`${sum('apps')} league games for the senior clubs listed here.`, `${sum('apps')} Ligaspiele für die hier genannten Profiklubs.`, `${sum('apps')} partite di campionato con i club elencati.`)
              : tr(`${plural(sum('goals'), 'goal')} in ${sum('apps')} league games for the senior clubs listed here.`, `${plural(sum('goals'), 'Tor', 'Tore')} in ${sum('apps')} Ligaspielen für die hier genannten Profiklubs.`, `${sum('goals')} gol in ${sum('apps')} partite di campionato con i club elencati.`)}</p>
            <table className="squad career">
              <thead><tr><th scope="col">{tr('Years', 'Jahre', 'Anni')}</th><th scope="col">{tr('Club', 'Klub', 'Club')}</th><th scope="col" className="opt"><span className="sr">{tr('Games as a bar', 'Spiele als Balken', 'Partite come barra')}</span></th><th scope="col" className="num">{tr('Games', 'Spiele', 'Partite')}</th><th scope="col" className="num">{keeper ? tr('Conceded', 'Gegentore', 'Subiti') : tr('Goals', 'Tore', 'Gol')}</th></tr></thead>
              <tbody>{[...career.clubs].reverse().map((c, i) => {
                const n = keeper ? c.conceded : c.goals
                return (
                  <tr key={i}><td>{c.years.replace('-', '\u2013')}{c.now && tr(' to now', ' bis heute', ' a oggi')}</td><th scope="row">{clubName(c.club)}{c.loan && <small> {tr('on loan', 'Leihe', 'prestito')}</small>}</th>
                    <td className="opt"><span className="span" style={{ width: `${((c.apps ?? 0) / most) * 100}%`, animationDelay: `${i * 50}ms` }}><i style={{ width: keeper || !c.apps ? 0 : `${Math.min(100, ((c.goals ?? 0) / c.apps) * 100)}%` }} /></span></td>
                    <td className="num">{c.apps ?? '\u2013'}</td><td className="num">{n ?? '\u2013'}</td></tr>
                )
              })}</tbody>
            </table>
            <p className="note">{tr('League games only. The long bar shows games', 'Nur Ligaspiele. Der lange Balken zeigt die Spiele', 'Solo campionato. La barra lunga indica le partite')}{keeper ? '.' : tr(', the dark part goals.', ', der dunkle Teil die Tore.', ', la parte scura i gol.')}</p>
          </>
        )}
      </section>
      <div className="two">
        <section>
          <h2>{tr('Goals this season', 'Tore in dieser Saison', 'Gol in questa stagione')}</h2>
          {goals.length === 0 ? <p className="intro">{tr('None in the league so far.', 'In der Liga noch keines.', 'Ancora nessuno in campionato.')}</p> : (
            <ol className="goal-list">{goals.map(({ g, m }, i) => {
              const them = m.home === p.team ? m.away : m.home
              return <li key={i}><b>{g.minute}{'\u2032'}</b><Crest team={them} /><span>{teamById[them].name}{g.kind === 'p' && <small> {tr('penalty', 'Elfmeter', 'rigore')}</small>}</span><small>{m.homeGoals}{'\u2013'}{m.awayGoals}, {day(m.date)}</small></li>
            })}</ol>
          )}
        </section>
        <section>
          <h2>{tr('Transfers and value', 'Transfers und Wert', 'Trasferimenti e valore')}</h2>
          {moves.length > 0 && <ul className="moves">{moves.map((t, i) => <li key={i}><strong>{t.direction === 'in' ? `${clubName(t.club)} ${tr('to', 'zu', 'a')} ${teamById[t.team].name}` : `${teamById[t.team].name} ${tr('to', 'zu', 'a')} ${clubName(t.club)}`}</strong><span>{deal(t)}</span></li>)}</ul>}
          <p className="intro">{moves.length === 0 && tr(`No move this season listed for ${club}. `, `Für ${club} ist diese Saison kein Wechsel verzeichnet. `, `Nessun movimento registrato in questa stagione (${club}). `)}{tr(
            'We show fees that were reported, not market values. Market values and rumours come from providers that do not allow reuse.',
            'Wir zeigen gemeldete Ablösen, keine Marktwerte. Marktwerte und Gerüchte stammen von Anbietern, die eine Weiterverwendung nicht erlauben.',
            'Mostriamo i costi comunicati, non i valori di mercato. Valori e voci di mercato vengono da fornitori che non ne permettono il riutilizzo.',
          )}</p>
        </section>
      </div>
    </>
  )
}
