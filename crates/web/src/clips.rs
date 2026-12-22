//! Real moments: official videos of the league, shown in YouTube's own player and only after a click.
use crate::i18n::{code, lang, pick};
use crate::parts::Crest;
use crate::t;
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Now,
    Joy,
    Legend,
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
    Clip { id: "bBWX5cYrhGc", kind: Kind::Club, title: ["Mirko Vučinić", "Mirko Vučinić", "Mirko Vučinić"], line: ["Long shots with both feet", "Weitschüsse mit beiden Füssen", "Tiri da lontano con entrambi i piedi"], clubs: &["LEC"], art: Art::Crests },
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
    move || {
        if open.get() {
            let src = format!("https://www.youtube-nocookie.com/embed/{}?autoplay=1&playsinline=1&rel=0&hl={}", clip.id, code(lang()));
            view! {
                <figure class="film open">
                    <iframe src=src title=title allow="autoplay; encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen></iframe>
                    <figcaption><a href=format!("https://www.youtube.com/watch?v={}", clip.id) target="_blank" rel="noopener">{pick("Open on YouTube", "Auf YouTube öffnen", "Apri su YouTube")}</a></figcaption>
                </figure>
            }
            .into_any()
        } else {
            let (class, back) = match clip.art {
                Art::Photo(file, _) => ("film photo", format!("background-image:url(./photos/{file})")),
                _ => ("film", String::new()),
            };
            let drawn = match clip.art {
                Art::Photo(..) => None,
                Art::Crests => Some(clip.clubs.iter().map(|id| view! { <Crest id=*id/> }).collect_view().into_any()),
                Art::Big(text) => Some(text.into_any()),
            };
            view! {
                <figure class=class>
                    <button type="button" style=back on:click=move |_| open.set(true) aria-label=t!("Play: {title}", "Abspielen: {title}", "Guarda: {title}")>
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

#[component]
pub fn Reel(kinds: &'static [Kind], #[prop(default = 99)] limit: usize) -> impl IntoView {
    view! { <div class="reel">{CLIPS.iter().filter(|c| kinds.contains(&c.kind)).take(limit).map(|clip| view! { <Film clip=clip/> }).collect_view()}</div> }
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

pub fn notice() -> &'static str {
    pick(
        "Official Serie A videos. They load from YouTube when you press play, and YouTube then receives your IP address. Some may be blocked in your country.",
        "Offizielle Videos der Serie A. Sie laden erst beim Abspielen von YouTube, das dabei deine IP-Adresse erhält. Einzelne können in deinem Land gesperrt sein.",
        "Video ufficiali della Serie A. Si caricano da YouTube solo quando li avvii, e YouTube riceve allora il tuo indirizzo IP. Alcuni potrebbero essere bloccati nel tuo Paese.",
    )
}
