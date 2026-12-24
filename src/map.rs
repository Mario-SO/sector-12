//! What the game draws on the map: land, runways, storms, aircraft, sparks and rising words.
//!
//! The pixel lines follow the traffic console of the TOTEMui gallery.

use std::rc::Rc;

use gpui::{
    AnyElement, App, BorderStyle, Bounds, Hsla, IntoElement, ParentElement, Pixels, Styled, Window,
    canvas, div, fill, point, prelude::FluentBuilder, px, quad, size, transparent_black,
};
use totemui::{Label, Marker, MarkerShape, Point, ScopePlot, Theme, Tone};

use crate::airport::Hazard;
use crate::game::{
    Aircraft, BERTH, BossKind, Class, Direction, EDGE, Game, Gear, HULL, Kind, Parcel, ahead,
};
use crate::sprite::{self, Paint};

type Place = gpui::Point<Pixels>;

/// The land of an airport. Every place is from -64 to 64.
#[derive(Clone)]
pub struct Land {
    /// Dots of land, and whether they lie on the coast.
    dots: Rc<[(Point, bool)]>,
    /// Places at sea where light glints.
    sea: Rc<[Point]>,
}

fn noise(x: f64, y: f64) -> f64 {
    let value = (x * 127.1 + y * 311.7).sin() * 43758.5453;
    value - value.floor()
}

/// Smooth noise, from 0 to 1.
fn hills(x: f64, y: f64) -> f64 {
    let (left, bottom) = (x.floor(), y.floor());
    let ease = |part: f64| part * part * (3.0 - 2.0 * part);
    let (across, up) = (ease(x - left), ease(y - bottom));
    let mix = |a: f64, b: f64, part: f64| a + (b - a) * part;
    mix(
        mix(noise(left, bottom), noise(left + 1.0, bottom), across),
        mix(
            noise(left, bottom + 1.0),
            noise(left + 1.0, bottom + 1.0),
            across,
        ),
        up,
    )
}

/// Make up the land around an airport.
pub fn land(seed: f64) -> Land {
    let height = |x: i32, y: i32| {
        let (x, y) = (f64::from(x) / 26.0 + seed, f64::from(y) / 26.0 + seed * 1.7);
        hills(x, y) * 0.65 + hills(x * 2.3, y * 2.3) * 0.25 + hills(x * 5.0, y * 5.0) * 0.1
    };
    let dry = |x: i32, y: i32| height(x, y) > 0.52;
    let (mut land, mut sea) = (Vec::new(), Vec::new());
    for y in -63..=63 {
        for x in -63..=63 {
            let place = Point::new(f64::from(x), f64::from(y));
            if !dry(x, y) {
                if noise(place.x + seed, place.y) > 0.965 {
                    sea.push(place);
                }
                continue;
            }
            let coast = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dy)| !dry(x + dx, y + dy));
            // Higher land has denser dots.
            let every = if height(x, y) > 0.66 { 2 } else { 4 };
            if coast || (x % every == 0 && y % every == 0) {
                land.push((place, coast));
            }
        }
    }
    Land {
        dots: land.into(),
        sea: sea.into(),
    }
}

/// Something to paint, relative to the corner of the map.
enum Mark {
    /// A line one pixel wide, and how many pixels it draws and leaves out.
    Line(Place, Place, Hsla, Option<(usize, usize)>),
    Ring(Place, Pixels, Hsla),
    /// A square around a place.
    Dot(Place, f32, Hsla),
    /// An area with its corner at a place.
    Area(Place, f32, f32, Hsla),
    Plane(Class, f64, Place, Paint),
    Parcel(Place, Paint),
    /// With the side of its pixels, and its tilt.
    Intruder(f32, f64, Place, Paint),
}

