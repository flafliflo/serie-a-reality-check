//! Lines over matchdays. Drawn as SVG that stretches with the page; the labels are ordinary text.
use crate::fmt::matchday;
use crate::i18n::pick;
use crate::parts::{hide_tip, show_tip};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Strong,
    /// Named like a strong line, but without the accent colour.
    Plain,
    Dashed,
    Quiet,
}

#[derive(Clone)]
pub struct Series {
    pub name: String,
    pub values: Vec<f64>,
    pub look: Look,
}

#[component]
pub fn LineChart(series: Vec<Series>, format: fn(f64) -> String, #[prop(into)] label: String) -> impl IntoView {
    let steps = series.first().map_or(1, |s| s.values.len().max(2) - 1);
    let top = series.iter().flat_map(|s| s.values.iter().copied()).fold(0.01, f64::max) * 1.06;
    let (px, py) = (move |i: usize| i as f64 / steps as f64 * 100., move |v: f64| 100. - v / top * 100.);
    let lines = series.iter().map(|s| {
        let d: String = s.values.iter().enumerate().map(|(i, v)| format!("{}{:.2} {:.2}", if i == 0 { 'M' } else { 'L' }, px(i), py(*v))).collect();
        let class = match s.look { Look::Strong => "strong", Look::Plain => "plain", Look::Dashed => "dashed", Look::Quiet => "quiet" };
        view! { <path class=class d=d vector-effect="non-scaling-stroke"/> }
    }).collect_view();
    // Names at the line ends, pushed apart where they would touch.
    let mut ends: Vec<(f64, String, f64)> = series.iter().filter(|s| s.look != Look::Quiet).map(|s| { let v = *s.values.last().unwrap_or(&0.); (py(v), s.name.clone(), v) }).collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    for i in 1..ends.len() {
        ends[i].0 = ends[i].0.max(ends[i - 1].0 + 8.);
    }
    let over = (ends.last().map_or(0., |e| e.0) - 100.).max(0.);
    let spoken = ends.iter().map(|(_, name, v)| format!("{name}: {}", format(*v))).collect::<Vec<_>>().join(", ");
    let labels = ends.into_iter().map(|(y, name, v)| view! { <span style=format!("top:{:.1}%", y - over)>{name}<b>{format(v)}</b></span> }).collect_view();
    let at = RwSignal::new(None::<usize>);
    let named: Vec<Series> = series.into_iter().filter(|s| s.look != Look::Quiet).collect();
    let hover = move |e: web_sys::PointerEvent| {
        let Some(el) = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return };
        let r = el.get_bounding_client_rect();
        let i = ((f64::from(e.client_x()) - r.left()) / r.width() * steps as f64).round().clamp(0., steps as f64) as usize;
        at.set(Some(i));
        let mut rows: Vec<(f64, String)> = named.iter().filter_map(|s| Some((*s.values.get(i)?, s.name.clone()))).collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        let title = if i == 0 { pick("August", "August", "Agosto").into() } else { matchday(i) };
        show_tip(&e, title, rows.into_iter().map(|(v, n)| (n, format(v))).collect());
    };
    view! {
        <figure class="chart" role="img" aria-label=label>
            <div class="plot" on:pointermove=hover on:pointerleave=move |_| { at.set(None); hide_tip(); }>
                <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                    <path class="grid" d="M0 0H100M0 50H100M0 100H100" vector-effect="non-scaling-stroke"/>
                    {lines}
                    {move || at.get().map(|i| view! { <path class="cross" d=format!("M{0} 0V100", px(i)) vector-effect="non-scaling-stroke"/> })}
                </svg>
                <p class="axis" aria-hidden="true"><span>{pick("August", "August", "Agosto")}</span><span>{matchday(steps)}</span></p>
            </div>
            <div class="ends" aria-hidden="true">{labels}</div>
        </figure>
        <p class="sr">{spoken}</p>
    }
}
