use crate::data::{fc, rules, site};
use crate::fmt::{day, num};
use crate::i18n::pick;
use crate::t;
use leptos::prelude::*;

pub fn link(url: &'static str, text: &'static str) -> impl IntoView {
    view! { <a href=url target="_blank" rel="noopener">{text}</a> }
}

#[component]
pub fn Part(title: &'static str, #[prop(optional)] open: bool, #[prop(optional, into)] id: Option<&'static str>, children: Children) -> impl IntoView {
    view! { <details class="more-block" id=id open=open><summary>{title}</summary><div>{children()}</div></details> }
}

/// What the site stores and whom the browser talks to, and where to write.
#[component]
pub fn Privacy() -> impl IntoView {
    view! {
        <Part id="privacy" title=pick("Privacy and contact", "Datenschutz und Kontakt", "Privacy e contatti")>
            <p>{pick("No cookies, no accounts, no tracking and no advertising. Your browser remembers your language and theme and keeps files for the next visit. Your club and tips stay on this device.", "Keine Cookies, keine Konten, kein Tracking, keine Werbung. Dein Browser merkt sich Sprache und Design und behält Dateien für den nächsten Besuch. Dein Klub und deine Tipps bleiben auf diesem Gerät.", "Niente cookie, account, tracciamento o pubblicità. Il browser ricorda la lingua e il tema e conserva alcuni file per la visita successiva. La tua squadra e i tuoi pronostici restano su questo dispositivo.")}</p>
            <p>{pick("The site is hosted by GitHub, which processes your IP address to deliver it. Live scores of the Serie A come from GitHub too. ", "Die Seite liegt bei GitHub. GitHub verarbeitet deine IP-Adresse, um sie auszuliefern. Auch die Live-Resultate der Serie A kommen von dort. ", "Il sito è ospitato da GitHub, che elabora il tuo indirizzo IP per fornirlo. Anche i risultati in diretta della Serie A arrivano da lì. ")}{link("https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement", pick("GitHub privacy statement", "Datenschutz von GitHub", "Privacy di GitHub"))}</p>
            <p>{pick("Highlights are loaded from YouTube only when you start one. Google then receives your IP address and may store data in your browser. ", "Highlights lädt die Seite erst von YouTube, wenn du eines startest. Google erhält dann deine IP-Adresse und kann Daten im Browser speichern. ", "I video vengono caricati da YouTube solo quando li avvii. Google riceve allora il tuo indirizzo IP e può salvare dati nel browser. ")}{link("https://policies.google.com/privacy", pick("Google privacy policy", "Datenschutz von Google", "Privacy di Google"))}</p>
            <p>{pick("Found a mistake or have a question? ", "Fehler gefunden oder eine Frage? ", "Hai trovato un errore o hai una domanda? ")}{link("https://github.com/flafliflo/serie-a-reality-check/issues", pick("Write to us on GitHub", "Schreib uns auf GitHub", "Scrivici su GitHub"))}</p>
        </Part>
    }
}

