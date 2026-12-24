//! The Champions League: who is likely to go how far, the table of 36 and every game.
use super::Missing;
use super::matches::{game_row, split};
use super::method::{Part, link};
use crate::browser::{Share, flip};
use crate::clips::{GoalClip, WatchGoal, on_youtube};
use crate::data::{cup, name};
use crate::fmt::{day, matchday, num, percent, place, signed};
use crate::i18n::pick;
use crate::parts::{Choice, Crest};
use crate::router::{at, to};
use crate::t;
use leptos::html::Ol;
use leptos::prelude::*;
use model::cup::{ALIVE, Club, Cup, DIRECT, Game, PHASE};
use model::site::GoalKind;

fn data() -> &'static Cup {
    cup().expect("only drawn with the data of the cup")
}

fn club_url(c: &Club) -> String {
    to("team", &c.slug)
}

/// Play-offs or better, round of 16, quarter-finals, semi-finals, final, title.
fn stages() -> [&'static str; 6] {
    pick(
        ["Top 24", "Round of 16", "Quarter-finals", "Semi-finals", "Final", "Title"],
        ["Top 24", "Achtelfinal", "Viertelfinal", "Halbfinal", "Final", "Titel"],
        ["Prime 24", "Ottavi", "Quarti", "Semifinali", "Finale", "Titolo"],
    )
}

/// Matchday of the league phase, or the name of the round after it.
fn round(k: usize) -> String {
    if k <= PHASE { matchday(k) } else { pick(["Play-offs", "Round of 16", "Quarter-finals", "Semi-finals", "Final"], ["Playoffs", "Achtelfinal", "Viertelfinal", "Halbfinal", "Final"], ["Spareggi", "Ottavi", "Quarti", "Semifinali", "Finale"])[(k - PHASE - 1).min(4)].into() }
}

pub fn cup_page(page: &str, arg: &str) -> AnyView {
    match page {
        "home" => view! { <Home/> }.into_any(),
        "season" => view! { <Table/> }.into_any(),
        "matches" => view! { <Matches/> }.into_any(),
        "forecast" => view! { <Odds/> }.into_any(),
        "team" => data().clubs.iter().find(|c| c.slug == arg).map_or_else(|| view! { <Missing/> }.into_any(), |c| view! { <OneClub c/> }.into_any()),
        "match" => data().games.iter().find(|g| g.slug == arg).map_or_else(|| view! { <Missing/> }.into_any(), |g| view! { <OneGame g/> }.into_any()),
        "method" => view! { <Method/><section class="wrap narrow prose"><super::method::Privacy/></section> }.into_any(),
        _ => view! { <Missing/> }.into_any(),
    }
}

/// The likeliest clubs of every round, fewer and larger towards the title.
#[component]
fn Road() -> impl IntoView {
    let rows = model::cup::STAGES.into_iter().enumerate().skip(1).map(|(stage, n)| {
        let clubs = data().by_stage(stage).into_iter().take(n).map(|c| {
            let (who, chance) = (name(&c.id), percent(c.now.stages[stage]));
            let tip = format!("{who}, {chance}");
            view! { <li><a href=club_url(c) title=tip><Crest id=c.id.clone()/><span class="sr">{who}</span><small>{chance}</small></a></li> }
        }).collect_view();
        view! { <section style=format!("--n:{n}")><h3>{stages()[stage]}</h3><ol>{clubs}</ol></section> }
    }).collect_view();
    view! { <div class="road">{rows}</div> }
}

