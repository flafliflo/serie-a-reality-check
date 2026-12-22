use crate::clips::{Kind, Reel, notice};
use crate::i18n::pick;
use leptos::prelude::*;

#[component]
pub fn Moments() -> impl IntoView {
    view! {
        <div class="dark cinema">
            <header class="wrap opening"><h1 tabindex="-1">{pick("Moments that stay.", "Momente, die bleiben.", "Momenti che restano.")}</h1></header>
            <section><h2 class="wrap">{pick("This season", "Diese Saison", "Questa stagione")}</h2><Reel kinds=&[Kind::Now]/></section>
            <section><h2 class="wrap">{pick("Pure joy", "Pure Freude", "Pura gioia")}</h2><Reel kinds=&[Kind::Joy]/></section>
            <section><h2 class="wrap">{pick("Best of", "Die Schönsten", "Il meglio")}</h2><Reel kinds=&[Kind::Best]/></section>
            <section><h2 class="wrap">{pick("Legends", "Legenden", "Leggende")}</h2><Reel kinds=&[Kind::Legend]/></section>
            <section><h2 class="wrap">{pick("More from the clubs", "Mehr von den Klubs", "Altri momenti dei club")}</h2><Reel kinds=&[Kind::Club]/></section>
            <p class="wrap fine">{notice()}</p>
        </div>
    }
}
