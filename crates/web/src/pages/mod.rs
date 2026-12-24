//! One file per page.
mod cup;
mod duel;
mod forecast;
mod game;
mod home;
mod matches;
mod match_stage;
mod method;
mod moments;
mod opening;
mod overview;
mod person;
mod players;
mod notable;
mod season;
mod team;
mod transfers;

pub use cup::cup_page;
pub use duel::Duel;
pub use forecast::ForecastPage;
pub use game::GamePage;
pub use home::Home;
pub use matches::Matches;
pub use method::Method;
pub use moments::Moments;
pub use opening::balls_seen;
pub use overview::Overview;
pub use person::Person;
pub use players::Players;
pub use season::SeasonPage;
pub use team::TeamPage;
pub use transfers::Transfers;

use crate::i18n::pick;
use leptos::prelude::*;

#[component]
pub fn Missing() -> impl IntoView {
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{pick("There is nothing here.", "Hier gibt es nichts.", "Qui non c\u{2019}è nulla.")}</h1>
            <p class="lead">{pick("The link may be old, or a player may have changed clubs.", "Der Link ist vielleicht alt, oder ein Spieler hat den Klub gewechselt.", "Il link potrebbe essere vecchio, oppure un giocatore ha cambiato club.")}</p>
            <p><a class="more" href=crate::router::to("home", "")>{pick("Go to the start page", "Zur Startseite", "Vai alla pagina iniziale")}</a></p>
        </header>
    }
}
