//! A single camera and canvas from orbit to midfield.
mod gl;
mod math;
mod mesh;
mod stadium;

use crate::{browser::now_ms, data::team};
use gl::Scene;
use leptos::{html::Canvas, prelude::*};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlCanvasElement, Response};

pub fn venue(home: &str) -> (&str, &'static str, &'static str) {
    use crate::i18n::pick;
    let id = match home {
        "LAZ" => "ROM",
        "INT" => "MIL",
        other => other,
    };
    let (ground, city) = match id {
        "ATA" => ("Stadio di Bergamo", "Bergamo"),
        "BOL" => ("Stadio Renato Dall'Ara", "Bologna"),
        "CAG" => ("Unipol Domus", "Cagliari"),
        "COM" => ("Stadio Giuseppe Sinigaglia", "Como"),
        "FIO" => ("Stadio Artemio Franchi", pick("Florence", "Florenz", "Firenze")),
        "FRO" => ("Stadio Benito Stirpe", "Frosinone"),
        "GEN" => ("Stadio Luigi Ferraris", pick("Genoa", "Genua", "Genova")),
        "MIL" => ("Stadio Giuseppe Meazza (San Siro)", pick("Milan", "Mailand", "Milano")),
        "JUV" => ("Allianz Stadium", pick("Turin", "Turin", "Torino")),
        "ROM" => ("Stadio Olimpico", pick("Rome", "Rom", "Roma")),
        "LEC" => ("Stadio Ettore Giardiniero", "Lecce"),
        "MON" => ("Stadio Brianteo", "Monza"),
        "NAP" => ("Stadio Diego Armando Maradona", pick("Naples", "Neapel", "Napoli")),
        "PAR" => ("Stadio Ennio Tardini", "Parma"),
        "SAS" => ("Mapei Stadium", "Reggio Emilia"),
        "TOR" => ("Stadio Olimpico Grande Torino", pick("Turin", "Turin", "Torino")),
        "UDI" => ("Stadio Friuli", "Udine"),
        "VEN" => ("Stadio Pier Luigi Penzo", pick("Venice", "Venedig", "Venezia")),
        "BVB" => ("Signal Iduna Park", "Dortmund"),
        "FCB" => ("Allianz Arena", "München"),
        "LIV" => ("Anfield", "Liverpool"),
        _ => ("", ""),
    };
    (id, ground, city)
}
fn colour(id: &str) -> [f32; 3] {
    let packed =
        team(id).and_then(|t| t.colors.first()).and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok()).unwrap_or(0x2264ae);
    [16, 8, 0].map(|shift| ((packed >> shift) & 255) as f32 / 255.)
}

struct Listeners {
    canvas: HtmlCanvasElement,
    lost: Closure<dyn FnMut()>,
    visibility: Closure<dyn FnMut()>,
}
impl Drop for Listeners {
    fn drop(&mut self) {
        let _ = self.canvas.remove_event_listener_with_callback("webglcontextlost", self.lost.as_ref().unchecked_ref());
        let _ = document().remove_event_listener_with_callback("visibilitychange", self.visibility.as_ref().unchecked_ref());
    }
}
struct Run {
    scene: Scene,
    _listeners: Listeners,
    id: &'static str,
    last: f64,
    elapsed: f64,
    waiting: f64,
    sum: f64,
    frames: u32,
    still: Option<f64>,
}
type Slot = StoredValue<Option<Run>, LocalStorage>;
type Finish = Callback<bool>;
pub fn still_frame() -> Option<f64> {
    js_sys::Reflect::get(&window(), &"__flight".into()).ok().and_then(|v| v.as_f64()).filter(|v| (0.0..=1.).contains(v))
}
fn tick(slot: Slot, done: Finish, progress: RwSignal<f64>) {
    request_animation_frame(move || {
        let outcome = slot.try_update_value(|state| -> Result<Option<bool>, JsValue> {
            let Some(run) = state.as_mut() else { return Ok(Some(false)) };
            let now = now_ms();
            let dt = if run.last == 0. { 0. } else { now - run.last };
            run.last = now;
            if document().hidden() {
                run.last = 0.;
                return Ok(None);
            }
            let (coarse, fine) = if run.waiting < 6000. { run.scene.ready(run.id)? } else { (true, false) };
            if !coarse {
                return Ok(None);
            }
            if fine || run.waiting >= 6000. {
                run.elapsed += dt;
            } else {
                run.waiting += dt;
            }
            if dt > 0. && !run.scene.reduced {
                run.sum += dt;
                run.frames += 1;
                if run.frames >= 24 {
                    run.scene.reduced = run.sum / run.frames as f64 > 28.;
                    run.frames = 0;
                    run.sum = 0.;
                }
            }
            let t = if fine || run.waiting >= 6000. { run.still.unwrap_or(run.elapsed / 13000.).min(1.) } else { 0. };
            run.scene.draw(t, run.id)?;
            progress.try_set(t);
            if run.still.is_some() && (fine || run.waiting >= 6000.) {
                return Ok(Some(false));
            }
            Ok((t == 1.).then_some(true))
        });
        match outcome {
            Some(Ok(None)) => tick(slot, done, progress),
            Some(Ok(Some(true))) => done.run(true),
            Some(Err(_)) => done.run(false),
            _ => {}
        }
    });
}
#[component]
pub fn Flight(home: &'static str, away: &'static str, done: Finish, progress: RwSignal<f64>) -> impl IntoView {
    let node = NodeRef::<Canvas>::new();
    let slot = StoredValue::new_local(None::<Run>);
    let id = venue(home).0;
    Effect::new(move |_| {
        let Some(canvas) = node.get() else { return };
        let still = still_frame();
        spawn_local(async move {
            let setup = async {
                let gl = Scene::context(&canvas)?;
                let base = [Scene::image("world")?, Scene::image("europe")?];
                let r: Response = JsFuture::from(window().fetch_with_str(&format!("./stadiums/{id}.json"))).await?.dyn_into()?;
                if !r.ok() {
                    return Err(JsValue::from_str("stadium"));
                }
                let text = JsFuture::from(r.text()?).await?.as_string().ok_or("stadium")?;
                if slot.is_disposed() {
                    return Ok(());
                }
                let g = serde_json::from_str(&text).map_err(|e| JsValue::from_str(&e.to_string()))?;
                let scene = Scene::new(canvas.clone(), gl, g, base, colour(home), colour(away), id)?;
                let listeners = Listeners {
                    canvas: canvas.clone(),
                    lost: Closure::new(move || done.run(false)),
                    visibility: Closure::new(move || {
                        slot.try_update_value(|s| {
                            if let Some(r) = s {
                                r.last = 0.;
                            }
                        });
                    }),
                };
                canvas.add_event_listener_with_callback("webglcontextlost", listeners.lost.as_ref().unchecked_ref())?;
                document().add_event_listener_with_callback("visibilitychange", listeners.visibility.as_ref().unchecked_ref())?;
                slot.set_value(Some(Run {
                    scene,
                    _listeners: listeners,
                    id,
                    last: 0.,
                    elapsed: 0.,
                    waiting: 0.,
                    sum: 0.,
                    frames: 0,
                    still,
                }));
                tick(slot, done, progress);
                Ok::<_, JsValue>(())
            }
            .await;
            if setup.is_err() && !slot.is_disposed() {
                done.run(false)
            }
        });
    });
    view! {<canvas node_ref=node aria-hidden="true"></canvas>}
}
