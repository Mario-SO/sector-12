//! Plays by itself: behind the menus, and to measure how hard the game is.

use crate::game::{Aircraft, BossKind, Class, Direction, Game, Gear, Phase, ahead, distance};

pub struct Pilot {
    /// Seconds it takes for an order.
    pub pace: f64,
    /// Banks at this multiplier.
    pub bank_at: u32,
    /// Which route it takes, from 0 to 2.
    pub route: usize,
    busy: f64,
}

impl Pilot {
    pub fn new(pace: f64, bank_at: u32) -> Self {
        Self {
            pace,
            bank_at,
            route: 0,
            busy: 0.0,
        }
    }

    /// Give at most one order. It keeps aircraft apart first, and then heads for the rings.
    pub fn play(&mut self, game: &mut Game, dt: f64) {
        if matches!(game.phase, Phase::Drafting(_)) {
            game.choose(0);
            return;
        }
        if matches!(game.phase, Phase::Routing(_)) {
            game.set_out(self.route);
            return;
        }
        self.busy -= dt;
        if self.busy <= 0.0 {
            let waiting = game.traffic.iter().filter(|it| !it.cleared);
            let reached = || waiting.clone().filter(|it| !game.in_storm(it.at));
            let order = reached()
                .find_map(|it| Some((it.id, dodge(it, game)?)))
                .or_else(|| {
                    let clear = reached().filter(|it| !is_threatened(it, game));
                    { clear }.find_map(|it| Some((it.id, plan(it, game)?)))
                });
            if let Some((id, to)) = order {
                game.select(id);
                game.steer(to);
                self.busy = self.pace;
            }
        }
        if game.multiplier >= self.bank_at {
            game.bank();
        }
    }
}

const WAYS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

/// How close an aircraft comes to any other in the next seconds, on this heading.
fn room(it: &Aircraft, heading: f64, game: &Game) -> f64 {
    let others = game.traffic.iter().filter(|other| other.id != it.id);
    let gaps = others.flat_map(|other| {
        (1..=8).map(move |step| {
            let seconds = f64::from(step) * 0.5;
            let wide = it.class == Class::Giant || other.class == Class::Giant;
            let berth = if wide { 8.0 } else { 0.0 };
            distance(
                ahead(it.at, heading, it.speed() * seconds),
                ahead(other.at, other.heading, other.speed() * seconds),
            ) - berth
        })
    });
    gaps.fold(f64::MAX, f64::min)
}

fn is_threatened(it: &Aircraft, game: &Game) -> bool {
    room(it, it.heading, game) < 7.0
}

/// The turn that keeps an aircraft away from the others, if it needs one.
fn dodge(it: &Aircraft, game: &Game) -> Option<Direction> {
    let now = room(it, it.heading, game);
    if now >= 7.0 {
        return None;
    }
    let turns = WAYS.into_iter().filter(|to| {
        let turn = (to.heading() - it.heading).rem_euclid(180.0);
        turn == 90.0
    });
    let best = turns.max_by(|a, b| {
        let room = |to: &Direction| room(it, to.heading(), game);
        room(a).total_cmp(&room(b))
    })?;
    (room(it, best.heading(), game) > now + 1.0).then_some(best)
}

/// The order that brings an aircraft closer to its ring, if it needs one.
fn plan(it: &Aircraft, game: &Game) -> Option<Direction> {
    // A jet goes after the intruder first.
    let mother = game.boss.filter(|it| it.kind == BossKind::Mothership);
    let targets = mother.map(|it| it.at).into_iter();
    let mut targets = targets.chain(game.intruders.iter().map(|it| it.at));
    let hunted = targets.next().filter(|_| it.class == Class::Jet);
    let fix = hunted.unwrap_or_else(|| game.runways()[it.runway].fix());
    let (x, y) = (fix.x - it.at.x, fix.y - it.at.y);
    let across = if x > 0.0 {
        Direction::East
    } else {
        Direction::West
    };
    let along = if y > 0.0 {
        Direction::North
    } else {
        Direction::South
    };
    let goes = |to: Direction| to.heading() == it.heading;
    let to = if y.abs() < 2.0 {
        across
    } else if x.abs() < 2.0 {
        along
    } else if goes(across) || goes(along) {
        return None;
    } else if (it.heading - across.heading()).abs() == 180.0 {
        along
    } else {
        across
    };
    if goes(to) {
        // The order it already has, again, takes it back to its usual speed.
        return (it.gear == Gear::Slow).then_some(to);
    }
    // Turning around takes two turns.
    if (to.heading() - it.heading).abs() == 180.0 {
        return Some(match to {
            Direction::East | Direction::West => along,
            Direction::North | Direction::South => across,
        });
    }
    Some(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airport::AIRPORTS;
    use crate::game::Setup;

    /// For a feeling of the numbers: `cargo test balance -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints numbers to tune by"]
    fn balance() {
        let play = |airport: usize, bank_at: u32, route: usize| {
            const RUNS: u32 = 60;
            let mut ended = [0; 8];
            let (mut landed, mut strikes, mut scores) = (0, 0, Vec::new());
            let (mut met, mut beaten) = (0, 0);
            for seed in 0..RUNS {
                let setup = Setup {
                    airport,
                    ..Setup::default()
                };
                let mut game = Game::new(setup, seed.into());
                let mut pilot = Pilot::new(0.6, bank_at);
                pilot.route = route;
                let mut facing = false;
                while !matches!(game.phase, Phase::Over(_)) && game.shift < 8 {
                    pilot.play(&mut game, 1.0 / 30.0);
                    game.advance(1.0 / 30.0);
                    met += u32::from(!facing && game.boss.is_some());
                    facing = game.boss.is_some();
                }
                ended[game.shift as usize - 1] += 1;
                landed += game.stats.landed;
                strikes += game.strikes;
                scores.push(game.score);
                beaten += game.stats.bosses;
            }
            scores.sort_unstable();
            println!(
                "{} bank x{bank_at} route {route}: ended in shift {ended:?}, a run lands {}, {strikes} strikes, median score {}, bosses {beaten}/{met}",
                AIRPORTS[airport].name,
                landed / RUNS,
                scores[scores.len() / 2],
            );
        };
        std::thread::scope(|scope| {
            for airport in 0..AIRPORTS.len() {
                for route in 0..3 {
                    let play = &play;
                    scope.spawn(move || play(airport, 4, route));
                }
            }
        });
    }
}
