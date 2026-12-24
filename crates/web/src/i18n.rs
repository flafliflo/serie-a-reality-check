//! Three languages. Every text carries all of them, so none can go missing.
use leptos::prelude::*;
use std::sync::OnceLock;

/// In the order of `model::address::LANGUAGES`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
    It,
}

pub const LANGUAGES: [(Lang, &str, &str); 3] = [(Lang::De, "de", "Deutsch"), (Lang::En, "en", "English"), (Lang::It, "it", "Italiano")];

fn find(code: &str) -> Option<Lang> {
    LANGUAGES.iter().find(|l| code.starts_with(l.1)).map(|l| l.0)
}

pub fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

const ORDER: [Lang; 3] = [Lang::En, Lang::De, Lang::It];

/// The language of the address wins, then an earlier choice, then the browser.
fn detect() -> Lang {
    if let Some(l) = crate::router::place().lang {
        return ORDER[l];
    }
    let saved = storage().and_then(|s| s.get_item("lang").ok().flatten()).and_then(|c| find(&c));
    saved.or_else(|| window().navigator().languages().iter().find_map(|l| find(&l.as_string()?))).unwrap_or(Lang::En)
}

static LANG: OnceLock<ArcRwSignal<Lang>> = OnceLock::new();

/// The page is drawn again when this changes, so texts inside it read the language once.
pub fn lang_signal() -> &'static ArcRwSignal<Lang> {
    LANG.get_or_init(|| ArcRwSignal::new(detect()))
}

pub fn lang() -> Lang {
    // The tests run without a browser that could be asked.
    if cfg!(not(target_arch = "wasm32")) {
        return Lang::En;
    }
    lang_signal().get_untracked()
}

pub fn code(l: Lang) -> &'static str {
    LANGUAGES.iter().find(|x| x.0 == l).map_or("en", |x| x.1)
}

pub fn set_lang(code: &str) {
    if let Some(l) = find(code) {
        if let Some(s) = storage() {
            // Without storage the choice lasts until the page is closed.
            let _ = s.set_item("lang", code);
        }
        lang_signal().update_untracked(|x| *x = l);
        crate::router::translate();
        // The page is drawn again; the reader stays at the same place.
        let y = window().scroll_y().unwrap_or(0.);
        lang_signal().set(l);
        request_animation_frame(move || window().scroll_to_with_x_and_y(0., y));
    }
}

/// The language of an address the reader went back to.
pub fn show(position: usize) {
    lang_signal().set(ORDER[position]);
}

pub fn pick<T>(en: T, de: T, it: T) -> T {
    match lang() {
        Lang::En => en,
        Lang::De => de,
        Lang::It => it,
    }
}

/// `t!("English {x}", "Deutsch {x}", "Italiano {x}")`
#[macro_export]
macro_rules! t {
    ($en:literal, $de:literal, $it:literal $(,)?) => {
        model::text::one_article(match $crate::i18n::lang() {
            $crate::i18n::Lang::En => format!($en),
            $crate::i18n::Lang::De => format!($de),
            $crate::i18n::Lang::It => format!($it),
        })
    };
}

/// An Italian club with its article: il Milan, la Lazio, l'Inter.
pub fn article(id: &str, capital: bool) -> String {
    let name = crate::data::name(id);
    let a = model::text::article(id, &name);
    if capital { format!("{}{}{name}", a[..1].to_uppercase(), &a[1..]) } else { format!("{a}{name}") }
}

/// Only the Italian title is a scudetto.
pub fn title_word() -> &'static str {
    pick("Title", "Titel", if crate::data::rules().id == "serie-a" { "Scudetto" } else { "Titolo" })
}

/// "lo scudetto" or "il titolo", for sentences in Italian.
pub fn the_title() -> &'static str {
    if crate::data::rules().id == "serie-a" { "lo scudetto" } else { "il titolo" }
}
