use super::Missing;
use super::duel::DuelBoard;
use crate::clips::{GoalClip, WatchGoal, WatchThere};
use crate::data::{db, diff, name, player, rules};
use crate::fmt::{day, num, percent, plural};
use crate::i18n::pick;
use crate::matchup::typical;
use crate::parts::{Choice, ClubLink, Crest, Diff};
use crate::router::href;
use crate::t;
use crate::words::{age, club_name, deal, position};
use leptos::prelude::*;
use model::site::{Career, GoalKind, SitePlayer};
use model::types::Map;
use std::sync::OnceLock;

static CAREERS: OnceLock<Map<Career>> = OnceLock::new();

#[derive(Clone, Copy, PartialEq)]
enum Load {
    Waiting,
    Ready,
    Failed,
}

/// Whether this competition has careers at all.
fn known() -> bool {
    crate::file(rules().id, "careers").is_some()
}

async fn read() -> bool {
    match crate::fetch(rules().id, "careers").await {
        Ok(text) => serde_json::from_str(&text).ok().map(|c| CAREERS.get_or_init(|| c)).is_some(),
        Err(_) => false,
    }
}

/// Fetches the careers while the reader looks at a list of players, so that the next page has them at once.
pub fn warm() {
    if CAREERS.get().is_none() && known() && !crate::browser::saves_data() {
        set_timeout(|| leptos::task::spawn_local(async { read().await; }), std::time::Duration::from_millis(1500));
    }
}

fn careers() -> RwSignal<Load> {
    let state = RwSignal::new(if CAREERS.get().is_some() || !known() { Load::Ready } else { Load::Waiting });
    if state.get_untracked() == Load::Waiting {
        leptos::task::spawn_local(async move {
            state.try_set(if read().await { Load::Ready } else { Load::Failed });
        });
    }
    state
}

#[component]
fn ThisSeason(p: &'static SitePlayer) -> impl IntoView {
    let goals: Vec<_> = db().index.original(&p.team).iter().copied().flat_map(|m| {
        let home = m.home == p.team;
        m.goals.iter().filter(move |g| g.home == home && g.player == p.name && g.kind != GoalKind::Own).map(move |g| (g, m))
    }).collect();
    let open = RwSignal::new(None::<usize>);
    let moves = db().index.moves(&p.id);
    view! {
        {(!goals.is_empty()).then(|| view! {
            <h2>{pick("Every goal", "Jedes Tor", "Ogni gol")}</h2>
            <ol class="goals-list">{goals.into_iter().enumerate().map(|(i, (g, m))| {
                let them = if m.home == p.team { &m.away } else { &m.home };
                let score = m.score.map_or(String::new(), |(x, y)| format!("{x}:{y}"));
                let film = m.video.as_deref();
                let against = name(them);
                let title = { let (who, minute) = (&p.name, &g.minute); t!("{who} against {against}, minute {minute}", "{who} gegen {against}, Minute {minute}", "{who} contro {against}, minuto {minute}") };
                let shown = Signal::derive(move || open.get() == Some(i));
                let whole = g.clip.is_none();
                let label = {
                    let title = &title;
                    if whole { t!("Watch the highlights of the match: {title}", "Highlights des Spiels ansehen: {title}", "Guarda gli highlights della partita: {title}") } else { t!("Watch the goal: {title}", "Tor ansehen: {title}", "Guarda il gol: {title}") }
                };
                let there = m.watch.as_deref().filter(|_| film.is_none()).map(|video| { let title = &title; view! { <WatchThere video label=t!("Highlights on YouTube: {title}", "Highlights auf YouTube: {title}", "Highlights su YouTube: {title}")/> } });
                let minute = &g.minute;
                let hint = whole.then(|| t!("Highlights of the whole match. The goal came in minute {minute}.", "Highlights des ganzen Spiels. Das Tor fiel in Minute {minute}.", "Highlights di tutta la partita. Il gol è arrivato al minuto {minute}."));
                view! { <li><b>{g.minute.clone()}"\u{2032}"</b><Crest id=them.clone()/><span class="name">{name(them)}{(g.kind == GoalKind::Penalty).then(|| view! { <small>{pick("penalty", "Elfmeter", "rigore")}</small> })}</span><small>{score}", "{day(&m.date)}</small>
                    {film.map(|_| view! { <WatchGoal open=shown label=label on_press=move || open.update(|o| *o = if *o == Some(i) { None } else { Some(i) })/> })}
                    {there}
                    {film.map(|video| view! { <Show when=move || shown.get()>
                        <GoalClip video clip=g.clip title=title.clone() game=href("match", &m.id) hint=hint.clone()/>
                    </Show> })}
                </li> }
            }).collect_view()}</ol>
        })}
        {(!moves.is_empty()).then(|| view! {
            <h2>{pick("Transfer", "Wechsel", "Trasferimento")}</h2>
            <ul class="moves">{moves.into_iter().map(|m| {
                let (from, to) = if m.direction == "in" { (club_name(m.club.as_deref()), name(&m.team)) } else { (name(&m.team), club_name(m.club.as_deref())) };
                view! { <li><span>{t!("{from} to {to}", "{from} zu {to}", "{from} a {to}")}</span><small>{deal(m)}</small></li> }
            }).collect_view()}</ul>
        })}
    }
}

