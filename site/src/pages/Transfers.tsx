import { useRef, useState } from 'react'
import { impact, newcomers, profiles, type Newcomer } from '../lib/analysis'
import { teamById, teams, transfers } from '../lib/data'
import { num, percent, plural } from '../lib/format'
import { tr } from '../lib/i18n'
import { useFlip } from '../lib/motion'
import { href } from '../lib/router'
import { clubName, deal, impactName, millions, paid } from '../lib/words'
import { ClubLink, Crest, Diff } from '../ui/parts'

type Sort = 'diff' | 'fee' | 'apps' | 'goals' | 'behind'
const value: Record<Sort, (n: Newcomer) => number> = {
  diff: (n) => n.player.projection.diff ?? -99, behind: (n) => -(n.player.projection.diff ?? 99), fee: (n) => n.move.fee ?? -1,
  apps: (n) => n.player.apps ?? -1, goals: (n) => n.player.goals ?? -1,
}
// Players bought after a loan were already there, so they do not count as new.
const fresh = newcomers.filter((n) => n.move.kind !== 'bought')
const balance = teams.map((t) => {
  const arrivals = fresh.filter((n) => n.player.team === t.id)
  const goals = arrivals.reduce((s, n) => s + (n.player.goals ?? 0), 0)
  const all = profiles[t.id].scored * profiles[t.id].games
  const fees = (d: 'in' | 'out') => transfers.filter((m) => m.team === t.id && m.direction === d).map(paid).filter((f): f is number => f !== null)
  const sum = (v: number[]) => v.reduce((a, b) => a + b, 0)
  return { id: t.id, count: transfers.filter((m) => m.team === t.id && m.direction === 'in' && m.kind !== 'bought').length, goals, share: all ? goals / all : 0, spent: sum(fees('in')), earned: sum(fees('out')) }
}).sort((a, b) => b.share - a.share)

