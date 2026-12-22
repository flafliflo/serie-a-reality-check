import { useRef, useState } from 'react'
import { forecast, LATEST, teamById, teams, type Metric } from '../lib/data'
import { ordinal, percent } from '../lib/format'
import { article, tr } from '../lib/i18n'
import { useFlip } from '../lib/motion'
import { LineChart } from '../ui/LineChart'
import { Choice, ClubLink, Rolling, useTip } from '../ui/parts'

const metrics = (): [Metric, string][] => [['title', tr('Title', 'Titel', 'Scudetto')], ['top4', tr('Top four', 'Top 4', 'Prime 4')], ['relegation', tr('Relegation', 'Abstieg', 'Retrocessione')]]
const chanceOf = (m: Metric) => ({
  title: tr('Chance of winning the title', 'Chance auf den Titel', 'Probabilità di vincere lo scudetto'),
  top4: tr('Chance of a top-four finish', 'Chance auf die Top 4', 'Probabilità di finire tra le prime 4'),
  relegation: tr('Chance of relegation', 'Abstiegsrisiko', 'Probabilità di retrocedere'),
})[m]

export function Forecast() {
  const METRICS = metrics()
  const [when, setWhen] = useState<'now' | 'august'>('now')
  const [metric, setMetric] = useState<Metric>('title')
  const body = useRef<HTMLTableSectionElement>(null)
  const tip = useTip()
  const source = when === 'now' ? forecast.current.teams : forecast.preseason.teams
  const order = teams.map((t) => t.id).sort((a, b) => source[a].expRank - source[b].expRank)
  useFlip(body, order.join())

  const now = forecast.current.teams
  const leaders = [...order].sort((a, b) => now[b][metric] - now[a][metric])
  const favourites = teams.map((t) => t.id).sort((a, b) => now[b].title - now[a].title)
  const [first, second] = favourites.map((id) => teamById[id].name)
  const chance = favourites.slice(0, 2).map((id) => percent(now[id].title))
  const history = teams
    .map(({ id, name }) => ({
      id, name,
      values: [forecast.preseason.teams[id][metric], ...forecast.snapshots.map((s) => s.teams[id][metric])],
      look: leaders.indexOf(id) < 5 ? ('strong' as const) : ('quiet' as const),
    }))
    .sort((a) => (a.look === 'quiet' ? -1 : 1))

  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1}>{tr(`${first} are favourites, with a ${chance[0]} chance of the title`, `${first} ist Favorit, mit ${chance[0]} Chance auf den Titel`, `${article(favourites[0], first, true)} è in pole: scudetto al ${chance[0]}`)}</h1>
        <p className="lead">{tr(`We play out the rest of the season 10,000 times and count how often each club finishes in each place. ${second} come next, on ${chance[1]}.`, `Wir spielen den Rest der Saison 10.000 Mal durch und zählen, wie oft jeder Klub auf welchem Platz landet. Dahinter folgt ${second} mit ${chance[1]}.`, `Simuliamo il resto della stagione 10.000 volte e contiamo quante volte ogni club finisce in ciascuna posizione. Segue ${article(favourites[1], second)} con il ${chance[1]}.`)}</p>
      </header>

      <section className="flush">
        <div className="controls">
          <Choice label={tr('Forecast date', 'Stand der Prognose', 'Data della previsione')} options={[['now', tr('Now', 'Jetzt', 'Ora')], ['august', tr('August', 'August', 'Agosto')]]} value={when} onChange={setWhen} />
          <div className="narrow-only"><Choice label={tr('Chance of', 'Chance auf', 'Probabilità di')} options={METRICS} value={metric} onChange={setMetric} /></div>
        </div>
        <table className="forecast" data-metric={metric}>
          <caption className="sr">{tr('Expected final table', 'Erwartete Schlusstabelle', 'Classifica finale prevista')}, {when === 'now' ? tr(`after matchday ${LATEST}`, `nach dem ${LATEST}. Spieltag`, `dopo la ${LATEST}ª giornata`) : tr('before the season', 'vor der Saison', 'prima della stagione')}</caption>
          <thead>
            <tr>
              <th scope="col"><span className="sr">{tr('Expected place', 'Erwarteter Platz', 'Posizione prevista')}</span></th><th scope="col">{tr('Club', 'Klub', 'Club')}</th>
              <th scope="col" className="num">{tr('Points', 'Punkte', 'Punti')}</th><th scope="col" className="num range">{tr('Likely range', 'Wahrscheinlich', 'Intervallo')}</th>
              <th scope="col" className="places"><span className="places-head"><span>{ordinal(1)}</span><span>{tr('Chance of each final place', 'Chance auf jeden Endplatz', 'Probabilità di ogni posizione')}</span><span>{ordinal(20)}</span></span></th>
              {METRICS.map(([id, text]) => <th key={id} scope="col" className={`num m-${id}`}>{text}</th>)}
            </tr>
          </thead>
          <tbody ref={body}>
            {order.map((id, i) => {
              const f = source[id]
              const peak = Math.max(...f.positions)
              const likely = f.positions.indexOf(peak) + 1
              return (
                <tr key={id} data-key={id}>
                  <td className="pos">{i + 1}</td>
                  <th scope="row"><ClubLink team={id} /></th>
                  <td className="num strong"><Rolling value={f.expPoints} format={(n) => String(Math.round(n))} /></td>
                  <td className="num range">{f.p10}{tr(' to ', ' bis ', '\u2013')}{f.p90}</td>
                  <td className="places">
                    <span className="heat" role="img" aria-label={tr(`Most likely ${ordinal(likely)}, ${percent(peak)}`, `Am ehesten Platz ${likely}, ${percent(peak)}`, `Più probabile: ${ordinal(likely)}, ${percent(peak)}`)}>
                      {f.positions.map((p, k) => <i key={k} style={{ '--p': Math.sqrt(p / 0.75) } as React.CSSProperties} {...tip(<><strong>{teamById[id].name}</strong><span className="tip-row">{tr(`Finish ${ordinal(k + 1)}`, `Platz ${k + 1}`, `${ordinal(k + 1)} posizione`)}<b>{percent(p)}</b></span></>)} />)}
                    </span>
                  </td>
                  {METRICS.map(([m]) => <td key={m} className={`num m-${m}`}><Rolling value={f[m]} /></td>)}
                </tr>
              )
            })}
          </tbody>
        </table>
        <p className="note">{tr('In 8 of 10 simulated seasons the club’s points land inside the likely range.', 'In 8 von 10 simulierten Saisons liegen die Punkte des Klubs in diesem Bereich.', 'In 8 stagioni simulate su 10 i punti del club rientrano in questo intervallo.')}</p>
      </section>

      <section>
        <h2>{tr('How the forecast has moved', 'Wie sich die Prognose verändert hat', 'Come è cambiata la previsione')}</h2>
        <div className="controls"><Choice label={tr('Chance of', 'Chance auf', 'Probabilità di')} options={METRICS} value={metric} onChange={setMetric} /></div>
        <LineChart key={metric} series={history} format={percent} axis={(n) => `${Math.round(n * 100)}%`} label={chanceOf(metric)} height={340} />
        <p className="note">{chanceOf(metric)}{tr(' after each matchday. The five clubs with the highest chance today are named; the thin lines are everyone else.', ' nach jedem Spieltag. Beschriftet sind die fünf Klubs mit dem heute höchsten Wert, die dünnen Linien sind alle anderen.', ' dopo ogni giornata. Sono indicati i cinque club con il valore più alto oggi; le linee sottili sono tutti gli altri.')}</p>
      </section>
    </>
  )
}
