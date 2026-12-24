use crate::{data::{db, latest}, fmt::{num, signed}, i18n::pick, notable::{Finding, Reason}, parts::{Choice, Crest}, router::href, t};
use leptos::prelude::*;
use model::notable::{Check, Kind};
use serde::Deserialize;

pub fn title() -> &'static str { pick("Players to watch", "Auffällig", "Da seguire") }
fn label(kind: Kind) -> &'static str {
    match kind {
        Kind::Surprise => pick("Surprises", "Überraschungen", "Sorprese"),
        Kind::Slump => pick("Slumps", "Formtief", "In calo"),
        Kind::Fit => pick("Still settling in", "Passt noch nicht", "Da inserire"),
    }
}

/// Says why he is on the list. Alone on a page the line also says how sure that is; in the lists one note does.
fn reason(f: &Finding, alone: bool) -> String {
    match &f.reason {
        Reason::Forecast { goals, expected, tentative, drought, last } => {
            let e = num(*expected,1);
            let mut line = if *goals == 1 { t!("1 goal, {e} predicted", "1 Tor, {e} erwartet", "1 gol, {e} previsti") }
                else { t!("{goals} goals, {e} predicted", "{goals} Tore, {e} erwartet", "{goals} gol, {e} previsti") };
            if let Some(d) = drought.filter(|d| *d > 1) { line += &t!(" · none for {d} matchdays"," · seit {d} Spieltagen ohne Tor"," · a secco da {d} giornate"); }
            if let Some(last) = last {
                let (g,a) = (last.goals,last.apps);
                line += &t!(" · {g} in {a} games last season"," · Vorsaison {g} in {a} Spielen"," · {g} in {a} gare la scorsa stagione");
            }
            if !tentative { line += pick(" · clearly stands out"," · klar auffällig"," · scostamento netto"); }
            else if alone { line += pick(" · could still be chance"," · könnte Zufall sein"," · potrebbe essere un caso"); }
            line
        }
        Reason::Earlier { before, here, rank } => {
            let (b,h) = (num(*before,2),num(*here,2));
            let mut line = t!("{b} goals per game before, {h} here","Früher {b} Tore pro Spiel, hier {h}","Prima {b} gol a partita, qui {h}");
            if let Some((metric,r)) = rank {
                let little = match *metric {
                    "shots" => pick("the team shoots little","das Team schiesst selten","la squadra tira poco"),
                    "corners" => pick("the team wins few corners","das Team holt wenige Ecken","la squadra ottiene pochi angoli"),
                    "possession" => pick("the team has little of the ball","das Team hat wenig Ballbesitz","la squadra ha poco possesso"),
                    _ => pick("the team scores little","das Team trifft selten","la squadra segna poco"),
                };
                line += &t!(" · possible reason: {little} (rank {r})", " · möglicher Grund: {little} (Rang {r})", " · possibile motivo: {little} ({r}º posto)");
            }
            line
        }
    }
}

fn note(group: &str) -> &'static str {
    match group {
        "fit" => pick("Signings who scored far more often at their last clubs, often in other leagues. The reason is our rough guess from the figures of the team.",
            "Neuzugänge, die bei ihren letzten Klubs viel öfter trafen, oft in anderen Ligen. Der Grund ist unsere grobe Schätzung aus den Zahlen des Teams.",
            "Nuovi acquisti che segnavano molto di più nei club precedenti, spesso in altri campionati. Il motivo è una nostra stima approssimativa dai numeri della squadra."),
        _ => pick("Found anew after every update. Without “clearly stands out” it can also be chance. We do not know about injuries.",
            "Wird nach jedem Update neu gesucht. Ohne «klar auffällig» kann es auch Zufall sein. Verletzungen kennen wir nicht.",
            "La ricerca riparte a ogni aggiornamento. Senza «scostamento netto» può anche essere un caso. Non conosciamo gli infortuni."),
    }
}

fn row(f: &'static Finding<'static>) -> impl IntoView {
    let p = f.player;
    let number = match f.reason {
        Reason::Forecast { expected,goals,.. } => signed(f64::from(goals)-expected,1),
        Reason::Earlier { here,before,.. } => signed(here-before,2),
    };
    view! { <li><a href=href("player",&p.id)><Crest id=p.team.clone()/><span class="name">{p.name.clone()}<small>{reason(f,false)}</small></span><b class="num">{number}</b></a></li> }
}

pub fn person(id: &str) -> Option<String> {
    db().notable.iter().find(|f| f.player.id==id).map(|f| format!("{} · {}",label(f.kind),reason(f,true)))
}

