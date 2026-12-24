use crate::{
    approach::{self, Approach, FilmCredits, film},
    browser::calm,
    clips::notice,
    data::{name, site},
    flight::{Flight, venue},
    fmt::day,
    i18n::{code, lang, pick},
    parts::{Crest, Outlook},
    tour::{Tour, TourCredits, shots},
};
use leptos::{
    html::{Button, Iframe},
    prelude::*,
};
use model::site::SiteMatch;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Flying,
    Tour,
    Landed,
    Result,
    Video,
}

fn country() -> &'static str {
    match crate::data::rules().id {
        "premier-league" => pick("England", "England", "Inghilterra"),
        "bundesliga" => pick("Germany", "Deutschland", "Germania"),
        _ => pick("Italy", "Italien", "Italia"),
    }
}

#[component]
pub fn MatchStage(m: &'static SiteMatch) -> impl IntoView {
    let (_, stadium, city) = venue(&m.home);
    // By club, not by ground: the stands wear its colours, and some grounds have two clubs.
    let film = film(&m.home);
    // Without a model of the stadium there is nothing to fly to.
    let ground = !stadium.is_empty();
    let phase = RwSignal::new(if ground || m.video.is_some() { Phase::Idle } else { Phase::Result });
    let progress = RwSignal::new(0.);
    let player = NodeRef::<Iframe>::new();
    let skip = NodeRef::<Button>::new();
    let title = format!("{} – {}", name(&m.home), name(&m.away));
    let video = m.video.as_deref();
    let landed = RwSignal::new(false);
    let finish = Callback::new(move |arrived: bool| {
        landed.set(arrived);
        if !arrived {
            approach::stop();
        }
        phase.set(if video.is_some() {
            Phase::Video
        } else if arrived {
            Phase::Landed
        } else {
            Phase::Result
        })
    });
    let arrive = Callback::new(move |landed: bool| if landed && !shots(&m.home).is_empty() { phase.set(Phase::Tour) } else { finish.run(landed) });
    // The last picture stays behind the player until YouTube has something to show.
    let toured = RwSignal::new(false);
    let toured_out = Callback::new(move |_: bool| {
        toured.set(true);
        finish.run(true)
    });
    let key = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && matches!(phase.get_untracked(), Phase::Flying | Phase::Tour) {
            finish.run(false)
        }
    });
    on_cleanup(move || key.remove());
    Effect::new(move |_| {
        if let Some(button) = skip.get() {
            let _ = button.focus();
        }
    });
    Effect::new(move |_| {
        if let Some(p) = player.get() {
            let _ = p.focus();
        }
    });
    let score = m.score.map(|(x, y)| format!("{x} – {y}"));
    let still = calm() || !ground;
    let button = if still && video.is_some() {
        pick("Play highlights", "Highlights abspielen", "Guarda gli highlights")
    } else if still {
        pick("Show match", "Spiel anzeigen", "Mostra partita")
    } else {
        pick("Fly to the stadium", "Ins Stadion fliegen", "Vola allo stadio")
    };
    view! {
        <header class="flight-stage dark" class:grounded=!ground && video.is_none()>
            <h1 class="sr" tabindex="-1">{title.clone()}</h1>
            <Show when=move ||phase.get()==Phase::Idle || (phase.get()==Phase::Flying && progress.get()==0.)>
                <div class="flight-orbit" class:flight-still=still aria-hidden="true"></div>
            </Show>
            {film.filter(|_| still).map(|f| view! { <img class="flight-poster" src=format!("./films/{}.webp", f.id) alt=""/> })}
            {film.map(|f| view! {
                <Show when=move || matches!(phase.get(), Phase::Flying | Phase::Tour | Phase::Landed) || (phase.get() == Phase::Video && landed.get())>
                    <div class="flight-canvas flight-film"><Approach film=f done=arrive progress/></div>
                </Show>
            })}
            <Show when=move ||film.is_none() && matches!(phase.get(),Phase::Flying|Phase::Tour|Phase::Landed)>
                <div class="flight-canvas" class:flight-finish=move ||{video.is_some() && shots(&m.home).is_empty() && progress.get()>0.975 && crate::flight::still_frame().is_none()}>
                    <Flight home=&m.home away=&m.away done=arrive progress/>
                </div>
            </Show>
            <Show when=move ||matches!(phase.get(),Phase::Flying|Phase::Tour) || (phase.get()==Phase::Video && toured.get())>
                <Tour home=m.home.clone() play=Signal::derive(move || phase.get()==Phase::Tour) done=toured_out/>
            </Show>
            <Show when=move ||matches!(phase.get(),Phase::Idle|Phase::Landed|Phase::Result)>
                <div class="flight-intro">
                    <p>{day(&m.date)}</p>
                    <div class="flight-pair">
                        <span><Crest id=m.home.clone() large=true/>{name(&m.home)}</span>
                        <strong>{let score = score.clone(); move || score.clone().or_else(|| crate::live::state(m)?.score.map(|(x, y)| format!("{x} – {y}"))).unwrap_or_else(||"–".into())}</strong>
                        <span><Crest id=m.away.clone() large=true/>{name(&m.away)}</span>
                    </div>
                    <Show when=move ||phase.get()==Phase::Idle>
                        <button class="pill" type="button" on:click=move |_|if still{finish.run(false)}else{phase.set(Phase::Flying)}>{button}</button>
                    </Show>
                    <Show when=move ||phase.get()!=Phase::Idle>
                        {if let Some(v)=&m.watch{view!{<a class="pill" href=format!("https://www.youtube.com/watch?v={v}") target="_blank" rel="noopener">{pick("Watch on YouTube","Auf YouTube ansehen","Guarda su YouTube")}</a>}.into_any()}
                        else if m.score.is_some(){let videos=site().matches.iter().any(|m|m.video.is_some());view!{<p hidden=!videos>{pick("We have no video of this game.","Zu diesem Spiel haben wir kein Video.","Non abbiamo un video di questa partita.")}</p>}.into_any()}
                        else{view!{<Outlook id=&m.id plain=true/>}.into_any()}}
                    </Show>
                </div>
            </Show>
            <Show when=move ||matches!(phase.get(),Phase::Flying|Phase::Tour)>
                <button node_ref=skip class="flight-skip pill quiet" type="button" on:click=move |_|finish.run(false)>{pick("Skip","Überspringen","Salta")}</button>
            </Show>
            <Show when=move ||phase.get()==Phase::Flying && film.is_some_and(|f| f.name.contains(&progress.get()))>
                <div class="flight-caption named"><strong>{stadium}</strong></div>
            </Show>
            <Show when=move ||film.is_none() && phase.get()==Phase::Flying>
                <div class="flight-caption"><strong>{move || {
                        if progress.get() < 0.36 { country() } else if progress.get() < 0.56 { city } else { stadium }
                    }}</strong>
                    <span>{name(&m.home)}" – "{name(&m.away)}" · "{day(&m.date)}</span></div>
            </Show>
            {video.map(|v|{
                let src=format!("https://www.youtube-nocookie.com/embed/{v}?autoplay=1&playsinline=1&rel=0&hl={}",code(lang()));
                view!{<Show when=move ||phase.get()==Phase::Video>
                    <iframe node_ref=player src=src.clone() title=title.clone() allow="autoplay; encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen></iframe>
                </Show>}
            })}
        </header>
        <aside class="wrap flight-notes">
            {video.map(|v|view!{<div>
                <Show when=move ||ground && phase.get()==Phase::Idle><a class="link" href=format!("https://www.youtube.com/watch?v={v}") on:click=move |e|{e.prevent_default();finish.run(false)}>{pick("Video only","Nur Video","Solo video")}</a>" · "</Show>
                <a class="link" href=format!("https://www.youtube.com/watch?v={v}") target="_blank" rel="noopener">{pick("Open on YouTube","Auf YouTube öffnen","Apri su YouTube")}</a>
            </div><p>{notice()}</p>})}
            <details><summary>{pick("Picture sources", "Bildquellen", "Fonti delle immagini")}</summary>
            {film.map(|film| view! { <FilmCredits film/> })}
            {(ground && film.is_none()).then(||view!{<p>"NASA Blue Marble. Contains modified Copernicus Sentinel data 2026. © "<a href="https://www.openstreetmap.org/copyright">"OpenStreetMap contributors"</a>", Overture Maps. "
                {pick("The stadium is our model.","Das Stadion ist unser Modell.","Lo stadio è un nostro modello.")}</p>})}
            <TourCredits home=m.home.clone()/></details>
        </aside>
    }
}
