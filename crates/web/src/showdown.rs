//! The big game of a matchday: two crests that meet, the chances and what happened the last times.
use crate::buzz::{countdown, derby, hype, meetings};
use crate::data::{colors, fixture, game, name, rank_now, rules};
use crate::fmt::{day, matchday, num, ordinal, percent};
use crate::i18n::pick;
use crate::parts::Crest;
use crate::router::href;
use crate::t;
use leptos::prelude::*;

/// A photo of an old meeting: both clubs, file, width, height, season, author if known, page on Commons. All public domain according to Commons.
type Photo = (&'static str, &'static str, &'static str, u32, u32, &'static str, &'static str, &'static str);
#[rustfmt::skip]
const PHOTOS: &[Photo] = &[
    ("BOL", "JUV", "duel-bol-juv.webp", 452, 660, "1971/72", "", "https://commons.wikimedia.org/wiki/File:Serie_A_1971-72,_Bologna_v_Juventus,_Giuseppe_(I)_e_Gianluigi_(II)_Savoldi.jpg"),
    ("INT", "JUV", "duel-int-juv.webp", 1100, 633, "1971/72", "", "https://commons.wikimedia.org/wiki/File:1971%E2%80%9372_Serie_A_-_Juventus_v_Inter_Milan_-_Causio%27s_hat-trick.jpg"),
    ("INT", "MIL", "duel-int-mil.webp", 1100, 622, "1974/75", "", "https://commons.wikimedia.org/wiki/File:1974%E2%80%9375_Serie_A_-_AC_Milan_v_Inter_Milan_-_Benetti%27s_goal.jpg"),
    ("LAZ", "ROM", "duel-laz-rom.webp", 1100, 620, "1970/71", "", "https://commons.wikimedia.org/wiki/File:1970%E2%80%9371_Serie_A_-_AS_Roma_v_SS_Lazio_-_Chinaglia,_Pellegrini,_Cordova_and_Santarini.jpg"),
    ("JUV", "TOR", "duel-juv-tor.webp", 1100, 619, "1971/72", "", "https://commons.wikimedia.org/wiki/File:1971%E2%80%9372_Serie_A_-_Juventus_v_Torino_-_Capello%27s_goal.jpg"),
    ("JUV", "MIL", "duel-juv-mil.webp", 1001, 843, "1973/74", "", "https://commons.wikimedia.org/wiki/File:1973%E2%80%9374_Serie_A_-_AC_Milan_v_Juventus_-_Gianni_Rivera_and_Giuseppe_Furino.jpg"),
    ("JUV", "NAP", "duel-juv-nap.webp", 1100, 619, "1969/70", "", "https://commons.wikimedia.org/wiki/File:Serie_A_1970-03-08_Juventus_v_SSC_Napoli_-_Anastasi_and_Zoff.jpg"),
    ("FIO", "JUV", "duel-fio-juv.webp", 624, 900, "1969/70", "", "https://commons.wikimedia.org/wiki/File:1969%E2%80%9370_Serie_A_-_AC_Fiorentina_v_Juventus_FC_-_Brizi,_Anastasi_and_Ferrante.jpg"),
    ("JUV", "LAZ", "duel-juv-laz.webp", 1013, 900, "1972/73", "", "https://commons.wikimedia.org/wiki/File:Serie_A_1972-10-15_Lazio_v_Juventus_-_Roberto_Bettega.jpg"),
    ("CAG", "JUV", "duel-cag-juv.webp", 681, 900, "1971/72", "LaPresse", "https://commons.wikimedia.org/wiki/File:1971%E2%80%9372_Serie_A_-_Cagliari_v_Juventus_-_Riva_and_Albertosi.jpg"),
    ("JUV", "ROM", "duel-juv-rom.webp", 980, 739, "1969/70", "", "https://commons.wikimedia.org/wiki/File:Serie_A_1969-70_-_Roma_vs_Juventus_-_Salvadore,_Leonardi,_Haller,_Anastasi.jpg"),
    ("BOL", "INT", "duel-bol-int.webp", 1100, 860, "1969/70", "ANSA", "https://commons.wikimedia.org/wiki/File:1969-70_Serie_A_Inter_v_Bologna.jpg"),
    ("BOL", "LAZ", "duel-bol-laz.webp", 600, 447, "1974/75", "", "https://commons.wikimedia.org/wiki/File:Serie_A_1974-75,_Lazio_vs_Bologna,_Savoldi_(I),_Chinaglia.jpg"),
    ("INT", "ROM", "duel-int-rom.webp", 594, 900, "1968/69", "", "https://commons.wikimedia.org/wiki/File:Giacinto_Facchetti_during_Roma-Inter_(1968%E2%80%9369_Serie_A).jpg"),
    ("CAG", "MIL", "duel-cag-mil.webp", 839, 849, "1971/72", "", "https://commons.wikimedia.org/wiki/File:1971%E2%80%9372_Serie_A_-_Milan_AC_v_Cagliari_Calcio_-_Enrico_Albertosi_and_Alberto_Bigon.jpg"),
    ("NAP", "ROM", "duel-nap-rom.webp", 1100, 733, "1973/74", "", "https://commons.wikimedia.org/wiki/File:Calcio_Franco_Cordova_Napoli_-_Roma_1973-74.jpg"),
    ("FIO", "ROM", "duel-fio-rom.webp", 1100, 775, "1969/70", "", "https://commons.wikimedia.org/wiki/File:Serie_A_1969-70_Ginulfi_ACF_-_ASR.jpg"),
];

/// A colour of the club that shows on black.
fn glow(id: &str) -> String {
    let bright = |c: &&String| c.trim_start_matches('#').as_bytes().chunks(2).filter_map(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()).max().is_some_and(|m| m > 100);
    colors(id).iter().find(bright).cloned().unwrap_or("#8e8e93".into())
}