pub fn club(id: &str) -> impl IntoView {
    let list: Vec<_> = db().notable.iter().filter(|f| f.player.team==id).collect();
    (!list.is_empty()).then(|| view! { <section class="wrap narrow notable"><h2>{title()}</h2><ul class="signings">{list.into_iter().map(row).collect_view()}</ul></section> })
}

#[component]
pub fn Standouts() -> impl IntoView {
    let group = RwSignal::new("up");
    let limit = RwSignal::new(5usize);
    let selected = move || {
        let kind = match group.get() { "up"=>Kind::Surprise,"down"=>Kind::Slump,_=>Kind::Fit };
        db().notable.iter().filter(move |f| f.kind==kind)
    };
    view! { <section class="notable"><h2>{title()}</h2>
        {if latest()<5 {
            view! { <p>{pick("The first five matchdays give us a starting point.","Nach fünf Spieltagen gibt es eine erste Einschätzung.","Le prime cinque giornate ci daranno un primo quadro.")}</p> }.into_any()
        } else {
            view! {
                <Choice label=title() options=vec![("up",label(Kind::Surprise)),("down",label(Kind::Slump)),("fit",label(Kind::Fit))]
                    value=group on_pick=move |v| { group.set(v); limit.set(5); }/>
                <p class="fine">{move || note(group.get())}</p>
                <ul class="signings">{move || selected().take(limit.get()).map(row).collect_view()}</ul>
                {move || (selected().count()==0).then(|| view! { <p>{pick("Nobody meets these criteria yet.","Aktuell erfüllt niemand diese Kriterien.","Per ora nessuno soddisfa questi criteri.")}</p> })}
                <button class="pill quiet" type="button" hidden=move || selected().count()<=limit.get() on:click=move |_| limit.update(|n| *n+=5)>{pick("Show more","Mehr anzeigen","Mostra altri")}</button>
            }.into_any()
        }}
    </section> }
}

#[derive(Deserialize)]
struct Validation { notable: Option<Check> }

pub fn midpoint(league: &str) -> impl IntoView {
    let file: &[u8] = match league {
        "serie-a" => include_bytes!("../../../../data/serie-a/validation.json"),
        "bundesliga" => include_bytes!("../../../../data/bundesliga/validation.json"),
        "premier-league" => include_bytes!("../../../../data/premier-league/validation.json"),
        "la-liga" => include_bytes!("../../../../data/la-liga/validation.json"),
        _ => return None,
    };
    let c = serde_json::from_slice::<Validation>(file).ok()?.notable?;
    let day = c.cutoff;
    let caption = t!("After matchday {day} · goals per appearance", "Nach Spieltag {day} · Tore pro Einsatz", "Dopo la giornata {day} · gol per presenza");
    let rows = [(label(Kind::Surprise),c.surprises),(label(Kind::Slump),c.slumps),(pick("Rest","Übrige","Altri"),c.rest)];
    let [early,late] = c.unmatched;
    Some(view! { <p>{pick("We selected players at the midpoint using only goals recorded by then. We estimated appearances in proportion to club games played. The table compares the remaining games with the preseason forecast.",
        "Zur Saisonmitte zählten nur die bis dahin erfassten Tore. Die Einsätze haben wir proportional zu den Klubspielen geschätzt. Die Tabelle vergleicht die restlichen Spiele mit der Prognose vor Saisonbeginn.",
        "A metà del periodo abbiamo usato solo i gol segnati fino ad allora. Le presenze sono stimate in proporzione alle partite del club. La tabella confronta le gare successive con la previsione precampionato.")}</p>
        <table><caption>{caption}</caption><thead><tr><th>{pick("Group","Gruppe","Gruppo")}</th><th>{pick("Players","Spieler","Giocatori")}</th><th>{pick("Actual","Ist","Reali")}</th><th>{pick("Forecast","Prognose","Previsti")}</th></tr></thead>
        <tbody>{rows.into_iter().map(|(name,g)| {
            let rate = |v| if g.appearances==0 { "–".to_string() } else { num(v/f64::from(g.appearances),2) };
            view! { <tr><th scope="row">{name}</th><td>{g.players}</td><td>{rate(f64::from(g.goals))}</td><td>{rate(g.expected)}</td></tr> }
        }).collect_view()}</tbody></table>
        {(early+late>0).then(|| t!("Unmatched goals: {early} before the cutoff, {late} after.","Nicht zugeordnete Tore: {early} vor dem Stichtag, {late} danach.","Gol non attribuiti: {early} prima del limite, {late} dopo."))}
    })
}