#[component]
fn CareerTable(p: &'static SitePlayer, state: RwSignal<Load>) -> impl IntoView {
    let keeper = p.position.as_deref() == Some("GK");
    move || match (state.get(), CAREERS.get().and_then(|c| c.get(&p.id))) {
        (Load::Waiting, _) => view! { <p class="soft center">{pick("Loading.", "Wird geladen.", "Caricamento.")}</p> }.into_any(),
        (Load::Failed, _) => view! { <p class="soft center">{pick("The career could not be loaded. Reload the page.", "Die Karriere konnte nicht geladen werden. Lade die Seite neu.", "Impossibile caricare la carriera. Ricarica la pagina.")}</p> }.into_any(),
        (Load::Ready, None) => view! { <p class="soft center">{pick("Wikipedia has no readable career table for this player.", "Wikipedia hat für diesen Spieler keine auswertbare Karrieretabelle.", "Wikipedia non ha una tabella della carriera leggibile per questo giocatore.")}</p> }.into_any(),
        (Load::Ready, Some(c)) => {
            let wiki = if rules().id == "serie-a" { "it" } else { "en" };
            let title = p.id.split_once(':').map_or(p.name.as_str(), |(_, title)| title);
            let source = format!("https://{wiki}.wikipedia.org/wiki/{}", js_sys::encode_uri_component(title));
            let games: u32 = c.clubs.iter().filter_map(|s| s.apps).sum();
            let goals: u32 = c.clubs.iter().filter_map(|s| s.goals).sum();
            let most = c.clubs.iter().filter_map(|s| s.apps).max().unwrap_or(1).max(1);
            view! {
                <dl class="facts"><div><dd>{games}</dd><dt>{pick("League games", "Ligaspiele", "Partite di campionato")}</dt></div>{(!keeper).then(|| view! { <div><dd>{goals}</dd><dt>{pick("League goals", "Ligatore", "Gol in campionato")}</dt></div> })}</dl>
                <ol class="career">{c.clubs.iter().rev().enumerate().map(|(i, s)| {
                    let count = |n: Option<u32>, one: &str, many: &str| n.map_or_else(|| format!("\u{2013} {many}"), |n| plural(n as usize, one, many));
                    let apps = count(s.apps, pick("game", "Spiel", "partita"), pick("games", "Spiele", "partite"));
                    let n = if keeper { count(s.conceded, pick("conceded", "Gegentor", "subito"), pick("conceded", "Gegentore", "subiti")) } else { count(s.goals, pick("goal", "Tor", "gol"), pick("goals", "Tore", "gol")) };
                    let years = s.years.replace('-', "\u{2013}");
                    let years = if let Some(end) = s.years.strip_prefix('-') { t!("until {end}", "bis {end}", "fino al {end}") } else if s.now { t!("{years} to now", "{years} bis heute", "{years} a oggi") } else { years };
                    view! { <li class:now=s.now style=format!("--w:{:.1}%;animation-delay:{}ms", f64::from(s.apps.unwrap_or(0)) / f64::from(most) * 100., i * 60)><small>{years}</small><strong>{club_name(Some(&s.club))}{s.loan.then(|| view! { <small>{pick("on loan", "Leihe", "prestito")}</small> })}</strong><span>{apps}", "{n}</span><i aria-hidden="true"></i></li> }
                }).collect_view()}</ol>
                <p class="fine"><a href=source>{pick("Career source", "Quelle der Karrieredaten", "Fonte della carriera")}" · Wikipedia"</a></p>
            }.into_any()
        }
    }
}