/// The question and the three favourites. The front page draws the same thing while its crests fly into place.
pub fn top(draws: u32, k: usize, first: Vec<(&'static str, String, f64)>, to: impl Fn(&str, &str) -> String) -> AnyView {
    let n = num(draws.into(), 0);
    view! {
        <section class="cup-top dark"><div class="wrap center">
            <h1 tabindex="-1">{pick("Who wins the Champions League?", "Wer gewinnt die Champions League?", "Chi vince la Champions League?")}</h1>
            <p class="lead">{t!("Played {n} times, with every result up to matchday {k}.", "{n} Mal durchgespielt, mit allen Resultaten bis zum {k}. Spieltag.", "Simulata {n} volte, con tutti i risultati fino alla {k}ª giornata.")}</p>
            <ol class="podium">{first.into_iter().map(|(id, url, chance)| view! { <li><a href=url><Crest id=id large=true/><strong>{percent(chance)}</strong><span>{name(id)}</span></a></li> }).collect_view()}</ol>
            <p class="ways"><a class="pill" href=to("forecast", "")>{pick("All chances", "Alle Chancen", "Tutte le probabilità")}</a><a class="more" href=to("season", "")>{pick("See the table", "Tabelle ansehen", "Guarda la classifica")}</a></p>
        </div></section>
    }.into_any()
}

#[component]
fn Home() -> impl IntoView {
    let d = data();
    let k = d.matchday();
    let next = d.next();
    let when = round(d.coming());
    let more = d.surprise().map(|c| (c, signed(c.now.points - c.before.points, 0)));
    view! {
        {top(d.draws, k, d.by_stage(5).into_iter().take(3).map(|c| (c.id.as_str(), club_url(c), c.now.title())).collect(), to)}
        <section class="band"><div class="wrap center">
            <h2>{pick("The likeliest road to the title.", "So geht es wohl weiter.", "La strada più probabile.")}</h2>
            <Road/>
        </div></section>
        {(!next.is_empty()).then(|| view! { <section class="band grey"><div class="wrap">
            <div class="head"><h2>{when}</h2><a class="more" href=to("matches", "")>{pick("All games", "Alle Spiele", "Tutte le partite")}</a></div>
            <ol class="fixtures">{next.into_iter().take(4).enumerate().map(|(i, g)| row(i, g)).collect_view()}</ol>
        </div></section> })}
        {more.map(|(c, extra)| { let club = name(&c.id); view! { <section class="band surprise"><a class="wrap" href=club_url(c)>
            <Crest id=c.id.clone() large=true/>
            <h2>{t!("{club} surprise everyone.", "{club} überrascht alle.", "La sorpresa: {club}.")}</h2>
            <p class="lead">{t!("{extra} points more than we expected before the start.", "{extra} Punkte zu dem, was wir vor dem Start erwartet haben.", "{extra} punti rispetto a quanto previsto prima del via.")}</p>
        </a></section> } })}
    }
}

fn row(i: usize, g: &'static Game) -> impl IntoView {
    game_row(i, to("match", &g.slug), &g.date, &g.home, &g.away, g.score, g.chance, None, None)
}

#[component]
fn Table() -> impl IntoView {
    let d = data();
    let part = |from: usize, to: usize, title: &'static str| view! {
        <tbody>
            <tr class="zone"><th colspan="7" scope="rowgroup">{title}</th></tr>
            {d.clubs[from..to.min(d.clubs.len())].iter().enumerate().map(|(i, c)| view! { <tr>
                <td class="place">{from + i + 1}</td>
                <th scope="row"><a class="club" href=club_url(c)><Crest id=c.id.clone()/><span>{name(&c.id)}</span></a></th>
                <td class="num wide">{c.played}</td>
                <td class="num wide">{format!("{}:{}", c.goals, c.against)}</td>
                <td class="num strong">{c.points}</td>
                <td class="num wide">{percent(c.now.direct)}</td>
                <td class="num">{percent(c.now.stages[0])}</td>
            </tr> }).collect_view()}
        </tbody>
    };
    let (lead, points) = (name(&d.clubs[0].id), d.clubs[0].points);
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{pick("36 clubs, one table.", "36 Klubs, eine Tabelle.", "36 squadre, una classifica.")}</h1>
            <p class="lead">{t!("{lead} lead with {points} points. The first eight will go straight to the round of 16.", "{lead} führt mit {points} Punkten. Die ersten acht kommen direkt ins Achtelfinal.", "{lead} in testa con {points} punti. Le prime otto andranno dritte agli ottavi.")}</p>
        </header>
        <section class="wrap"><table class="final cup-table">
            <thead><tr>
                <th scope="col"><span class="sr">{pick("Place", "Platz", "Posizione")}</span></th><th scope="col">{pick("Club", "Klub", "Club")}</th>
                <th scope="col" class="num wide">{pick("Games", "Spiele", "Partite")}</th><th scope="col" class="num wide">{pick("Goals", "Tore", "Gol")}</th><th scope="col" class="num">{pick("Points", "Punkte", "Punti")}</th>
                <th scope="col" class="num wide">{pick("Chance of top 8", "Chance auf Top 8", "Prime 8")}</th><th scope="col" class="num">{pick("Top 24", "Top 24", "Prime 24")}</th>
            </tr></thead>
            {part(0, DIRECT, pick("Straight to the round of 16", "Direkt ins Achtelfinal", "Direttamente agli ottavi"))}
            {part(DIRECT, ALIVE, pick("Play-offs", "Playoffs", "Spareggi"))}
            {part(ALIVE, d.clubs.len(), if d.coming() <= PHASE && d.games.iter().any(|g| g.matchday <= PHASE && g.score.is_none()) { pick("Out for now", "Zurzeit draussen", "Fuori, per ora") } else { pick("Out", "Ausgeschieden", "Eliminate") })}
        </table></section>
    }
}

