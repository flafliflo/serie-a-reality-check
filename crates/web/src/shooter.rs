//! "Your shot": tap the pitch, see the odds, watch the ball. Keeps a tally of goals against the odds.
use crate::fmt::{num, percent, plural, signed};
use crate::i18n::pick;
use crate::scene::{POST, WIDTH, goal_angle, goal_distance};
use crate::stage::{Ending, Play, Stage, StageView, shot_chance};
use crate::t;
use leptos::prelude::*;

#[derive(Clone, Copy, Default)]
struct Tally {
    shots: u32,
    goals: u32,
    odds: f64,
}

/// A shot from here with a random ending that follows the odds.
fn shoot(x: f64, y: f64) -> Play {
    let r = js_sys::Math::random;
    let mid = WIDTH / 2.;
    let side = if r() < 0.5 { -1. } else { 1. };
    let (ending, at) = if r() < shot_chance(x, y) {
        (Ending::Goal, (mid + side * (POST - 0.35 - r() * 1.3), 0.25 + r() * 1.9))
    } else if r() < 0.55 {
        (Ending::Saved, (mid + side * r() * 2., 0.4 + r() * 1.3))
    } else {
        (Ending::Wide, (mid + side * (POST + 0.5 + r() * 2.2), 0.4 + r() * 2.6))
    };
    Play { route: vec![(x, y)], ending, at, attack: "#2997ff".into(), keeper: "#c8c8cc".into(), aim: true }
}

#[component]
pub fn Shooter() -> impl IntoView {
    let stage = StoredValue::new_local(Stage::new());
    let spot = RwSignal::new(None::<(f64, f64)>);
    let flying = RwSignal::new(None::<Ending>);
    let seen = RwSignal::new(None::<Ending>);
    let tally = RwSignal::new(Tally::default());
    stage.with_value(|s| s.on_arrival(move || {
        let (Some((x, y)), Some(end)) = (spot.get_untracked(), flying.get_untracked()) else { return };
        flying.set(None);
        seen.set(Some(end));
        tally.update(|t| {
            t.shots += 1;
            t.goals += u32::from(end == Ending::Goal);
            t.odds += shot_chance(x, y);
        });
    }));
    let fire = move |(x, y): (f64, f64)| {
        if flying.get_untracked().is_some() {
            return;
        }
        let play = shoot(x, y);
        spot.set(Some((x, y)));
        flying.set(Some(play.ending));
        seen.set(None);
        stage.with_value(|s| s.play(play));
    };
    let chance = Signal::derive(move || spot.get().map_or(0., |(x, y)| shot_chance(x, y)));
    let result = move || match seen.get() {
        Some(Ending::Goal) => pick("Goal.", "Tor.", "Gol."),
        Some(Ending::Saved) => pick("Saved.", "Gehalten.", "Parata."),
        Some(Ending::Wide) => pick("Wide.", "Vorbei.", "Fuori."),
        None => "",
    };
    let label = move || if seen.get().is_some() { result() } else { pick("Football pitch", "Fussballfeld", "Campo da calcio") };
    // From the keyboard: a few typical places.
    let places = [(99., 34.), (94., 34.), (88., 24.), (82., 38.), (97., 48.)];
    let turn = StoredValue::new(0usize);
    let next = move |_: web_sys::MouseEvent| {
        if tally.get_untracked().shots == 0 {
            fire((94., 34.));
        } else {
            turn.update_value(|t| *t += 1);
            fire(places[turn.get_value() % places.len()]);
        }
    };
    view! {
        <section class="shooter dark">
            <div class="wrap head">
                <h2>{pick("Your shot.", "Dein Schuss.", "Il tuo tiro.")}</h2>
                <p>{pick("Tap the pitch. Every spot has its odds.", "Tippe aufs Feld. Jede Stelle hat ihre Chance.", "Tocca il campo. Ogni punto ha la sua probabilità.")}</p>
            </div>
            <div class="pitch">
                <StageView stage=stage label=Signal::derive(move || label().to_string()) on_spot=Callback::new(fire)/>
                <p class="shout" aria-live="polite" class:on=move || seen.get().is_some()>{result}</p>
            </div>
            <dl class="wrap readout still">
                <div><dt>{pick("Distance", "Distanz", "Distanza")}</dt><dd>{move || spot.get().map_or("\u{2013}".into(), |(x, y)| format!("{} m", num(goal_distance(x, y), 0)))}</dd></div>
                <div><dt>{pick("Angle", "Winkel", "Angolo")}</dt><dd>{move || spot.get().map_or("\u{2013}".into(), |(x, y)| format!("{}°", num(goal_angle(x, y).to_degrees(), 0)))}</dd></div>
                <div class="xg"><dt>{pick("Chance of a goal", "Torchance", "Probabilità di gol")}</dt><dd>{move || if spot.get().is_some() { percent(chance.get()) } else { "\u{2013}".into() }}</dd></div>
            </dl>
            // One button for good, so it keeps the focus between shots.
            <p class="wrap tally">
                {move || {
                    let Tally { shots, goals, odds } = tally.get();
                    (shots > 0).then(|| {
                        let (n, o, d) = (num(f64::from(goals), 0), num(odds, 1), signed(f64::from(goals) - odds, 1));
                        let from = plural(shots as usize, pick("shot", "Schuss", "tiro"), pick("shots", "Schüssen", "tiri"));
                        view! { <span>{t!("You: {n} from {from}, {o} expected ({d}).", "Du: {n} aus {from}, erwartet {o} ({d}).", "Tu: {n} su {from}, attesi {o} ({d}).")}</span> }
                    })
                }}
                <button type="button" class="pill" on:click=next>{move || if tally.get().shots == 0 { pick("Shoot", "Schiessen", "Tira") } else { pick("Next shot", "Nächster Schuss", "Altro tiro") }}</button>
            </p>
        </section>
    }
}
