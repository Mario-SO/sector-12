//! Pairs of cards that do more together, and the ways into the next shift.

use super::{Card, Forecast, Game};

/// Two cards that belong together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combo {
    BumperCars,
    Conveyor,
    JumboJet,
    BlackMarket,
    FlowState,
    TopGun,
    CompoundInterest,
    GoldenParachute,
    Overtime,
    RescueTeam,
}

impl Combo {
    pub const ALL: [Self; 10] = [
        Self::BumperCars,
        Self::Conveyor,
        Self::JumboJet,
        Self::BlackMarket,
        Self::FlowState,
        Self::TopGun,
        Self::CompoundInterest,
        Self::GoldenParachute,
        Self::Overtime,
        Self::RescueTeam,
    ];

    pub fn cards(self) -> [Card; 2] {
        match self {
            Self::BumperCars => [Card::Daredevil, Card::BubbleWrap],
            Self::Conveyor => [Card::Autothrottle, Card::ChainReaction],
            Self::JumboJet => [Card::HeavyDuty, Card::ReserveTanks],
            Self::BlackMarket => [Card::Magnet, Card::SupplyLine],
            Self::FlowState => [Card::DeepFocus, Card::CleanHands],
            Self::TopGun => [Card::ThreadTheNeedle, Card::Ace],
            Self::CompoundInterest => [Card::Interest, Card::HighRoller],
            Self::GoldenParachute => [Card::BlackBox, Card::WarmStreak],
            Self::Overtime => [Card::OpenSkies, Card::NightOwl],
            Self::RescueTeam => [Card::Guardian, Card::WideRings],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::BumperCars => "BUMPER CARS",
            Self::Conveyor => "CONVEYOR BELT",
            Self::JumboJet => "JUMBO JET",
            Self::BlackMarket => "BLACK MARKET",
            Self::FlowState => "FLOW STATE",
            Self::TopGun => "TOP GUN",
            Self::CompoundInterest => "COMPOUND INTEREST",
            Self::GoldenParachute => "GOLDEN PARACHUTE",
            Self::Overtime => "OVERTIME",
            Self::RescueTeam => "RESCUE TEAM",
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            Self::BumperCars => "Every third close shave is a shield, and shields pay 500 x X",
            Self::Conveyor => "Every landing counts twice in a chain",
            Self::JumboJet => "Landing a HVY raises X by 2 more",
            Self::BlackMarket => "Every parcel holds cash as well",
            Self::FlowState => "Landings in focus pay double",
            Self::TopGun => "A close shave with a JET raises X",
            Self::CompoundInterest => "The pot grows by 3% a second, not 2%",
            Self::GoldenParachute => "A crash leaves you half of X",
            Self::Overtime => "Half of those you call early are VIPs",
            Self::RescueTeam => "A MAYDAY pays double again",
        }
    }
}

/// A way into the next shift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Route {
    pub forecast: Forecast,
    /// From 0, which is safe, to 2.
    pub risk: u8,
}

impl Route {
    pub fn name(self) -> &'static str {
        ["SCENIC ROUTE", "EXPRESS", "RED EYE"][usize::from(self.risk)]
    }

    /// What it does to the quota.
    pub fn quota(self) -> f64 {
        1.0 + 0.45 * f64::from(self.risk)
    }

    /// What clearing the shift brings.
    pub fn reward(self) -> &'static str {
        match self.risk {
            0 => "ONE CARD",
            1 => "TWO CARDS",
            _ => "TWO CARDS, AND A STRIKE WIPED",
        }
    }

    pub(super) fn picks(self) -> u32 {
        1 + u32::from(self.risk > 0)
    }
}

impl Game {
    pub fn combo(&self, combo: Combo) -> bool {
        combo.cards().into_iter().all(|card| self.has(card))
    }

    /// The combo that taking this card would complete.
    pub fn completes(&self, card: Card) -> Option<Combo> {
        Combo::ALL.into_iter().find(|combo| {
            let [a, b] = combo.cards();
            (a == card && self.has(b)) || (b == card && self.has(a))
        })
    }

    /// The safe way, and two others.
    pub(super) fn routes(&mut self) -> Vec<Route> {
        let mut twists = Forecast::SPECIAL.to_vec();
        self.rng.shuffle(&mut twists);
        let risky = twists.into_iter().zip(1..=2);
        let risky = risky.map(|(forecast, risk)| Route { forecast, risk });
        std::iter::once(Route::default()).chain(risky).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_in_one_combo_at_most() {
        let mut cards: Vec<Card> = Combo::ALL.into_iter().flat_map(Combo::cards).collect();
        let count = cards.len();
        cards.sort_by_key(|card| card.name());
        cards.dedup();
        assert_eq!(cards.len(), count);
    }
}
