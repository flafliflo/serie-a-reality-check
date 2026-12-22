//! Opening scene: a real penalty that stops at the kick, shows the odds and then plays on.
use crate::browser::calm;
use crate::fmt::num;
use crate::i18n::pick;
use leptos::html::Video;
use leptos::prelude::*;

/// Seconds into the clip: the last frame before the kick, and the ball in the net.
const KICK: f64 = 1.80;
const NET: f64 = 2.42;
const HOLD: f64 = 3200.;
/// Ball positions in the clip after the kick, one every 0.05 s from 1.95 s. Picture size 1560 x 878.
const TRAIL: [(f64, f64); 10] = [(227., 446.), (371., 407.), (475., 384.), (623., 358.), (721., 345.), (876., 325.), (997., 317.), (1164., 306.), (1281., 304.), (1478., 304.)];
/// About 78 of 100 penalties are scored.
const PENALTY: f64 = 0.78;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
enum Phase {
    Runup,
    Odds,
    Flight,
    Net,
}

#[component]
pub fn Hero() -> impl IntoView {
    let video = NodeRef::<Video>::new();
    let phase = RwSignal::new(Phase::Runup);
    let time = RwSignal::new(0f64);
    let round = StoredValue::new(0u32);
    let odds = crate::browser::tween(Signal::derive(move || if phase.get() == Phase::Runup { 0. } else { PENALTY }));

    let start = move || {
        round.update_value(|r| *r += 1);
        phase.set(Phase::Runup);
        time.set(0.);
        let Some(v) = video.get_untracked() else { return };
        v.set_muted(true);
        if calm() {
            v.set_current_time(KICK);
            return phase.set(Phase::Odds);
        }
        v.set_playback_rate(1.);
        v.set_current_time(0.);
        // Browsers may refuse to start by themselves. The poster and the odds still tell the story.
        let _ = v.play();
        follow(video, phase, time, round, round.get_value());
    };
    Effect::new(move |_| {
        if video.get().is_some() {
            start();
        }
    });
    let from = move |p: Phase| phase.get() >= p;
    let trail = move || {
        let at = ((time.get() - 1.95) / 0.05 + 1.).clamp(0., (TRAIL.len() - 1) as f64);
        let whole = at as usize;
        let mut d = format!("M{} {}", TRAIL[0].0, TRAIL[0].1);
        for (x, y) in &TRAIL[1..=whole] {
            d += &format!("L{x} {y}");
        }
        if let Some((x, y)) = TRAIL.get(whole + 1) {
            let f = at.fract();
            d += &format!("L{} {}", TRAIL[whole].0 + (x - TRAIL[whole].0) * f, TRAIL[whole].1 + (y - TRAIL[whole].1) * f);
        }
        d
    };
    view! {
        <section class="hero" class:odds=move || from(Phase::Odds) class:flight=move || from(Phase::Flight) class:net=move || from(Phase::Net)>
            <div class="screen">
                <video node_ref=video poster="./video/penalty.jpg" src="./video/penalty.mp4" muted playsinline preload="auto" aria-hidden="true" tabindex="-1"></video>
                <svg viewBox="0 0 1560 878" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
                    <path class="cone" d="M227 446 868 578 1492 510z"/>
                    <path class="rays" pathLength="1" d="M227 446 868 578"/><path class="rays" pathLength="1" d="M227 446 1492 510"/>
                    <path class="mouth" d="M868 578V212L1495 198 1492 510"/>
                    <path class="trail" d=trail/>
                    <circle class="ring" cx="227" cy="446" r="26"/>
                </svg>
            </div>
            <div class="hero-text">
                <h1 tabindex="-1">{pick("First the prediction. Then the game.", "Erst die Prognose. Dann das Spiel.", "Prima la previsione. Poi la partita.")}</h1>
                <p>{pick("Serie A, checked against the odds after every matchday.", "Die Serie A, nach jedem Spieltag nachgerechnet.", "La Serie A, messa alla prova dopo ogni giornata.")}</p>
            </div>
            <dl class="readout">
                <div><dt>{pick("Distance", "Distanz", "Distanza")}</dt><dd>"11 m"</dd></div>
                <div><dt>{pick("Angle", "Winkel", "Angolo")}</dt><dd>{num(36.8, 1)}"°"</dd></div>
                <div class="xg"><dt>{pick("Expected goals (xG)", "Torchance (xG)", "Gol attesi (xG)")}</dt><dd><span aria-hidden="true">{move || num(odds.get(), 2)}</span><span class="sr">{num(PENALTY, 2)}</span></dd></div>
                <div class="verdict"><dt class="sr">{pick("Result", "Ergebnis", "Risultato")}</dt><dd>{pick("Goal.", "Tor.", "Gol.")}</dd></div>
            </dl>
            <p class="hero-foot">
                <button type="button" on:click=move |_| start()>{pick("Play again", "Nochmal", "Rivedi")}</button>
                <span>{pick("Toulouse against Angers, 2018. ", "Toulouse gegen Angers, 2018. ", "Tolosa contro Angers, 2018. ")}<a href="https://commons.wikimedia.org/wiki/File:Penalty_Max-Alain_Gradel_(2018-04-21).ogv" target="_blank" rel="noopener">{pick("Video: Gaillac, cropped", "Video: Gaillac, zugeschnitten", "Video: Gaillac, ritagliato")}</a>", "<a href="https://creativecommons.org/licenses/by-sa/4.0/" target="_blank" rel="noopener">"CC BY-SA 4.0"</a></span>
            </p>
        </section>
    }
}

/// Watches the clip: stop at the kick, wait, then slow motion until the ball is in.
fn follow(video: NodeRef<Video>, phase: RwSignal<Phase>, time: RwSignal<f64>, round: StoredValue<u32>, id: u32) {
    request_animation_frame(move || {
        if round.try_get_value() != Some(id) {
            return;
        }
        let Some(v) = video.try_get_untracked().flatten() else { return };
        let t = v.current_time();
        match phase.get_untracked() {
            Phase::Runup if t >= KICK => {
                let _ = v.pause();
                phase.set(Phase::Odds);
                set_timeout(
                    move || {
                        if round.try_get_value() == Some(id) {
                            if let Some(v) = video.try_get_untracked().flatten() {
                                v.set_playback_rate(0.35);
                                let _ = v.play();
                                phase.set(Phase::Flight);
                            }
                        }
                    },
                    std::time::Duration::from_millis(HOLD as u64),
                );
            }
            Phase::Flight => {
                time.set(t);
                if t >= NET {
                    v.set_playback_rate(1.);
                    phase.set(Phase::Net);
                }
            }
            Phase::Net => return,
            _ => {}
        }
        follow(video, phase, time, round, id);
    });
}
