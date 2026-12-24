//! What waits at the end of every third shift.

use totemui::{Point, Tone};

use super::{
    Aircraft, Class, EDGE, Event, Game, Gear, Intruder, Kind, MOST, ahead, bearing, distance,
};

/// Everyone else has to stay this far away from Air Force One.
pub const BERTH: f64 = 15.0;
/// How near a jet has to come to hit the mothership.
pub const HULL: f64 = 9.0;
/// Seconds that a boss takes at most.
const VISIT: f64 = 75.0;
/// Seconds to learn the places by heart, and between two glimpses after that.
const LEARN: f64 = 4.0;
const GLIMPSE_EVERY: f64 = 5.0;
const GLIMPSE: f64 = 0.8;
const BOUNTY: f64 = 1000.0;
/// Seconds to enjoy it before the cards.
const REST: f64 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossKind {
    AirForceOne,
    Mothership,
    LightsOut,
}

impl BossKind {
    pub const ALL: [Self; 3] = [Self::AirForceOne, Self::Mothership, Self::LightsOut];

    pub fn name(self) -> &'static str {
        match self {
            Self::AirForceOne => "AIR FORCE ONE",
            Self::Mothership => "MOTHERSHIP",
            Self::LightsOut => "LIGHTS OUT",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::AirForceOne => "LAND IT, AND KEEP EVERYONE ELSE OUT OF ITS CIRCLE",
            Self::Mothership => "RAM IT WITH A JET, THREE TIMES",
            Self::LightsOut => "THE RADAR DIES. LAND THEM ALL FROM MEMORY",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Boss {
    pub kind: BossKind,
    /// Where the mothership is.
    pub at: Point,
    /// Of the mothership, or the patience of Air Force One. Goes from 1 to 0.
    pub health: f64,
    /// Seconds until it is over.
    pub left: f64,
    /// Seconds until the mothership can be hit again.
    pub hurt: f64,
    /// Seconds until the next intruder leaves it.
    drop_in: f64,
    /// Whether Air Force One is on the map.
    came: bool,
    /// The strikes when it began.
    strikes: u32,
}

impl Game {
    /// Who waits at the end of a shift.
    pub fn boss_of(&self, shift: u32) -> Option<BossKind> {
        let index = self.first_boss + (shift / 3) as usize;
        shift
            .is_multiple_of(3)
            .then(|| BossKind::ALL[index % BossKind::ALL.len()])
    }

    pub(super) fn faces(&self, kind: BossKind) -> bool {
        self.boss.is_some_and(|boss| boss.kind == kind)
    }

    /// How well anyone can be seen while the radar is dead.
    pub(super) fn glimpse(&self) -> Option<f64> {
        let boss = self.boss.filter(|it| it.kind == BossKind::LightsOut)?;
        let since = VISIT - boss.left;
        if since < LEARN {
            return Some((LEARN - since).min(1.0));
        }
        let part = (since - LEARN) % GLIMPSE_EVERY - (GLIMPSE_EVERY - GLIMPSE);
        Some((part / GLIMPSE * std::f64::consts::PI).sin().max(0.0) * 0.7)
    }

    pub(super) fn summon(&mut self, kind: BossKind) {
        self.intruders.clear();
        self.boss = Some(Boss {
            kind,
            at: Point::new(0.0, EDGE + 14.0),
            health: 1.0,
            left: VISIT,
            hurt: 0.0,
            drop_in: 6.0,
            came: false,
            strikes: self.strikes,
        });
        self.banner = Some((kind.name().into(), Tone::Red, 0.0));
        self.say(format!("{} / {}", kind.name(), kind.about()), Tone::Red);
        self.events.push(Event::BossUp);
        self.shock(Point::new(0.0, 0.0), 0.8);
        if kind == BossKind::LightsOut {
            for _ in self.traffic.len()..4 {
                self.arrive();
            }
            for aircraft in &mut self.traffic {
                aircraft.fuel = aircraft.fuel.max(40.0);
            }
        } else {
            self.next_in = self.next_in.min(3.0);
        }
    }

    /// Move the boss, and see whether it is over.
    pub(super) fn confront(&mut self, dt: f64) {
        let Some(mut boss) = self.boss else {
            return;
        };
        boss.left -= dt;
        boss.hurt -= dt;
        match boss.kind {
            BossKind::AirForceOne => self.escort(&mut boss, dt),
            BossKind::Mothership => self.besiege(&mut boss, dt),
            BossKind::LightsOut => {
                if self.traffic.is_empty() && self.strikes == boss.strikes {
                    self.beat(Point::new(0.0, 0.0));
                } else if self.traffic.is_empty() || boss.left <= 0.0 {
                    self.say("THE RADAR IS BACK".into(), Tone::Paper);
                    self.dismiss();
                }
            }
        }
        // Unless that was the end of it.
        if self.boss.is_some() {
            self.boss = Some(boss);
        }
    }

    fn escort(&mut self, boss: &mut Boss, dt: f64) {
        let giant = |it: &&Aircraft| it.class == Class::Giant;
        let Some((id, at)) = self.traffic.iter().find(giant).map(|it| (it.id, it.at)) else {
            if boss.came {
                // It crashed, which was a strike already.
                self.dismiss();
            } else if self.traffic.len() < MOST {
                self.enter();
                boss.came = true;
            }
            return;
        };
        let near = |it: &&Aircraft| it.id != id && distance(it.at, at) < BERTH;
        let guests = self.traffic.iter().filter(near).count();
        boss.health -= guests as f64 * 0.22 * dt;
        if boss.health <= 0.0 {
            self.traffic.retain(|it| it.id != id);
            self.incident(at, "AIR FORCE ONE TURNED BACK".into());
            self.dismiss();
        }
    }

    fn enter(&mut self) {
        self.roll();
        let free = (1..=MOST as u8).find(|id| self.traffic.iter().all(|it| it.id != *id));
        let (Some(id), Some(next)) = (free, self.next.take()) else {
            return;
        };
        self.paid.retain(|&(a, b)| a != id && b != id);
        self.traffic.push(Aircraft {
            id,
            class: Class::Giant,
            kind: Kind::Normal,
            runway: next.runway,
            at: next.at,
            heading: next.to.heading(),
            facing: next.to.heading(),
            wind: 1.0,
            route: Vec::new(),
            cleared: false,
            clean: false,
            away: true,
            gear: Gear::Cruise,
            fuel: VISIT,
            trail: Vec::new(),
        });
        self.selected = Some(id);
        self.roll();
    }

    fn besiege(&mut self, boss: &mut Boss, dt: f64) {
        let since = VISIT - boss.left;
        let to = Point::new(
            (since * 0.35).sin() * 34.0,
            22.0 + (since * 0.5).sin() * 12.0,
        );
        let way = distance(boss.at, to).min(14.0 * dt);
        boss.at = ahead(boss.at, bearing(boss.at, to), way);
        boss.drop_in -= dt;
        if boss.drop_in <= 0.0 && self.intruders.len() < 2 {
            boss.drop_in = 11.0;
            self.intruders.push(Intruder {
                at: boss.at,
                age: 0.0,
            });
            self.events.push(Event::Intruder);
        }
        let at = boss.at;
        let hit = |it: &&mut Aircraft| it.class == Class::Jet && distance(it.at, at) < HULL;
        if boss.hurt <= 0.0
            && let Some(jet) = self.traffic.iter_mut().find(hit)
        {
            // It bounces off, and is yours again.
            jet.heading = (jet.heading + 180.0) % 360.0;
            jet.route.clear();
            (jet.cleared, jet.away) = (false, true);
            boss.hurt = 2.5;
            boss.health -= 1.0 / 3.0;
            self.deliver(at, 200.0 * f64::from(self.multiplier), Tone::Pink);
            self.burst(at, Tone::Pink, 40, 30.0);
            self.shock(at, 0.9);
            self.popup("HIT".into(), Tone::Green, at);
            self.events.push(Event::ShotDown);
            if boss.health < 0.1 {
                self.intruders.clear();
                self.beat(at);
                return;
            }
        }
        if boss.left <= 0.0 {
            self.intruders.clear();
            self.incident(at, "THE MOTHERSHIP GOT AWAY".into());
            self.dismiss();
        }
    }

    /// The boss lost.
    pub(super) fn beat(&mut self, at: Point) {
        let Some(boss) = self.boss else {
            return;
        };
        self.deliver(at, BOUNTY * f64::from(self.multiplier), Tone::Green);
        self.stats.bosses += 1;
        self.charge(1.0);
        self.say(format!("{} DONE", boss.kind.name()), Tone::Green);
        self.banner = Some(("BOSS BEATEN".into(), Tone::Green, 0.0));
        for (tone, speed) in [(Tone::Green, 40.0), (Tone::Pink, 30.0), (Tone::Paper, 20.0)] {
            self.burst(at, tone, 60, speed);
        }
        self.shock(at, 1.0);
        self.events.push(Event::BossDown);
        self.dismiss();
    }

    fn dismiss(&mut self) {
        self.boss = None;
        self.rest = REST;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Phase, STEP, Setup};
    use super::*;

    /// A game that is about to meet a boss, with nobody around.
    fn meet(kind: BossKind) -> Game {
        let mut game = Game::new(Setup::default(), 3);
        game.shift = 3;
        while game.boss_of(3) != Some(kind) {
            game.first_boss += 1;
        }
        (game.parcel_in, game.intruder_in) = (f64::MAX, f64::MAX);
        game.traffic.clear();
        game.pot = 1e5;
        game.left = 0.01;
        game.advance(STEP);
        assert!(game.faces(kind));
        game
    }

    fn wait(game: &mut Game, seconds: f64) {
        for _ in 0..(seconds / STEP) as usize {
            game.advance(STEP);
        }
    }

    #[test]
    fn air_force_one_wants_to_be_alone() {
        let mut game = meet(BossKind::AirForceOne);
        game.next_in = f64::MAX;
        wait(&mut game, 1.0);
        let index = game.traffic.iter().position(|it| it.class == Class::Giant);
        let giant = &mut game.traffic[index.unwrap()];
        // Bring it in along its runway.
        let runway = crate::airport::AIRPORTS[0].runways[giant.runway];
        giant.at = ahead(runway.fix(), runway.heading, -20.0);
        (giant.heading, giant.route) = (runway.heading, Vec::new());
        for _ in 0..600 {
            game.next_in = f64::MAX;
            game.traffic.retain(|it| it.class == Class::Giant);
            game.advance(STEP);
        }
        assert_eq!((game.stats.bosses, game.strikes), (1, 0));
        assert!(matches!(game.phase, Phase::Drafting(_)));
    }

    #[test]
    fn a_guest_makes_air_force_one_turn_back() {
        let mut game = meet(BossKind::AirForceOne);
        wait(&mut game, 0.2);
        game.boss.as_mut().unwrap().health = 0.01;
        let giant = |it: &&Aircraft| it.class == Class::Giant;
        let mut guest = game.traffic.iter().find(giant).unwrap().clone();
        (guest.id, guest.class) = (9, Class::Medium);
        guest.at = ahead(guest.at, guest.heading, 12.0);
        game.traffic.push(guest);
        wait(&mut game, 0.2);
        assert!(game.boss.is_none());
        assert_eq!((game.stats.bosses, game.strikes), (0, 1));
    }

    #[test]
    fn three_rams_bring_the_mothership_down() {
        let mut game = meet(BossKind::Mothership);
        wait(&mut game, 5.0);
        for hits in 1..=3 {
            let at = game.boss.unwrap().at;
            game.traffic.clear();
            game.enter();
            let jet = &mut game.traffic[0];
            (jet.class, jet.at) = (Class::Jet, at);
            game.advance(STEP);
            assert_eq!(game.stats.bosses, u32::from(hits == 3));
            game.intruders.clear();
            game.traffic.clear();
            wait(&mut game, 3.0);
        }
        assert_eq!(game.strikes, 0);
        assert!(matches!(game.phase, Phase::Drafting(_)));
    }

    #[test]
    fn lights_out_hides_everyone_and_ends_when_they_are_down() {
        let mut game = meet(BossKind::LightsOut);
        assert!(game.traffic.len() >= 4);
        wait(&mut game, LEARN + 1.0);
        assert!(game.traffic.iter().all(|it| game.visibility(it) == 0.0));
        game.traffic.clear();
        game.strikes = 0;
        game.boss.as_mut().unwrap().strikes = 0;
        wait(&mut game, 0.1);
        assert_eq!(game.stats.bosses, 1);
    }
}
