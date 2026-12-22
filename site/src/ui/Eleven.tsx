import { bestEleven, oneFromBan } from '../lib/analysis'
import { teamById } from '../lib/data'
import { tr } from '../lib/i18n'
import { href } from '../lib/router'
import { shortName } from '../lib/words'
import { useTip } from './parts'

/** The likely eleven on a pitch. Players walk out line by line. */
export function Eleven({ team }: { team: string }) {
  const tip = useTip()
  const eleven = bestEleven(team)
  if (!eleven) return <p className="soft">{tr('Not enough appearances yet for a line-up.', 'Noch zu wenige Einsätze für eine Aufstellung.', 'Ancora troppo poche presenze per una formazione.')}</p>
  const risk = eleven.lines.flat().filter(oneFromBan)
  const [a, b] = teamById[team].colors
  return (
    <figure className="eleven" key={team} style={{ '--a': a, '--b': b } as React.CSSProperties}>
      <figcaption><strong>{eleven.shape.join('-')}</strong></figcaption>
      <div className="grass">
        <svg viewBox="0 0 100 120" preserveAspectRatio="none" aria-hidden="true"><path d="M1 1H99V119H1ZM1 1M22 119V101H78V119M38 119V112H62V119M36 1A14 12 0 0 0 64 1" /></svg>
        <ol>
          {[...eleven.lines].reverse().map((line, i) => (
            <li key={i} style={{ animationDelay: `${(3 - i) * 90}ms` }}>
              {line.map((p) => (
                <a key={p.id} href={href('player', p.id)} {...tip(<><strong>{p.name}</strong><span>{tr(`Played ${p.apps} of ${eleven.games} games`, `${p.apps} von ${eleven.games} Spielen`, `${p.apps} partite su ${eleven.games}`)}</span></>)}>
                  <i aria-hidden="true" /><span>{shortName(p)}</span>
                </a>
              ))}
            </li>
          ))}
        </ol>
      </div>
      {risk.length > 0 && <p className="soft small">{tr('One yellow card from a ban: ', 'Eine Gelbe Karte vor der Sperre: ', 'In diffida: ')}{risk.map((p) => p.name).join(', ')}</p>}
    </figure>
  )
}
export const elevenNote = () => tr(
  'Our estimate from appearances this season. Injuries, suspensions and the coach’s plans are not included.',
  'Unsere Schätzung nach Einsätzen in dieser Saison. Verletzungen, Sperren und Pläne des Trainers sind nicht enthalten.',
  'Stima basata sulle presenze in questa stagione. Non considera infortuni, squalifiche e scelte dell’allenatore.',
)
