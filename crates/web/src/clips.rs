//! Real moments: official videos of the league, shown in YouTube's own player and only after a click.
use crate::i18n::{code, lang, pick};
use crate::parts::Crest;
use crate::t;
use leptos::html::{Div, Iframe};
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Now,
    Joy,
    Legend,
    /// The best of one kind.
    Best,
    /// One moment for a club that has none above.
    Club,
}

pub struct Clip {
    pub id: &'static str,
    pub kind: Kind,
    title: [&'static str; 3],
    line: [&'static str; 3],
    /// Clubs whose page shows the film.
    clubs: &'static [&'static str],
    art: Art,
}

/// What a film shows before it plays.
enum Art {
    /// Photo in `web/photos` and its credit.
    Photo(&'static str, &'static str),
    /// The logos of its clubs.
    Crests,
    Big(&'static str),
}

impl Clip {
    fn text(&self, t: &[&'static str; 3]) -> &'static str {
        pick(t[0], t[1], t[2])
    }
}

/// All from the league's own channel (youtube.com/@seriea), checked on 22 December 2026.
pub const CLIPS: &[Clip] = &[
    Clip { id: "Ky1g6O2dXzY", kind: Kind::Joy, title: ["The most famous celebrations", "Die berühmtesten Torjubel", "Le esultanze più famose"], line: ["From the mask to the ear", "Von der Maske bis zum Ohr", "Dalla maschera all\u{2019}orecchio"], clubs: &[], art: Art::Photo("torino-1972.jpg", "Torino\u{2013}Juventus, 1972. Wikimedia Commons") },
    Clip { id: "K__w-Wzb8nc", kind: Kind::Now, title: ["Lazio win the derby", "Lazio gewinnt das Derby", "La Lazio vince il derby"], line: ["Lazio\u{2013}Roma, 2026/27", "Lazio\u{2013}Roma, 2026/27", "Lazio-Roma, 2026/27"], clubs: &["LAZ", "ROM"], art: Art::Crests },
    Clip { id: "H3KfZHMYKQs", kind: Kind::Joy, title: ["Goals in the last minute", "Tore in letzter Minute", "Gol all\u{2019}ultimo minuto"], line: ["All of 2025/26", "Alle aus 2025/26", "Tutti quelli del 2025/26"], clubs: &[], art: Art::Photo("juventus-2008.jpg", "Juventus\u{2013}Genoa, 2008. mitsurinho / Danyele, CC BY 2.0") },
    Clip { id: "7G3VV-tTnaY", kind: Kind::Now, title: ["Every goal of matchday 16", "Alle Tore des 16. Spieltags", "Tutti i gol della 16ª giornata"], line: ["2026/27", "2026/27", "2026/27"], clubs: &[], art: Art::Big("16") },
    Clip { id: "gB3U9A7Zcig", kind: Kind::Now, title: ["Ché Adams against Inter", "Ché Adams gegen Inter", "Ché Adams contro l\u{2019}Inter"], line: ["Every angle, 2026/27", "Aus jedem Winkel, 2026/27", "Da ogni angolo, 2026/27"], clubs: &["TOR", "INT"], art: Art::Crests },
    Clip { id: "w7_--plQBrs", kind: Kind::Now, title: ["Inter: the last 7 minutes", "Inter: die letzten 7 Minuten", "Inter: gli ultimi 7 minuti"], line: ["The whole comeback, 2026/27", "Die ganze Aufholjagd, 2026/27", "La rimonta intera, 2026/27"], clubs: &["INT"], art: Art::Crests },
    Clip { id: "BcGJd0fz4WY", kind: Kind::Now, title: ["Comeback in four minutes", "Die Wende in vier Minuten", "Rimonta in quattro minuti"], line: ["Roma\u{2013}Atalanta, 2026/27", "Roma\u{2013}Atalanta, 2026/27", "Roma-Atalanta, 2026/27"], clubs: &["ROM", "ATA"], art: Art::Crests },
    Clip { id: "TB7x1fqqShQ", kind: Kind::Joy, title: ["Stoppage-time madness", "Wahnsinn in der Nachspielzeit", "Follia nel recupero"], line: ["Parma\u{2013}Roma, 2025/26", "Parma\u{2013}Roma, 2025/26", "Parma-Roma, 2025/26"], clubs: &["PAR", "ROM"], art: Art::Crests },
    Clip { id: "BnzfM_MGhyE", kind: Kind::Joy, title: ["Criscito in stoppage time", "Criscito in der Nachspielzeit", "Criscito nel recupero"], line: ["Genoa\u{2013}Lazio 2:1", "Genoa\u{2013}Lazio 2:1", "Genoa-Lazio 2-1"], clubs: &["GEN", "LAZ"], art: Art::Crests },
    Clip { id: "M4cFytVHg4E", kind: Kind::Now, title: ["Inter turn it around late", "Inter dreht es ganz spät", "Inter, rimonta nel finale"], line: ["Inter\u{2013}Fiorentina, 2026/27", "Inter\u{2013}Fiorentina, 2026/27", "Inter-Fiorentina, 2026/27"], clubs: &["INT", "FIO"], art: Art::Crests },
    Clip { id: "syY44ndn-9U", kind: Kind::Joy, title: ["Title party at the Maradona", "Meisterfest im Maradona", "Festa scudetto al Maradona"], line: ["Napoli 2022/23, 36 minutes", "Napoli 2022/23, 36 Minuten", "Napoli 2022/23, 36 minuti"], clubs: &["NAP"], art: Art::Crests },
    Clip { id: "J_VwrzY1XYA", kind: Kind::Joy, title: ["Milan lift the Scudetto", "Milan holt den Scudetto", "Il Milan alza lo scudetto"], line: ["The ceremony 2021/22, 52 minutes", "Die Siegerehrung 2021/22, 52 Minuten", "La premiazione 2021/22, 52 minuti"], clubs: &["MIL"], art: Art::Crests },
    Clip { id: "6WxwewEpajo", kind: Kind::Joy, title: ["Inter are champions", "Inter ist Meister", "L\u{2019}Inter è campione d\u{2019}Italia"], line: ["2025/26, 49 minutes", "2025/26, 49 Minuten", "2025/26, 49 minuti"], clubs: &["INT"], art: Art::Crests },
    Clip { id: "w_R2Y56b8mA", kind: Kind::Best, title: ["Overhead kicks", "Fallrückzieher", "Rovesciate"], line: ["The most beautiful, part 1", "Die schönsten, Teil 1", "Le più belle, parte 1"], clubs: &[], art: Art::Photo("riva-1970.jpg", "Gigi Riva, 1970. Wikimedia Commons") },
    Clip { id: "TTQmR1L2YJ8", kind: Kind::Best, title: ["The best free kicks", "Die besten Freistösse", "Le migliori punizioni"], line: ["2024/25", "2024/25", "2024/25"], clubs: &[], art: Art::Big("24/25") },
    Clip { id: "4ULcKdsRQmc", kind: Kind::Best, title: ["The 30 best long shots", "Die 30 besten Weitschüsse", "I 30 migliori tiri da lontano"], line: ["2022/23", "2022/23", "2022/23"], clubs: &[], art: Art::Big("30") },
    Clip { id: "YJfbxAyLzm8", kind: Kind::Best, title: ["Maignan\u{2019}s best saves", "Maignans beste Paraden", "Le migliori parate di Maignan"], line: ["Milan, 2025/26", "Milan, 2025/26", "Milan, 2025/26"], clubs: &["MIL"], art: Art::Crests },
    Clip { id: "yHtKXlpH8kE", kind: Kind::Legend, title: ["Maradona", "Maradona", "Maradona"], line: ["Napoli, 1984\u{2013}1991", "Napoli, 1984\u{2013}1991", "Napoli, 1984-1991"], clubs: &["NAP"], art: Art::Photo("maradona.jpg", "Maradona & Platini, 1987. Wikimedia Commons") },
    Clip { id: "FGeHE-vjYEM", kind: Kind::Legend, title: ["George Weah", "George Weah", "George Weah"], line: ["Milan, 1995\u{2013}2000", "Milan, 1995\u{2013}2000", "Milan, 1995-2000"], clubs: &["MIL"], art: Art::Photo("weah.jpg", "Napoli\u{2013}Paris, 1992. Wikimedia Commons") },
    Clip { id: "gdaov7jsr4A", kind: Kind::Legend, title: ["Batistuta", "Batistuta", "Batistuta"], line: ["Fiorentina, 1991\u{2013}2000", "Fiorentina, 1991\u{2013}2000", "Fiorentina, 1991-2000"], clubs: &["FIO"], art: Art::Photo("batistuta.jpg", "Roberto Vicario, CC BY-SA 3.0") },
    Clip { id: "ZXaSa2vEtF8", kind: Kind::Legend, title: ["Ronaldo", "Ronaldo", "Ronaldo"], line: ["Inter, 1997\u{2013}2002", "Inter, 1997\u{2013}2002", "Inter, 1997-2002"], clubs: &["INT"], art: Art::Photo("ballon-dor.jpg", "Ballon d\u{2019}Or 1997. Snake90, Wikimedia Commons") },
    Clip { id: "qI3l1yP87sI", kind: Kind::Legend, title: ["Kaká", "Kaká", "Kaká"], line: ["Milan, 2003\u{2013}2009", "Milan, 2003\u{2013}2009", "Milan, 2003-2009"], clubs: &["MIL"], art: Art::Photo("milan-2007.jpg", "Milan, 2007. Antigoni, CC BY-SA 3.0") },
    Clip { id: "XaT4-Njg_xg", kind: Kind::Legend, title: ["Shevchenko", "Schewtschenko", "Shevchenko"], line: ["Milan, 1999\u{2013}2006", "Milan, 1999\u{2013}2006", "Milan, 1999-2006"], clubs: &["MIL"], art: Art::Photo("shevchenko.jpg", "2004. Anastasiya Fedorenko / Danyele, CC BY-SA 3.0") },
    Clip { id: "6D_9PjovCOk", kind: Kind::Legend, title: ["The best goals of a decade", "Die schönsten Tore eines Jahrzehnts", "I gol più belli di un decennio"], line: ["2010\u{2013}2019", "2010\u{2013}2019", "2010-2019"], clubs: &[], art: Art::Big("10\u{2013}19") },
    Clip { id: "Ri5pvkOGiCI", kind: Kind::Club, title: ["Iličić, Gómez, Zapata", "Iličić, Gómez, Zapata", "Iličić, Gómez, Zapata"], line: ["2019/20", "2019/20", "2019/20"], clubs: &["ATA"], art: Art::Crests },
    Clip { id: "MZI57QnHmc0", kind: Kind::Club, title: ["Marco Di Vaio", "Marco Di Vaio", "Marco Di Vaio"], line: ["The Bologna captain", "Der Kapitän von Bologna", "Il capitano del Bologna"], clubs: &["BOL"], art: Art::Crests },
    Clip { id: "n55mstz5JH0", kind: Kind::Club, title: ["Gigi Riva", "Gigi Riva", "Gigi Riva"], line: ["The Roar of Thunder", "Der Donner von Cagliari", "Rombo di Tuono"], clubs: &["CAG"], art: Art::Crests },
    Clip { id: "2anjAgq_ajE", kind: Kind::Club, title: ["Como beat Juventus", "Como schlägt Juventus", "Il Como batte la Juventus"], line: ["2026/27", "2026/27", "2026/27"], clubs: &["COM"], art: Art::Crests },
    Clip { id: "U6TPJ3bGJgE", kind: Kind::Club, title: ["Winner in stoppage time", "Siegtor in der Nachspielzeit", "Gol vittoria nel recupero"], line: ["Udinese\u{2013}Frosinone, 2026/27", "Udinese\u{2013}Frosinone, 2026/27", "Udinese\u{2013}Frosinone, 2026/27"], clubs: &["FRO"], art: Art::Crests },
    Clip { id: "646dTPWNlAE", kind: Kind::Club, title: ["Genoa\u{2019}s best goals", "Die schönsten Tore von Genoa", "I gol più belli del Genoa"], line: ["2025/26", "2025/26", "2025/26"], clubs: &["GEN"], art: Art::Crests },
    Clip { id: "Z5Svd468jXM", kind: Kind::Club, title: ["Pavel Nedvěd", "Pavel Nedvěd", "Pavel Nedvěd"], line: ["Juventus, 2001\u{2013}2009", "Juventus, 2001\u{2013}2009", "Juventus, 2001\u{2013}2009"], clubs: &["JUV"], art: Art::Crests },
    Clip { id: "bBWX5cYrhGc", kind: Kind::Club, title: ["Mirko Vučinić", "Mirko Vučinić", "Mirko Vučinić"], line: ["Long shots with both feet", "Weitschüsse mit beiden Füssen", "Bordate con entrambi i piedi"], clubs: &["LEC"], art: Art::Crests },
    Clip { id: "Fr-ErhDB2Cw", kind: Kind::Club, title: ["Varela decides it again", "Varela entscheidet schon wieder", "Varela decide ancora"], line: ["Venezia\u{2013}Monza, 2026/27", "Venezia\u{2013}Monza, 2026/27", "Venezia\u{2013}Monza, 2026/27"], clubs: &["MON"], art: Art::Crests },
    Clip { id: "G6CTkyokTJk", kind: Kind::Club, title: ["Hernán Crespo", "Hernán Crespo", "Hernán Crespo"], line: ["His five best goals", "Seine fünf schönsten Tore", "I suoi cinque gol più belli"], clubs: &["PAR"], art: Art::Crests },
    Clip { id: "g6bms1cgNWw", kind: Kind::Club, title: ["Roma\u{2019}s best goals", "Die schönsten Tore der Roma", "I gol più belli della Roma"], line: ["2025/26", "2025/26", "2025/26"], clubs: &["ROM"], art: Art::Crests },
    Clip { id: "HeQhwdUa3Jo", kind: Kind::Club, title: ["The Berardi show", "Die Berardi-Show", "Berardi show"], line: ["Every goal and assist, 2021/22", "Alle Tore und Vorlagen, 2021/22", "Tutti i gol e gli assist, 2021/22"], clubs: &["SAS"], art: Art::Crests },
    Clip { id: "01YbUwKv7PA", kind: Kind::Club, title: ["Belotti\u{2019}s overhead kick", "Belottis Fallrückzieher", "La rovesciata di Belotti"], line: ["Torino\u{2013}Sassuolo 3:2", "Torino\u{2013}Sassuolo 3:2", "Torino\u{2013}Sassuolo 3:2"], clubs: &["TOR"], art: Art::Crests },
    Clip { id: "Izcplf0dWMM", kind: Kind::Club, title: ["Antonio Di Natale", "Antonio Di Natale", "Antonio Di Natale"], line: ["His best goals", "Seine schönsten Tore", "I suoi gol più belli"], clubs: &["UDI"], art: Art::Crests },
    Clip { id: "3VnOT4Wkc8Y", kind: Kind::Club, title: ["Álvaro Recoba", "Álvaro Recoba", "Álvaro Recoba"], line: ["His most incredible goals", "Seine unglaublichsten Tore", "I suoi gol più incredibili"], clubs: &["VEN"], art: Art::Crests },
];

/// One film. The first click loads the player, so nothing reaches YouTube before that.
#[component]
pub fn Film(clip: &'static Clip) -> impl IntoView {
    let open = RwSignal::new(false);
    let (title, line) = (clip.text(&clip.title), clip.text(&clip.line));
    // The button is gone once the player is there, so the keyboard focus moves on to the player.
    let player = NodeRef::<Iframe>::new();
    Effect::new(move |_| if let Some(p) = player.get() { let _ = p.focus(); });
    move || {
        if open.get() {
            let src = format!("https://www.youtube-nocookie.com/embed/{}?autoplay=1&playsinline=1&rel=0&hl={}", clip.id, code(lang()));
            view! {
                <figure class="film open">
                    <iframe node_ref=player src=src title=title allow="autoplay; encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen></iframe>
                    <figcaption><a href=format!("https://www.youtube.com/watch?v={}", clip.id) target="_blank" rel="noopener">{pick("Open on YouTube", "Auf YouTube öffnen", "Apri su YouTube")}</a></figcaption>
                </figure>
            }
            .into_any()
        } else {
            let (class, back) = match clip.art {
                Art::Photo(file, _) => ("film photo", Some(format!("./photos/{file}"))),
                _ => ("film", None),
            };
            let drawn = match clip.art {
                Art::Photo(..) => None,
                Art::Crests => Some(clip.clubs.iter().map(|id| view! { <Crest id=*id large=true/> }).collect_view().into_any()),
                Art::Big(text) => Some(text.into_any()),
            };
            view! {
                <figure class=class>
                    <button type="button" on:click=move |_| open.set(true) aria-label=t!("Play: {title}", "Abspielen: {title}", "Guarda: {title}")>
                        {back.map(|src| view! { <img src=src alt="" loading="lazy" decoding="async"/> })}
                        {drawn.map(|d| view! { <span class="art" aria-hidden="true">{d}</span> })}
                        <svg class="play" viewBox="0 0 48 48" aria-hidden="true"><circle cx="24" cy="24" r="24"/><path d="M19 15.500v17l14-8.500z"/></svg>
                        <span class="film-text"><strong>{title}</strong><span>{line}</span></span>
                    </button>
                    {if let Art::Photo(_, credit) = clip.art { Some(view! { <figcaption>{credit}</figcaption> }) } else { None }}
                </figure>
            }
            .into_any()
        }
    }
}

/// A row of films that runs off the screen. Arrows move it, because a mouse cannot swipe.
#[component]
pub fn Reel(kinds: &'static [Kind], #[prop(default = 99)] limit: usize, #[prop(optional)] title: &'static str) -> impl IntoView {
    let row = NodeRef::<Div>::new();
    // Whether there is more to the left and to the right.
    let more = RwSignal::new((false, true));
    let look = move || if let Some(r) = row.get_untracked() {
        let at = r.scroll_left();
        let now = (at > 4, at + r.client_width() < r.scroll_width() - 4);
        if now != more.get_untracked() { more.set(now) }
    };
    Effect::new(move |_| if row.get().is_some() { request_animation_frame(look) });
    let resize = window_event_listener(leptos::ev::resize, move |_| look());
    on_cleanup(move || resize.remove());
    // As many whole films as fit into the page column.
    let turn = move |way: f64| if let Some(r) = row.get_untracked() {
        let left = |i| r.children().item(i).map_or(0., |c| c.get_bounding_client_rect().left());
        let film = (left(1) - left(0)).max(1.);
        let column = f64::from(r.client_width()).min(1140.);
        r.scroll_by_with_x_and_y(way * film * (column / film).floor().max(1.), 0.);
    };
    let arrows = move || view! {
        <div class="steps" class:none=move || more.get() == (false, false)>
            <button type="button" class="round-button" aria-label=pick("Previous videos", "Vorherige Videos", "Video precedenti") disabled=move || !more.get().0 on:click=move |_| turn(-1.)><i class="to-left"></i></button>
            <button type="button" class="round-button" aria-label=pick("More videos", "Weitere Videos", "Altri video") disabled=move || !more.get().1 on:click=move |_| turn(1.)><i></i></button>
        </div>
    };
    view! {
        {(!title.is_empty()).then(|| view! { <div class="wrap head"><h2>{title}</h2>{arrows()}</div> })}
        <div class="reel" node_ref=row on:scroll=move |_| look()>{CLIPS.iter().filter(|c| kinds.contains(&c.kind)).take(limit).map(|clip| view! { <Film clip=clip/> }).collect_view()}</div>
        {title.is_empty().then(|| view! { <div class="wrap turn">{arrows()}</div> })}
    }
}

/// The films of one club.
#[component]
pub fn ClubFilms(id: &'static str) -> impl IntoView {
    let films: Vec<_> = CLIPS.iter().filter(|c| c.clubs.contains(&id)).collect();
    (!films.is_empty()).then(|| view! {
        <h2>{pick("Goose bumps", "Gänsehaut", "Da brividi")}</h2>
        <div class="films">{films.into_iter().map(|clip| view! { <Film clip=clip/> }).collect_view()}</div>
        <p class="fine">{notice()}</p>
    })
}

/// The part of a video that shows one goal, or all of it while nobody noted where the goal is.
fn part(clip: Option<(u16, u16)>) -> String {
    clip.map_or_else(String::new, |(start, end)| format!("&start={start}&end={end}"))
}

/// A goal in the video of its game, or the whole video. Loads from YouTube only after the visitor asked for it.
#[component]
pub fn GoalClip(
    video: &'static str,
    clip: Option<(u16, u16)>,
    title: String,
    /// Address of the game, unless the clip stands on its page.
    #[prop(optional)]
    game: Option<String>,
    /// What the visitor should know about this video.
    #[prop(optional_no_strip)]
    hint: Option<String>,
) -> impl IntoView {
    // Each run needs a frame of its own: one with the same address would stay as it is.
    let run = RwSignal::new(0);
    let src = move || format!("https://www.youtube-nocookie.com/embed/{video}?autoplay=1&playsinline=1&rel=0{}&hl={}", part(clip), crate::i18n::code(crate::i18n::lang()));
    let next = match game {
        Some(url) => view! { <a class="link" href=url>{pick("Go to the match", "Zum Spiel", "Vai alla partita")}</a> }.into_any(),
        None => view! { <a class="link" href=on_youtube(video) target="_blank" rel="noopener">{pick("Open on YouTube", "Auf YouTube öffnen", "Apri su YouTube")}</a> }.into_any(),
    };
    view! {
        <div class="goal-clip">
            <div class="goal-screen dark"><For each=move || [run.get()] key=|n| *n let(_n)><iframe src=src title=title.clone() allow="autoplay; encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen></iframe></For></div>
            <p><button type="button" class="link" on:click=move |_| run.update(|n| *n += 1)>{pick("Watch again", "Nochmals ansehen", "Rivedi")}</button>{next}</p>
            {hint.map(|text| view! { <p class="fine">{text}</p> })}
            <p class="fine">{notice()}</p>
        </div>
    }
}

pub fn on_youtube(video: &str) -> String {
    format!("https://www.youtube.com/watch?v={video}")
}

/// Leads to a video that its owner only lets play on YouTube.
#[component]
pub fn WatchThere(video: &'static str, #[prop(into)] label: String) -> impl IntoView {
    view! {
        <a class="watch-goal" href=on_youtube(video) target="_blank" rel="noopener" aria-label=label>
            <svg viewBox="0 0 20 20" aria-hidden="true"><path style="fill:none" d="M8 5H5v10h10v-3M11 4h5v5M16 4l-7 7"/></svg>
            <span>"YouTube"</span>
        </a>
    }
}

/// The button that opens and closes a goal clip.
#[component]
pub fn WatchGoal(open: Signal<bool>, #[prop(into)] label: String, on_press: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button type="button" class="watch-goal" aria-expanded=move || open.get().to_string() aria-label=label on:click=move |_| on_press()>
            <svg viewBox="0 0 20 20" aria-hidden="true"><path d=move || if open.get() { "M6 6l8 8M14 6l-8 8" } else { "M7 4.5v11l9-5.500z" }/></svg>
            <span>{move || if open.get() { pick("Close", "Schliessen", "Chiudi") } else { pick("Watch", "Ansehen", "Guarda") }}</span>
        </button>
    }
}

pub fn notice() -> &'static str {
    pick(
        "Official videos of the leagues, clubs and broadcasters. They load from YouTube when you press play, and YouTube then receives your IP address. Some may be blocked in your country.",
        "Offizielle Videos der Ligen, Klubs und Sender. Sie laden erst beim Abspielen von YouTube, das dabei deine IP-Adresse erhält. Einzelne können in deinem Land gesperrt sein.",
        "Video ufficiali di leghe, club ed emittenti. Si caricano da YouTube solo quando li avvii, e YouTube riceve allora il tuo indirizzo IP. Alcuni potrebbero essere bloccati nel tuo Paese.",
    )
}

#[cfg(test)]
mod tests {
    use super::part;

    #[test]
    fn a_goal_without_seconds_plays_the_whole_video() {
        assert_eq!(part(Some((93, 112))), "&start=93&end=112");
        assert_eq!(part(None), "");
    }
}
