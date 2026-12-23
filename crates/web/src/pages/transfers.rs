use crate::analysis::{Newcomer, impact, newcomers};
use crate::data::{db, diff, ids, name, site};
use crate::fmt::{percent, plural};
use crate::i18n::pick;
use crate::parts::{Choice, ClubLink, Crest, Diff};
use crate::router::href;
use crate::t;
use crate::words::{club_name, deal, impact as verdict, millions, paid};
use leptos::prelude::*;
use model::site::{Currency, TransferKind};

#[component]
pub fn Transfers() -> impl IntoView {
    // Players bought after a loan were already there, so they do not count as new.
    let fresh = StoredValue::new({
        let mut v: Vec<Newcomer> = newcomers().into_iter().filter(|n| n.deal.kind != TransferKind::Bought).collect();
        v.sort_by(|a, b| diff(b.player).unwrap_or(-99.).total_cmp(&diff(a.player).unwrap_or(-99.)));
        v
    });
    let count = |goals: u32| plural(goals as usize, pick("goal", "Tor", "gol"), pick("goals", "Tore", "gol"));
    let heading = match fresh.with_value(|f| f.first().copied()) {
        Some(Newcomer { deal: m, player: p }) => {
            let (who, goals, from, to) = (p.name.clone(), count(p.goals.unwrap_or(0)), club_name(m.club.as_deref()), name(&p.team));
            view! {
                <Crest id=p.team.clone()/>
                <h1 tabindex="-1"><a href=href("player", &p.id)>{t!("{who}. The\u{a0}signing of the\u{a0}season.", "{who}. Der\u{a0}Transfer der\u{a0}Saison.", "{who}. L\u{2019}acquisto della\u{a0}stagione.")}</a></h1>
                <p class="lead">{t!("{goals} since moving from {from} to {to}.", "{goals} seit dem Wechsel von {from} zu {to}.", "{goals} dopo il passaggio da {from} a {to}.")}</p>
            }.into_any()
        }
        None => view! { <h1 tabindex="-1">{pick("Transfers.", "Transfers.", "Mercato.")}</h1> }.into_any(),
    };
    let currency = Currency::for_league(crate::data::rules().id);
    let sort = RwSignal::new("hits");
    let limit = RwSignal::new(10usize);
    let ranked = fresh.with_value(|v| v.iter().filter(|n| n.deal.currency == currency && paid(n.deal).is_some()).count());
    let shown_count = move || if sort.get() == "fee" { ranked } else { fresh.with_value(Vec::len) };
    let rows = move || {
        let mut v = fresh.with_value(Clone::clone);
        match sort.get() {
            "flops" => v.sort_by(|a, b| diff(a.player).unwrap_or(99.).total_cmp(&diff(b.player).unwrap_or(99.))),
            "fee" => {
                v.retain(|n| n.deal.currency == currency && paid(n.deal).is_some());
                v.sort_by(|a, b| paid(b.deal).unwrap_or(-1.).total_cmp(&paid(a.deal).unwrap_or(-1.)));
            }
            _ => {}
        }
        v.into_iter().take(limit.get()).map(|Newcomer { deal: m, player: p }| view! {
            <li><a href=href("player", &p.id)><Crest id=p.team.clone()/><span class="name">{p.name.clone()}<small>{club_name(m.club.as_deref())}", "{deal(m)}</small></span>
                <span class="num">{match p.goals.filter(|_| p.position.as_deref() != Some("GK")) { Some(g) => count(g), None => String::new() }}{(sort.get() == "fee" || p.apps.is_none()).then(|| view! { <small>{if p.apps.is_some() { verdict(impact(p)) } else { pick("No data", "Keine Daten", "Nessun dato") }}</small> })}</span>
                {diff(p).map(|d| view! { <Diff value=d/> })}</a></li>
        }).collect_view()
    };
    let balance = {
        let mut v: Vec<_> = ids().map(|id| {
            let goals: u32 = fresh.with_value(|f| f.iter().filter(|n| n.player.team == id).filter_map(|n| n.player.goals).sum());
            let all: u32 = db().profiles[id].scored_by.iter().sum();
            let sum = |way: &str| site().transfers.iter().filter(|m| m.currency == currency && m.team == id && m.direction == way).filter_map(paid).sum::<f64>();
            (id, goals, f64::from(goals) / f64::from(all.max(1)), sum("in"), sum("out"))
        }).collect();
        v.sort_by(|a, b| b.2.total_cmp(&a.2));
        v
    };
    let money = move |n: f64| if n > 0. { millions(n, currency) } else { "\u{2013}".into() };
    view! {
        <header class="wrap opening">
            {heading}
            <Choice label=pick("Order", "Reihenfolge", "Ordine") options=vec![("hits", pick("Hits", "Volltreffer", "Colpi")), ("flops", pick("Letdowns", "Enttäuschungen", "Delusioni")), ("fee", pick("Most expensive", "Am teuersten", "Più costosi"))] value=sort on_pick=move |v| { sort.set(v); limit.set(10); }/>
        </header>
        <section class="wrap narrow">
            <ol class="signings">{rows}</ol>
            <p class="center"><button type="button" class="pill quiet" hidden=move || shown_count() <= limit.get() on:click=move |_| limit.update(|l| *l += 30)>{pick("Show more", "Mehr anzeigen", "Mostra altri")}</button></p>
            <details class="more-block"><summary>{pick("Which clubs profit most", "Welche Klubs am meisten profitieren", "Quali club ci guadagnano di più")}</summary>
                <table><thead><tr><th scope="col">{pick("Club", "Klub", "Club")}</th><th scope="col" class="num">{pick("Goals by new players", "Tore der Neuen", "Gol dei nuovi")}</th><th scope="col" class="num wide">{pick("Known spending", "Bekannte Ausgaben", "Spese note")}</th><th scope="col" class="num wide">{pick("Known income", "Bekannte Einnahmen", "Entrate note")}</th></tr></thead>
                <tbody>{balance.into_iter().map(|(id, goals, share, spent, earned)| view! { <tr><th scope="row"><ClubLink id=id/></th><td class="num">{goals}" "<small>{percent(share)}</small></td><td class="num wide">{money(spent)}</td><td class="num wide">{money(earned)}</td></tr> }).collect_view()}</tbody></table>
            </details>
            <p class="fine">{let sign = currency.sign(); t!("Totals and fee rankings include only known permanent transfer fees in {sign}.", "Summen und Rangliste berücksichtigen nur bekannte Ablösen für feste Transfers in {sign}.", "Totali e classifica includono solo importi noti in {sign} per trasferimenti definitivi.")}</p>
        </section>
    }
}
