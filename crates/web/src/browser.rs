//! The few browser features that need a hand-written binding, and motion helpers built on them.
use leptos::prelude::*;
use std::collections::HashMap;
use wasm_bindgen::{JsCast, JsValue, prelude::*};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(extends = web_sys::Element)]
    type Moving;
    #[wasm_bindgen(method)]
    fn animate(this: &Moving, frames: &JsValue, options: &JsValue) -> JsValue;

    #[wasm_bindgen(extends = web_sys::Document)]
    type Doc;
    #[wasm_bindgen(method, js_name = startViewTransition)]
    fn start_view_transition(this: &Doc, change: &js_sys::Function) -> JsValue;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(extends = web_sys::Navigator)]
    type Sharing;
    #[wasm_bindgen(method, catch)]
    fn share(this: &Sharing, data: &JsValue) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(method, getter, catch)]
    fn clipboard(this: &Sharing) -> Result<Clipboard, JsValue>;
    type Clipboard;
    #[wasm_bindgen(method, catch, js_name = writeText)]
    fn write_text(this: &Clipboard, text: &str) -> Result<js_sys::Promise, JsValue>;
}

/// Hands the address of this page to the system, or copies it where that is not possible.
#[component]
pub fn Share(title: String) -> impl IntoView {
    use crate::i18n::pick;
    use wasm_bindgen_futures::JsFuture;
    let copied = RwSignal::new(false);
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let click = move |_| {
        let Ok(path) = window().location().pathname() else { return };
        let url = format!("{}{path}", model::address::ORIGIN);
        let nav = window().navigator();
        let share = nav.unchecked_ref::<Sharing>();
        if js_sys::Reflect::get(&nav, &"share".into()).is_ok_and(|f| f.is_function()) {
            let data = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&data, &"title".into(), &title.as_str().into());
            let _ = js_sys::Reflect::set(&data, &"url".into(), &url.into());
            if let Ok(promise) = share.share(&data) {
                leptos::task::spawn_local(async move { let _ = JsFuture::from(promise).await; });
            }
        } else if let Ok(promise) = share.clipboard().and_then(|c| c.write_text(&url)) {
            leptos::task::spawn_local(async move {
                if JsFuture::from(promise).await.is_ok() && timer.try_get_value().is_some() {
                    if let Some(previous) = timer.get_value() { previous.clear(); }
                    copied.set(true);
                    timer.set_value(set_timeout_with_handle(move || { copied.try_set(false); }, std::time::Duration::from_secs(2)).ok());
                }
            });
        }
    };
    view! {
        <button type="button" class="link" on:click=click>{pick("Share", "Teilen", "Condividi")}</button>
        <span role="status" class="fine">{move || copied.get().then(|| pick("Link copied", "Link kopiert", "Link copiato"))}</span>
    }
}

/// The visitor asked for less motion.
pub fn calm() -> bool {
    window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|m| m.matches())
}

/// The visitor asked the browser to save data.
pub fn saves_data() -> bool {
    let get = |from: &JsValue, key: &str| js_sys::Reflect::get(from, &key.into()).ok().filter(|v| !v.is_undefined());
    get(&window().navigator(), "connection").and_then(|c| get(&c, "saveData")).is_some_and(|v| v.is_truthy())
}

pub fn now_ms() -> f64 {
    window().performance().map_or(0., |p| p.now())
}

pub fn animate(el: &web_sys::Element, frames: &str, options: &str) {
    let parse = |s: &str| js_sys::JSON::parse(s).unwrap_or(JsValue::NULL);
    if !calm() && js_sys::Reflect::has(el, &"animate".into()).unwrap_or(false) {
        el.unchecked_ref::<Moving>().animate(&parse(frames), &parse(options));
    }
}

/// Changes the page inside a view transition where the browser has them.
pub fn transition(change: impl FnOnce() + 'static) {
    let doc = document();
    if calm() || !js_sys::Reflect::has(&doc, &"startViewTransition".into()).unwrap_or(false) {
        return change();
    }
    let run = Closure::once_into_js(move || {
        change();
        // The view is redrawn in a microtask; the browser takes its picture after this promise.
        js_sys::Promise::new(&mut |done, _| {
            let _ = window().set_timeout_with_callback(&done);
        })
    });
    let result = doc.unchecked_ref::<Doc>().start_view_transition(run.unchecked_ref());
    // A transition is dropped when the visitor moves on quickly. That is fine.
    let ignore = Closure::once_into_js(|_: JsValue| {});
    for part in ["ready", "finished"] {
        if let Ok(p) = js_sys::Reflect::get(&result, &part.into()).and_then(|p| p.dyn_into::<js_sys::Promise>().map_err(JsValue::from)) {
            let catch = js_sys::Reflect::get(&p, &"catch".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok());
            if let Some(f) = catch {
                let _ = f.call1(&p, &ignore);
            }
        }
    }
}

/// A number that glides to each new value.
pub fn tween(target: Signal<f64>) -> Signal<f64> {
    let shown = RwSignal::new(target.get_untracked());
    let run = StoredValue::new(0u32);
    Effect::new(move |first: Option<()>| {
        let to = target.get();
        if first.is_none() || calm() {
            return shown.set(to);
        }
        run.update_value(|r| *r += 1);
        step(shown, run, run.get_value(), shown.get_untracked(), to, now_ms());
    });
    shown.into()
}

fn step(shown: RwSignal<f64>, run: StoredValue<u32>, id: u32, from: f64, to: f64, start: f64) {
    request_animation_frame(move || {
        if run.try_get_value() != Some(id) {
            return;
        }
        let t = ((now_ms() - start) / 600.).clamp(0., 1.);
        shown.try_set(from + (to - from) * (1. - (1. - t).powi(3)));
        if t < 1. {
            step(shown, run, id, from, to, start);
        }
    });
}

/// Lets rows glide to their new places. Rows are the children with `data-key`.
pub fn flip(list: Option<web_sys::Element>, change: impl FnOnce()) {
    let tops = |list: &web_sys::Element| -> HashMap<String, (f64, web_sys::Element)> {
        let rows = list.query_selector_all("[data-key]").ok();
        rows.iter().flat_map(|r| (0..r.length()).filter_map(|i| r.get(i)?.dyn_into::<web_sys::Element>().ok())).filter_map(|e| Some((e.get_attribute("data-key")?, (e.get_bounding_client_rect().top(), e)))).collect()
    };
    let before = list.as_ref().map(tops);
    change();
    let (Some(list), Some(before)) = (list, before) else { return };
    request_animation_frame(move || {
        for (key, (top, el)) in tops(&list) {
            match before.get(&key) {
                Some((old, _)) if (old - top).abs() > 1. => animate(&el, &format!(r#"[{{"transform":"translateY({}px)"}},{{"transform":"none"}}]"#, old - top), r#"{"duration":480,"easing":"cubic-bezier(.3,0,.1,1)"}"#),
                Some(_) => {}
                None => animate(&el, r#"[{"opacity":0},{"opacity":1}]"#, r#"{"duration":300}"#),
            }
        }
    });
}
