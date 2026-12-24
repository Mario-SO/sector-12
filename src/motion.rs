//! Everything that moves and is not part of the rules: the glass, points in flight, and panels
//! that slide in.

use totemui::{Point, Tone};

use crate::career::Effects;
use crate::crt::Glass;
use crate::game::{EDGE, Game};

/// Seconds that points take to fly, and a shock wave to pass.
const FLIGHT: f64 = 0.65;
const WAVE: f64 = 0.9;
/// Seconds for the tube to warm up, and to go dark.
const WARM_UP: f64 = 1.3;
const GO_DARK: f64 = 0.45;

/// Points on their way.
#[derive(Clone, Copy, Debug)]
pub struct Flyer {
    /// The place on the map it left from. Without one, it goes from the pot to the quota.
    pub from: Option<Point>,
    pub points: u32,
    pub tone: Tone,
    /// Goes from 0 to 1.
    pub age: f64,
}

#[derive(Clone, Copy, Debug)]
struct Wave {
    at: Point,
    age: f64,
    strength: f64,
}

/// Where the map is in the window.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub left: f32,
    pub top: f32,
    pub side: f32,
}

impl Frame {
    /// The place in the window of a place on the map.
    pub fn project(&self, at: Point) -> (f32, f32) {
        let part = |at: f64| ((at + EDGE) / (2.0 * EDGE)) as f32 * self.side;
        (self.left + part(at.x), self.top + part(-at.y))
    }
}

/// What the console is doing, for the glass to follow.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mood {
    /// In a run, with nothing over the map.
    pub flying: bool,
    pub paused: bool,
    /// Sixteenths a second of the music.
    pub tempo: f64,
    /// The place of a crash that is shown again.
    pub replay: Option<Point>,
}

#[derive(Debug, Default)]
pub struct Motion {
    time: f64,
    /// From 0, which is off, to 1.
    power: f64,
    closing: bool,
    glitch: f64,
    kick: f64,
    danger: f64,
    focus: f64,
    rush: f64,
    cheer: f64,
    paused: f64,
    beat: f64,
    zoom: f64,
    zoom_at: Option<Point>,
    waves: Vec<Wave>,
    pub flyers: Vec<Flyer>,
    /// The pot as shown, which follows the real one once points arrive.
    pot: f64,
    multiplier: u32,
    punch: f64,
    /// Seconds since the panels changed, and since a menu opened over the map.
    pub entered: f64,
    pub opened: f64,
}

/// Go a part of the way, the same at any frame rate.
fn follow(now: &mut f64, to: f64, rate: f64, dt: f64) {
    *now += (to - *now) * (1.0 - (-rate * dt).exp());
}

/// Fast at first, and slow at the end.
pub fn ease_out(part: f64) -> f64 {
    1.0 - (1.0 - part.clamp(0.0, 1.0)).powi(3)
}

impl Motion {
    pub fn advance(&mut self, game: &Game, mood: Mood, dt: f64) {
        self.time += dt;
        self.entered += dt;
        self.opened += dt;
        self.power = if self.closing {
            (self.power - dt / GO_DARK).max(0.0)
        } else {
            (self.power + dt / WARM_UP).min(1.0)
        };
        for fading in [&mut self.glitch, &mut self.kick, &mut self.cheer] {
            *fading = (*fading - dt * 2.4).max(0.0);
        }
        self.punch = (self.punch - dt * 5.0).max(0.0);
        self.beat = (self.beat + mood.tempo / 4.0 * dt).fract();

        let worry = if !mood.flying {
            0.0
        } else if !game.conflicts().is_empty() {
            0.8
        } else if game.traffic.iter().any(|it| it.is_low()) {
            0.4
        } else {
            0.0
        };
        let danger = worry + game.flash * f64::from(u8::from(mood.tempo > 0.0));
        let on = |is: bool| f64::from(u8::from(is));
        follow(&mut self.danger, danger, 9.0, dt);
        follow(&mut self.focus, on(mood.flying && game.focusing), 8.0, dt);
        follow(&mut self.rush, on(mood.flying && game.is_rush()), 4.0, dt);
        follow(&mut self.paused, on(mood.paused), 12.0, dt);
        self.zoom_at = mood.replay.or(self.zoom_at);
        let close = on(mood.replay.is_some());
        follow(
            &mut self.zoom,
            close,
            if close > 0.0 { 1.1 } else { 9.0 },
            dt,
        );

        for wave in &mut self.waves {
            wave.age += dt / WAVE;
        }
        self.waves.retain(|wave| wave.age < 1.0);
        for flyer in &mut self.flyers {
            flyer.age += dt / FLIGHT;
        }
        self.flyers.retain(|flyer| flyer.age < 1.0);

        let on_the_way = self.flyers.iter().filter(|it| it.from.is_some());
        let on_the_way: f64 = on_the_way.map(|it| f64::from(it.points)).sum();
        follow(&mut self.pot, (game.pot - on_the_way).max(0.0), 16.0, dt);
        if (self.pot - game.pot).abs() < 1.0 {
            self.pot = game.pot;
        }
        if game.multiplier > self.multiplier {
            self.punch = 1.0;
        }
        self.multiplier = game.multiplier;
    }

