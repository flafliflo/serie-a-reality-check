use crate::clips::{Kind, Reel, notice};
use crate::i18n::pick;
use leptos::prelude::*;

#[component]
pub fn Moments() -> impl IntoView {
    view! {
        <div class="dark cinema">
            <header class="wrap opening"><h1 tabindex="-1">{pick("Moments that stay.", "Momente, die bleiben.", "Momenti che restano.")}</h1></header>
            <section><Reel title=pick("This season", "Diese Saison", "Questa stagione") kinds=&[Kind::Now]/></section>
            <section><Reel title=pick("Pure joy", "Pure Freude", "Pura gioia") kinds=&[Kind::Joy]/></section>
            <section><Reel title=pick("Best of", "Die Schönsten", "Il meglio") kinds=&[Kind::Best]/></section>
            <section><Reel title=pick("Legends", "Legenden", "Leggende") kinds=&[Kind::Legend]/></section>
            <section><Reel title=pick("More from the clubs", "Mehr von den Klubs", "Altri momenti dei club") kinds=&[Kind::Club]/></section>
            <p class="wrap fine">{notice()}</p>
        </div>
    }
}