impl Mark {
    fn paint(&self, origin: Place, window: &mut Window) {
        match *self {
            Self::Line(from, to, color, dash) => line(origin, from, to, color, dash, window),
            Self::Ring(at, radius, color) => {
                let corner = origin + at - point(radius, radius);
                let area = Bounds::new(corner, size(radius * 2.0, radius * 2.0));
                window.paint_quad(quad(
                    area,
                    radius,
                    transparent_black(),
                    px(1.0),
                    color,
                    BorderStyle::Solid,
                ));
            }
            Self::Dot(at, side, color) => {
                let half = px((side / 2.0).floor());
                let corner = origin + point(at.x.round() - half, at.y.round() - half);
                window.paint_quad(fill(Bounds::new(corner, size(px(side), px(side))), color));
            }
            Self::Area(at, across, down, color) => {
                let area = Bounds::new(origin + at, size(px(across), px(down)));
                window.paint_quad(fill(area, color));
            }
            Self::Plane(class, heading, at, paint) => {
                sprite::aircraft(class, heading, origin + whole(at), paint, window);
            }
            Self::Parcel(at, paint) => sprite::parcel(origin + whole(at), paint, window),
            Self::Intruder(pixel, tilt, at, paint) => {
                sprite::intruder(pixel, tilt, origin + whole(at), paint, window);
            }
        }
    }
}

fn whole(place: Place) -> Place {
    point(place.x.round(), place.y.round())
}

/// A drawing in one color, such as a shadow.
fn flat(body: Hsla) -> Paint {
    Paint {
        body,
        glass: body,
        light: None,
        shaded: false,
    }
}

fn line(
    origin: Place,
    from: Place,
    to: Place,
    color: Hsla,
    dash: Option<(usize, usize)>,
    window: &mut Window,
) {
    let whole = |place: Place| (f32::from(place.x).round(), f32::from(place.y).round());
    let ((x, y), (to_x, to_y)) = (whole(from), whole(to));
    let (across, down) = (to_x - x, to_y - y);
    if dash.is_none() && (across == 0.0 || down == 0.0) {
        let corner = origin + point(px(x.min(to_x)), px(y.min(to_y)));
        let area = size(px(across.abs() + 1.0), px(down.abs() + 1.0));
        window.paint_quad(fill(Bounds::new(corner, area), color));
        return;
    }
    let steps = across.abs().max(down.abs());
    for step in 0..=steps as usize {
        if dash.is_some_and(|(on, off)| step % (on + off) >= on) {
            continue;
        }
        let part = step as f32 / steps.max(1.0);
        let corner = point(
            px((x + across * part).round()),
            px((y + down * part).round()),
        );
        let pixel = Bounds::new(origin + corner, size(px(1.0), px(1.0)));
        window.paint_quad(fill(pixel, color));
    }
}

pub fn color(theme: &Theme, tone: Tone) -> Hsla {
    match tone {
        Tone::Paper => theme.paper,
        Tone::Muted => theme.muted,
        Tone::Blue => theme.blue,
        Tone::Green => theme.green,
        Tone::Red => theme.red,
        Tone::Pink => theme.pink,
    }
}

/// Puts the marks of the map together, from the ground up.
struct Artist<'a> {
    game: &'a Game,
    plot: &'a ScopePlot,
    theme: &'a Theme,
    /// Which contrail is in use.
    trail: usize,
    marks: Vec<Mark>,
}