    /// Take over what just happened on the map.
    pub fn collect(&mut self, game: &mut Game) {
        for shock in game.shocks.drain(..) {
            let (at, strength) = (shock.at, shock.strength);
            self.waves.push(Wave {
                at,
                age: 0.0,
                strength,
            });
            if strength >= 0.9 {
                (self.glitch, self.kick) = (strength * 0.8, 1.0);
            }
        }
        // The shader has room for six. Large ones matter most.
        self.waves.sort_by(|a, b| b.strength.total_cmp(&a.strength));
        self.waves.truncate(6);
        for delivery in game.deliveries.drain(..) {
            self.flyers.push(Flyer {
                from: Some(delivery.at),
                points: delivery.points,
                tone: delivery.tone,
                age: 0.0,
            });
        }
    }

    /// The pot goes to the quota.
    pub fn bank(&mut self, points: u32) {
        self.flyers.retain(|it| it.from.is_none());
        self.flyers.push(Flyer {
            from: None,
            points,
            tone: Tone::Green,
            age: 0.0,
        });
        self.cheer = 1.0;
    }

    pub fn cheer(&mut self) {
        self.cheer = 1.0;
    }

    /// Another screen: the picture tears, and the panels slide in.
    pub fn cut(&mut self) {
        self.glitch = self.glitch.max(0.55);
        self.kick = self.kick.max(0.5);
        self.entered = 0.0;
        self.waves.clear();
        self.flyers.clear();
    }

    pub fn open(&mut self) {
        self.opened = 0.0;
        self.kick = self.kick.max(0.4);
    }

    pub fn switch_off(&mut self) {
        self.closing = true;
    }

    /// Whether the tube went dark after it was switched off.
    pub fn is_out(&self) -> bool {
        self.closing && self.power <= 0.0
    }

    pub fn pot(&self) -> u32 {
        self.pot as u32
    }

    /// From 1 to 0 after the multiplier went up.
    pub fn punch(&self) -> f32 {
        self.punch as f32
    }

    /// How far from its place the panel at `index` still is, from 1 to 0.
    pub fn slide(&self, index: usize) -> f32 {
        let late = self.entered - index as f64 * 0.045;
        1.0 - ease_out(late / 0.32) as f32
    }

    /// The same for the cards on the table.
    pub fn deal(&self, index: usize) -> f32 {
        let late = self.opened - 0.1 - index as f64 * 0.09;
        1.0 - ease_out(late / 0.38) as f32
    }

    /// Something that floats, in pixels.
    pub fn bob(&self, index: usize) -> f32 {
        ((self.time * 2.6 + index as f64 * 1.3).sin() * 3.0) as f32
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn glass(
        &self,
        effects: Effects,
        tint: [f32; 4],
        frame: Frame,
        scale: f32,
        casing: [f32; 2],
    ) -> Option<Glass> {
        let wild = match effects {
            Effects::Off if casing[0] > 0.0 => {
                // Clear glass, but still in its casing.
                return Some(Glass {
                    scale,
                    casing,
                    power: 1.0,
                    ..Glass::default()
                });
            }
            Effects::Off => return None,
            Effects::Soft => 0.0,
            Effects::Full => 1.0,
        };
        let some = |value: f64, least: f32| value as f32 * f32::max(wild, least);
        let waves = self.waves.iter().filter(|_| wild > 0.0).map(|wave| {
            let (x, y) = frame.project(wave.at);
            [x, y, wave.age as f32, wave.strength as f32]
        });
        Some(Glass {
            // Small numbers keep the noise of the shader fine.
            time: (self.time % 600.0) as f32,
            scale,
            amount: if wild > 0.0 { 1.0 } else { 0.5 },
            power: self.power as f32,
            glitch: some(self.glitch, 0.0),
            shift: some(self.kick, 0.1),
            danger: some(self.danger, 0.4),
            focus: some(self.focus, 0.5),
            rush: some(self.rush, 0.4),
            beat: some((1.0 - self.beat).powi(3), 0.0),
            map: [
                frame.left,
                frame.top,
                frame.left + frame.side,
                frame.top + frame.side,
            ],
            tint,
            casing,
            // The console paints it.
            plastic: [0.0; 4],
            waves: waves.collect(),
            paused: some(self.paused, 0.3),
            cheer: some(self.cheer, 0.4),
            zoom: {
                let at = self.zoom_at.unwrap_or(Point::new(0.0, 0.0));
                let (x, y) = frame.project(at);
                [x, y, some(self.zoom, 0.0), some(self.zoom, 0.0)]
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Delivery, Setup};

    #[test]
    fn points_reach_the_pot_when_they_land_there() {
        let mut game = Game::new(Setup::default(), 1);
        let mut motion = Motion::default();
        game.pot = 300.0;
        game.deliveries.push(Delivery {
            at: Point::new(0.0, 0.0),
            points: 300,
            tone: Tone::Blue,
        });
        motion.collect(&mut game);
        motion.advance(&game, Mood::default(), FLIGHT * 0.9);
        assert_eq!(motion.pot(), 0);
        for _ in 0..60 {
            motion.advance(&game, Mood::default(), 1.0 / 60.0);
        }
        assert_eq!(motion.pot(), 300);
    }

    #[test]
    fn the_glass_can_be_calm_or_off() {
        let mut motion = Motion::default();
        motion.cut();
        let frame = Frame {
            left: 0.0,
            top: 0.0,
            side: 100.0,
        };
        let glass = |effects| motion.glass(effects, [0.0; 4], frame, 1.0, [0.0; 2]);
        assert!(glass(Effects::Full).unwrap().glitch > 0.0);
        assert_eq!(glass(Effects::Soft).unwrap().glitch, 0.0);
        assert!(glass(Effects::Off).is_none());
        let cased = motion.glass(Effects::Off, [0.0; 4], frame, 1.0, [20.0, 14.0]);
        assert_eq!(cased.unwrap().amount, 0.0, "the casing stays");
    }
}
