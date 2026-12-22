//! The likely line-up on a pitch in perspective.
use crate::analysis::{best_eleven, one_from_ban};
use crate::data::{db, team};
use crate::i18n::pick;
use crate::parts::{hide_tip, show_tip};
use crate::router::href;
use crate::scene::{Camera, WIDTH, markings};
use crate::t;
use crate::words::short_name;
use leptos::prelude::*;

#[component]
pub fn Lineup(id: &'static str) -> impl IntoView {
    let Some(eleven) = best_eleven(id) else {
        return view! { <p class="soft">{pick("Not enough games yet for a line-up.", "Noch zu wenige Spiele für eine Aufstellung.", "Ancora troppo poche partite per una formazione.")}</p> }.into_any();
    };
    let camera = Camera::new([-58., WIDTH / 2., 74.], [44., WIDTH / 2., 0.], 47., 600., 560.);
    let colors = team(id).map(|t| t.colors.clone()).unwrap_or_default();
    let (a, b) = (colors.first().cloned().unwrap_or("#888".into()), colors.get(1).cloned().unwrap_or("#fff".into()));
    let games = db().profiles[id].games;
    let risk: Vec<_> = eleven.lines.iter().flatten().filter(|p| one_from_ban(p)).map(|p| p.name.as_str()).collect();
    let men = eleven.lines.iter().zip([6., 27., 52., 78.]).flat_map(|(line, x)| {
        let n = line.len() as f64;
        line.iter().enumerate().map(move |(i, p)| {
            // Attacking up the page, so the right side of the pitch is on the right.
            let y = WIDTH - WIDTH * (i as f64 + 0.5) / n;
            let y = WIDTH / 2. + (y - WIDTH / 2.) * if n < 4. { 0.8 } else { 1. };
            (*p, x, y)
        })
    }).map(|(p, x, y)| {
        let (cx, cy, s) = camera.at([x, y, 0.]);
        let r = s * 2.5;
        let apps = p.apps.unwrap_or(0);
        view! {
            <g><a href=href("player", &p.id) style=format!("animation-delay:{:.0}ms", x * 6.) on:pointerenter=move |e| show_tip(&e, p.name.clone(), vec![(pick("Games", "Spiele", "Partite").into(), format!("{apps}/{games}"))]) on:pointerleave=move |_| hide_tip()>
                <ellipse class="shade" cx=cx cy=cy + r * 0.9 rx=r * 0.9 ry=r * 0.25/>
                <circle cx=cx cy=cy r=r fill=a.clone() stroke=b.clone() stroke-width="3"/>
                <text x=cx y=cy + r + 17. text-anchor="middle">{short_name(p).to_string()}</text>
            </a></g>
        }
    }).collect_view();
    let grass = camera.path(&[[-3., -3., 0.], [108., -3., 0.], [108., WIDTH + 3., 0.], [-3., WIDTH + 3., 0.]], true);
    let shape = eleven.shape;
    view! {
        <figure class="lineup">
            <figcaption>{shape}</figcaption>
            <svg viewBox="0 100 600 460"><path class="grass" d=grass/><path class="chalk" d=markings(&camera)/>{men}</svg>
            {(!risk.is_empty()).then(|| { let names = risk.join(", "); view! { <p class="fine">{t!("One yellow card from a ban: {names}", "Eine Gelbe Karte vor der Sperre: {names}", "In diffida: {names}")}</p> } })}
        </figure>
    }.into_any()
}

pub fn lineup_note() -> &'static str {
    pick("Estimated from appearances. Injuries and suspensions are not included.", "Geschätzt nach Einsätzen. Verletzungen und Sperren sind nicht enthalten.", "Stima in base alle presenze. Infortuni e squalifiche non sono considerati.")
}
