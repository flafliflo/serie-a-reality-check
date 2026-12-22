use crate::analysis::by_performance;
use crate::clips::{Kind, Reel};
use crate::data::{fc, latest, name, next_round, now, perf, rank_now};
use crate::fmt::{day, matchday, ordinal, percent, signed};
use crate::hero::Hero;
use crate::i18n::{article, pick};
use crate::parts::{Crest, Outlook};
use crate::router::href;
use crate::shooter::Shooter;
use crate::t;
use leptos::prelude::*;

#[component]
pub fn Home() -> impl IntoView {
    let best = by_performance()[0];
    let (club, il) = (name(best), article(best, false));
    let (then, today) = (perf(best).preseason_rank, rank_now(best));
    let extra = signed(perf(best).diff, 0);
    let mut race: Vec<&'static str> = fc().current.teams.keys().map(String::as_str).collect();
    race.sort_by(|a, b| now(b).title.total_cmp(&now(a).title));
    let round = next_round();
    let first = round.first().map(|m| (matchday(m.matchday), day(&m.date)));
    let played = latest();
    view! {
        <Hero/>
        <Shooter/>
        <section class="band surprise">
            <a class="wrap" href=href("team", best)>
                <Crest id=best/>
                <h2>{t!("Nobody saw {club} coming.", "Mit {club} hat keiner gerechnet.", "Nessuno si aspettava {il}.")}</h2>
                <p class="jump"><span>{ordinal(then)}<small>{pick("predicted", "erwartet", "previsione")}</small></span><i aria-hidden="true"></i><span class="to">{ordinal(today)}<small>{pick("now", "jetzt", "adesso")}</small></span></p>
                <p class="lead">{t!("{extra} points against the prediction after {played} matchdays.", "{extra} Punkte gegenüber der Prognose nach {played} Spieltagen.", "{extra} punti rispetto alla previsione dopo {played} giornate.")}</p>
            </a>
            <p class="wrap center"><a class="more" href="#/season">{pick("Watch the season unfold", "Die ganze Saison ansehen", "Guarda tutta la stagione")}</a></p>
        </section>
        <section class="band grey">
            <div class="wrap center">
                <h2>{pick("Who wins the title?", "Wer wird Meister?", "Chi vince lo scudetto?")}</h2>
                <ol class="podium">{race.into_iter().take(3).map(|id| view! { <li><a href=href("team", id)><Crest id=id/><strong>{percent(now(id).title)}</strong><span>{name(id)}</span></a></li> }).collect_view()}</ol>
                <p><a class="more" href="#/forecast/play">{pick("Play the season yourself", "Spiel die Saison selbst durch", "Gioca tu la stagione")}</a></p>
            </div>
        </section>
        <section class="goose dark">
            <header><div class="wrap head"><h2>{pick("Goose bumps.", "Gänsehaut.", "Da brividi.")}</h2><a class="more" href="#/moments">{pick("All moments", "Alle Momente", "Tutti i momenti")}</a></div></header>
            <Reel kinds=&[Kind::Now, Kind::Joy] limit=8/>
            <p class="wrap fine">{pick("Background: Genoa\u{2019}s Gradinata Nord, 2023. Photo: ", "Hintergrund: die Gradinata Nord von Genoa, 2023. Foto: ", "Sfondo: la Gradinata Nord del Genoa, 2023. Foto: ")}<a href="https://commons.wikimedia.org/wiki/File:Foto_Gradinata_Nord_Genoa_2023-24.jpg" target="_blank" rel="noopener">"GiacomOC123"</a>", "<a href="https://creativecommons.org/licenses/by-sa/4.0/" target="_blank" rel="noopener">"CC BY-SA 4.0"</a></p>
        </section>
        {first.map(|(title, date)| view! {
            <section class="band">
                <div class="wrap head"><h2>{title}</h2><p>{t!("From {date}", "Ab {date}", "Dal {date}")}</p></div>
                <div class="shelf">{round.into_iter().map(|m| view! { <Outlook id=&m.id/> }).collect_view()}</div>
            </section>
        })}
    }
}