#[component]
pub fn Person(id: String) -> impl IntoView {
    let Some(p) = player(&id) else { return view! { <Missing/> }.into_any() };
    let state = careers();
    let keeper = p.position.as_deref() == Some("GK");
    let games = db().profiles[p.team.as_str()].games;
    let tab = RwSignal::new("now");
    let mut tabs = vec![("now", pick("Season", "Saison", "Stagione")), ("career", pick("Career", "Karriere", "Carriera")), ("duel", pick("Next opponent", "Nächster Gegner", "Prossimo avversario"))];
    tabs.retain(|t| t.0 != "career" || known());
    let years = move || (state.get() == Load::Ready).then(|| CAREERS.get()?.get(&p.id)?.born.as_deref().and_then(age)).flatten().map(|a| t!(", {a} years old", ", {a} Jahre", ", {a} anni"));
    view! {
        <header class="wrap opening person">
            <ClubLink id=p.team.clone()/>
            <h1 tabindex="-1">{p.name.clone()}</h1>
            <p class="lead">{position(p.position.as_deref())}{years}{p.left.then(|| pick(", has left the club", ", nicht mehr im Klub", ", ceduto"))}</p>
            <dl class="facts">
                <div><dd>{p.apps.map_or("\u{2013}".into(), |a| a.to_string())}</dd><dt>{t!("of {games} games", "von {games} Spielen", "su {games} partite")}</dt></div>
                {if keeper { p.conceded.map(|n| view! { <div><dd>{n}</dd><dt>{pick("conceded", "Gegentore", "subiti")}</dt></div> }).into_any() } else { view! { <div><dd>{p.goals.map_or("\u{2013}".into(), |a| a.to_string())}</dd><dt>{pick("goals", "Tore", "gol")}</dt></div> }.into_any() }}
                {p.projection.rates.as_ref().map(|r| view! { <div class="wide"><dd>{num(r.expected_goals, 1)}</dd><dt>{pick("predicted", "erwartet", "previsti")}</dt></div> })}
                {diff(p).map(|d| view! { <div><dd><Diff value=d/></dd><dt>{pick("vs predicted", "zur Prognose", "vs previsti")}</dt></div> })}
                {typical(p).map(|c| view! { <div><dd>{percent(c)}</dd><dt>{pick("scores per game", "trifft pro Spiel", "segna a partita")}</dt></div> })}
            </dl>
            <Choice label=pick("View", "Ansicht", "Vista") options=tabs value=tab on_pick=move |v| tab.set(v)/>
            {super::notable::person(&p.id).map(|line| view! { <p>{line}</p> })}
        </header>
        <section class="wrap narrow tab">{move || match tab.get() {
            "career" => view! { <CareerTable p=p state=state/> }.into_any(),
            "duel" => view! { <DuelBoard who=Signal::derive(move || p) start=None/> }.into_any(),
            _ => view! { <ThisSeason p=p/> }.into_any(),
        }}</section>
    }.into_any()
}
