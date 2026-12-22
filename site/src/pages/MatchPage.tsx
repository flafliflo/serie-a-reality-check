import { weaknesses } from '../lib/analysis'
import { fixtureById, forecast, matchById, players, teamById } from '../lib/data'
import { day, percent } from '../lib/format'
import { tr } from '../lib/i18n'
import { matchup } from '../lib/model'
import { matchupHref } from '../lib/router'
import { metricName } from '../lib/words'
import { Eleven, elevenNote } from '../ui/Eleven'
import { ClubLink, Crest, Outlook } from '../ui/parts'
import { Missing } from './Missing'

export function MatchPage({ id }: { id: string }) {
  const m = matchById[id]
  const fixture = fixtureById[id]
  if (!m || !fixture) return <Missing />
  const threats = [m.home, m.away].map((team, i) => players
    .filter((p) => p.team === team && !p.left && (p.apps ?? 0) >= 5)
    .map((p) => ({ p, m: matchup(forecast.matchups, p, i ? m.home : m.away, i ? 'away' : 'home') }))
    .filter((x) => x.m.kind === 'goals').sort((a, b) => b.m.chance - a.m.chance).slice(0, 5))
  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1}>{teamById[m.home].name}{'\u2013'}{teamById[m.away].name}</h1>
        <p className="lead">{tr(`Matchday ${m.matchday}, ${day(m.date)}.`, `${m.matchday}. Spieltag, ${day(m.date)}.`, `${m.matchday}ª giornata, ${day(m.date)}.`)}</p>
        <ul className="single"><Outlook fixture={fixture} plain /></ul>
      </header>
      <section className="flush">
        <h2>{tr('Likely line-ups', 'Voraussichtliche Aufstellungen', 'Probabili formazioni')}</h2>
        <p className="intro">{elevenNote()}</p>
        <div className="two">{[m.home, m.away].map((t) => <div key={t}><h3><ClubLink team={t} /></h3><Eleven team={t} /></div>)}</div>
      </section>
      <div className="two">{[m.home, m.away].map((team, i) => {
        const rival = i ? m.home : m.away
        const weak = weaknesses(rival)
        return (
          <section key={team}>
            <h2>{tr(`How ${teamById[team].name} can win`, `So kann ${teamById[team].name} gewinnen`, `${teamById[team].name}: come può vincere`)}</h2>
            <p className="intro">{weak.length ? tr(`Where ${teamById[rival].name} are weak:`, `Wo ${teamById[rival].name} schwach ist:`, `Dove soffre l’avversario (${teamById[rival].name}):`) : tr(`${teamById[rival].name} have no clear weak spot in the numbers.`, `${teamById[rival].name} hat in den Zahlen keine klare Schwachstelle.`, `Nei numeri l’avversario (${teamById[rival].name}) non ha un punto debole chiaro.`)}</p>
            <ul className="plain">{weak.map((f) => <li key={f.id}>{metricName(f.id)} <small>{tr(`${f.rank} of 20`, `Rang ${f.rank} von 20`, `${f.rank}º su 20`)}</small></li>)}</ul>
            <h3>{tr('Most likely to score', 'Höchste Torchance', 'Più probabile che segni')}</h3>
            <ol className="threats">{threats[i].map(({ p, m: x }) => <li key={p.id}><a href={matchupHref(p.id, rival, i ? 'away' : 'home')}><Crest team={p.team} /><span className="name">{p.name}</span><span /><span className="num">{percent(x.chance)}</span></a></li>)}</ol>
          </section>
        )
      })}</div>
    </>
  )
}