impl Artist<'_> {
    fn miles(&self, miles: f64) -> Pixels {
        px((miles * f64::from(self.plot.size) / (2.0 * EDGE)) as f32)
    }

    fn ground(&mut self, land: &Land) {
        self.sea(land);
        for &(at, coast) in land.dots.iter() {
            let (side, strength) = if coast { (2.0, 0.62) } else { (1.0, 0.8) };
            let at = self.plot.project(at);
            self.marks
                .push(Mark::Dot(at, side, self.theme.muted.opacity(strength)));
        }
        for runway in self.game.runways() {
            let tone = color(self.theme, runway.tone);
            let (from, to) = (
                self.plot.project(runway.threshold),
                self.plot.project(runway.end()),
            );
            let fix = runway.fix();
            // The lanes that lead to its ring. Turn on one, and you hit it.
            for (from, to) in [
                (Point::new(-EDGE, fix.y), Point::new(EDGE, fix.y)),
                (Point::new(fix.x, -EDGE), Point::new(fix.x, EDGE)),
            ] {
                let (from, to) = (self.plot.project(from), self.plot.project(to));
                let faint = tone.opacity(0.5);
                self.marks.push(Mark::Line(from, to, faint, Some((1, 5))));
            }
            let across = if from.y == to.y {
                point(px(0.0), px(1.0))
            } else {
                point(px(1.0), px(0.0))
            };
            // Tarmac, its edges, and the line down the middle.
            for offset in -7..=7 {
                let offset = across * offset as f32;
                let tarmac = self.theme.panel;
                self.marks
                    .push(Mark::Line(from + offset, to + offset, tarmac, None));
            }
            for offset in [-8.0, 8.0] {
                let offset = across * offset;
                self.marks
                    .push(Mark::Line(from + offset, to + offset, tone, None));
            }
            let middle = self.theme.muted;
            self.marks.push(Mark::Line(from, to, middle, Some((6, 6))));
            // Lights that run towards the runway.
            let lights = 7;
            let running = (self.game.sweep / 360.0 * 28.0) as usize % lights;
            for light in 0..lights {
                let miles = 20.0 / lights as f64 * light as f64;
                let at = self.plot.project(ahead(fix, runway.heading, miles));
                let (side, strength) = if light == running {
                    (4.0, 1.0)
                } else {
                    (2.0, 0.6)
                };
                self.marks.push(Mark::Dot(at, side, tone.opacity(strength)));
            }
            let ring = self.miles(self.game.ring());
            let at = self.plot.project(fix);
            self.marks.push(Mark::Ring(at, ring, tone));
            let wave = (self.game.sweep / 120.0).fract() as f32;
            let fading = tone.opacity(0.5 * (1.0 - wave));
            self.marks
                .push(Mark::Ring(at, ring * (1.0 + 0.5 * wave), fading));
        }
    }

    /// Light on the water, and at Neon City the lights of the streets.
    fn sea(&mut self, land: &Land) {
        let time = self.game.time;
        for &at in land.sea.iter() {
            let own = noise(at.x, at.y);
            let glint = ((time * (0.6 + own) + own * 40.0).sin() - 0.55).max(0.0) as f32;
            if glint > 0.0 {
                let place = self.plot.project(at);
                let color = self.theme.blue.opacity(glint * 1.3);
                self.marks.push(Mark::Dot(place, 2.0, color));
            }
        }
        if !self.game.airport().lights {
            return;
        }
        let colors = [
            self.theme.pink,
            self.theme.blue,
            self.theme.paper,
            self.theme.pink,
        ];
        for &(at, coast) in land.dots.iter() {
            let own = noise(at.x * 3.1, at.y * 1.7);
            if coast || own < 0.45 {
                continue;
            }
            // Some are always on, and some flicker.
            let steady = noise(at.y, at.x) > 0.25;
            let beat = noise(own, (time * 3.0 + own * 9.0).floor());
            let strength = if steady { 0.75 } else { beat as f32 };
            let color = colors[(own * 97.0) as usize % colors.len()];
            let place = self.plot.project(at);
            self.marks
                .push(Mark::Dot(place, 2.0, color.opacity(strength)));
        }
    }

    /// What is in the air above the traffic.
    fn weather(&mut self) {
        let time = self.game.time;
        let around = |at: f64| at.rem_euclid(2.0 * EDGE) - EDGE;
        match self.game.airport().hazard {
            Hazard::Storms => {
                for drop in 0..110 {
                    let drop = f64::from(drop);
                    let speed = 70.0 + 50.0 * noise(drop, 1.0);
                    let fallen = time * speed + noise(drop, 2.0) * 400.0;
                    let lane = (fallen / (2.0 * EDGE)).floor();
                    let x = around(noise(drop, lane) * 128.0 - fallen * 0.12);
                    let at = self.plot.project(Point::new(x, -around(fallen)));
                    let color = self.theme.blue.opacity(0.34);
                    let long = (speed / 9.0) as f32;
                    self.marks.push(Mark::Area(whole(at), 1.0, long, color));
                }
            }
            Hazard::Night => {
                for flake in 0..90 {
                    let flake = f64::from(flake);
                    let fallen = time * (5.0 + 6.0 * noise(flake, 1.0));
                    let y = -around(fallen + noise(flake, 2.0) * 128.0);
                    let sway = (time * 0.8 + flake).sin() * 2.5;
                    let x = around(noise(flake, 3.0) * 128.0 + sway);
                    let at = self.plot.project(Point::new(x, y));
                    let color = self.theme.paper.opacity(0.35);
                    self.marks.push(Mark::Dot(at, 2.0, color));
                }
            }
            Hazard::None | Hazard::Visitors => {}
        }
    }

    /// Curtains of light over Polar Night.
    fn aurora(&mut self) {
        if self.game.airport().hazard != Hazard::Night {
            return;
        }
        let time = self.game.time;
        let wide = f32::from(self.miles(2.0));
        for (band, color) in [(0.0, self.theme.green), (1.0, self.theme.pink)] {
            for column in 0..64 {
                let x = f64::from(column) * 2.0 - EDGE;
                let sway = (x / 15.0 + time * 0.25 + band * 2.0).sin() * 9.0
                    + (x / 6.0 - time * 0.45).sin() * 4.0;
                let foot = 20.0 + band * 14.0 + sway;
                let bright = 0.5 + 0.5 * (x / 7.0 + time * 0.9 + band * 3.0).sin();
                // Bright at the foot, and fading upwards.
                for step in 0..6 {
                    let from = foot + f64::from(step) * 3.5;
                    let at = whole(self.plot.project(Point::new(x, from + 3.5)));
                    let fade = 1.0 - step as f32 / 6.0;
                    let strength = 0.15 * fade * bright as f32;
                    let high = f32::from(self.miles(3.5)).ceil();
                    let color = color.opacity(strength);
                    self.marks.push(Mark::Area(at, wide.ceil(), high, color));
                }
            }
        }
    }

    /// A bolt from a storm, a few times a minute.
    fn lightning(&mut self) {
        for (index, storm) in self.game.storms.iter().enumerate() {
            let clock = self.game.time / 5.5 + index as f64 * 0.37;
            let (strike, part) = (clock.floor(), clock.fract());
            if part > 0.05 {
                continue;
            }
            let color = self.theme.paper.opacity(1.0 - part as f32 * 16.0);
            let mut from = storm.at;
            for joint in 0..7 {
                let aside = noise(strike + f64::from(joint), index as f64) * 9.0 - 4.5;
                let to = Point::new(from.x + aside, from.y - storm.radius * 0.28);
                let (a, b) = (self.plot.project(from), self.plot.project(to));
                for thick in 0..3 {
                    let aside = point(px(thick as f32), px(0.0));
                    self.marks
                        .push(Mark::Line(a + aside, b + aside, color, None));
                }
                from = to;
            }
            let glow = self.theme.paper.opacity(0.5 - part as f32 * 9.0);
            let (at, radius) = (self.plot.project(storm.at), self.miles(storm.radius));
            self.marks.push(Mark::Ring(at, radius * 0.7, glow));
            self.marks.push(Mark::Ring(at, radius * 0.4, glow));
        }
    }

    fn parcels(&mut self) {
        let time = self.game.time;
        for parcel in &self.game.parcels {
            if !shows(parcel, time) {
                continue;
            }
            let at = self.plot.project(parcel.at);
            let tone = color(self.theme, parcel.what.tone());
            let bob = px((time * 3.0).sin() as f32 * 2.0);
            let ring = self.miles(self.game.grasp());
            let beat = (time * 0.9).fract() as f32;
            self.marks.push(Mark::Ring(at, ring, tone.opacity(0.5)));
            self.marks
                .push(Mark::Ring(at, ring * beat, tone.opacity(1.0 - beat)));
            let paint = Paint {
                body: tone,
                glass: self.theme.paper,
                light: None,
                shaded: true,
            };
            self.marks
                .push(Mark::Parcel(at + point(px(0.0), bob), paint));
        }
    }

    /// The intruders, and what they come from.
    fn intruders(&mut self) {
        for intruder in &self.game.intruders {
            self.saucer(intruder.at, 2.0, crate::game::REACH, self.theme.pink);
        }
        let Some(boss) = self.game.boss else {
            return;
        };
        match boss.kind {
            BossKind::Mothership => {
                // It is white while it cannot be hit.
                let hurt = boss.hurt > 0.0 && (self.game.time * 14.0) as i32 % 2 == 0;
                let tone = if hurt {
                    self.theme.paper
                } else {
                    self.theme.red
                };
                self.saucer(boss.at, 5.0, HULL, tone);
            }
            BossKind::AirForceOne => {
                let mut traffic = self.game.traffic.iter();
                let Some(giant) = traffic.find(|it| it.class == Class::Giant) else {
                    return;
                };
                let others = self.game.traffic.iter().filter(|it| it.id != giant.id);
                let close = |it: &Aircraft| crate::game::distance(it.at, giant.at) < BERTH;
                let broken = { others }.any(close);
                let at = self.plot.project(giant.at);
                let radius = self.miles(BERTH);
                let tone = if broken {
                    self.theme.red
                } else {
                    self.theme.paper
                };
                self.marks.push(Mark::Ring(at, radius, tone.opacity(0.8)));
                // Its escort of lights goes around.
                for light in 0..24 {
                    let way = f64::from(light) * 15.0 + self.game.time * 30.0;
                    let at = self.plot.project(ahead(giant.at, way, BERTH));
                    self.marks.push(Mark::Dot(at, 4.0, tone));
                }
            }
            BossKind::LightsOut => {}
        }
    }

    /// A flying saucer, with the reach that its rings show.
    fn saucer(&mut self, at: Point, pixel: f32, reach: f64, body: Hsla) {
        let (time, theme) = (self.game.time, self.theme);
        let at = self.plot.project(at);
        let bob = px((time * 5.0).sin() as f32 * 1.5 * pixel);
        let shadow = theme.ink.opacity(0.7);
        let low = at + point(px(3.0 * pixel), px(7.0 * pixel));
        self.marks
            .push(Mark::Intruder(pixel, 0.0, low, flat(shadow)));
        for wave in 0..3 {
            let part = ((time * 0.8 + f64::from(wave) / 3.0).fract()) as f32;
            let radius = self.miles(reach) * (0.6 + 1.2 * part);
            let color = theme.red.opacity(0.7 * (1.0 - part));
            self.marks.push(Mark::Ring(at, radius, color));
        }
        let lit = (time * 8.0) as i32 % 2 == 0;
        let paint = Paint {
            body,
            glass: theme.green,
            light: Some(if lit { theme.paper } else { theme.red }),
            shaded: true,
        };
        let tilt = (time * 2.2).sin() * 10.0;
        self.marks
            .push(Mark::Intruder(pixel, tilt, at + point(px(0.0), bob), paint));
    }

    fn storms(&mut self) {
        for storm in &self.game.storms {
            let reach = storm.radius.ceil() as i32;
            let at = self.plot.project(storm.at);
            for y in -reach..=reach {
                for x in -reach..=reach {
                    let away = f64::from(x * x + y * y).sqrt() / storm.radius;
                    // Thinner towards the edge, and never still.
                    let grain = noise(
                        f64::from(x),
                        f64::from(y) + (self.game.sweep / 40.0).floor(),
                    );
                    if away > 1.0 || grain < away * 0.7 {
                        continue;
                    }
                    let offset = point(self.miles(f64::from(x)), self.miles(f64::from(y)));
                    let gray = self.theme.muted.opacity(0.55);
                    self.marks.push(Mark::Dot(at + offset, 3.0, gray));
                }
            }
            let radius = self.miles(storm.radius);
            let edge = self.theme.muted.opacity(0.6);
            self.marks.push(Mark::Ring(at, radius, edge));
        }
    }

    fn contrail(&mut self, aircraft: &Aircraft, tone: Hsla, strength: f32) {
        let count = aircraft.trail.len();
        let sideways = {
            let (east, north) = aircraft.heading.to_radians().sin_cos();
            point(px(north as f32 * 4.0), px(east as f32 * 4.0))
        };
        for (index, &at) in aircraft.trail.iter().enumerate() {
            let fresh = (index + 1) as f32 / count as f32;
            let place = self.plot.project(at);
            let fade = |color: Hsla| color.opacity(fresh * fresh * 0.8 * strength);
            match self.trail {
                0 => self
                    .marks
                    .push(Mark::Dot(place, 2.0, fade(self.theme.muted))),
                1 if index % 3 == 0 => self.marks.push(Mark::Dot(place, 4.0, fade(tone))),
                1 => {}
                2 => {
                    for side in [sideways, point(-sideways.x, -sideways.y)] {
                        self.marks.push(Mark::Dot(place + side, 2.0, fade(tone)));
                    }
                }
                3 => {
                    let jitter = |salt: f64| px((noise(at.x + salt, at.y) as f32 - 0.5) * 9.0);
                    let ember = if index % 2 == 0 {
                        self.theme.red
                    } else {
                        self.theme.pink
                    };
                    let place = place + point(jitter(1.0), jitter(2.0));
                    self.marks.push(Mark::Dot(place, 3.0, fade(ember)));
                }
                _ => {
                    let theme = self.theme;
                    let colors = [theme.blue, theme.green, theme.paper, theme.pink];
                    let color = colors[index / 2 % colors.len()];
                    self.marks.push(Mark::Dot(place, 4.0, fade(color)));
                }
            }
        }
    }

    fn traffic(&mut self) {
        let (game, theme) = (self.game, self.theme);
        for rollout in &game.rollouts {
            let fade = (3.0 - 3.0 * rollout.age as f32).min(1.0);
            let tone = color(theme, game.runways()[rollout.runway].tone);
            let paint = Paint {
                body: tone.opacity(fade),
                glass: theme.ink,
                light: None,
                shaded: true,
            };
            let at = self.plot.project(rollout.at);
            self.marks
                .push(Mark::Plane(rollout.class, rollout.heading, at, paint));
        }
        for aircraft in &game.traffic {
            let strength = game.visibility(aircraft) as f32;
            if strength < 0.01 {
                continue;
            }
            let tone = color(theme, game.runways()[aircraft.runway].tone);
            self.contrail(aircraft, tone, strength);
            let from = self.plot.project(aircraft.at);
            let within = |miles: f64| {
                let to = ahead(aircraft.at, aircraft.heading, miles);
                let edge = |at: f64| at.clamp(-EDGE, EDGE);
                self.plot.project(Point::new(edge(to.x), edge(to.y)))
            };
            if game.selected == Some(aircraft.id) {
                let far = within(2.0 * EDGE);
                self.marks
                    .push(Mark::Line(from, far, theme.paper, Some((2, 4))));
            } else {
                // Where it is in two seconds.
                let soon = within(2.0 * aircraft.speed());
                let faint = tone.opacity(0.7 * strength);
                self.marks.push(Mark::Line(from, soon, faint, None));
            }
        }
        for (a, b) in game.conflicts() {
            if game.visibility(a).min(game.visibility(b)) < 0.01 {
                continue;
            }
            let (from, to) = (self.plot.project(a.at), self.plot.project(b.at));
            self.marks
                .push(Mark::Line(from, to, theme.red, Some((2, 3))));
            for aircraft in [a, b] {
                let at = self.plot.project(aircraft.at);
                // Two of these touch when their aircraft collide.
                let radius = self.miles(game.collision() / 2.0);
                self.marks.push(Mark::Ring(at, radius, theme.red));
            }
        }
        for aircraft in &game.traffic {
            let strength = game.visibility(aircraft) as f32;
            if strength < 0.01 {
                continue;
            }
            let at = self.plot.project(aircraft.at);
            let tone = color(theme, game.runways()[aircraft.runway].tone);
            let selected = game.selected == Some(aircraft.id);
            // The shadow says how high it is.
            let height = if aircraft.cleared { 3.0 } else { 7.0 };
            let (class, facing) = (aircraft.class, aircraft.facing);
            let below = at + point(px(height), px(height));
            let shadow = theme.ink.opacity(0.75 * strength);
            self.marks
                .push(Mark::Plane(class, facing, below, flat(shadow)));
            // Two quick flashes every second or so, not all at once.
            let blink = (game.time * 0.9 + f64::from(aircraft.id) * 0.31).fract();
            let lit = blink < 0.07 || (0.14..0.21).contains(&blink);
            let paint = Paint {
                body: if selected { theme.paper } else { tone }.opacity(strength),
                glass: if selected { tone } else { theme.ink },
                light: lit.then(|| theme.paper.opacity(strength)),
                shaded: true,
            };
            self.marks.push(Mark::Plane(class, facing, at, paint));
            if aircraft.gear == Gear::Fast {
                let behind = -(f64::from(sprite::reach(aircraft.class)) / 5.0);
                let flame = self
                    .plot
                    .project(ahead(aircraft.at, aircraft.facing, behind));
                let side = 3.0 + (self.game.sweep as i32 / 7 % 3) as f32 * 2.0;
                self.marks.push(Mark::Dot(flame, side, theme.red));
            }
            if selected {
                let breath = (game.time * 6.0).sin() as f32 * 1.5;
                let reach = sprite::reach(aircraft.class) + 5.0 + breath;
                self.brackets(at, reach.round(), tone);
            }
            if aircraft.kind != Kind::Normal {
                let pulse = (self.game.sweep / 60.0).fract() as f32;
                let tone = match aircraft.kind {
                    Kind::Mayday => theme.red,
                    _ => theme.paper,
                };
                let radius = px(18.0 + 12.0 * pulse);
                self.marks
                    .push(Mark::Ring(at, radius, tone.opacity(1.0 - pulse)));
            }
        }
        for spark in &game.sparks {
            let side = if spark.age < 0.4 { 4.0 } else { 2.0 };
            let color = color(theme, spark.tone).opacity(1.0 - spark.age as f32);
            self.marks
                .push(Mark::Dot(self.plot.project(spark.at), side, color));
        }
    }

    /// Four corners around the selected aircraft.
    fn brackets(&mut self, at: Place, reach: f32, color: Hsla) {
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let corner = at + point(px(x * reach), px(y * reach));
            for thick in [0.0, 1.0] {
                let inner = point(px(-x * thick), px(-y * thick));
                let from = corner + inner;
                let along = from + point(px(-x * 8.0), px(0.0));
                let down = from + point(px(0.0), px(-y * 8.0));
                self.marks.push(Mark::Line(from, along, color, None));
                self.marks.push(Mark::Line(from, down, color, None));
            }
        }
    }
}