#[component]
fn Matches() -> impl IntoView {
    let d = data();
    let last = d.games.iter().map(|g| g.matchday).max().unwrap_or(1);
    let at = RwSignal::new(d.coming());
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{pick("Nights in Europe.", "Europäische Nächte.", "Notti europee.")}</h1>
            <p class="lead">{pick("Every game, with the chances of both clubs.", "Jedes Spiel, mit den Chancen beider Klubs.", "Ogni partita, con le probabilità di tutte e due.")}</p>
        </header>
        <section class="wrap">
            <div class="head"><h2>{move || round(at.get())}</h2><div class="steps">
                <button type="button" class="round-button" aria-label=pick("Previous round", "Vorige Runde", "Turno precedente") disabled=move || at.get() <= 1 on:click=move |_| at.update(|k| *k -= 1)><i class="to-left"></i></button>
                <button type="button" class="round-button" aria-label=pick("Next round", "Nächste Runde", "Turno successivo") disabled=move || at.get() == last on:click=move |_| at.update(|k| *k += 1)><i></i></button>
            </div></div>
            {move || {
                let mut games: Vec<&'static Game> = d.games.iter().filter(|g| g.matchday == at.get()).collect();
                games.sort_by_key(|g| (&g.date, &g.id));
                view! { <ol class="fixtures">{games.into_iter().enumerate().map(|(i, g)| row(i, g)).collect_view()}</ol> }
            }}
        </section>
    }
}

#[component]
fn Odds() -> impl IntoView {
    const IDS: [&str; 6] = ["alive", "last16", "quarter", "semi", "final", "title"];
    let (stage, when, all) = (RwSignal::new("title"), RwSignal::new("now"), RwSignal::new(false));
    let list = NodeRef::<Ol>::new();
    let best = data().by_stage(5)[0];
    let (club, chance) = (name(&best.id), percent(best.now.title()));
    let of = |c: &Club, when: &str, stage: &str| {
        let k = IDS.iter().position(|x| *x == stage).unwrap_or(5);
        if when == "now" { c.now.stages[k] } else { c.before.stages[k] }
    };
    let rows = move || {
        let (s, w) = (stage.get(), when.get());
        let mut v: Vec<&'static Club> = data().clubs.iter().collect();
        v.sort_by(|a, b| of(b, w, s).total_cmp(&of(a, w, s)));
        let top = of(v[0], w, s).max(0.01);
        v.into_iter().take(if all.get() { 36 } else { 12 }).map(|c| {
            let p = of(c, w, s);
            view! { <li data-key=c.id.clone()><a href=club_url(c)><Crest id=c.id.clone()/><span class="name">{name(&c.id)}</span>
                <span class="bar" aria-hidden="true"><i style=format!("width:{:.1}%", p / top * 100.)></i></span><b>{percent(p)}</b></a></li> }
        }).collect_view()
    };
    let animate = move |change: Box<dyn FnOnce()>| flip(list.get_untracked().map(|l| (*l).clone().into()), change);
    view! {
        <header class="wrap opening"><h1 tabindex="-1">{t!("{club}: {chance} for the title.", "{club}: {chance} für den Titel.", "{club}: {chance} per il titolo.")}</h1></header>
        <section class="wrap narrow">
            <div class="controls">
                <Choice label=pick("Forecast date", "Stand der Prognose", "Data della previsione") options=vec![("now", pick("Now", "Jetzt", "Ora")), ("before", pick("Before the start", "Vor dem Start", "Prima del via"))] value=when on_pick=move |v| animate(Box::new(move || when.set(v)))/>
                <Choice label=pick("Chance of", "Chance auf", "Probabilità di") options=(1..6).rev().map(|i| (IDS[i], stages()[i])).collect() value=stage on_pick=move |v| animate(Box::new(move || stage.set(v)))/>
            </div>
            <ol class="odds-list" node_ref=list>{rows}</ol>
            <p class="center"><button type="button" class="link" hidden=move || all.get() on:click=move |_| all.set(true)>{pick("Show all 36 clubs", "Alle 36 Klubs anzeigen", "Mostra tutte le 36 squadre")}</button></p>
        </section>
    }
}

