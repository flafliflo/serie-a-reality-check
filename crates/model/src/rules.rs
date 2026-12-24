//! What differs between the competitions: size, places that matter and how clubs level on points are ranked.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// Points and goal difference among the tied clubs, then overall goal difference and goals.
    DirectFirst,
    /// Overall goal difference and goals, then points among the tied clubs.
    DifferenceFirst,
}

/// When yellow cards add up to a ban.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bans {
    /// After these numbers of cards.
    At(&'static [u32]),
    Every(u32),
    /// Number of cards, and the matchday up to which it counts.
    Until(&'static [(u32, usize)]),
}

impl Bans {
    /// Whether the next card means a ban, after this many matchdays.
    pub fn next(self, cards: u32, played: usize) -> bool {
        match self {
            Bans::At(list) => list.contains(&(cards + 1)),
            Bans::Every(n) => (cards + 1) % n == 0,
            Bans::Until(list) => list.iter().any(|&(n, last)| cards + 1 == n && played < last),
        }
    }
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
    /// Place that plays off against a club of the second division.
    pub playoff: Option<usize>,
    pub order: Order,
    /// The division below.
    pub below: &'static str,
    pub bans: Bans,
}

impl Rules {
    pub const fn matches(&self) -> usize {
        self.clubs * (self.clubs - 1)
    }
    pub const fn matchdays(&self) -> usize {
        2 * (self.clubs - 1)
    }
}

pub const SERIE_A: Rules = Rules { id: "serie-a", name: "Serie A", clubs: 20, down: 3, playoff: None, order: Order::DirectFirst, below: "Serie B", bans: Bans::At(&[5, 10, 14, 17, 19]) };
pub const PREMIER_LEAGUE: Rules = Rules {
    id: "premier-league", name: "Premier League", clubs: 20, down: 3, playoff: None, order: Order::DifferenceFirst, below: "Championship", bans: Bans::Until(&[(5, 19), (10, 32), (15, 38)]),
};
pub const BUNDESLIGA: Rules = Rules { id: "bundesliga", name: "Bundesliga", clubs: 18, down: 2, playoff: Some(16), order: Order::DifferenceFirst, below: "2. Bundesliga", bans: Bans::Every(5) };

pub const LA_LIGA: Rules = Rules { id: "la-liga", name: "La Liga", clubs: 20, down: 3, playoff: None, order: Order::DirectFirst, below: "Segunda División", bans: Bans::Every(5) };

pub const LEAGUES: [&Rules; 4] = [&SERIE_A, &PREMIER_LEAGUE, &BUNDESLIGA, &LA_LIGA];

pub fn by_id(id: &str) -> Option<&'static Rules> {
    LEAGUES.into_iter().find(|r| r.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_card_before_a_ban() {
        assert!(SERIE_A.bans.next(4, 16) && !SERIE_A.bans.next(5, 16) && SERIE_A.bans.next(13, 30));
        assert!(PREMIER_LEAGUE.bans.next(4, 18) && !PREMIER_LEAGUE.bans.next(4, 19) && PREMIER_LEAGUE.bans.next(9, 19));
        assert!(BUNDESLIGA.bans.next(4, 30) && BUNDESLIGA.bans.next(9, 30) && !BUNDESLIGA.bans.next(5, 30));
    }
}
