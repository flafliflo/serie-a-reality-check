import { useState } from 'react'
import { diffAt, forecast, LATEST, matches, players, rankNow, tableAt, teamById, transfers } from '../lib/data'
import { num, ordinal, percent, place, plural, signed } from '../lib/format'
import { tr } from '../lib/i18n'
import { href } from '../lib/router'
import { profiles } from '../lib/analysis'
import { Eleven, elevenNote } from '../ui/Eleven'
import { GoalFilm, Quarters } from '../ui/GoalFilm'
import { Insight, insightNote } from '../ui/Insight'
import { clubName, deal } from '../lib/words'
import { LineChart } from '../ui/LineChart'
import { Crest, Diff, fixturesOf, Outlook, useTip } from '../ui/parts'
import { Missing } from './Missing'

export function Team({ id }: { id: string }) {
  const [all, setAll] = useState(false)
  const tip = useTip()
  const team = teamById[id]
  if (!team) return <Missing />
  const p = forecast.performance[id]
  const [before, now] = [forecast.preseason.teams[id], forecast.current.teams[id]]
  const actual = [0]
  const predicted = [0]
  for (let k = 1; k <= LATEST; k++) {
    const pts = tableAt(k).find((r) => r.id === id)!.points
    actual.push(pts)
    predicted.push(pts - diffAt(id, k))
  }
  const final = Math.round(now.expPoints)
  const style = profiles[id]
  // The best-known deals first: those with a fee, then players who are in the league's statistics.
  const moves = (d: 'in' | 'out') => transfers.filter((m) => m.team === id && m.direction === d).sort((a, b) => (b.fee ?? -1) - (a.fee ?? -1) || Number(!!b.player) - Number(!!a.player))
  const ahead = Math.round(p.diff)
  const likely = (v: number[]) => ordinal(v.indexOf(Math.max(...v)) + 1)
  const top = Math.max(...before.positions, ...now.positions)
  const rest = fixturesOf(matches.filter((m) => m.homeGoals === null && (m.home === id || m.away === id)).sort((a, b) => a.date.localeCompare(b.date)).map((m) => m.id))
  const squad = players.filter((x) => x.team === id && (x.apps ?? 0) > 0).sort((a, b) => b.goals! - a.goals! || b.apps! - a.apps!)
  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1} className="team-title"><span data-carry="" style={{ viewTransitionName: 'club' }}><Crest team={id} />{team.name}</span></h1>
        <p className="lead">
          {tr(
            `Predicted ${ordinal(p.preseasonRank)}, now ${place(rankNow[id])} with ${p.points} points.`,
            `Erwartet auf Platz ${p.preseasonRank}, jetzt mit ${plural(p.points, 'Punkt', 'Punkten')} ${place(rankNow[id])}.`,
            `Previsione: ${ordinal(p.preseasonRank)} posizione. Ora è ${place(rankNow[id])} con ${plural(p.points, 'punto', 'punti')}.`,
          )}{' '}
          {ahead === 0
            ? tr('That is right on the prediction.', 'Das entspricht genau der Prognose.', 'Esattamente come previsto.')
            : tr(
                `That is ${Math.abs(ahead)} ${ahead > 0 ? 'more' : 'fewer'} than predicted by this stage.`,
                `Das sind ${Math.abs(ahead)} ${ahead > 0 ? 'mehr' : 'weniger'} als bis hierhin erwartet.`,
                `Sono ${Math.abs(ahead)} in ${ahead > 0 ? 'più' : 'meno'} rispetto a quanto previsto finora.`,
              )}{' '}
          {tr(`The forecast has them finishing on about ${final}.`, `Am Saisonende rechnen wir mit etwa ${final} Punkten.`, `A fine stagione prevediamo circa ${final} punti.`)}
        </p>
        <dl className="facts">
          <div><dt>{tr('Title', 'Titel', 'Scudetto')}</dt><dd>{percent(now.title)}</dd></div>
          <div><dt>{tr('Top four', 'Top 4', 'Prime 4')}</dt><dd>{percent(now.top4)}</dd></div>
          <div><dt>{tr('Relegation', 'Abstieg', 'Retrocessione')}</dt><dd>{percent(now.relegation)}</dd></div>
        </dl>
      </header>
      <div className="two">
        <section>
          <h2>{tr('Points, matchday by matchday', 'Punkte nach Spieltagen', 'Punti giornata per giornata')}</h2>
          <LineChart label={tr(`${team.name} points against prediction`, `${team.name}: Punkte und Prognose`, `${team.name}: punti e previsione`)} format={(n) => String(Math.round(n))} height={280}
            series={[{ id: 'p', name: tr('Predicted', 'Erwartet', 'Previsti'), values: predicted, look: 'dashed' }, { id: 'a', name: tr('Actual', 'Tatsächlich', 'Reali'), values: actual, look: 'strong' }]} />
        </section>
        <section>
          <h2>{tr('Where they could finish', 'Mögliche Endplätze', 'Dove potrebbe finire')}</h2>
          <div className="places-chart" role="img" aria-label={tr(`Most likely finish now: ${likely(now.positions)}. In August: ${likely(before.positions)}.`, `Wahrscheinlichster Endplatz jetzt: ${likely(now.positions)} Im August: ${likely(before.positions)}`, `Posizione finale più probabile ora: ${likely(now.positions)}. Ad agosto: ${likely(before.positions)}.`)}>
            {now.positions.map((v, i) => (
              <span key={i} {...tip(<><strong>{tr(`Finish ${ordinal(i + 1)}`, `Platz ${i + 1}`, `${ordinal(i + 1)} posizione`)}</strong><span className="tip-row">{tr('Now', 'Jetzt', 'Ora')}<b>{percent(v)}</b></span><span className="tip-row">{tr('August', 'August', 'Agosto')}<b>{percent(before.positions[i])}</b></span></>)}>
                <i className="then" style={{ height: `${(before.positions[i] / top) * 100}%` }} />
                <i className="nowbar" style={{ height: `${(v / top) * 100}%` }} />
                <small>{[0, 3, 9, 16, 19].includes(i) ? i + 1 : ''}</small>
              </span>
            ))}
          </div>
          <p className="legend"><span><i className="k-now" />{tr('Now', 'Jetzt', 'Ora')}</span><span><i className="k-then" />{tr('August prediction', 'Prognose im August', 'Previsione di agosto')}</span></p>
        </section>
      </div>
      <section>
        <h2>{tr('Weak spots and strengths', 'Schwachstellen und Stärken', 'Punti deboli e punti di forza')}</h2>
        <p className="intro">{insightNote()}</p>
        <Insight team={id} />
      </section>
      <div className="two">
        <section>
          <h2>{tr('How the goals fall', 'Wie die Tore fallen', 'Come arrivano i gol')}</h2>
          <GoalFilm key={id} team={id} />
        </section>
        <section>
          <h2>{tr('Style in numbers', 'Spielstil in Zahlen', 'Lo stile in numeri')}</h2>
          <h3 className="spaced">{tr('Goals by quarter hour', 'Tore nach Viertelstunde', 'Gol per quarto d’ora')}</h3>
          <Quarters scored={style.scoredBy} conceded={style.concededBy} />
          <h3 className="spaced">{tr('Who scores', 'Wer trifft', 'Chi segna')}</h3>
          <ul className="roles">{([['FW', tr('Forwards', 'Sturm', 'Attacco')], ['MF', tr('Midfield', 'Mittelfeld', 'Centrocampo')], ['DF', tr('Defence', 'Abwehr', 'Difesa')], ['other', tr('Own goals and others', 'Eigentore und andere', 'Autogol e altri')]] as const).map(([k, text]) => (
            <li key={k}><span>{text}</span><span className="share"><i style={{ width: `${(style.roles[k] / Math.max(1, ...Object.values(style.roles))) * 100}%` }} /><b>{style.roles[k]}</b></span></li>
          ))}</ul>
        </section>
      </div>
      <section>
        <h2>{tr('Likely line-up', 'Voraussichtliche Aufstellung', 'Probabile formazione')}</h2>
        <p className="intro">{elevenNote()}</p>
        <div className="two">
          <Eleven team={id} />
          <div>
            {(['in', 'out'] as const).map((d) => (
              <div key={d} className="moves-block">
                <h3>{d === 'in' ? tr('Arrivals', 'Zugänge', 'Arrivi') : tr('Departures', 'Abgänge', 'Partenze')}</h3>
                <ul className="compact">{moves(d).slice(0, 9).map((m, i) => <li key={i}>{m.player ? <a href={href('player', m.player)}>{m.name}</a> : <span>{m.name}</span>}<small>{clubName(m.club)}, {deal(m)}</small></li>)}</ul>
              </div>
            ))}
            <p><a href="#/transfers">{tr('How all signings are doing', 'So schlagen sich alle Neuzugänge', 'Come vanno tutti gli acquisti')}</a></p>
          </div>
        </div>
      </section>
      {rest.length > 0 && (
        <section>
          <h2>{tr('Still to play', 'Noch zu spielen', 'Ancora da giocare')}</h2>
          <ul className="outlooks">{(all ? rest : rest.slice(0, 6)).map((f) => <Outlook key={f.id} fixture={f} />)}</ul>
          {!all && rest.length > 6 && <button type="button" onClick={() => setAll(true)}>{tr(`Show all ${rest.length} games`, `Alle ${rest.length} Spiele anzeigen`, `Mostra tutte le ${rest.length} partite`)}</button>}
        </section>
      )}
      <section>
        <h2>{tr('Squad', 'Kader', 'Rosa')}</h2>
        <table className="squad">
          <thead><tr><th scope="col">{tr('Player', 'Spieler', 'Giocatore')}</th><th scope="col" className="num">{tr('Apps', 'Einsätze', 'Presenze')}</th><th scope="col" className="num">{tr('Goals', 'Tore', 'Gol')}</th><th scope="col" className="num opt">{tr('Predicted', 'Erwartet', 'Previsti')}</th><th scope="col" className="num">{tr('Difference', 'Differenz', 'Differenza')}</th></tr></thead>
          <tbody>
            {squad.map((x) => (
              <tr key={x.id}>
                <th scope="row"><a href={href('player', x.id)}>{x.name}</a>{x.left && <small> {tr('left the club', 'nicht mehr im Klub', 'ceduto')}</small>}</th>
                <td className="num">{x.apps}</td>
                <td className="num">{x.position === 'GK' ? <small>{tr(`${x.conceded} conceded`, `${x.conceded} Gegentore`, `${x.conceded} subiti`)}</small> : x.goals}</td>
                <td className="num opt">{x.projection.expectedGoals === undefined ? '\u2013' : num(x.projection.expectedGoals, 1)}</td>
                <td className="num">{x.projection.diff === undefined ? '\u2013' : <Diff value={x.projection.diff} digits={1} />}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="sr">{signed(p.diff, 1)} {tr('points against prediction', 'Punkte gegenüber der Prognose', 'punti rispetto alla previsione')}</p>
      </section>
    </>
  )
}