#[component]
fn OneClub(c: &'static Club) -> impl IntoView {
    let d = data();
    let (club, rank, points) = (name(&c.id), place(d.place(&c.id)), c.points);
    let (then, today) = (num(c.before.points, 0), num(c.now.points, 0));
    let mut games: Vec<&'static Game> = d.games.iter().filter(|g| g.home == c.id || g.away == c.id).collect();
    games.sort_by_key(|g| &g.date);
    let title = club.clone();
    view! {
        <header class="wrap opening">
            <Crest id=c.id.clone() large=true/>
            <h1 tabindex="-1">{title}</h1>
            <p class="lead">{t!("{points} points, {rank}. We expected {then} points after eight games, now it looks like {today}.", "{points} Punkte, {rank}. Erwartet haben wir {then} Punkte nach acht Spielen, jetzt sieht es nach {today} aus.", "{points} punti, {rank}. Ne avevamo previsti {then} dopo otto partite, ora sembrano {today}.")}</p>
            <div class="actions"><Share title=club.clone()/></div>
            {c.home.as_ref().map(|(league, slug)| {
                let league_name = model::rules::by_id(league).map_or("", |r| r.name);
                view! { <a class="more" href=at(league, "team", slug)>{t!("{club} in the {league_name}", "{club} in der {league_name}", "{club} in {league_name}")}</a> }
            })}
        </header>
        <section class="wrap narrow">
            <h2 class="center">{pick("How far will they go?", "Wie weit geht es?", "Fin dove arriva?")}</h2>
            <table class="stages">
                <thead><tr><th scope="col"><span class="sr">{pick("Round", "Runde", "Turno")}</span></th><th scope="col" class="num">{pick("Before", "Vorher", "Prima")}</th><th scope="col" class="num">{pick("Now", "Jetzt", "Ora")}</th></tr></thead>
                <tbody>{stages().into_iter().enumerate().map(|(i, s)| {
                    let (a, b) = (c.before.stages[i], c.now.stages[i]);
                    view! { <tr><th scope="row">{s}<span class="bar" aria-hidden="true"><i style=format!("width:{:.1}%", b * 100.)></i><u style=format!("left:{:.1}%", a * 100.)></u></span></th><td class="num">{percent(a)}</td><td class="num strong">{percent(b)}</td></tr> }
                }).collect_view()}</tbody>
            </table>
            <p class="fine center">{pick("The bar shows today, the line the forecast before the start.", "Der Balken zeigt heute, der Strich die Prognose vor dem Start.", "La barra mostra oggi, la linea la previsione prima del via.")}</p>
        </section>
        <section class="wrap band"><h2 class="center">{pick("Games", "Spiele", "Partite")}</h2><ol class="fixtures">{games.into_iter().enumerate().map(|(i, g)| row(i, g)).collect_view()}</ol></section>
    }
}

