//! Real shots, one after the other. On the page of a competition an introduction says first what the site is.
//! Each shot stops at the kick, shows the odds and plays on.
use crate::browser::calm;
use crate::fmt::num;
use crate::i18n::pick;
use crate::parts::Crest;
use crate::shots::SHOTS;
use leptos::html::Video;
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// How long the picture stands still at the kick, and the pause after the goal, in milliseconds.
const HOLD: u64 = 3200;
const REST: u64 = 2800;
/// The introduction: when the crests move to their real places, and when the films begin.
const MOVE: u64 = 2400;
const INTRO: u64 = 8500;
/// How long before its start a film is fetched.
const AHEAD: u64 = 4000;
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
    /// Whether there is an introduction, and whether it covers the films now.
    told: bool,
    intro: RwSignal<bool>,
    /// The crests stand in today's order instead of the predicted one.
    real: RwSignal<bool>,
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

    /// Says what the site is. The films follow by themselves.
    fn open(self) {
        self.round.update_value(|r| *r += 1);
        if let Some(v) = self.video() {
            let _ = v.pause();
        }
        self.phase.set(Phase::Runup);
        self.at.set(0);
        self.intro.set(true);
        self.real.set(calm());
        let id = self.round.get_value();
        if calm() {
            return;
        }
        set_timeout(move || if self.live(id) { self.real.set(true) }, Duration::from_millis(MOVE));
        if self.auto.get_untracked() {
            // The introduction covers the films, so the first one can wait until shortly before.
            set_timeout(move || if self.live(id) { self.load(0) }, Duration::from_millis(INTRO - AHEAD));
            self.rest(id, INTRO);
        }
    }

    /// Without an introduction the first film starts when the reader gets there.
    fn wait(self, id: u32) {
        let look = move || {
            let Some(v) = self.video().filter(|_| self.live(id)) else { return };
            let screens = v.get_bounding_client_rect().top() / window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(800.);
            if screens < 2. {
                self.load(0);
            }
            match screens < 0.6 {
                true if self.auto.get_untracked() => self.go(0),
                true => self.still(),
                false => self.wait(id),
            }
        };
        set_timeout(look, Duration::from_millis(400));
    }

    fn go(self, i: usize) {
        if let Some(v) = self.video() {
            let _ = v.pause();
        }
        self.intro.set(false);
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
                    self.still();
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
            return self.go(self.at.get_untracked());
        }
        self.round.update_value(|r| *r += 1);
        self.real.set(true);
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

    /// The next scene comes only while this one is on screen and nobody is about to press a button in it.
    fn rest(self, id: u32, ms: u64) {
        let next = move || {
            let Some(v) = self.video().filter(|_| self.live(id)) else { return };
            if !self.auto.get_untracked() {
                return;
            }
            let busy = document().query_selector(".intro .go:is(:hover,:focus-within)").ok().flatten().is_some();
            if v.get_bounding_client_rect().bottom() > 120. && !(busy && self.intro.get_untracked()) {
                match self.at.get_untracked() + 1 {
                    _ if self.intro.get_untracked() => self.go(0),
                    N if self.told => self.open(),
                    N => self.go(0),
                    i => self.go(i),
                }
            } else {
                self.rest(id, 1000);
            }
        };
        set_timeout(next, Duration::from_millis(ms));
    }
}

impl Player {
    fn new(told: bool) -> Self {
        Self { videos: std::array::from_fn(|_| NodeRef::new()), at: RwSignal::new(0), phase: RwSignal::new(Phase::Runup), time: RwSignal::new(0.), auto: RwSignal::new(!calm()), round: StoredValue::new(0), told, intro: RwSignal::new(told), real: RwSignal::new(calm()) }
    }
}

/// The row moves on only when crests that fly in from the front page have landed.
fn begin(film: Player) {
    if crate::arrival::active() {
        set_timeout(move || begin(film), Duration::from_millis(80));
    } else {
        film.open();
    }
}