/// Whether a parcel is in the lit half of a blink. It blinks before it goes.
fn shows(parcel: &Parcel, time: f64) -> bool {
    parcel.left > 4.0 || (time * 6.0) as i32 % 2 == 1
}

/// The key of an aircraft, and what is wrong with it.
fn tag(aircraft: &Aircraft, game: &Game, plot: &ScopePlot, theme: &Theme) -> impl IntoElement {
    let at = plot.project(aircraft.at);
    let selected = game.selected == Some(aircraft.id);
    let tone = color(theme, game.runways()[aircraft.runway].tone);
    let reach = px(sprite::reach(aircraft.class) + 3.0);
    let side = px(plot.size);
    let note = if aircraft.is_low() {
        Some((format!("FUEL {:.0}", aircraft.fuel.ceil()), Tone::Red))
    } else if aircraft.kind == Kind::Mayday {
        Some(("MAYDAY".into(), Tone::Red))
    } else if aircraft.kind == Kind::Vip {
        Some(("VIP X3".into(), Tone::Paper))
    } else if aircraft.gear == Gear::Slow {
        Some(("SLOW".into(), Tone::Muted))
    } else {
        None
    };
    // An aircraft at an edge keeps its number inside.
    let left = (at.x + reach).round().min(side - px(18.0)).max(px(2.0));
    let top = (at.y - reach - px(14.0)).round().max(px(2.0));
    div()
        .absolute()
        .left(left)
        .top(top)
        .flex()
        .items_center()
        .gap(px(4.0))
        .opacity(game.visibility(aircraft) as f32)
        .child(
            div()
                .flex_none()
                .w(px(16.0))
                .flex()
                .justify_center()
                .text_size(px(22.0))
                .line_height(px(20.0))
                .bg(if selected {
                    tone
                } else {
                    theme.ink.opacity(0.7)
                })
                .text_color(if selected {
                    theme.ink
                } else if aircraft.cleared {
                    theme.muted
                } else {
                    theme.paper
                })
                .child(aircraft.id.to_string()),
        )
        .children(note.map(|(text, tone)| Label::new(text).tone(tone)))
}