/// "45+2" comes before "46".
fn minute(m: &str) -> (u16, u16) {
    let mut parts = m.split('+').map(|p| p.trim().parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

#[component]
fn OneGame(g: &'static Game) -> impl IntoView {
    let (home, away) = (name(&g.home), name(&g.away));
    let title = match g.score {
        Some((x, y)) => t!("{home} {x}\u{2013}{y} {away}", "{home} {x}:{y} {away}", "{home} {x}-{y} {away}"),
        None => format!("{home} \u{2013} {away}"),
    };
    let mut goals: Vec<_> = g.goals.iter().collect();
    goals.sort_by_key(|x| minute(&x.minute));
    let (mut x, mut y) = (0, 0);
    let film = g.video.as_deref();
    // What plays: nothing, the whole video, or the goal with this number.
    let open = RwSignal::new(None::<Option<usize>>);
    let toggle = move |what: Option<usize>| open.update(|o| *o = if *o == Some(what) { None } else { Some(what) });
    let all = Signal::derive(move || open.get() == Some(None));
    let named = format!("Highlights: {home} \u{2013} {away}");
    let side = |id: &'static String| data().club(id).map(|c| view! { <a href=club_url(c)><Crest id=id.clone() large=true/><span>{name(id)}</span></a> });
    view! {
        <header class="wrap opening">
            <p class="soft">{round(g.matchday)}", "{day(&g.date)}</p>
            <h1 class="sr" tabindex="-1">{title}</h1>
            <div class="tie">{side(&g.home)}<b aria-hidden="true">{g.score.map_or("\u{2013}".into(), |(x, y)| format!("{x} \u{2013} {y}"))}</b>{side(&g.away)}</div>
            {film.map(|video| view! {
                <button type="button" class="pill" aria-expanded=move || all.get().to_string() on:click=move |_| toggle(None)>{move || if all.get() { pick("Close highlights", "Highlights schliessen", "Chiudi gli highlights") } else { pick("Play highlights", "Highlights abspielen", "Guarda gli highlights") }}</button>
                <Show when=move || all.get()><div class="narrow-film"><GoalClip video clip=None title=named.clone()/></div></Show>
            })}
            {g.watch.as_deref().filter(|_| film.is_none()).map(|v| view! { <a class="pill" href=on_youtube(v) target="_blank" rel="noopener">{pick("Highlights on YouTube", "Highlights auf YouTube", "Highlights su YouTube")}</a> })}
            <div class="actions"><Share title=format!("{home} – {away}")/></div>
            {g.chance.map(|p| view! { <div class="narrow-box outlook">{split(p)}</div><p class="fine">{pick("Home win, draw, away win.", "Heimsieg, Remis, Auswärtssieg.", "Vittoria in casa, pari, vittoria in trasferta.")}</p> })}
        </header>
        {g.score.map(|s| view! { <section class="wrap narrow">
            <h2>{pick("Goals", "Tore", "Gol")}</h2>
            {g.goals.is_empty().then(|| view! { <p class="soft">{if s == (0, 0) { pick("No goals.", "Keine Tore.", "Nessun gol.") } else { pick("Scorers unavailable.", "Torschützen fehlen.", "Marcatori non disponibili.") }}</p> })}
            <ol class="flight-goals">{goals.into_iter().enumerate().map(|(i, goal)| {
                if goal.home { x += 1 } else { y += 1 }
                let kind = match goal.kind { GoalKind::Goal => "", GoalKind::Penalty => pick("Penalty", "Penalty", "Rigore"), GoalKind::Own => pick("Own goal", "Eigentor", "Autogol") };
                let id = if goal.home { &g.home } else { &g.away };
                let clip = film.zip(goal.clip);
                let shown = Signal::derive(move || open.get() == Some(Some(i)));
                let title = { let (who, minute) = (&goal.player, &goal.minute); t!("{who}, minute {minute}", "{who}, Minute {minute}", "{who}, minuto {minute}") };
                let label = { let title = &title; t!("Watch the goal: {title}", "Tor ansehen: {title}", "Guarda il gol: {title}") };
                view! { <li class:flight-away=!goal.home><span class="flight-scorer"><Crest id=id.clone()/><span class="sr">{name(id)}" "</span><span>{goal.player.clone()}<small>{kind}</small></span></span><span class="flight-minute">{goal.minute.clone()}"\u{2032}"<b>{format!("{x} \u{2013} {y}")}</b></span>
                    {clip.map(|_| view! { <WatchGoal open=shown label=label on_press=move || toggle(Some(i))/> })}
                    {clip.map(|(video, clip)| view! { <Show when=move || shown.get()><GoalClip video clip=Some(clip) title=title.clone()/></Show> })}</li> }
            }).collect_view()}</ol>
        </section> })}
    }
}

#[component]
fn Method() -> impl IntoView {
    let d = data();
    let n = num(d.draws.into(), 0);
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{pick("How it works.", "So funktioniert es.", "Come funziona.")}</h1>
            <p class="lead">{t!("The model learns how strong 36 clubs and their leagues are. Then it plays the rest of the Champions League {n} times.", "Das Modell lernt, wie stark die 36 Klubs und ihre Ligen sind. Dann spielt es den Rest der Champions League {n} Mal durch.", "Il modello impara quanto sono forti le 36 squadre e i loro campionati. Poi gioca il resto della Champions League {n} volte.")}</p>
        </header>
        <section class="wrap narrow prose">
            <Part title=pick("How accurate is it?", "Wie genau ist das?", "Quanto è preciso?") open=true>
                <p>{pick("Every game was predicted using only earlier results. Lower is better.", "Jedes Spiel nur mit früheren Ergebnissen vorhergesagt. Tiefer ist besser.", "Ogni partita è stata prevista usando solo i risultati precedenti. Più basso è meglio.")}</p>
                <table><thead><tr><th scope="col">{pick("Error (log loss)", "Fehler (Log Loss)", "Errore (log loss)")}</th>{d.trials.iter().map(|t| view! { <th scope="col" class="num">{t.season.replace('-', "/")}</th> }).collect_view()}</tr></thead>
                <tbody>{[(pick("This model", "Dieses Modell", "Questo modello"), 0), (pick("Elo ratings", "Elo-Wertung", "Punteggio Elo"), 1), (pick("Averages", "Durchschnitt", "Medie"), 2)].map(|(text, k)| view! {
                    <tr><th scope="row">{text}</th>{d.trials.iter().map(|t| view! { <td class="num">{num([t.model, t.elo, t.base][k], 3)}</td> }).collect_view()}</tr>
                }).collect_view()}</tbody></table>
                <p>{pick("Clearly better than averages. Whether it beats Elo, a simpler system, is not certain yet: the difference may be chance.", "Klar besser als der Durchschnitt. Ob es das einfachere Elo schlägt, ist noch nicht sicher: Der Unterschied kann Zufall sein.", "Nettamente meglio delle medie. Se batta anche il più semplice Elo non è ancora certo: la differenza può essere un caso.")}</p>
            </Part>
            <Part title=pick("Clubs and leagues", "Klubs und Ligen", "Squadre e campionati")>
                <p>{pick("A win in a strong league counts for more. How strong a league is comes from European games since 2021. Strengths change slowly, a little more in the summer.", "Ein Sieg in einer starken Liga zählt mehr. Wie stark eine Liga ist, zeigen die Europacup-Spiele seit 2021. Stärken ändern sich langsam, im Sommer etwas mehr.", "Una vittoria in un campionato forte vale di più. La forza dei campionati viene dalle partite europee dal 2021. I valori cambiano piano, un po\u{2019} di più in estate.")}</p>
                <p>{pick("Draws for the knock-out rounds follow the rules of UEFA. Injuries and suspensions are not known to the model.", "Die Auslosung der K.-o.-Runden folgt den Regeln der UEFA. Verletzungen und Sperren kennt das Modell nicht.", "I sorteggi della fase a eliminazione seguono le regole UEFA. Il modello non conosce infortuni e squalifiche.")}</p>
            </Part>
            <Part title=pick("Sources", "Quellen", "Fonti")>
                <p>{link("https://www.openligadb.de/", "OpenLigaDB")}" (ODbL), "{link("https://github.com/openfootball", "openfootball")}" (CC0)"</p>
            </Part>
        </section>
    }
}
