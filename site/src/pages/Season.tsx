import { forecast, goalPlayers, LATEST, matches, rankNow, teamById, teams, type Player } from '../lib/data'
import { day, num, oneIn, ordinal, place, plural, signed, tone } from '../lib/format'
import { article, tr } from '../lib/i18n'
import { matchupHref } from '../lib/router'
import { ClubLink, Crest, Diff, Outlook, useTip } from '../ui/parts'
import { Replay } from '../ui/Replay'

const perf = forecast.performance
const byDiff = teams.map((t) => t.id).sort((a, b) => perf[b].diff - perf[a].diff)

function PointsBars() {
  const tip = useTip()
  const max = Math.max(...byDiff.map((id) => Math.abs(perf[id].diff)))
  return (
    <ul className="bars">
      {byDiff.map((id) => {
        const p = perf[id]
        const size = (Math.abs(p.diff) / max) * 50
        const luck = p.diff >= 0 ? p.tailProbability : 1 - p.tailProbability
        return (
          <li key={id} {...tip(<><strong>{teamById[id].name}</strong><span className="tip-row">{tr('Points', 'Punkte', 'Punti')}<b>{p.points}</b></span><span className="tip-row">{tr('Predicted by now', 'Bisher erwartet', 'Previsti finora')}<b>{num(p.expectedPoints, 1)}</b></span><span>{tr(`Chance of being this far ${p.diff >= 0 ? 'ahead' : 'behind'} if the prediction was right`, `Chance auf so ${p.diff >= 0 ? 'viele' : 'wenige'} Punkte, falls die Prognose stimmt`, `Probabilità di così ${p.diff >= 0 ? 'tanti' : 'pochi'} punti se la previsione era giusta`)}: {oneIn(luck)}</span></>)}>
            <ClubLink team={id} />
            <span className="track" aria-hidden="true"><i className={tone(p.diff)} style={{ width: `${size}%`, [p.diff >= 0 ? 'left' : 'right']: '50%' }} /></span>
            <Diff value={p.diff} digits={1} />
          </li>
        )
      })}
    </ul>
  )
}

function PlayerDots({ list }: { list: Player[] }) {
  const tip = useTip()
  const max = Math.max(...list.flatMap((p) => [p.goals!, p.projection.expectedGoals!])) * 1.05
  return (
    <ul className="dumbbells">
      {list.map((p) => {
        const expected = p.projection.expectedGoals!
        const [lo, hi] = [Math.min(expected, p.goals!), Math.max(expected, p.goals!)].map((n) => (n / max) * 100)
        return (
          <li key={p.id} {...tip(<><strong>{p.name}</strong><span className="tip-row">{tr('Goals', 'Tore', 'Gol')}<b>{p.goals}</b></span><span className="tip-row">{tr('Predicted', 'Erwartet', 'Previsti')}<b>{num(expected, 1)}</b></span><span className="tip-row">{tr('Appearances', 'Einsätze', 'Presenze')}<b>{p.apps}</b></span></>)}>
            <a href={matchupHref(p.id)}><Crest team={p.team} /><span className="name">{p.name}</span></a>
            <span className="track" aria-hidden="true">
              <i className={`bar ${tone(p.projection.diff!)}`} style={{ left: `${lo}%`, width: `${hi - lo}%` }} />
              <i className="mark open" style={{ left: `${(expected / max) * 100}%` }} />
              <i className={`mark ${tone(p.projection.diff!)}`} style={{ left: `${(p.goals! / max) * 100}%` }} />
            </span>
            <span className="num"><span className="sr">{tr(`${p.goals} goals, difference `, `${p.goals} Tore, Differenz `, `${p.goals} gol, differenza `)}</span>{signed(p.projection.diff!, 1)}</span>
          </li>
        )
      })}
    </ul>
  )
}

