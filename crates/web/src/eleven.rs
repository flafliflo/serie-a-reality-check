//! The likely line-up on a pitch in perspective.
use crate::analysis::{best_eleven, one_from_ban};
use crate::data::{colors, db, latest};
use crate::i18n::pick;
use crate::parts::{hide_tip, show_tip};
use crate::router::href;
use crate::scene::{Camera, WIDTH, markings};
use crate::t;
use crate::words::short_name;
use leptos::prelude::*;

/// Long double names take two lines, so that neighbours do not touch.
fn halves(name: &str) -> Vec<&str> {
    let middle = name.len() / 2;
    match name.match_indices(' ').min_by_key(|(i, _)| i.abs_diff(middle)) {
        Some((i, _)) if name.chars().count() > 10 => vec![&name[..i], &name[i + 1..]],
        _ => vec![name],
    }
}

/// `coming`: this is about the next league game, the only one a known ban applies to.
#[component]
pub fn Lineup(id: &'static str, #[prop(default = true)] coming: bool) -> impl IntoView {
    let Some(eleven) = best_eleven(id, coming) else {
        let counted = db().index.squad(id).iter().any(|p| p.apps.is_some());
        return view! { <p class="soft center">{if counted || latest() < 3 {
            pick("Not enough games yet for a line-up.", "Noch zu wenige Spiele für eine Aufstellung.", "Ancora troppo poche partite per una formazione.")
        } else {
            pick("Our sources do not list appearances for this club yet, so there is no line-up.", "Für diesen Klub nennen unsere Quellen noch keine Einsätze, darum fehlt die Aufstellung.", "Le nostre fonti non riportano ancora le presenze di questo club, quindi manca la formazione.")
        }}</p> }.into_any();
    };
    let camera = Camera::new([-20., WIDTH / 2., 150.], [51., WIDTH / 2., 0.], 29.5, 360., 470.);
    let colors = colors(id);
    let (a, b) = (colors.first().cloned().unwrap_or("#888".into()), colors.get(1).cloned().unwrap_or("#fff".into()));
    let games = db().profiles[id].games;
    let out: Vec<_> = db().index.squad(id).iter().filter(|p| coming && p.suspended).map(|p| p.name.as_str()).collect();
    let risk: Vec<_> = eleven.lines.iter().flatten().filter(|p| one_from_ban(p)).map(|p| p.name.as_str()).collect();
    let men = eleven.lines.iter().zip([6., 27., 52., 78.]).flat_map(|(line, x)| {
        let n = line.len() as f64;
        line.iter().enumerate().map(move |(i, p)| {
            // Attacking up the page, so the right side of the pitch is on the right.
            let y = WIDTH - WIDTH * (i as f64 + 0.5) / n;
            let y = WIDTH / 2. + (y - WIDTH / 2.) * if n < 4. { 0.8 } else { 1. };
            // Five in a row stand in a zigzag, which leaves room for their names.
            let step = if n < 5. { 0. } else if i % 2 == 0 { 3. } else { -3. };
            (*p, x + step, y)
        })
    }).map(|(p, x, y)| {
        let (cx, cy, s) = camera.at([x, y, 0.]);
        let r = s * 2.5;
        let apps = p.apps.unwrap_or(0);
        view! {
            <g><a href=href("player", &p.id) style=format!("animation-delay:{:.0}ms", x * 6.) on:pointerenter=move |e| show_tip(&e, p.name.clone(), vec![(pick("Games", "Spiele", "Partite").into(), format!("{apps}/{games}"))]) on:pointerleave=move |_| hide_tip()>
                <ellipse class="shade" cx=cx cy=cy + r * 0.9 rx=r * 0.9 ry=r * 0.25/>
                <circle cx=cx cy=cy r=r fill=a.clone() stroke=b.clone() stroke-width="3"/>
                <text text-anchor="middle">{halves(short_name(p)).into_iter().zip([15., 28.]).map(|(part, down)| view! { <tspan x=cx y=cy + r + down>{part.to_string()}</tspan> }).collect_view()}</text>
            </a></g>
        }
    }).collect_view();
    let grass = camera.path(&[[-3., -3., 0.], [108., -3., 0.], [108., WIDTH + 3., 0.], [-3., WIDTH + 3., 0.]], true);
    let shape = eleven.shape;
    view! {
        <figure class="lineup">
            <figcaption>{shape}</figcaption>
            <svg viewBox="0 45 360 425"><path class="grass" d=grass/><path class="chalk" d=markings(&camera)/>{men}</svg>
            {(!out.is_empty()).then(|| { let names = out.join(", "); view! { <p class="fine">{t!("Likely suspended: {names}", "Wohl gesperrt: {names}", "Probabili squalificati: {names}")}</p> } })}
            {(!risk.is_empty()).then(|| { let names = risk.join(", "); view! { <p class="fine">{t!("One yellow card from a ban: {names}", "Eine Gelbe Karte vor der Sperre: {names}", "In diffida: {names}")}</p> } })}
        </figure>
    }.into_any()
}

pub fn lineup_note() -> &'static str {
    pick("Estimated from appearances. Bans come from the cards of the last league game. We do not know sides or injuries.", "Geschätzt nach Einsätzen. Sperren folgen aus den Karten des letzten Ligaspiels. Seiten und Verletzungen kennen wir nicht.", "Stima in base alle presenze. Le squalifiche derivano dai cartellini dell\u{2019}ultima partita di campionato. Non conosciamo fasce e infortuni.")
}
