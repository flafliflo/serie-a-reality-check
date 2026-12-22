import { profiles, strengths, targets, weaknesses, type Finding } from '../lib/analysis'
import { teams } from '../lib/data'
import { ordinal, percent } from '../lib/format'
import { tr } from '../lib/i18n'
import { typicalChance } from '../lib/model'
import { href } from '../lib/router'
import { advice, metricName, metricValue, targetRoles } from '../lib/words'
import { Crest } from './parts'

function Numbers({ f }: { f: Finding }) {
  const n = teams.length
  return (
    <p className="soft small">{tr(
      `${metricValue(f.id, f.value)}, league average ${metricValue(f.id, f.league)}. ${ordinal(f.rank)} best of ${n}.`,
      `${metricValue(f.id, f.value)}, Ligaschnitt ${metricValue(f.id, f.league)}. Rang ${f.rank} von ${n}.`,
      `${metricValue(f.id, f.value)}, media ${metricValue(f.id, f.league)}. ${ordinal(f.rank)} su ${n}.`,
    )}</p>
  )
}

export function Insight({ team }: { team: string }) {
  const weak = weaknesses(team)
  const strong = strengths(team)
  return (
    <div className="two insight">
      <div>
        <h3>{tr('Weak spots and ideas', 'Schwachstellen und Vorschläge', 'Punti deboli e idee')}</h3>
        {weak.length === 0 && <p>{tr('No measure is clearly below the league average.', 'Kein Wert liegt klar unter dem Ligaschnitt.', 'Nessun valore è nettamente sotto la media del campionato.')}</p>}
        <ul>{weak.map((f) => {
          const names = targetRoles[f.id] ? targets(team, targetRoles[f.id]!) : []
          return (
            <li key={f.id} className="below">
              <strong>{metricName(f.id)}</strong><Numbers f={f} />
              <p>{advice(f.id, profiles[team].starName)}</p>
              {names.length > 0 && (
                <p className="fits"><span>{tr('Would fit by the numbers:', 'Nach Zahlen passend:', 'Adatti secondo i numeri:')}</span>{names.map((p) => <a key={p.id} href={href('player', p.id)}><Crest team={p.team} />{p.name} <small>{percent(typicalChance(p.projection))}</small></a>)}</p>
              )}
            </li>
          )
        })}</ul>
      </div>
      <div>
        <h3>{tr('Strengths', 'Stärken', 'Punti di forza')}</h3>
        {strong.length === 0 && <p>{tr('No measure is clearly above the league average.', 'Kein Wert liegt klar über dem Ligaschnitt.', 'Nessun valore è nettamente sopra la media del campionato.')}</p>}
        <ul>{strong.map((f) => <li key={f.id} className="above"><strong>{metricName(f.id)}</strong><Numbers f={f} /></li>)}</ul>
      </div>
    </div>
  )
}
export const insightNote = () => tr(
  'Found by comparing ten measures with the other clubs. The ideas are general football logic, not inside knowledge. The percentage is a player’s chance of scoring in a typical game; price and availability are not considered.',
  'Ermittelt aus dem Vergleich von zehn Werten mit den anderen Klubs. Die Vorschläge folgen allgemeiner Fussball-Logik, nicht Insiderwissen. Die Prozentzahl ist die Torchance des Spielers in einem durchschnittlichen Spiel. Preis und Verfügbarkeit sind nicht berücksichtigt.',
  'Ricavati dal confronto di dieci valori con gli altri club. Le idee seguono la logica generale del calcio, non informazioni riservate. La percentuale è la probabilità che il giocatore segni in una gara tipo; prezzo e disponibilità non sono considerati.',
)
