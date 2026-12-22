// Wording shared by the analysis, transfer and player pages.
import type { Impact, MetricId } from './analysis'
import type { Player, Transfer, TransferKind } from './data'
import { num, percent } from './format'
import { getLang, tr } from './i18n'

// Italian Wikipedia uses Italian city names. Whole words only, so club names stay intact.
const CITIES: [RegExp, string, string][] = ([
  ['Bayern Monaco', 'Bayern Munich', 'Bayern München'], ['Lipsia', 'Leipzig', 'Leipzig'], ['Strasburgo', 'Strasbourg', 'Strassburg'], ['Siviglia', 'Sevilla', 'Sevilla'],
  ['Marsiglia', 'Marseille', 'Marseille'], ['Lione', 'Lyon', 'Lyon'], ['Nizza', 'Nice', 'Nizza'], ['Francoforte', 'Frankfurt', 'Frankfurt'], ['Stoccarda', 'Stuttgart', 'Stuttgart'],
  ['Friburgo', 'Freiburg', 'Freiburg'], ['Magonza', 'Mainz', 'Mainz'], ['Colonia', 'Cologne', 'Köln'], ['Amburgo', 'Hamburg', 'Hamburg'], ['Brema', 'Bremen', 'Bremen'],
  ['Augusta', 'Augsburg', 'Augsburg'], ['Berlino', 'Berlin', 'Berlin'], ['Salisburgo', 'Salzburg', 'Salzburg'], ['Vienna', 'Vienna', 'Wien'], ['Basilea', 'Basel', 'Basel'], ['Zurigo', 'Zurich', 'Zürich'],
  ['Lucerna', 'Lucerne', 'Luzern'], ['San Gallo', 'St. Gallen', 'St. Gallen'], ['Losanna', 'Lausanne', 'Lausanne'], ['Ginevra', 'Geneva', 'Genf'], ['Lilla', 'Lille', 'Lille'], ['Tolosa', 'Toulouse', 'Toulouse'],
  ['Maiorca', 'Mallorca', 'Mallorca'], ['Barcellona', 'Barcelona', 'Barcelona'], ['Saragozza', 'Zaragoza', 'Saragossa'], ['Lisbona', 'Lisbon', 'Lissabon'], ['Anversa', 'Antwerp', 'Antwerpen'],
  ['Copenaghen', 'Copenhagen', 'Kopenhagen'], ['Spalato', 'Split', 'Split'], ['Zagabria', 'Zagreb', 'Zagreb'], ['Mosca', 'Moscow', 'Moskau'], ['Belgrado', 'Belgrade', 'Belgrad'], ['Praga', 'Prague', 'Prag'],
] as const).map(([it, en, de]) => [new RegExp(`(?<!\\p{L})${it}(?!\\p{L})`, 'u'), en, de])
export function clubName(name: string | null): string {
  if (!name) return tr('No club', 'Vereinslos', 'Svincolato')
  return getLang() === 'it' ? name : CITIES.reduce((s, [it, en, de]) => s.replace(it, tr(en, de, it.source)), name)
}

export const positionName = (p: string | null) => ({
  FW: tr('Forward', 'Stürmer', 'Attaccante'), MF: tr('Midfielder', 'Mittelfeld', 'Centrocampista'), DF: tr('Defender', 'Verteidiger', 'Difensore'), GK: tr('Goalkeeper', 'Torhüter', 'Portiere'),
})[p ?? ''] ?? tr('Not listed', 'Keine Angabe', 'Non indicato')

const kindName = (k: TransferKind) => ({
  permanent: tr('Permanent', 'Fester Transfer', 'A titolo definitivo'), bought: tr('Bought after a loan', 'Nach Leihe gekauft', 'Riscattato'), loan: tr('Loan', 'Leihe', 'Prestito'),
  loanOption: tr('Loan with option', 'Leihe mit Kaufoption', 'Prestito con diritto'), loanObligation: tr('Loan, then a purchase', 'Leihe mit Kaufpflicht', 'Prestito con obbligo'),
  free: tr('Free agent', 'Ablösefrei', 'Svincolato'), released: tr('Released', 'Vertrag aufgelöst', 'Risoluzione'), other: tr('Other', 'Anderes', 'Altro'),
})[k]
export const millions = (n: number) => (n === 0 ? tr('Free', 'Gratis', 'Gratuito') : tr(`€${num(n, n % 1 ? 1 : 0)}m`, `${num(n, n % 1 ? 1 : 0)} Mio. €`, `${num(n, n % 1 ? 1 : 0)} mln €`))
/** The type of deal. For a loan, the sum is what a later purchase would cost. */
export function deal(t: Transfer): string {
  if (t.fee === null) return kindName(t.kind)
  const later = t.kind === 'loan' || t.kind === 'loanOption' || t.kind === 'loanObligation'
  return `${kindName(t.kind)}, ${later && t.fee > 0 ? tr('later ', 'später ', 'poi ') : ''}${millions(t.fee)}`
}
/** A sum already due, as opposed to a possible later purchase. */
export const paid = (t: Transfer) => (t.kind === 'permanent' || t.kind === 'bought' ? t.fee : null)

