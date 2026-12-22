use super::Missing;
use crate::analysis::weaknesses;
use crate::data::{fixture, game, name, site};
use crate::eleven::{Lineup, lineup_note};
use crate::fmt::{day, matchday, percent};
use crate::i18n::pick;
use crate::matchup::{Outcome, Venue, matchup};
use crate::parts::{Choice, ClubLink, Crest, Outlook};
use crate::router::duel;
use crate::showdown::Meetings;
use crate::t;
use crate::words::metric;
use leptos::prelude::*;

#[component]
pub fn GamePage(id: String) -> impl IntoView {
    let (Some(m), Some(f)) = (game(&id), fixture(&id)) else { return view! { <Missing/> }.into_any() };
    let sides = [(m.home.as_str(), m.away.as_str(), Venue::Home), (m.away.as_str(), m.home.as_str(), Venue::Away)];
    let tab = RwSignal::new("lineups");
    let (x, y, p) = f.top_scores[0];
    let p = percent(p);
    view! {
        <header class="wrap opening">
            <p class="soft">{matchday(m.matchday)}", "{day(&m.date)}</p>
            <h1 class="fixture" tabindex="-1"><Crest id=m.home.clone()/><span>{name(&m.home)}</span><i>"\u{2013}"</i><span>{name(&m.away)}</span><Crest id=m.away.clone()/></h1>
            <div class="narrow-box"><Outlook id=&m.id plain=true/></div>
            <p class="fine">{t!("Likeliest score {x}\u{2013}{y}, at {p}.", "Wahrscheinlichstes Ergebnis {x}:{y}, mit {p}.", "Risultato più probabile: {x}-{y} ({p}).")}</p>
            <Choice label=pick("View", "Ansicht", "Vista") options=vec![("lineups", pick("Line-ups", "Aufstellungen", "Formazioni")), ("keys", pick("How to win", "So geht der Sieg", "Come si vince")), ("past", pick("Past games", "Bisherige Duelle", "Precedenti"))] value=tab on_pick=move |v| tab.set(v)/>
        </header>
        <section class="wrap">{move || if tab.get() == "lineups" {
            view! { <div class="two">{sides.map(|(t, _, _)| view! { <div><h2 class="center"><ClubLink id=t/></h2><Lineup id=t/></div> }).collect_view()}</div><p class="fine center">{lineup_note()}</p> }.into_any()
        } else if tab.get() == "past" {
            view! { <div class="narrow center-box"><Meetings a=&m.home b=&m.away/><p class="fine center">{pick("Serie A games since 2021.", "Spiele in der Serie A seit 2021.", "Partite di Serie A dal 2021.")}</p></div> }.into_any()
        } else {
            view! { <div class="two">{sides.map(|(t, rival, venue)| {
                let mut threats: Vec<_> = site().players.iter().filter(|p| p.team == t && !p.left && p.apps.unwrap_or(0) >= 5).map(|p| (p, matchup(p, rival, venue))).filter(|x| matches!(x.1.outcome, Outcome::Goals { .. })).collect();
                threats.sort_by(|a, b| b.1.chance.total_cmp(&a.1.chance));
                let weak = weaknesses(rival);
                let them = name(rival);
                view! { <div>
                    <h2><ClubLink id=t/></h2>
                    <p class="soft">{if weak.is_empty() { t!("{them} have no clear weak spot.", "{them} hat keine klare Schwachstelle.", "{them}: nessun punto debole chiaro.") } else { t!("Where {them} are weak", "Wo {them} schwach ist", "Dove soffre {them}") }}</p>
                    <ul class="chips">{weak.into_iter().map(|f| view! { <li>{metric(f.metric)}</li> }).collect_view()}</ul>
                    <h3>{pick("Most likely to score", "Höchste Torchance", "Più probabile che segni")}</h3>
                    <ol class="odds">{threats.into_iter().take(5).map(|(p, x)| view! { <li><a href=duel(&p.id, rival, venue.code())><Crest id=p.team.clone()/><span class="name">{p.name.clone()}</span><span class="lane" aria-hidden="true"><i style=format!("width:{:.1}%", x.chance * 100.)></i></span><span class="num">{percent(x.chance)}</span></a></li> }).collect_view()}</ol>
                </div> }
            }).collect_view()}</div> }.into_any()
        }}</section>
    }.into_any()
}
