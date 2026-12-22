import type { ReactNode } from 'react'
import { data, forecast } from '../lib/data'
import { day, num } from '../lib/format'
import { tr } from '../lib/i18n'

const link = (url: string, text: string): ReactNode => <a href={url}>{text}</a>
const IT = 'https://it.wikipedia.org/wiki/Serie_A_2026-2027'
const EN = 'https://en.wikipedia.org/wiki/2026%E2%80%9327_Serie_A'
const LICENCE = 'https://creativecommons.org/licenses/by-sa/4.0/'
const FOOTBALL = 'https://github.com/openfootball/football.json'
const LOGOS = 'https://github.com/flafliflo/serie-a-reality-check/blob/main/site/public/logos/SOURCES.md'

export function Method() {
  const { evaluation, preseason, playerCheck } = data.backtest
  const names = { dc: tr('This model', 'Dieses Modell', 'Questo modello'), elo: tr('Elo ratings', 'Elo-Wertung', 'Punteggio Elo'), base: tr('League averages', 'Ligadurchschnitt', 'Medie del campionato') }
  const years = Object.keys(evaluation)
  const label = (y: string) => `${y}/${String(Number(y) + 1).slice(2)}`
  const errors = Object.values(preseason).flatMap((s) => s.dc.maeBounds)
  const [low, high] = [num(Math.min(...errors)), num(Math.max(...errors))]
  const beaten = Object.entries(preseason).filter(([, s]) => s.baseline.maeBounds[1] < s.dc.maeBounds[0]).map(([y]) => label(y)).join(tr(' and ', ' und ', ' e '))
  const cutoff = day(forecast.preseason.cutoff)
  return (
    <article className="prose">
      <h1 tabIndex={-1}>{tr('How the predictions work', 'So entstehen die Prognosen', 'Come nascono le previsioni')}</h1>
      <p className="lead">{tr(
        'Every result since 2021 teaches the model how well each club attacks and defends. It then plays out the season 10,000 times.',
        'Aus allen Ergebnissen seit 2021 lernt das Modell, wie gut jeder Klub angreift und verteidigt. Dann spielt es die Saison 10.000 Mal durch.',
        'Da tutti i risultati dal 2021 il modello impara quanto ogni club attacca e difende bene. Poi simula la stagione 10.000 volte.',
      )}</p>

      <h2>{tr('Clubs', 'Klubs', 'Club')}</h2>
      <p>{tr(
        'Recent matches count more than old ones. Promoted clubs start from how earlier promoted clubs did, with more uncertainty. The method is known as Dixon–Coles.',
        'Neuere Spiele zählen mehr als alte. Aufsteiger starten mit den Werten früherer Aufsteiger und mit mehr Unsicherheit. Das Verfahren heisst Dixon-Coles.',
        'Le partite recenti contano più di quelle vecchie. Le neopromosse partono dai risultati delle neopromosse precedenti, con più incertezza. Il metodo si chiama Dixon-Coles.',
      )}</p>
      <p>{tr(
        `The August prediction uses only matches played before ${cutoff}. It was calculated later in the season and has not been adjusted to look better.`,
        `Die August-Prognose nutzt nur Spiele vor dem ${cutoff}. Sie wurde erst während der Saison berechnet und nicht nachträglich verschönert.`,
        `La previsione di agosto usa solo le partite giocate prima del ${cutoff}. È stata calcolata a stagione in corso e non è stata ritoccata per farla sembrare migliore.`,
      )}</p>

      <h2>{tr('Players', 'Spieler', 'Giocatori')}</h2>
      <p>{tr(
        'We start with the average for the player’s position, add last season, then add this season. A player with few games stays close to the average until there is more to go on. For a given opponent, we adjust for how many goals the player’s club should score in that game.',
        'Wir beginnen mit dem Durchschnitt für die Position, nehmen die letzte Saison dazu und dann die aktuelle. Wer wenige Spiele hat, bleibt nahe am Durchschnitt, bis mehr Daten da sind. Für einen bestimmten Gegner berücksichtigen wir, wie viele Tore der Klub in diesem Spiel schiessen dürfte.',
        'Partiamo dalla media del ruolo, aggiungiamo la scorsa stagione e poi quella in corso. Chi ha giocato poco resta vicino alla media finché non ci sono più dati. Per ogni avversario teniamo conto di quanti gol dovrebbe segnare il club in quella partita.',
      )}</p>
      <p>{tr(
        'Goals from Serie B last season count for 70%. That figure is our assumption, not something we could measure.',
        'Tore aus der Serie B der letzten Saison zählen zu 70%. Dieser Wert ist unsere Annahme, messen konnten wir ihn nicht.',
        'I gol in Serie B della scorsa stagione valgono il 70%. È una nostra ipotesi, non un valore che abbiamo potuto misurare.',
      )}</p>

      <h2>{tr('Line-ups, weak spots and moves', 'Aufstellungen, Schwachstellen und Spielzüge', 'Formazioni, punti deboli e azioni')}</h2>
      <p>{tr(
        'The likely line-up takes the players with the most appearances in a shape that fits them. We have not tested how often it is right. Weak spots compare ten measures with the league, and the ideas next to them are general. After so few games, some differences are chance.',
        'Die voraussichtliche Aufstellung nimmt die Spieler mit den meisten Einsätzen in einer passenden Formation. Wie oft sie stimmt, haben wir nicht getestet. Schwachstellen vergleichen zehn Werte mit der Liga, die Vorschläge dazu sind allgemein. Nach so wenigen Spielen ist mancher Unterschied Zufall.',
        'La probabile formazione prende i giocatori con più presenze in un modulo adatto. Non abbiamo verificato quanto spesso sia giusta. I punti deboli confrontano dieci valori con il campionato e le idee sono generali. Dopo così poche partite alcune differenze sono casuali.',
      )}</p>
      <p>{tr(
        'The goal animations use the real scorer, minute and score. The path of the ball is drawn from the scorer’s position. We do not use video, because match footage is protected.',
        'Die Tor-Animationen nutzen den echten Schützen, die Minute und den Spielstand. Der Weg des Balls ist nach der Position des Schützen gezeichnet. Videos verwenden wir nicht, weil Spielaufnahmen geschützt sind.',
        'Le animazioni dei gol usano marcatore, minuto e punteggio reali. Il percorso della palla è disegnato in base al ruolo del marcatore. Non usiamo video, perché le immagini delle partite sono protette.',
      )}</p>

      <h2>{tr('How accurate it is', 'Wie genau das ist', 'Quanto è preciso')}</h2>
      <p>{tr('We predicted each match using only earlier results. A lower score is better.', 'Jedes Spiel haben wir nur mit früheren Ergebnissen vorhergesagt. Ein niedrigerer Wert ist besser.', 'Abbiamo previsto ogni partita usando solo i risultati precedenti. Un valore più basso è migliore.')}</p>
      <table>
        <caption className="sr">{tr('Prediction error (log loss) by season', 'Prognosefehler (Log Loss) nach Saison', 'Errore di previsione (log loss) per stagione')}</caption>
        <thead><tr><th scope="col">{tr('Method', 'Methode', 'Metodo')}</th>{years.map((y) => <th key={y} scope="col" className="num">{label(y)}<small> {evaluation[y].matches} {tr('games', 'Spiele', 'partite')}</small></th>)}</tr></thead>
        <tbody>{(['dc', 'elo', 'base'] as const).map((k) => <tr key={k}><th scope="row">{names[k]}</th>{years.map((y) => <td key={y} className="num">{num(evaluation[y].scores[k].logLoss, 3)}</td>)}</tr>)}</tbody>
      </table>
      <p>{tr(
        'The model clearly beats league averages. Its lead over Elo, a simpler rating system, is small enough to be chance.',
        'Das Modell ist klar besser als der Ligadurchschnitt. Der Vorsprung auf Elo, ein einfacheres Wertungssystem, ist so klein, dass er Zufall sein kann.',
        'Il modello è nettamente migliore delle medie del campionato. Il vantaggio su Elo, un sistema più semplice, è così piccolo che potrebbe essere un caso.',
      )}</p>
      <p>
        {tr(
          `Pre-season tables are much rougher. Over the past three seasons they missed by ${low} to ${high} points per club.`,
          `Tabellen vor der Saison sind viel ungenauer. In den letzten drei Saisons lagen sie pro Klub um ${low} bis ${high} Punkte daneben.`,
          `Le classifiche previste prima del via sono molto meno precise. Nelle ultime tre stagioni l’errore è stato da ${low} a ${high} punti per club.`,
        )}
        {beaten && ' ' + tr(
          `In ${beaten}, repeating the previous season’s points would have been closer.`,
          `In der Saison ${beaten} wären die Punkte der Vorsaison näher dran gewesen.`,
          `Nella stagione ${beaten} ripetere i punti dell’anno prima sarebbe stato più preciso.`,
        )}
      </p>
      {playerCheck.preseasonBetter && <p>{tr(
        `For ${playerCheck.players} players this season, the pre-season scoring rates came closer than position averages alone.`,
        `Bei ${playerCheck.players} Spielern lagen die Torquoten von vor der Saison näher an der Wirklichkeit als der Durchschnitt ihrer Position.`,
        `Per ${playerCheck.players} giocatori le medie gol stimate prima della stagione sono state più precise della sola media del ruolo.`,
      )}</p>}

      <h2>{tr('What it doesn’t know', 'Was es nicht weiss', 'Cosa non sa')}</h2>
      <ul>
        <li>{tr('Injuries, suspensions, line-ups, and how good a new signing is before they play.', 'Verletzungen, Sperren, Aufstellungen und wie gut ein Neuzugang ist, bevor er spielt.', 'Infortuni, squalifiche, formazioni e quanto vale un nuovo acquisto prima che giochi.')}</li>
        <li>{tr('Minutes played. A late substitute counts the same as a starter.', 'Gespielte Minuten. Wer spät eingewechselt wird, zählt gleich wie ein Startspieler.', 'I minuti giocati. Chi entra nel finale conta come un titolare.')}</li>
        <li>{tr('Chance quality, often called expected goals. None of the openly licensed sources we found include it.', 'Die Qualität der Torchancen, oft Expected Goals genannt. Keine der frei nutzbaren Quellen, die wir gefunden haben, enthält sie.', 'La qualità delle occasioni, i cosiddetti expected goals. Nessuna delle fonti con licenza aperta che abbiamo trovato li include.')}</li>
      </ul>

      <h2>{tr('Data and updates', 'Daten und Aktualisierung', 'Dati e aggiornamenti')}</h2>
      <p>{tr(
        `The site checks for new results several times a day and updates once Wikipedia’s editors have entered them. When sources disagree about a score, the majority wins. The data last changed on ${day(data.updated)}.`,
        `Die Seite sucht mehrmals am Tag nach neuen Ergebnissen und aktualisiert sich, sobald sie bei Wikipedia eingetragen sind. Widersprechen sich die Quellen, zählt die Mehrheit. Die Daten wurden zuletzt am ${day(data.updated)} geändert.`,
        `Il sito cerca nuovi risultati più volte al giorno e si aggiorna quando vengono inseriti su Wikipedia. Se le fonti non concordano su un risultato, vale la maggioranza. Ultima modifica dei dati: ${day(data.updated)}.`,
      )}</p>
      <p>{tr(
        <>Results and player statistics come from {link(IT, 'Italian')} and {link(EN, 'English Wikipedia')}, under the {link(LICENCE, 'CC BY-SA 4.0')} licence. We combined and recalculated them, and our versions of that data carry the same licence. Fixtures and past seasons come from {link(FOOTBALL, 'openfootball')}, which is in the public domain.</>,
        <>Ergebnisse und Spielerstatistiken stammen aus der {link(IT, 'italienischen')} und der {link(EN, 'englischen Wikipedia')} unter der Lizenz {link(LICENCE, 'CC BY-SA 4.0')}. Wir haben sie zusammengeführt und neu berechnet, unsere Fassungen stehen unter derselben Lizenz. Spielplan und frühere Saisons stammen von {link(FOOTBALL, 'openfootball')} und sind gemeinfrei.</>,
        <>Risultati e statistiche dei giocatori vengono da Wikipedia in {link(IT, 'italiano')} e in {link(EN, 'inglese')}, con licenza {link(LICENCE, 'CC BY-SA 4.0')}. Li abbiamo combinati e ricalcolati, e le nostre versioni hanno la stessa licenza. Calendario e stagioni passate vengono da {link(FOOTBALL, 'openfootball')} e sono di pubblico dominio.</>,
      )}</p>
      <p>{tr(
        <>Club logos are trademarks of their clubs and are shown only to identify them. {link(LOGOS, 'Where the logos come from')}. Clubs without a suitable free logo have a plain shield in their colours.</>,
        <>Die Vereinslogos sind Marken der Klubs und dienen hier nur zur Kennzeichnung. {link(LOGOS, 'Herkunft der Logos')}. Klubs ohne passendes freies Logo haben ein einfaches Schild in ihren Farben.</>,
        <>I loghi sono marchi dei club e servono solo a identificarli. {link(LOGOS, 'Origine dei loghi')}. I club senza un logo libero adatto hanno uno scudo semplice con i loro colori.</>,
      )}</p>
    </article>
  )
}
