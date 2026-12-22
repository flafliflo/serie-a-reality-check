//! Opening scene: real shots, one after the other. Each stops at the kick, shows the odds and plays on.
use crate::browser::calm;
use crate::fmt::num;
use crate::i18n::pick;
use crate::shots::SHOTS;
use leptos::html::Video;
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// How long the picture stands still at the kick, and the pause after the goal, in milliseconds.
const HOLD: u64 = 3200;
const REST: u64 = 2800;
const N: usize = SHOTS.len();

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
enum Phase {
    Runup,
    Odds,
    Flight,
    Net,
}

#[derive(Clone, Copy)]
struct Player {
    /// One element for each shot, so that changing the scene never shows a wrong picture.
    videos: [NodeRef<Video>; N],
    at: RwSignal<usize>,
    phase: RwSignal<Phase>,
    time: RwSignal<f64>,
    /// Plays by itself, from one shot to the next.
    auto: RwSignal<bool>,
    /// Counts starts, so that whatever an older start planned is dropped.
    round: StoredValue<u32>,
}

impl Player {
    fn video(self) -> Option<web_sys::HtmlVideoElement> {
        self.videos[self.at.try_get_untracked()?].try_get_untracked().flatten()
    }

    /// Fetches a film shortly before it is needed.
    fn load(self, i: usize) {
        if let Some(v) = self.videos[i].get_untracked().filter(|v| !v.has_attribute("src")) {
            v.set_poster(&SHOTS[i].poster());
            v.set_src(&SHOTS[i].clip());
        }
    }

    fn go(self, i: usize) {
        if let Some(v) = self.video() {
            let _ = v.pause();
        }
        self.load(i);
        self.at.set(i);
        self.start();
    }

    fn start(self) {
        self.round.update_value(|r| *r += 1);
        self.phase.set(Phase::Runup);
        self.time.set(0.);
        let Some(v) = self.video() else { return };
        v.set_muted(true);
        if calm() && !self.auto.get_untracked() {
            return self.still();
        }
        v.set_playback_rate(1.);
        v.set_current_time(0.);
        let id = self.round.get_value();
        self.follow(id);
        // A phone that saves power refuses to start by itself. Then the picture waits until someone presses play.
        if let Ok(started) = v.play() {
            spawn_local(async move {
                let refused = JsFuture::from(started).await.is_err_and(|e| e.dyn_ref::<js_sys::Error>().is_some_and(|e| e.name() == "NotAllowedError"));
                if refused && self.live(id) {
                    self.auto.set(false);
                    self.round.update_value(|r| *r += 1);
                    if self.at.get_untracked() != 0 {
                        self.still();
                    }
                }
            });
        }
    }

    /// The moment of the kick with its odds.
    fn still(self) {
        if let Some(v) = self.video() {
            v.set_current_time(SHOTS[self.at.get_untracked()].kick);
            self.phase.set(Phase::Odds);
        }
    }

    fn toggle(self) {
        let on = !self.auto.get_untracked();
        self.auto.set(on);
        if on {
            return self.start();
        }
        self.round.update_value(|r| *r += 1);
        if let Some(v) = self.video() {
            let _ = v.pause();
        }
    }

    fn live(self, id: u32) -> bool {
        self.round.try_get_value() == Some(id)
    }

    /// Watches the clip: stop at the kick, wait, then slow motion until the ball is in.
    fn follow(self, id: u32) {
        request_animation_frame(move || {
            let Some(v) = self.video().filter(|_| self.live(id)) else { return };
            let (shot, t) = (&SHOTS[self.at.get_untracked()], v.current_time());
            match self.phase.get_untracked() {
                Phase::Runup if t >= shot.kick => {
                    let _ = v.pause();
                    self.phase.set(Phase::Odds);
                    self.load((self.at.get_untracked() + 1) % N);
                    let go_on = move || {
                        if let Some(v) = self.video().filter(|_| self.live(id)) {
                            v.set_playback_rate(0.35);
                            let _ = v.play();
                            self.phase.set(Phase::Flight);
                        }
                    };
                    set_timeout(go_on, Duration::from_millis(HOLD));
                }
                Phase::Flight => {
                    self.time.set(t);
                    if t >= shot.end || v.ended() {
                        v.set_playback_rate(1.);
                        self.phase.set(Phase::Net);
                        return self.rest(id, REST);
                    }
                }
                _ => {}
            }
            self.follow(id);
        });
    }

    /// The next shot comes only while the scene is on screen.
    fn rest(self, id: u32, ms: u64) {
        let next = move || {
            let Some(v) = self.video().filter(|_| self.live(id)) else { return };
            if !self.auto.get_untracked() {
                return;
            }
            if v.get_bounding_client_rect().bottom() > 120. {
                self.go((self.at.get_untracked() + 1) % N);
            } else {
                self.rest(id, 1000);
            }
        };
        set_timeout(next, Duration::from_millis(ms));
    }
}

