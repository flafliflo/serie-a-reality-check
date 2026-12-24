use crate::analysis::by_performance;
use crate::buzz::highlight;
use crate::clips::{Kind, Reel};
use crate::data::{latest, name, next_round, now, perf, predicted_order, rank_now, rules, site};
use crate::fmt::{ordinal, percent, signed};
use crate::hero::Hero;
use crate::i18n::{article, pick, the_title};
use crate::parts::Crest;
use crate::router::{href, to};
use crate::showdown::Showdown;
use crate::t;
use leptos::prelude::*;

pub fn what(league: &str) -> String {
    t!("The {league} against a forecast that knows nothing of this season. After every matchday you see which clubs and players are beating expectations.", "Die {league} gegen eine Prognose, die von dieser Saison nichts weiss. Nach jedem Spieltag siehst du, welche Klubs und Spieler die Erwartung schlagen.", "La {league} contro una previsione che non sa nulla di questa stagione. Dopo ogni giornata vedi quali club e giocatori superano le attese.")
}

pub fn links(season: String, forecast: String) -> AnyView {
    view! { <a class="pill" href=season>{pick("See the season", "Saison ansehen", "Guarda la stagione")}</a><a class="more" href=forecast>{pick("How it will end", "Wie sie ausgeht", "Come finirà")}</a> }.into_any()
}

#[component]
pub fn Home() -> impl IntoView {
    let best = by_performance()[0];
    let (club, il) = (name(best), article(best, false));
    let (then, today) = (perf(best).preseason_rank, rank_now(best));
    let extra = signed(perf(best).diff, 0);
    let race = model::glance::by_title(site());
    let league = rules().name;
    let clubs = predicted_order().into_iter().enumerate().map(|(then, id)| (id, then, rank_now(id) - 1)).collect();
    let title = the_title();
    let top = highlight(&next_round());
    let played = latest();
    view! {
        <Hero clubs=clubs what=what(league)>
            {links(to("season", ""), to("forecast", ""))}
        </Hero>
        {top.map(|m| view! { <Showdown id=&m.id home=true/> })}
        <section class="band surprise">
            <a class="wrap" href=href("team", best)>
                <Crest id=best large=true/>
                <h2>{if then <= 3 {
                    t!("{club}: even better than expected.", "{club}: noch besser als erwartet.", "{club}: ancora meglio del previsto.")
                } else {
                    t!("Nobody saw {club} coming.", "Mit {club} hat keiner gerechnet.", "Nessuno si aspettava {il}.")
                }}</h2>
                <p class="jump"><span>{ordinal(then)}<small>{pick("predicted", "erwartet", "previsione")}</small></span><i aria-hidden="true"></i><span class="to">{ordinal(today)}<small>{pick("now", "jetzt", "adesso")}</small></span></p>
                <p class="lead">{t!("{extra} points against the prediction after {played} matchdays.", "{extra} Punkte gegenüber der Prognose nach {played} Spieltagen.", "{extra} punti rispetto alla previsione dopo {played} giornate.")}</p>
            </a>
            <p class="wrap center"><a class="more" href=to("season", "")>{pick("Watch the season unfold", "Die ganze Saison ansehen", "Guarda tutta la stagione")}</a></p>
        </section>
        <section class="band grey">
            <div class="wrap center">
                <h2>{t!("Who wins the title?", "Wer wird Meister?", "Chi vince {title}?")}</h2>
                <ol class="podium">{race.into_iter().take(3).map(|id| view! { <li><a href=href("team", id)><Crest id=id large=true/><strong>{percent(now(id).title)}</strong><span>{name(id)}</span></a></li> }).collect_view()}</ol>
                <p><a class="more" href=to("forecast", "play")>{pick("Play the season yourself", "Spiel die Saison selbst durch", "Gioca tu la stagione")}</a></p>
            </div>
        </section>
        {(rules().id == "serie-a").then(|| view! { <section class="goose dark">
            <header><img src="./photos/marassi.jpg" alt="" loading="lazy" decoding="async"/><div class="wrap head"><h2>{pick("Goose bumps.", "Gänsehaut.", "Da brividi.")}</h2><a class="more" href=to("moments", "")>{pick("All moments", "Alle Momente", "Tutti i momenti")}</a></div></header>
            <Reel kinds=&[Kind::Now, Kind::Joy] limit=8/>
            <p class="wrap fine">{pick("Background: Genoa\u{2019}s Gradinata Nord, 2023. Photo: ", "Hintergrund: die Gradinata Nord von Genoa, 2023. Foto: ", "Sfondo: la Gradinata Nord del Genoa, 2023. Foto: ")}<a href="https://commons.wikimedia.org/wiki/File:Foto_Gradinata_Nord_Genoa_2023-24.jpg" target="_blank" rel="noopener">"GiacomOC123"</a>", "<a href="https://creativecommons.org/licenses/by-sa/4.0/" target="_blank" rel="noopener">"CC BY-SA 4.0"</a></p>
        </section> })}
    }
}
