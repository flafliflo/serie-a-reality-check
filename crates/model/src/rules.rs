//! What differs between the competitions: size, places that matter and how clubs level on points are ranked.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// Points and goal difference among the tied clubs, then overall goal difference and goals.
    DirectFirst,
    /// Overall goal difference and goals, then points among the tied clubs.
    DifferenceFirst,
}

#[derive(PartialEq, Eq, Debug)]
pub struct Rules {
    /// Used in addresses and as the folder of the data.
    pub id: &'static str,
    /// As written in the history of past seasons.
    pub name: &'static str,
    pub clubs: usize,
    /// Last places that go down without a play-off.
    pub down: usize,
    pub order: Order,
}

impl Rules {
    pub const fn matches(&self) -> usize {
        self.clubs * (self.clubs - 1)
    }
}

pub const SERIE_A: Rules = Rules { id: "serie-a", name: "Serie A", clubs: 20, down: 3, order: Order::DirectFirst };
pub const PREMIER_LEAGUE: Rules = Rules { id: "premier-league", name: "Premier League", clubs: 20, down: 3, order: Order::DifferenceFirst };
/// The club in 16th place plays off against the third of the second division.
pub const BUNDESLIGA: Rules = Rules { id: "bundesliga", name: "Bundesliga", clubs: 18, down: 2, order: Order::DifferenceFirst };

pub const LEAGUES: [&Rules; 3] = [&SERIE_A, &PREMIER_LEAGUE, &BUNDESLIGA];

pub fn by_id(id: &str) -> Option<&'static Rules> {
    LEAGUES.into_iter().find(|r| r.id == id)
}