#[component]
pub fn Method() -> impl IntoView {
    let b = &site().backtest;
    let label = |y: &str| y.parse::<u32>().map_or_else(|_| y.into(), |n| format!("{n}/{:02}", (n + 1) % 100));
    let (hits, played) = model::record::calls(site().matches.iter());
    let years: Vec<&String> = b.evaluation.keys().collect();
    let misses: Vec<f64> = b.preseason.values().flat_map(|s| [s.dc.mae_bounds.0, s.dc.mae_bounds.1]).collect();
    let low = num(misses.iter().copied().fold(f64::MAX, f64::min), 0);
    let high = num(misses.iter().copied().fold(0., f64::max), 0);
    let beaten = b.preseason.iter().filter(|(_, s)| s.baseline.mae_bounds.1 < s.dc.mae_bounds.0).map(|(y, _)| label(y)).collect::<Vec<_>>().join(", ");
    let (cutoff, updated, n) = (day(&fc().preseason.cutoff), day(&site().updated), num(f64::from(fc().draws), 0));
    // First season in the data: openfootball starts later for Italy and Spain.
    let since = match rules().id { "serie-a" => 2013, "la-liga" => 2012, _ => 2010 };
    let (italy, below) = (rules().id == "serie-a", rules().below);
    let figures = site().matches.iter().any(|m| !m.figures.is_empty());
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{pick("How it works.", "So funktioniert es.", "Come funziona.")}</h1>
            <p class="lead">{t!("The model learns from every result since {since} how well each club attacks and defends, and leans slightly on each club\u{2019}s Elo rating. Then it plays the season {n} times.", "Das Modell lernt aus allen Ergebnissen seit {since}, wie gut jeder Klub angreift und verteidigt, und stützt sich ein wenig auf die Elo-Wertung. Dann spielt es die Saison {n} Mal durch.", "Il modello impara da tutti i risultati dal {since} quanto bene ogni club attacca e difende e tiene conto in piccola parte del punteggio Elo. Poi gioca la stagione {n} volte.")}</p>
        </header>
        <section class="wrap narrow prose">
            <Part title=pick("How accurate is it?", "Wie genau ist das?", "Quanto è preciso?") open=true>
                <p>{pick("We predicted each past match using only earlier results. Lower is better.", "Jedes alte Spiel nur mit früheren Ergebnissen vorhergesagt. Tiefer ist besser.", "Abbiamo previsto ogni partita passata usando solo i risultati precedenti. Più basso è meglio.")}</p>
                {(played > 0).then(|| view! { <p>{t!("This season the result it held most likely came true in {hits} of {played} games. Even a perfect model would miss many, because football is random.", "In dieser Saison traf der wahrscheinlichste Ausgang in {hits} von {played} Spielen ein. Auch ein perfektes Modell läge oft daneben, denn Fussball ist zufällig.", "In questa stagione l\u{2019}esito più probabile si è avverato in {hits} partite su {played}. Anche un modello perfetto sbaglierebbe spesso, perché il calcio è casuale.")}</p> })}
                <table><thead><tr><th scope="col">{pick("Error (log loss)", "Fehler (Log Loss)", "Errore (log loss)")}</th>{years.iter().map(|y| view! { <th scope="col" class="num">{label(y)}</th> }).collect_view()}</tr></thead>
                <tbody>{[("dc", pick("This model", "Dieses Modell", "Questo modello")), ("elo", pick("Elo ratings", "Elo-Wertung", "Punteggio Elo")), ("base", pick("League averages", "Ligadurchschnitt", "Medie del campionato"))].map(|(k, text)| view! { <tr><th scope="row">{text}</th>{b.evaluation.values().map(|e| view! { <td class="num">{e.scores.get(k).map(|s| num(s.log_loss, 3))}</td> }).collect_view()}</tr> }).collect_view()}</tbody></table>
                <p>{pick("Clearly better than league averages. The lead over Elo, a simpler system, is small enough to be chance.", "Klar besser als der Ligaschnitt. Der Vorsprung auf das einfachere Elo kann Zufall sein.", "Nettamente meglio delle medie del campionato. Il vantaggio su Elo, un sistema più semplice, è così piccolo che potrebbe essere un caso.")}</p>
                <p>{t!("Pre-season tables are much rougher: {low} to {high} points off per club.", "Tabellen vor der Saison sind viel ungenauer: {low} bis {high} Punkte daneben pro Klub.", "Le classifiche prima del via sono molto meno precise: da {low} a {high} punti di errore per club.")}{(!beaten.is_empty()).then(|| t!(" In {beaten}, repeating the previous season\u{2019}s points would have been closer.", " In {beaten} wären die Punkte der Vorsaison näher dran gewesen.", " Nel {beaten} ripetere i punti dell\u{2019}anno prima sarebbe stato più preciso."))}</p>
            </Part>
            <Part title=pick("Clubs and players", "Klubs und Spieler", "Club e giocatori")>
                <p>{t!("Recent matches count more. The August prediction uses only matches before {cutoff}, but it was calculated later in the season.", "Neuere Spiele zählen mehr. Die August-Prognose nutzt nur Spiele vor dem {cutoff}, wurde aber erst während der Saison berechnet.", "Le partite recenti contano di più. La previsione di agosto usa solo le partite prima del {cutoff}, ma è stata calcolata a stagione in corso.")}</p>
                <p>{t!("Players start from the average for their position, then last season and this one are added. Goals from the {below} count for 70%, which is our assumption.", "Spieler starten beim Durchschnitt ihrer Position, dann kommen letzte und aktuelle Saison dazu. Tore aus der {below} zählen zu 70%, das ist unsere Annahme.", "I giocatori partono dalla media del ruolo, poi si aggiungono la scorsa stagione e quella in corso. I gol in {below} valgono il 70%, ed è una nostra ipotesi.")}</p>
                <p>{pick("It does not know injuries, suspensions or minutes played. A late substitute counts like a starter. Line-ups are estimates that we have not tested.", "Verletzungen, Sperren und Spielminuten kennt es nicht. Wer spät eingewechselt wird, zählt wie ein Startspieler. Die Aufstellungen sind Schätzungen, die wir nicht getestet haben.", "Non conosce infortuni, squalifiche e minuti giocati. Chi entra nel finale conta come un titolare. Le formazioni sono stime che non abbiamo verificato.")}</p>
            </Part>
            <Part title=pick("Anticipation and match marks", "Vorfreude und Spielnoten", "Attesa e voti alle partite")>
                <p>{pick("Both run from 0 or 1 to 10 and are our own formulas. Anticipation rises with the strength of both clubs, an open result and a derby.", "Beides sind eigene Formeln mit höchstens 10 Punkten. Die Vorfreude steigt mit der Stärke beider Klubs, einem offenen Ausgang und einem Derby.", "Sono formule nostre, con un massimo di 10. L\u{2019}attesa cresce con la forza dei club, un esito aperto e un derby.")}</p>
                <p>{pick("The mark for a played game counts goals, late deciders, comebacks and surprises. The headlines are put together from the same numbers.", "Die Note für ein gespieltes Spiel zählt Tore, späte Entscheidungen, Wenden und Überraschungen. Aus denselben Zahlen entstehen die Schlagzeilen.", "Il voto a una partita giocata conta gol, reti decisive nel finale, rimonte e sorprese. Dagli stessi numeri nascono i titoli.")}</p>
            </Part>
            <Part title=super::notable::title()>{super::notable::midpoint(rules().id)}</Part>
            <Part title=pick("Shots and xG", "Schüsse und xG", "Tiri e xG")>
                <p>{pick("For the shot from a tight angle in the opening videos, the odds follow distance and angle, using a published formula: ", "Beim Schuss aus spitzem Winkel in den Startvideos folgt die Chance aus Distanz und Winkel, nach einer veröffentlichten Formel: ", "Per il tiro da posizione defilata nei video iniziali la probabilità dipende da distanza e angolo, secondo una formula pubblicata: ")}{link("https://arxiv.org/abs/2401.09940", "Davis & Robberechts, 2024")}" (CC BY 4.0). "{pick("Defenders and the goalkeeper\u{2019}s position are not included.", "Verteidiger und die Position des Torwarts sind nicht enthalten.", "Difensori e posizione del portiere non sono inclusi.")}</p>
                <p>{pick("Penalties and direct free kicks in the videos use their usual rates of about 78% and 6%. The distances in the videos are our estimates from the pitch markings.", "Für Elfmeter und direkte Freistösse in den Videos gelten die üblichen Quoten von rund 78% und 6%. Die Distanzen in den Videos haben wir anhand der Spielfeldlinien geschätzt.", "Per i rigori e le punizioni dirette dei video usiamo le medie abituali, circa il 78% e il 6%. Le distanze nei video sono nostre stime in base alle linee del campo.")}</p>
                {figures.then(|| view! { <p>{pick("xG, shots and possession of this season\u{2019}s games come from Highlightly. The forecast does not use them. Live scores are renewed about every five to ten minutes.", "xG, Schüsse und Ballbesitz der Spiele dieser Saison stammen von Highlightly. Die Prognose nutzt sie nicht. Live-Spielstände werden etwa alle fünf bis zehn Minuten erneuert.", "xG, tiri e possesso palla delle partite di questa stagione vengono da Highlightly. La previsione non li usa. I risultati in diretta si aggiornano circa ogni cinque-dieci minuti.")}</p> })}
            </Part>
            <Part title=pick("Sources, pictures and logos", "Quellen, Bilder und Logos", "Fonti, immagini e loghi")>
                {if italy {
                    view! { <p>{pick("Results and statistics: ", "Ergebnisse und Statistiken: ", "Risultati e statistiche: ")}{link("https://highlightly.net/", "Highlightly")}", "{link("https://it.wikipedia.org/wiki/Serie_A_2026-2027", "Wikipedia (it)")}", "{link("https://en.wikipedia.org/wiki/2026%E2%80%9327_Serie_A", "Wikipedia (en)")}", "{link("https://creativecommons.org/licenses/by-sa/4.0/", "CC BY-SA 4.0")}". "{pick("We combined and recalculated them; our versions carry the same licence. Fixtures and past seasons: ", "Wir haben sie zusammengeführt und neu berechnet, unsere Fassungen stehen unter derselben Lizenz. Spielplan und frühere Saisons: ", "Li abbiamo combinati e ricalcolati, con la stessa licenza. Calendario e stagioni passate: ")}{link("https://github.com/openfootball/football.json", "openfootball")}"."</p> }.into_any()
                } else if rules().id == "la-liga" {
                    view! { <p>{pick("Results, squads, appearances and scorers: ", "Ergebnisse, Kader, Einsätze und Torschützen: ", "Risultati, rose, presenze e marcatori: ")}{link("https://en.wikipedia.org/wiki/2026%E2%80%9327_La_Liga", "Wikipedia (en)")}". "{pick("Dates: ", "Termine: ", "Date: ")}{link("https://it.wikipedia.org/wiki/Primera_Divisi%C3%B3n_2026-2027_(Spagna)", "Wikipedia (it)")}", "{link("https://creativecommons.org/licenses/by-sa/4.0/", "CC BY-SA 4.0")}". "{pick("We combined and recalculated them; our versions carry the same licence. Many clubs\u{2019} articles give no appearances, so their players have no forecast. Fixtures and past seasons: ", "Wir haben sie zusammengeführt und neu berechnet, unsere Fassungen stehen unter derselben Lizenz. Bei vielen Klubs fehlen dort die Einsätze, darum haben ihre Spieler keine Prognose. Spielplan und frühere Saisons: ", "Li abbiamo combinati e ricalcolati, con la stessa licenza. Per molti club mancano le presenze, quindi i loro giocatori non hanno una previsione. Calendario e stagioni passate: ")}{link("https://github.com/openfootball/football.json", "openfootball")}"."</p> }.into_any()
                } else {
                    let page = if rules().id == "bundesliga" { "https://en.wikipedia.org/wiki/2026%E2%80%9327_Bundesliga" } else { "https://en.wikipedia.org/wiki/2026%E2%80%9327_Premier_League" };
                    view! { <p>{pick("Fixtures, results and part of the scorers: ", "Spielplan, Ergebnisse und ein Teil der Torschützen: ", "Calendario, risultati e parte dei marcatori: ")}{link("https://www.openligadb.de", "OpenLigaDB")}", "{link("https://opendatacommons.org/licenses/odbl/1-0/", "ODbL 1.0")}". "{pick("Squads, appearances and scorers: the clubs\u{2019} season articles in ", "Kader, Einsätze und Torschützen: die Saisonartikel der Klubs in ", "Rose, presenze e marcatori: le voci stagionali dei club su ")}{link(page, "Wikipedia (en)")}", "{link("https://creativecommons.org/licenses/by-sa/4.0/", "CC BY-SA 4.0")}". "{pick("We combined and recalculated them; our versions carry the same licences. Past seasons: ", "Wir haben sie zusammengeführt und neu berechnet, unsere Fassungen stehen unter denselben Lizenzen. Frühere Saisons: ", "Li abbiamo combinati e ricalcolati, con le stesse licenze. Stagioni passate: ")}{link("https://github.com/openfootball/football.json", "openfootball")}"."</p> }.into_any()
                }}
                <p>{t!("New results are checked several times a day. Last change: {updated}.", "Neue Ergebnisse mehrmals täglich. Stand: {updated}.", "I nuovi risultati vengono cercati più volte al giorno. Ultima modifica: {updated}.")}</p>
                <p>{pick("Logos are trademarks of the clubs and only identify them. ", "Logos sind Marken der Klubs und dienen nur der Kennzeichnung. ", "I loghi sono marchi dei club e servono solo a identificarli. ")}{link("https://github.com/flafliflo/serie-a-reality-check/blob/main/web/SOURCES.md", pick("All picture and logo sources", "Alle Bild- und Logoquellen", "Tutte le fonti di immagini e loghi"))}</p>
            </Part>
            <Privacy/>
        </section>
    }
}