export function Transfers() {
  const [team, setTeam] = useState('')
  const [sort, setSort] = useState<Sort>('diff')
  const [limit, setLimit] = useState(25)
  const body = useRef<HTMLTableSectionElement>(null)
  const found = newcomers.filter((n) => !team || n.player.team === team).sort((a, b) => value[sort](b) - value[sort](a) || a.player.name.localeCompare(b.player.name))
  const shown = found.slice(0, limit)
  useFlip(body, shown.map((n) => n.player.id).join())
  const best = [...fresh].sort((a, b) => value.diff(b) - value.diff(a))[0]
  const most = Math.max(...balance.map((b) => b.share), 0.01)
  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1}>{tr(
          `${best.player.name}: ${best.player.goals} goals after his move`, `${best.player.name}: ${best.player.goals} Tore nach dem Wechsel`, `${best.player.name}: ${best.player.goals} gol dopo il trasferimento`,
        )}</h1>
        <p className="lead">{tr(
          `No signing beats the prediction by more. He joined ${teamById[best.player.team].name} from ${clubName(best.move.club)}, and we expected ${num(best.player.projection.expectedGoals!, 1)}. See how the season’s other arrivals are doing.`,
          `Kein Neuzugang übertrifft die Prognose deutlicher. Er kam von ${clubName(best.move.club)} zu ${teamById[best.player.team].name}, erwartet waren ${num(best.player.projection.expectedGoals!, 1)} Tore. So schlagen sich die anderen Neuen.`,
          `Nessun nuovo acquisto supera di più la previsione. Arriva da ${clubName(best.move.club)} e gioca nel club ${teamById[best.player.team].name}: ne prevedevamo ${num(best.player.projection.expectedGoals!, 1)}. Ecco come vanno gli altri arrivi.`,
        )}</p>
      </header>
      <section className="flush">
        <div className="controls filters">
          <label>{tr('Club', 'Klub', 'Club')}<select value={team} onChange={(e) => { setTeam(e.target.value); setLimit(25) }}><option value="">{tr('All clubs', 'Alle Klubs', 'Tutti i club')}</option>{teams.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select></label>
          <label>{tr('Order by', 'Sortieren nach', 'Ordina per')}<select value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
            <option value="diff">{tr('Biggest success', 'Grösster Erfolg', 'Miglior rendimento')}</option><option value="behind">{tr('Biggest letdown', 'Grösste Enttäuschung', 'Maggior delusione')}</option>
            <option value="fee">{tr('Highest fee', 'Höchste Ablöse', 'Costo più alto')}</option><option value="goals">{tr('Most goals', 'Meiste Tore', 'Più gol')}</option><option value="apps">{tr('Most appearances', 'Meiste Einsätze', 'Più presenze')}</option>
          </select></label>
        </div>
        <p className="soft small" role="status">{plural(found.length, tr('arrival', 'Neuzugang', 'arrivo'), tr('arrivals', 'Neuzugänge', 'arrivi'))}</p>
        <table className="squad players">
          <thead><tr>
            <th scope="col">{tr('Player', 'Spieler', 'Giocatore')}</th><th scope="col" className="opt">{tr('From', 'Von', 'Da')}</th><th scope="col" className="opt">{tr('Deal', 'Art', 'Formula')}</th>
            <th scope="col" className="num">{tr('Apps', 'Einsätze', 'Presenze')}</th><th scope="col" className="num">{tr('Goals', 'Tore', 'Gol')}</th><th scope="col" className="num">{tr('vs predicted', 'zur Prognose', 'vs previsti')}</th><th scope="col" className="opt verdict">{tr('So far', 'Bisher', 'Finora')}</th>
          </tr></thead>
          <tbody ref={body}>{shown.map((n) => {
            const { player: p, move } = n
            return (
              <tr key={p.id} data-key={p.id}>
                <th scope="row"><a href={href('player', p.id)}><Crest team={p.team} />{p.name}</a>{p.left && <small> {tr('left again', 'wieder weg', 'già ceduto')}</small>}</th>
                <td className="opt">{clubName(move.club)}</td><td className="opt">{deal(move)}</td>
                <td className="num">{p.apps ?? '\u2013'}</td><td className="num">{p.apps === null || p.position === 'GK' ? '\u2013' : p.goals}</td>
                <td className="num">{p.projection.diff === undefined ? '\u2013' : <Diff value={p.projection.diff} digits={1} />}</td><td className="opt verdict">{p.apps === null ? tr('No data', 'Keine Daten', 'Nessun dato') : impactName(impact(n))}</td>
              </tr>
            )
          })}</tbody>
        </table>
        {found.length > limit && <button type="button" onClick={() => setLimit(limit + 50)}>{tr('Show more', 'Mehr anzeigen', 'Mostra altri')}</button>}
        <p className="note">{tr(
          'Sums appear only where Wikipedia states them. “Later” is the agreed price of a possible purchase after a loan.',
          'Beträge stehen nur dort, wo Wikipedia sie nennt. «Später» ist der vereinbarte Preis für einen Kauf nach der Leihe.',
          'Le cifre compaiono solo se indicate su Wikipedia. «Poi» è il prezzo concordato per l’acquisto dopo il prestito.',
        )}</p>
      </section>
      <section>
        <h2>{tr('How much the new players bring', 'Wie viel die Neuen bringen', 'Quanto incidono i nuovi')}</h2>
        <p className="intro">{tr('Share of each club’s league goals scored by players who arrived this season.', 'Anteil der Ligatore, die Neuzugänge dieser Saison erzielt haben.', 'Quota dei gol in campionato segnati dai giocatori arrivati in questa stagione.')}</p>
        <table className="squad balance">
          <thead><tr><th scope="col">{tr('Club', 'Klub', 'Club')}</th><th scope="col">{tr('Goals by new players', 'Tore der Neuen', 'Gol dei nuovi')}</th><th scope="col" className="num opt">{tr('Arrivals', 'Zugänge', 'Arrivi')}</th><th scope="col" className="num opt">{tr('Known spending', 'Bekannte Ausgaben', 'Spese note')}</th><th scope="col" className="num opt">{tr('Known income', 'Bekannte Einnahmen', 'Entrate note')}</th></tr></thead>
          <tbody>{balance.map((b) => (
            <tr key={b.id}><th scope="row"><ClubLink team={b.id} /></th>
              <td><span className="share"><i style={{ width: `${(b.share / most) * 100}%` }} /><b>{b.goals}</b><small>{percent(b.share)}</small></span></td>
              <td className="num opt">{b.count}</td><td className="num opt">{b.spent ? millions(b.spent) : '\u2013'}</td><td className="num opt">{b.earned ? millions(b.earned) : '\u2013'}</td></tr>
          ))}</tbody>
        </table>
      </section>
    </>
  )
}