export function Season() {
  const best = byDiff[0]
  const worst = byDiff[byDiff.length - 1]
  const name = (id: string) => teamById[id].name
  const [up, down] = [Math.round(perf[best].diff), Math.round(-perf[worst].diff)]
  const cutoff = day(forecast.preseason.cutoff)
  const active = goalPlayers.filter((p) => !p.left).sort((a, b) => b.projection.diff! - a.projection.diff!)
  const upcoming = forecast.fixtures.map((f) => matches.find((m) => m.id === f.id)!).sort((a, b) => a.date.localeCompare(b.date))
  const round = upcoming.filter((m) => m.matchday === upcoming[0]?.matchday)
  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1}>{tr(
          `${name(best)} were predicted to finish ${ordinal(perf[best].preseasonRank)}. They are ${place(rankNow[best])}.`,
          `Erwartet war ${name(best)} auf Platz ${perf[best].preseasonRank}. Jetzt steht der Klub ${place(rankNow[best])}.`,
          `Ci aspettavamo ${article(best, name(best))} ${place(perf[best].preseasonRank)}. Ora è ${place(rankNow[best])}.`,
        )}</h1>
        <p className="lead">
          {tr(
            `After ${plural(LATEST, 'matchday')}, ${name(best)} have ${plural(up, 'more point', 'more points')} than predicted for the games they have played. ${name(worst)}, predicted ${ordinal(perf[worst].preseasonRank)}, are ${down} short and sit ${ordinal(rankNow[worst])}.`,
            `Nach ${plural(LATEST, 'Spieltag', 'Spieltagen')} hat ${name(best)} ${plural(up, 'Punkt', 'Punkte')} mehr, als für die bisherigen Spiele erwartet. ${name(worst)} war auf Platz ${perf[worst].preseasonRank} erwartet, liegt ${plural(down, 'Punkt', 'Punkte')} darunter und steht auf Platz ${rankNow[worst]}.`,
            `Dopo ${plural(LATEST, 'giornata', 'giornate')} ${article(best, name(best))} ha ${plural(up, 'punto', 'punti')} in più del previsto per le partite giocate. ${article(worst, name(worst), true)}, ${place(perf[worst].preseasonRank)} nella previsione, ha ${plural(down, 'punto', 'punti')} in meno e ora è ${place(rankNow[worst])}.`,
          )}
        </p>
      </header>
      <Replay />
      <p className="note">{tr(`The August prediction is a reconstruction: it uses only matches played before ${cutoff}, but it was calculated later.`, `Die August-Prognose ist eine Rekonstruktion: Sie nutzt nur Spiele vor dem ${cutoff}, wurde aber später berechnet.`, `La previsione di agosto è una ricostruzione: usa solo le partite giocate prima del ${cutoff}, ma è stata calcolata dopo.`)} <a href="#/method">{tr('How it works', 'So funktioniert es', 'Come funziona')}</a></p>

      <section>
        <h2>{tr('Points against the prediction', 'Punkte im Vergleich zur Prognose', 'Punti rispetto alla previsione')}</h2>
        <p className="intro">{tr('Each club’s points so far, compared with what the August prediction gave it for the same games.', 'Die bisherigen Punkte jedes Klubs, verglichen mit der August-Prognose für dieselben Spiele.', 'I punti di ogni club finora, confrontati con quelli previsti ad agosto per le stesse partite.')}</p>
        <PointsBars />
      </section>

      <section>
        <h2>{tr('Players against the prediction', 'Spieler im Vergleich zur Prognose', 'Giocatori rispetto alla previsione')}</h2>
        <p className="intro">{tr('The open circle is the number of goals predicted from last season, position and appearances. The filled one is what happened.', 'Der offene Kreis zeigt die erwarteten Tore nach Vorsaison, Position und Einsätzen. Der gefüllte zeigt die tatsächlichen.', 'Il cerchio vuoto indica i gol previsti in base a scorsa stagione, ruolo e presenze. Quello pieno indica i gol segnati.')}</p>
        <div className="two">
          <div><h3>{tr('Scoring more than predicted', 'Treffen öfter als erwartet', 'Segnano più del previsto')}</h3><PlayerDots list={active.slice(0, 8)} /></div>
          <div><h3>{tr('Still waiting', 'Warten noch auf ihre Tore', 'Ancora in attesa')}</h3><PlayerDots list={active.slice(-8).reverse()} /></div>
        </div>
        <p><a href="#/players">{tr('See every player', 'Alle Spieler ansehen', 'Vedi tutti i giocatori')}</a></p>
      </section>

      {round.length > 0 && (
        <section>
          <h2>{tr(`Matchday ${round[0].matchday}`, `${round[0].matchday}. Spieltag`, `${round[0].matchday}ª giornata`)}</h2>
          <p className="intro">{tr(`Next up, from ${day(round[0].date)}.`, `Als Nächstes, ab dem ${day(round[0].date)}.`, `Prossime partite, a partire dal ${day(round[0].date)}.`)}</p>
          <ul className="outlooks">{round.map((m) => <Outlook key={m.id} fixture={forecast.fixtures.find((f) => f.id === m.id)!} />)}</ul>
        </section>
      )}
    </>
  )
}