/// Everything over the scope.
pub fn overlay(game: &Game, land: &Land, trail: usize, plot: &ScopePlot, cx: &App) -> AnyElement {
    let theme = Theme::of(cx);
    let mut artist = Artist {
        game,
        plot,
        theme: &theme,
        trail,
        marks: Vec::new(),
    };
    artist.ground(land);
    artist.aurora();
    artist.parcels();
    artist.storms();
    artist.traffic();
    artist.intruders();
    artist.lightning();
    artist.weather();
    let marks = artist.marks;
    let drawing = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            for mark in &marks {
                mark.paint(bounds.origin, window);
            }
        },
    );
    let ring = game.ring() as f32 * plot.size / (2.0 * EDGE) as f32;
    let names = game.runways().iter().map(|runway| {
        let at = plot.project(runway.fix());
        div()
            .absolute()
            .left(at.x.round() + px(6.0))
            .top(at.y.round() - px(ring + 14.0))
            .child(Label::new(runway.name).tone(runway.tone))
    });
    let blink = (game.sweep / 45.0) as i32 % 2 == 0;
    let inbound = game.inbound().map(|next| {
        let at = plot.project(ahead(next.at, next.to.heading(), 3.0));
        let shape = match next.to {
            Direction::North => MarkerShape::Rise,
            Direction::East | Direction::South | Direction::West => MarkerShape::Diamond,
        };
        let tone = game.runways()[next.runway].tone;
        let side = px(plot.size);
        div()
            .absolute()
            .left((at.x - px(5.0)).round())
            .top((at.y - px(5.0)).round())
            .opacity(if blink { 1.0 } else { 0.3 })
            .child(Marker::new(shape).tone(tone))
            .child(
                div()
                    .absolute()
                    .top(if at.y > side / 2.0 {
                        px(-16.0)
                    } else {
                        px(14.0)
                    })
                    .map(|text| {
                        if at.x > side / 2.0 {
                            text.right(px(0.0))
                        } else {
                            text.left(px(0.0))
                        }
                    })
                    .child(Label::new(next.class.name()).tone(tone)),
            )
    });
    let parcels = game.parcels.iter().filter(|it| shows(it, game.time));
    let parcels = parcels.map(|parcel| {
        let at = plot.project(parcel.at);
        div()
            .absolute()
            .left((at.x - px(40.0)).round())
            .top((at.y + px(13.0)).round())
            .w(px(80.0))
            .flex()
            .justify_center()
            .child(Label::new(parcel.what.name()).tone(parcel.what.tone()))
    });
    let popups = game.popups.iter().map(|popup| {
        let at = plot.project(popup.at);
        div()
            .absolute()
            .left(at.x.min(px(plot.size - 130.0)).round())
            .top(
                (at.y - px(24.0 + 34.0 * popup.age as f32))
                    .max(px(2.0))
                    .round(),
            )
            .opacity((2.0 - 2.0 * popup.age as f32).min(1.0))
            .text_color(color(&theme, popup.tone))
            .text_size(px(22.0))
            .line_height(px(24.0))
            .child(popup.text.clone())
    });
    let banner = game.banner.as_ref().filter(|_| game.is_playing());
    let banner = banner.map(|(text, tone, age)| {
        let age = *age as f32;
        // In from the left, out to the right.
        let slide = if age < 0.15 {
            (age / 0.15 - 1.0) * 60.0
        } else if age > 0.8 {
            (age - 0.8) / 0.2 * 60.0
        } else {
            0.0
        };
        div()
            .absolute()
            .top(px(plot.size * 0.3))
            .left(px(slide))
            .w_full()
            .flex()
            .justify_center()
            .opacity((age / 0.12).min((1.0 - age) / 0.2).clamp(0.0, 1.0))
            .child(
                div()
                    .px(px(24.0))
                    .py(px(6.0))
                    .bg(color(&theme, *tone))
                    .text_color(theme.ink)
                    .text_size(px(55.0))
                    .line_height(px(56.0))
                    .child(text.clone()),
            )
    });
    let shake = px((game.flash * 9.0 * (game.flash * 40.0).sin()) as f32);
    div()
        .relative()
        .size(px(plot.size))
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left(shake)
                .top(shake * -0.6)
                .size_full()
                .child(drawing.absolute().inset_0())
                .children(names)
                .children(inbound)
                .children(parcels)
                .children(
                    game.traffic
                        .iter()
                        .map(|aircraft| tag(aircraft, game, plot, &theme)),
                )
                .children(popups),
        )
        .children(banner)
        .when(game.flash > 0.0, |map| {
            let flash = theme.red.opacity(0.3 * game.flash as f32);
            map.child(div().absolute().inset_0().bg(flash))
        })
        .into_any_element()
}