#[component]
pub fn Showdown(id: &'static str, #[prop(optional)] home: bool) -> impl IntoView {
    let (m, f) = (game(id)?, fixture(id)?);
    let photo = PHOTOS.iter().find(|p| crate::buzz::same((p.0, p.1), &m.home, &m.away));
    let old = meetings(&m.home, &m.away);
    let when = [Some(matchday(m.matchday)), Some(day(&m.date)), countdown(&m.date)].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let side = |id: &'static str, class: &'static str| view! {
        <a class=class href=href("team", id)><Crest id=id large=true/><strong>{name(id)}</strong><span>{let (n, o) = (rank_now(id), ordinal(rank_now(id))); t!("{o} place", "{o} Platz", "{n}º posto")}</span></a>
    };
    let part = |class: &'static str, p: f64| view! { <i class=class style=format!("flex-grow:{p}")></i> };
    let title = derby(m).map_or_else(|| pick("The game to watch.", "Das Spiel des Spieltags.", "La partita della giornata.").to_string(), |d| format!("{d}."));
    let (x, y, p) = f.top_scores[0];
    let p = percent(p);
    Some(view! {
        <section class="showdown dark" class:pictured=photo.is_some() style=format!("--a:{};--b:{}", glow(&m.home), glow(&m.away))>
            <div class="wrap">
                <p class="when">{when}</p>
                {if home { view! { <h2>{title}</h2> }.into_any() } else { view! { <h1 tabindex="-1">{title}</h1> }.into_any() }}
                <div class="clash">{side(&m.home, "l")}{match photo {
                    Some(p) => {
                        let y = p.5;
                        let caption = format!("{} \u{2013} {}, {}", name(&m.home), name(&m.away), y);
                        view! { <figure><img src=format!("./photos/{}", p.2) width=p.3 height=p.4 alt=caption.clone() loading=home.then_some("lazy") decoding="async"/><figcaption>{t!("From {y}", "Aus der Saison {y}", "Stagione {y}")}</figcaption></figure> }.into_any()
                    }
                    None => view! { <b aria-hidden="true">"VS"</b> }.into_any(),
                }}{side(&m.away, "r")}</div>
                <div class="chances">
                    <span class="split" aria-hidden="true">{part("s-home", f.p_home)}{part("s-draw", f.p_draw)}{part("s-away", f.p_away)}</span>
                    <p><strong>{percent(f.p_home)}</strong><span>{pick("Draw", "Remis", "Pari")}" "{percent(f.p_draw)}</span><strong>{percent(f.p_away)}</strong></p>
                </div>
                <dl class="readout">
                    <div><dt>{pick("Anticipation", "Vorfreude", "Attesa")}</dt><dd>{num(hype(m), 1)}<small>{pick(" of 10", " von 10", " su 10")}</small></dd></div>
                    <div><dt>{pick("Likeliest score", "Wahrscheinlichstes Resultat", "Risultato più probabile")}</dt><dd>{format!("{x}:{y}")}<small>" "{p}</small></dd></div>
                    {old.first().map(|o| view! { <div><dt>{pick("Last time", "Letztes Mal", "L\u{2019}ultima volta")}", "{o.0[..4].to_string()}</dt><dd>{format!("{}:{}", o.2.0, o.2.1)}<small>" "{name(o.1)}{pick(" at home", " zu Hause", " in casa")}</small></dd></div> })}
                </dl>
                <p class="go"><a class="pill" href=href("match", id)>{pick("Preview and line-ups", "Vorschau und Aufstellungen", "Anteprima e formazioni")}</a>{home.then(|| view! { <a class="more" href=crate::router::to("matches", "")>{pick("All games", "Alle Spiele", "Tutte le partite")}</a> })}</p>
                {photo.map(|p| view! { <p class="fine">{pick("Photo: ", "Bild: ", "Foto: ")}{if p.6.is_empty() { pick("author unknown", "Urheber unbekannt", "autore sconosciuto") } else { p.6 }}{pick(", public domain, ", ", gemeinfrei, ", ", pubblico dominio, ")}<a href=p.7 target="_blank" rel="noopener">"Wikimedia Commons"</a></p> })}
            </div>
        </section>
    })
}

/// Wins of both clubs and every result since 2021.
#[component]
pub fn Meetings(a: &'static str, b: &'static str, #[prop(optional)] before: Option<&'static str>) -> impl IntoView {
    let mut old = meetings(a, b);
    if let Some(date) = before {old.retain(|m|m.0 < date);}
    if old.is_empty() {
        return view! { <p class="soft center">{let league = rules().name; t!("No {league} meeting since 2021.", "Seit 2021 kein Duell in der {league}.", "Nessuna sfida in {league} dal 2021.")}</p> }.into_any();
    }
    let won = |id: &str| old.iter().filter(|o| (o.2.0 > o.2.1 && o.1 == id) || (o.2.1 > o.2.0 && o.3 == id)).count();
    let (x, y) = (won(a), won(b));
    let drawn = old.len() - x - y;
    view! {
        <dl class="tally"><div><dt>{name(a)}</dt><dd>{x}</dd></div><div><dt>{pick("Draws", "Remis", "Pareggi")}</dt><dd>{drawn}</dd></div><div><dt>{name(b)}</dt><dd>{y}</dd></div></dl>
        <ol class="past">{old.into_iter().map(|(date, h, (x, y), v)| view! {
            <li><span class="soft">{day(date)}" "{date[..4].to_string()}</span><span class="home">{name(h)}<Crest id=h/></span><b>{format!("{x}:{y}")}</b><span><Crest id=v/>{name(v)}</span></li>
        }).collect_view()}</ol>
    }.into_any()
}
