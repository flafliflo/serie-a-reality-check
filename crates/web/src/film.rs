//! Every goal of a club as a short scene. Scorer, minute and score are real, the ball's path is drawn.
use crate::analysis::{Timed, scorer, timeline};
use crate::data::{name, site, team};
use crate::fmt::matchday;
use crate::i18n::pick;
use crate::parts::{hide_tip, show_tip};
use crate::scene::{LENGTH, POST, WIDTH};
use crate::stage::{Ending, Play, Stage, StageView};
use crate::t;
use leptos::prelude::*;
use model::site::GoalKind;

fn noise(seed: &str, k: u32) -> f64 {
    let h = seed.bytes().fold(2_166_136_261 ^ k, |h: u32, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
    f64::from((h ^ (h >> 13)) % 1000) / 1000.
}

/// Only the scorer's position and penalties are real; the rest is a typical move.
fn play(club: &str, g: &Timed) -> Play {
    let other = if g.game.home == club { &g.game.away } else { &g.game.home };
    let (attack, defend) = if g.ours { (club, other.as_str()) } else { (other.as_str(), club) };
    let seed = format!("{}{}", g.game.id, g.goal.minute);
    let r = |k| noise(&seed, k);
    let mid = WIDTH / 2.;
    let route = if g.goal.kind == GoalKind::Penalty {
        vec![(LENGTH - 11., mid)]
    } else {
        let depth = match scorer(site(), attack, g.goal).and_then(|p| p.position.as_deref()) {
            Some("DF") => 6.5,
            Some("MF") => 19.,
            _ => 10.,
        };
        let wing = if r(1) < 0.5 { 9. } else { WIDTH - 9. };
        vec![(LENGTH - 33. + r(2) * 6., mid + (r(3) - 0.5) * 24.), (LENGTH - 20. + r(5) * 12., wing), (LENGTH - depth - r(6) * 3., mid + (r(7) - 0.5) * 15.)]
    };
    let colour = |id: &str| team(id).and_then(|t| t.colors.first().cloned()).unwrap_or("#888".into());
    let side = if r(8) < 0.5 { -1. } else { 1. };
    Play { route, ending: Ending::Goal, at: (mid + side * (POST - 0.4 - r(4) * 1.6), 0.25 + r(9) * 1.8), attack: colour(attack), keeper: colour(defend), aim: false }
}

#[component]
pub fn GoalFilm(id: &'static str) -> impl IntoView {
    let goals = StoredValue::new(timeline(site(), id));
    let count = goals.with_value(Vec::len);
    if count == 0 {
        return view! { <p class="soft">{pick("No goals yet.", "Noch keine Tore.", "Ancora nessun gol.")}</p> }.into_any();
    }
    let stage = StoredValue::new_local(Stage::new());
    let at = RwSignal::new(count - 1);
    let running = RwSignal::new(false);
    let show = move |i: usize| {
        at.set(i);
        stage.with_value(|s| s.play(goals.with_value(|g| play(id, &g[i]))));
    };
    stage.with_value(|s| s.on_arrival(move || {
        if !running.get_untracked() {
            return;
        }
        let here = at.get_untracked();
        set_timeout(move || {
            if running.try_get_untracked() == Some(true) && at.get_untracked() == here {
                if here + 1 < count { show(here + 1) } else { running.set(false) }
            }
        }, std::time::Duration::from_millis(1300));
    }));
    let pick_goal = move |i: usize| {
        running.set(false);
        show(i);
    };
    let text = move || {
        goals.with_value(|g| {
            let g = &g[at.get()];
            let suffix = match g.goal.kind {
                GoalKind::Penalty => pick(" (penalty)", " (Elfmeter)", " (rigore)"),
                GoalKind::Own => pick(" (own goal)", " (Eigentor)", " (autogol)"),
                GoalKind::Goal => "",
            };
            (format!("{}\u{2032} {}{suffix}", g.goal.minute, g.goal.player), format!("{}, {}", name(if g.game.home == id { &g.game.away } else { &g.game.home }), matchday(g.game.matchday)), format!("{}:{}", g.us, g.them))
        })
    };
    let marks = goals.with_value(|g| g.iter().enumerate().map(|(i, g)| {
        let (title, minute) = (g.goal.player.clone(), format!("{}\u{2032}", g.goal.minute));
        let class = if g.ours { "above" } else { "below" };
        let left = format!("left:{:.1}%", f64::from(g.base.min(90)) / 90. * 100.);
        view! { <i class=class class:on=move || at.get() == i style=left on:click=move |_| pick_goal(i) on:pointerenter=move |e| show_tip(&e, title.clone(), vec![(minute.clone(), String::new())]) on:pointerleave=move |_| hide_tip()></i> }
    }).collect_view());
    view! {
        <div class="goalfilm dark">
            <div class="pitch"><StageView stage=stage label=Signal::derive(move || text().0)/></div>
            <div class="caption" aria-live="polite"><strong>{move || text().0}</strong><span>{move || text().1}</span><b>{move || text().2}</b></div>
            <div class="marks" aria-hidden="true">{marks}</div>
            <div class="controls">
                <button type="button" class="round" aria-label=pick("Previous goal", "Voriges Tor", "Gol precedente") disabled=move || at.get() == 0 on:click=move |_| pick_goal(at.get_untracked().saturating_sub(1))>"\u{2039}"</button>
                <button type="button" class="pill" on:click=move |_| {
                    let go = !running.get_untracked();
                    running.set(go);
                    if go { show(if at.get_untracked() + 1 >= count { 0 } else { at.get_untracked() }) }
                }>{move || if running.get() { pick("Pause", "Pause", "Pausa") } else { pick("Play all goals", "Alle Tore abspielen", "Guarda tutti i gol") }}</button>
                <button type="button" class="round" aria-label=pick("Next goal", "Nächstes Tor", "Gol successivo") disabled=move || at.get() == count - 1 on:click=move |_| pick_goal((at.get_untracked() + 1).min(count - 1))>"\u{203a}"</button>
            </div>
            <p class="fine">{t!("{count} goals. Scorer, minute and score are real, the path of the ball is schematic.", "{count} Tore. Schütze, Minute und Spielstand sind echt, der Weg des Balls ist schematisch.", "{count} gol. Marcatore, minuto e punteggio sono reali, il percorso della palla è schematico.")}</p>
        </div>
    }.into_any()
}