export const impactName = (i: Impact) => ({
  hit: tr('Beating the prediction', 'Schlägt ein', 'Sopra le attese'), regular: tr('Regular', 'Stammkraft', 'Titolare'), rotation: tr('Rotation', 'Rotation', 'Rotazione'),
  fringe: tr('Hardly plays', 'Spielt kaum', 'Gioca poco'), behind: tr('Behind the prediction', 'Unter den Erwartungen', 'Sotto le attese'),
})[i]

export const metricName = (m: MetricId) => ({
  scored: tr('Goals per game', 'Tore pro Spiel', 'Gol a partita'), conceded: tr('Conceded per game', 'Gegentore pro Spiel', 'Gol subiti a partita'),
  late: tr('Conceded per game after minute 75', 'Gegentore pro Spiel ab der 76. Minute', 'Gol subiti a partita dopo il 75º'), early: tr('Conceded per game in the first 30 minutes', 'Gegentore pro Spiel in den ersten 30 Minuten', 'Gol subiti a partita nei primi 30 minuti'),
  dropped: tr('Points per game lost after leading', 'Nach Führung verspielte Punkte pro Spiel', 'Punti persi a partita dopo il vantaggio'), behind: tr('Points per game after conceding first', 'Punkte pro Spiel nach Rückstand', 'Punti a partita dopo lo svantaggio'),
  star: tr('Goals from the top scorer', 'Anteil des besten Torschützen', 'Gol del miglior marcatore'), homePoints: tr('Points per home game', 'Punkte pro Heimspiel', 'Punti a partita in casa'),
  awayPoints: tr('Points per away game', 'Punkte pro Auswärtsspiel', 'Punti a partita in trasferta'), support: tr('Goals per game from midfield and defence', 'Tore pro Spiel aus Mittelfeld und Abwehr', 'Gol a partita da centrocampo e difesa'),
})[m]
export const metricValue = (m: MetricId, v: number) => (m === 'star' ? percent(v) : num(v, 2))

/** What a club could try. General coaching ideas tied to the measure, not inside knowledge. */
export const advice = (m: MetricId, star: string) => ({
  scored: tr('Commit one more player to attacks and look for a proven scorer.', 'Einen Spieler mehr in die Angriffe schicken und einen erprobten Torjäger suchen.', 'Portare un uomo in più in attacco e cercare un bomber affidabile.'),
  conceded: tr('Keep the lines closer together and protect the area in front of the defence.', 'Enger zusammenstehen und den Raum vor der Abwehr besser schützen.', 'Tenere le linee più strette e proteggere lo spazio davanti alla difesa.'),
  late: tr('Bring on fresh legs before minute 70 and defend further from the own goal.', 'Vor der 70. Minute frische Kräfte bringen und weiter weg vom eigenen Tor verteidigen.', 'Inserire forze fresche prima del 70º e difendere più lontano dalla porta.'),
  early: tr('Start with less risk: secure passing first, press later.', 'Mit weniger Risiko beginnen: erst sicher passen, später pressen.', 'Iniziare con meno rischi: prima il possesso sicuro, poi il pressing.'),
  dropped: tr('When ahead, keep the ball longer instead of dropping back.', 'Nach einer Führung den Ball länger halten, statt sich zurückzuziehen.', 'In vantaggio, tenere di più il pallone invece di abbassarsi.'),
  behind: tr('Prepare a second plan with an extra attacker for when they fall behind.', 'Einen zweiten Plan mit zusätzlichem Angreifer für Rückstände einüben.', 'Preparare un piano B con un attaccante in più in caso di svantaggio.'),
  star: tr(`Find a second source of goals, so that a quiet day for ${star} is not decisive.`, `Eine zweite Torquelle finden, damit ein schwacher Tag von ${star} nicht entscheidet.`, `Trovare una seconda fonte di gol, così una giornata storta di ${star} non decide tutto.`),
  homePoints: tr('Take more initiative at home against teams that defend deep.', 'Zu Hause mehr Initiative zeigen, wenn der Gegner tief verteidigt.', 'In casa prendere più iniziativa contro chi si chiude.'),
  awayPoints: tr('Play away games more compactly and look for quick counter-attacks.', 'Auswärts kompakter spielen und auf schnelle Konter setzen.', 'In trasferta giocare più compatti e puntare sul contropiede.'),
  support: tr('Let midfielders arrive in the box more often and practise set pieces.', 'Mittelfeldspieler öfter in den Strafraum nachrücken lassen und Standards üben.', 'Far inserire di più i centrocampisti in area e lavorare sui calci piazzati.'),
})[m]
export const targetRoles: Partial<Record<MetricId, string[]>> = { scored: ['FW'], star: ['FW'], support: ['MF', 'DF'] }

export function age(born: string, on = new Date()): number {
  const [y, m, d] = born.split('-').map(Number)
  return on.getFullYear() - y - (on.getMonth() + 1 < m || (on.getMonth() + 1 === m && on.getDate() < d) ? 1 : 0)
}
export const shortName = (p: Player) => p.name.split(' ').slice(p.name.includes(' ') ? 1 : 0).join(' ')