#[component]
pub fn Hero() -> impl IntoView {
    let film = Player { videos: std::array::from_fn(|_| NodeRef::new()), at: RwSignal::new(0), phase: RwSignal::new(Phase::Runup), time: RwSignal::new(0.), auto: RwSignal::new(!calm()), round: StoredValue::new(0) };
    let Player { videos, at, phase, time, auto, .. } = film;
    // Whoever asks for less motion gets the headline over the first picture.
    Effect::new(move |_| {
        if videos[0].get().is_some() && !calm() {
            film.start();
        }
    });
    let shot = move || &SHOTS[at.get()];
    let from = move |p: Phase| phase.get() >= p;
    let odds = crate::browser::tween(Signal::derive(move || if from(Phase::Odds) { shot().chance() } else { 0. }));
    let points = |list: &[(f64, f64)]| list.iter().map(|(x, y)| format!(" {x} {y}")).collect::<String>();
    let films = SHOTS.iter().zip(videos).enumerate().map(|(i, (s, video))| {
        let first = i == 0;
        view! { <video node_ref=video class:on=move || at.get() == i poster=first.then(|| s.poster()) src=first.then(|| s.clip()) muted playsinline preload="auto" aria-hidden="true" tabindex="-1"></video> }
    }).collect_view();
    view! {
        <section class="hero" class:later=move || at.get() != 0 class:odds=move || from(Phase::Odds) class:flight=move || from(Phase::Flight) class:net=move || from(Phase::Net)>
            <div class="screen">
                {films}
                <svg viewBox=move || format!("0 0 {} {}", shot().size.0, shot().size.1) style=move || format!("--u:{:.3}", shot().size.0 / 1560.) preserveAspectRatio="xMidYMid slice" aria-hidden="true">
                    <path class="cone" d=move || { let s = shot(); format!("M{}z", points(&[s.ball, s.posts[0], s.posts[3]])) }/>
                    <path class="rays" pathLength="1" d=move || { let s = shot(); format!("M{}", points(&[s.ball, s.posts[0]])) }/>
                    <path class="rays" pathLength="1" d=move || { let s = shot(); format!("M{}", points(&[s.ball, s.posts[3]])) }/>
                    <path class="mouth" d=move || format!("M{}", points(&shot().posts))/>
                    <path class="trail" d=move || shot().path(time.get())/>
                    <circle class="ring" cx=move || shot().ball.0 cy=move || shot().ball.1 r=move || 26. * shot().size.0 / 1560./>
                </svg>
            </div>
            <div class="hero-text">
                <h1 tabindex="-1">{pick("First the prediction. Then the game.", "Erst die Prognose. Dann das Spiel.", "Prima la previsione. Poi la partita.")}</h1>
                <p>{pick("Serie A, checked against the odds after every matchday.", "Die Serie A, nach jedem Spieltag nachgerechnet.", "La Serie A, messa alla prova dopo ogni giornata.")}</p>
                <p class="ask" aria-hidden="true">{move || shot().name()}</p>
            </div>
            <dl class="readout">
                <div><dt>{pick("Distance", "Distanz", "Distanza")}</dt><dd>{move || num(shot().metres(), 0)}" m"</dd></div>
                <div><dt>{pick("Angle", "Winkel", "Angolo")}</dt><dd>{move || num(shot().degrees(), 0)}"°"</dd></div>
                <div class="xg"><dt>{pick("Chance of a goal (xG)", "Torchance (xG)", "Probabilità di gol (xG)")}</dt><dd><span aria-hidden="true">{move || num(odds.get(), 2)}</span><span class="sr">{move || num(shot().chance(), 2)}</span></dd></div>
                <div class="verdict"><dt class="sr">{pick("Result", "Ergebnis", "Risultato")}</dt><dd>{pick("Goal.", "Tor.", "Gol.")}</dd></div>
            </dl>
            <div class="hero-foot">
                <div class="scenes">
                    <button type="button" class="hold" on:click=move |_| film.toggle() aria-label=move || if auto.get() { pick("Pause", "Pause", "Pausa") } else { pick("Play", "Abspielen", "Riproduci") }>
                        <svg viewBox="0 0 14 14" aria-hidden="true"><path d=move || if auto.get() { "M3 2h3v10H3zM8 2h3v10H8z" } else { "M3 1.500v11l9.500-5.500z" }/></svg>
                    </button>
                    {SHOTS.iter().enumerate().map(|(i, s)| {
                        let jump = move |_| {
                            if !calm() {
                                auto.set(true);
                            }
                            film.go(i);
                        };
                        view! { <button type="button" class="dot" on:click=jump aria-label=s.name() aria-current=move || (at.get() == i).then_some("true")><i></i></button> }
                    }).collect_view()}
                </div>
                <p>{move || shot().game()}". "<a href=move || shot().source target="_blank" rel="noopener">{move || format!("Video: {}", shot().author)}</a>{pick(", edited, ", ", bearbeitet, ", ", modificato, ")}<a href=move || shot().licence.1 target="_blank" rel="noopener">{move || shot().licence.0}</a></p>
            </div>
        </section>
    }
}