/// Question, row of crests and links. The front page draws the same thing while its crests fly into place.
pub fn intro(clubs: Vec<(&'static str, usize, usize)>, real: RwSignal<bool>, what: String, links: AnyView) -> AnyView {
    let n = clubs.len();
    let crests = clubs.into_iter().map(|(id, then, today)| {
        let slot = move || {
            let p = if real.get() { today } else { then };
            format!("--p:{p};--col:{};--row:{};--wait:{}ms", p % 10, p / 10, today * 35)
        };
        view! { <li style=slot><Crest id=id/></li> }
    }).collect_view();
    let places = (0..n).map(|p| view! { <li class="n" style=format!("--p:{p};--col:{};--row:{}", p % 10, p / 10)>{p + 1}</li> }).collect_view();
    view! {
        <div class="intro dark">
            <h1 tabindex="-1">{pick("Who is beating the prediction?", "Wer ist besser als die Prognose?", "Chi sta battendo la previsione?")}</h1>
            <p class="what">{what}</p>
            <div class="order" aria-hidden="true">
                <p><span class:on=move || !real.get()>{pick("The prediction before the season", "Die Prognose vor der Saison", "La previsione prima della stagione")}</span><span class:on=real>{pick("The table today", "Die Tabelle heute", "La classifica di oggi")}</span></p>
                <ol style=format!("--clubs:{n}")>{crests}{places}</ol>
            </div>
            <p class="go">{links}</p>
        </div>
    }.into_any()
}

/// The introduction and then the films. `clubs` are the clubs with their predicted place and the one of today, from 0;
/// `what` says what the page is about, the children are its links.
#[component]
pub fn Hero(clubs: Vec<(&'static str, usize, usize)>, #[prop(into)] what: String, children: Children) -> impl IntoView {
    let film = Player::new(true);
    let real = film.real;
    // Whoever asks for less motion keeps the introduction until they press play.
    Effect::new(move |_| {
        if film.videos[0].get().is_some() && !calm() {
            begin(film);
        }
    });
    screen(film, intro(clubs, real, what, children().into_any()))
}

/// The films alone. They start when they come into view.
#[component]
pub fn Films() -> impl IntoView {
    let film = Player::new(false);
    Effect::new(move |_| {
        if film.videos[0].get().is_some() {
            film.wait(film.round.get_value());
        }
    });
    screen(film, view! { <h2 class="sr">{pick("Real shots and their chance of a goal", "Echte Schüsse und ihre Torchance", "Tiri veri e la loro probabilità di gol")}</h2> }.into_any())
}

fn screen(film: Player, before: AnyView) -> impl IntoView {
    let Player { videos, at, phase, time, auto, told, intro, .. } = film;
    let shot = move || &SHOTS[at.get()];
    let from = move |p: Phase| phase.get() >= p;
    let odds = crate::browser::tween(Signal::derive(move || if from(Phase::Odds) { shot().chance() } else { 0. }));
    let points = |list: &[(f64, f64)]| list.iter().map(|(x, y)| format!(" {x} {y}")).collect::<String>();
    let films = videos.into_iter().enumerate().map(|(i, video)| {
        view! { <video node_ref=video class:on=move || at.get() == i muted playsinline preload="auto" aria-hidden="true" tabindex="-1"></video> }
    }).collect_view();
    view! {
        <section class="hero" class:telling=move || intro.get() class:odds=move || from(Phase::Odds) class:flight=move || from(Phase::Flight) class:net=move || from(Phase::Net)>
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
                <p class="ask" aria-hidden="true">{move || shot().name()}</p>
            </div>
            <dl class="readout">
                <div><dt>{pick("Distance", "Distanz", "Distanza")}</dt><dd>{move || num(shot().metres(), 0)}" m"</dd></div>
                <div><dt>{pick("Angle", "Winkel", "Angolo")}</dt><dd>{move || num(shot().degrees(), 0)}"°"</dd></div>
                <div class="xg"><dt>{pick("Chance of a goal (xG)", "Torchance (xG)", "Probabilità di gol (xG)")}</dt><dd><span aria-hidden="true">{move || num(odds.get(), 2)}</span><span class="sr">{move || num(shot().chance(), 2)}</span></dd></div>
                <div class="verdict"><dt class="sr">{pick("Result", "Ergebnis", "Risultato")}</dt><dd>{pick("Goal.", "Tor.", "Gol.")}</dd></div>
            </dl>
            {before}
            <div class="hero-foot">
                <div class="scenes">
                    <button type="button" class="hold" on:click=move |_| film.toggle() aria-label=move || if auto.get() { pick("Pause", "Pause", "Pausa") } else { pick("Play", "Abspielen", "Riproduci") }>
                        <svg viewBox="0 0 14 14" aria-hidden="true"><path d=move || if auto.get() { "M3 2h3v10H3zM8 2h3v10H8z" } else { "M3 1.500v11l9.500-5.500z" }/></svg>
                    </button>
                    {told.then(|| view! { <button type="button" class="dot" on:click=move |_| film.open() aria-label=pick("What this site is", "Was diese Website ist", "Che cos\u{2019}è questo sito") aria-current=move || intro.get().then_some("true")><i></i></button> })}
                    {SHOTS.iter().enumerate().map(|(i, s)| {
                        let jump = move |_| {
                            if !calm() {
                                auto.set(true);
                            }
                            film.go(i);
                        };
                        view! { <button type="button" class="dot" on:click=jump aria-label=s.name() aria-current=move || (at.get() == i && !intro.get()).then_some("true")><i></i></button> }
                    }).collect_view()}
                </div>
                <p>{move || shot().game()}". "<a href=move || shot().source target="_blank" rel="noopener">{move || format!("Video: {}", shot().author)}</a>{pick(", edited, ", ", bearbeitet, ", ", modificato, ")}<a href=move || shot().licence.1 target="_blank" rel="noopener">{move || shot().licence.0}</a></p>
            </div>
        </section>
    }
}
