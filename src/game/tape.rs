//! The last seconds before a crash, to see them again.

use std::collections::VecDeque;

use totemui::{Point, Tone};

use super::{Aircraft, Boss, Game, Intruder, Setup, ahead};

/// Seconds between two shots, and how many are kept.
const EVERY: f64 = 1.0 / 15.0;
const SHOTS: usize = 45;
/// The last seconds before it happens are the slowest.
const CLOSE_UP: f64 = 0.7;
/// Seconds that the replay goes on after the crash.
const AFTER: f64 = 1.8;

#[derive(Clone, Debug)]
struct Shot {
    traffic: Vec<Aircraft>,
    intruders: Vec<Intruder>,
    boss: Option<Boss>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Tape {
    shots: VecDeque<Shot>,
    next_in: f64,
}

/// What it takes to show a crash again.
#[derive(Clone, Debug)]
pub struct Crash {
    shots: Vec<Shot>,
    /// Who did not survive it.
    gone: Vec<u8>,
    at: Point,
    text: String,
    shift: u32,
}

impl Game {
    pub(super) fn record(&mut self, dt: f64) {
        self.tape.next_in -= dt;
        if self.tape.next_in > 0.0 {
            return;
        }
        self.tape.next_in += EVERY;
        if self.tape.shots.len() == SHOTS {
            self.tape.shots.pop_front();
        }
        self.tape.shots.push_back(Shot {
            traffic: self.traffic.clone(),
            intruders: self.intruders.clone(),
            boss: self.boss,
        });
    }

    /// Keep the tape. Whoever crashed is off the map by now.
    pub(super) fn keep_tape(&mut self, at: Point, text: &str) {
        let shots: Vec<Shot> = self.tape.shots.drain(..).collect();
        let Some(last) = shots.last() else {
            return;
        };
        let here = |id| self.traffic.iter().any(|it| it.id == id);
        let gone = last.traffic.iter().map(|it| it.id);
        let gone = gone.filter(|&id| !here(id)).collect();
        self.crash = Some(Crash {
            shots,
            gone,
            at,
            text: text.into(),
            shift: self.shift,
        });
    }
}

/// A crash on a stage of its own.
pub struct Replay {
    /// What the map shows.
    pub game: Game,
    crash: Crash,
    time: f64,
    /// Seconds since it happened.
    after: f64,
}

impl Replay {
    pub fn new(crash: Crash, setup: Setup) -> Self {
        let mut game = Game::new(setup, 0);
        game.shift = crash.shift;
        game.banner = None;
        game.all_seen = true;
        game.take_events();
        let mut replay = Self {
            game,
            crash,
            time: 0.0,
            after: 0.0,
        };
        replay.pose();
        replay
    }

    pub fn at(&self) -> Point {
        self.crash.at
    }

    pub fn text(&self) -> &str {
        &self.crash.text
    }

    pub fn is_over(&self) -> bool {
        self.after >= AFTER
    }

    fn length(&self) -> f64 {
        (self.crash.shots.len() - 1) as f64 * EVERY
    }

    /// Put everyone where they were.
    fn pose(&mut self) {
        let place = (self.time / EVERY).max(0.0);
        let index = (place as usize).min(self.crash.shots.len() - 1);
        let part = (place - index as f64).clamp(0.0, 1.0);
        let shot = self.crash.shots[index].clone();
        let next = self.crash.shots.get(index + 1);
        let between =
            |a: Point, b: Point| Point::new(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part);
        self.game.traffic = shot.traffic;
        self.game.intruders = shot.intruders;
        self.game.boss = shot.boss;
        for aircraft in &mut self.game.traffic {
            let later = next.and_then(|it| it.traffic.iter().find(|it| it.id == aircraft.id));
            if let Some(later) = later {
                aircraft.at = between(aircraft.at, later.at);
                let turn = (later.facing - aircraft.facing + 540.0).rem_euclid(360.0) - 180.0;
                aircraft.facing += turn * part;
            }
        }
        if let Some(next) = next {
            for (intruder, later) in self.game.intruders.iter_mut().zip(&next.intruders) {
                intruder.at = between(intruder.at, later.at);
            }
        }
    }

    pub fn advance(&mut self, seconds: f64) {
        let left = self.length() - self.time;
        let pace = if self.after > 0.0 {
            0.5
        } else if left < CLOSE_UP {
            0.25
        } else {
            0.8
        };
        let dt = seconds.min(0.25) * pace;
        self.game.decorate(dt);
        if self.after > 0.0 {
            self.after += seconds;
            for aircraft in &mut self.game.traffic {
                aircraft.at = ahead(aircraft.at, aircraft.heading, aircraft.speed() * dt);
            }
            return;
        }
        self.time += dt;
        self.pose();
        if self.time >= self.length() {
            self.after = seconds.max(1e-6);
            let (at, gone) = (self.crash.at, &self.crash.gone);
            self.game.traffic.retain(|it| !gone.contains(&it.id));
            self.game.flash = 1.0;
            self.game.shock(at, 1.0);
            self.game.burst(at, Tone::Red, 60, 26.0);
            self.game.burst(at, Tone::Paper, 40, 16.0);
            self.game.burst(at, Tone::Pink, 40, 40.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Event, STEP};
    use super::*;

    #[test]
    fn a_crash_can_be_seen_again() {
        let mut game = Game::new(Setup::default(), 1);
        for _ in 0..90 {
            game.advance(STEP);
        }
        let mut twin = game.traffic[0].clone();
        twin.id = 9;
        game.traffic.push(twin);
        game.advance(STEP);
        assert!(game.take_events().contains(&Event::Crashed));
        let crash = game.crash.clone().expect("the tape was kept");
        let first = crash.gone[0];
        let mut replay = Replay::new(crash, Setup::default());
        let there = |replay: &Replay| replay.game.traffic.iter().any(|it| it.id == first);
        for _ in 0..60 {
            replay.advance(1.0 / 60.0);
        }
        assert!(there(&replay) && !replay.is_over());
        for _ in 0..900 {
            replay.advance(1.0 / 60.0);
        }
        assert!(!there(&replay) && replay.is_over());
    }
}
