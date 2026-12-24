//! The rules of a run: aircraft, runways, the pot, the shifts and the cards. Nothing here draws
//! or makes a sound.

mod boss;
mod deck;
mod tape;

use std::collections::HashSet;

use fastrand::Rng;
use totemui::{Point, Tone};

use crate::airport::{AIRPORTS, Airport, Hazard, Runway};

pub use boss::{BERTH, Boss, BossKind, HULL};
pub use deck::{Combo, Route};
use tape::Tape;
pub use tape::{Crash, Replay};

/// Half the width of the sector. The scope shows -64 to 64 each way.
pub const EDGE: f64 = 64.0;
/// Seconds in a shift.
pub const SHIFT: f64 = 90.0;
/// The seconds at the end of a shift when everyone wants to land.
const RUSH: f64 = 25.0;
/// Closer than this, two aircraft are in conflict.
pub const SEPARATION: f64 = 10.0;
/// Closer than this, they collide.
const COLLISION: f64 = 3.6;
/// Seconds of fuel, and when to start warning about it.
const FUEL: f64 = 45.0;
const MAYDAY_FUEL: f64 = 22.0;
pub const LOW_FUEL: f64 = 12.0;
/// How near the middle of its ring an aircraft has to come to be cleared.
const CAPTURE: f64 = 5.0;
/// There is a key for this many aircraft.
const MOST: usize = 9;
/// Seconds between two early calls.
const CALL_COOLDOWN: f64 = 2.0;
/// Seconds of warning before an arrival.
const WARNING: f64 = 2.0;
const SHAVE: f64 = 50.0;
/// Degrees a second that the radar turns.
const SWEEP: f64 = 100.0;
const STEP: f64 = 1.0 / 30.0;
/// Points on a contrail, and the seconds between them.
const TRAIL: usize = 22;
const TRAIL_EVERY: f64 = 0.12;
/// Degrees a second that the picture of an aircraft turns. The aircraft itself turns at once.
const TURN: f64 = 420.0;
/// How fast time goes in focus, and how many real seconds a full charge lasts.
const SLOW: f64 = 0.35;
const FOCUS: f64 = 4.0;
/// Seconds after a landing in which the next one makes a chain.
const CHAIN: f64 = 6.0;
/// Seconds between two parcels, and how long one waits.
const PARCEL_EVERY: f64 = 14.0;
pub const PARCEL_LIFE: f64 = 14.0;
/// How near an aircraft has to come to a parcel, and to an intruder.
pub const REACH: f64 = 5.0;
const MOST_SHIELDS: u32 = 3;
/// The points for an intruder, its speed, and the seconds until it gives up.
const BOUNTY: f64 = 400.0;
const HUNT: f64 = 2.8;
const VISIT: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Heavy,
    Medium,
    Jet,
    /// Air Force One.
    Giant,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Self::Heavy => "HVY",
            Self::Medium => "MED",
            Self::Jet => "JET",
            Self::Giant => "AF1",
        }
    }

    /// Miles a second.
    fn speed(self) -> f64 {
        match self {
            Self::Heavy => 4.0,
            Self::Medium => 5.0,
            Self::Jet => 6.5,
            Self::Giant => 3.4,
        }
    }

    fn points(self) -> f64 {
        match self {
            Self::Heavy => 150.0,
            Self::Medium => 100.0,
            Self::Jet => 120.0,
            Self::Giant => 300.0,
        }
    }
}

/// What is special about a flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Normal,
    /// Pays triple.
    Vip,
    /// Pays triple, and has little fuel left.
    Mayday,
}

/// What a shift is like. The next one is known while picking a card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Forecast {
    #[default]
    Clear,
    Tailwind,
    GoldenHour,
    SupplyDay,
    Visitors,
    HeavyMetal,
    Blackout,
}

impl Forecast {
    const SPECIAL: [Self; 6] = [
        Self::Tailwind,
        Self::GoldenHour,
        Self::SupplyDay,
        Self::Visitors,
        Self::HeavyMetal,
        Self::Blackout,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "CLEAR SKIES",
            Self::Tailwind => "TAILWIND",
            Self::GoldenHour => "GOLDEN HOUR",
            Self::SupplyDay => "SUPPLY DAY",
            Self::Visitors => "VISITORS",
            Self::HeavyMetal => "HEAVY METAL",
            Self::Blackout => "BLACKOUT",
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            Self::Clear => "Nothing out of the ordinary",
            Self::Tailwind => "Everyone flies 30% faster and pays 50% more",
            Self::GoldenHour => "Many VIPs, who pay triple",
            Self::SupplyDay => "Parcels drop twice as often",
            Self::Visitors => "Intruders all shift. Ram them with a JET",
            Self::HeavyMetal => "Only HVY aircraft: slow, and worth more",
            Self::Blackout => "Aircraft fade between sweeps, and pay 50% more",
        }
    }

    fn pay(self) -> f64 {
        match self {
            Self::Tailwind | Self::Blackout => 1.5,
            _ => 1.0,
        }
    }
}

/// What is in a parcel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    Fuel,
    Cash,
    Shield,
    Boost,
    Focus,
}

impl Supply {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fuel => "FUEL",
            Self::Cash => "CASH",
            Self::Shield => "SHIELD",
            Self::Boost => "X+2",
            Self::Focus => "FOCUS",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::Fuel => Tone::Red,
            Self::Cash => Tone::Green,
            Self::Shield => Tone::Blue,
            Self::Boost => Tone::Pink,
            Self::Focus => Tone::Paper,
        }
    }
}

/// It waits on the map for an aircraft to fly through it.
#[derive(Clone, Copy, Debug)]
pub struct Parcel {
    pub at: Point,
    pub what: Supply,
    /// Seconds until it is gone.
    pub left: f64,
}

/// It follows aircraft that are not on final. A jet can ram it.
#[derive(Clone, Copy, Debug)]
pub struct Intruder {
    pub at: Point,
    /// Seconds since it came.
    pub age: f64,
}

/// Something to shake the picture, and how hard.
#[derive(Clone, Copy, Debug)]
pub struct Shock {
    pub at: Point,
    pub strength: f64,
}

/// Points on their way to the pot, from a place on the map.
#[derive(Clone, Copy, Debug)]
pub struct Delivery {
    pub at: Point,
    pub points: u32,
    pub tone: Tone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gear {
    Slow,
    #[default]
    Cruise,
    Fast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    pub fn heading(self) -> f64 {
        match self {
            Self::North => 0.0,
            Self::East => 90.0,
            Self::South => 180.0,
            Self::West => 270.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Aircraft {
    /// The key that selects it, from 1 to 9.
    pub id: u8,
    pub class: Class,
    pub kind: Kind,
    /// Its place among the runways of the airport.
    pub runway: usize,
    pub at: Point,
    /// In degrees, clockwise from north.
    pub heading: f64,
    /// Where its picture points, which follows the heading.
    pub facing: f64,
    /// How much the wind speeds it up.
    wind: f64,
    /// The rest of its final approach, nearest first. Empty until it is cleared.
    route: Vec<Point>,
    /// Whether it lands by itself.
    pub cleared: bool,
    /// Whether it entered its ring along the runway.
    clean: bool,
    /// Whether it has been away from its ring, so that breaking off an approach sticks.
    away: bool,
    pub gear: Gear,
    pub fuel: f64,
    /// Where it was, oldest first.
    pub trail: Vec<Point>,
}

impl Aircraft {
    /// Miles a second.
    pub fn speed(&self) -> f64 {
        let gear = match self.gear {
            Gear::Slow => 0.55,
            Gear::Cruise => 1.0,
            Gear::Fast => 1.8,
        };
        self.class.speed() * gear * self.wind
    }

    pub fn is_low(&self) -> bool {
        !self.cleared && self.fuel < LOW_FUEL
    }

    /// Miles left on its final approach.
    fn remaining(&self) -> f64 {
        let mut from = self.at;
        self.route.iter().fold(0.0, |sum, &to| {
            let leg = distance(from, to);
            from = to;
            sum + leg
        })
    }

    fn fly(&mut self, mut miles: f64) {
        while let Some(&next) = self.route.first() {
            let leg = distance(self.at, next);
            if leg > 0.01 {
                self.heading = bearing(self.at, next);
            }
            if leg > miles {
                break;
            }
            self.at = next;
            self.route.remove(0);
            miles -= leg;
        }
        self.at = ahead(self.at, self.heading, miles);
        if self.route.is_empty() && self.at.x.abs().max(self.at.y.abs()) > EDGE - 1.0 {
            // Nobody leaves the sector: turn around.
            self.at = inside(self.at);
            self.heading = (self.heading + 180.0) % 360.0;
        }
    }
}

/// An aircraft that is about to come in.
#[derive(Clone, Copy, Debug)]
pub struct Arrival {
    pub at: Point,
    pub to: Direction,
    pub class: Class,
    pub kind: Kind,
    pub runway: usize,
}

/// An aircraft on the ground, for the looks.
#[derive(Clone, Debug)]
pub struct Rollout {
    pub class: Class,
    pub runway: usize,
    pub at: Point,
    pub heading: f64,
    speed: f64,
    /// Goes from 0 to 1.
    pub age: f64,
}

/// A spark of a crash or a landing.
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub at: Point,
    velocity: (f64, f64),
    pub tone: Tone,
    /// Goes from 0 to 1.
    pub age: f64,
    life: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Storm {
    pub at: Point,
    pub radius: f64,
    drift: (f64, f64),
}

/// Something to hold for the rest of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Card {
    ThreadTheNeedle,
    Autothrottle,
    HeavyDuty,
    Daredevil,
    BlackBox,
    ReserveTanks,
    ReliefCrew,
    WarmStreak,
    OpenSkies,
    CleanHands,
    WideRings,
    NightOwl,
    Interest,
    Guardian,
    HighRoller,
    DeepFocus,
    Magnet,
    ChainReaction,
    SupplyLine,
    Ace,
    BubbleWrap,
}

impl Card {
    /// Every card, in the order in which ranks unlock them.
    pub const ALL: [Self; 21] = [
        Self::ThreadTheNeedle,
        Self::Autothrottle,
        Self::HeavyDuty,
        Self::Daredevil,
        Self::BlackBox,
        Self::ReserveTanks,
        Self::ReliefCrew,
        Self::WarmStreak,
        Self::DeepFocus,
        Self::OpenSkies,
        Self::Magnet,
        Self::CleanHands,
        Self::ChainReaction,
        Self::WideRings,
        Self::SupplyLine,
        Self::NightOwl,
        Self::Ace,
        Self::Interest,
        Self::BubbleWrap,
        Self::Guardian,
        Self::HighRoller,
    ];

    /// How many cards someone of this rank can be offered. The first rank is 1.
    pub fn unlocked(rank: u32) -> usize {
        (5 + 2 * rank as usize).min(Self::ALL.len())
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ThreadTheNeedle => "THREAD THE NEEDLE",
            Self::Autothrottle => "AUTOTHROTTLE",
            Self::HeavyDuty => "HEAVY DUTY",
            Self::Daredevil => "DAREDEVIL",
            Self::BlackBox => "BLACK BOX",
            Self::ReserveTanks => "RESERVE TANKS",
            Self::ReliefCrew => "RELIEF CREW",
            Self::WarmStreak => "WARM STREAK",
            Self::OpenSkies => "OPEN SKIES",
            Self::CleanHands => "CLEAN HANDS",
            Self::WideRings => "WIDE RINGS",
            Self::NightOwl => "NIGHT OWL",
            Self::Interest => "INTEREST",
            Self::Guardian => "GUARDIAN",
            Self::HighRoller => "HIGH ROLLER",
            Self::DeepFocus => "DEEP FOCUS",
            Self::Magnet => "MAGNET",
            Self::ChainReaction => "CHAIN REACTION",
            Self::SupplyLine => "SUPPLY LINE",
            Self::Ace => "ACE",
            Self::BubbleWrap => "BUBBLE WRAP",
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            Self::ThreadTheNeedle => "Aircraft collide at 30% less distance",
            Self::Autothrottle => "On final, nobody overtakes the one ahead",
            Self::HeavyDuty => "HVY aircraft pay double",
            Self::Daredevil => "Close shaves pay triple",
            Self::BlackBox => "The first crash of a shift banks the pot",
            Self::ReserveTanks => "Aircraft arrive with 50% more fuel",
            Self::ReliefCrew => "Wipes one strike, now",
            Self::WarmStreak => "Banking keeps half of the multiplier",
            Self::OpenSkies => "Calling traffic early adds +2, not +1",
            Self::CleanHands => "Clean approaches pay triple, not double",
            Self::WideRings => "Rings are 40% wider",
            Self::NightOwl => "Rush hour starts 15 seconds earlier",
            Self::Interest => "The pot grows by 2% every second",
            Self::Guardian => "Landing a MAYDAY wipes a strike",
            Self::HighRoller => "The multiplier goes up to 15, not 9",
            Self::DeepFocus => "Focus lasts twice as long",
            Self::Magnet => "Catch parcels from twice as far",
            Self::ChainReaction => "A chain waits 10 seconds, not 6",
            Self::SupplyLine => "Parcels drop twice as often",
            Self::Ace => "JET aircraft pay double",
            Self::BubbleWrap => "Every shift starts with a shield",
        }
    }
}

/// What the hangar adds to every run.
#[derive(Clone, Copy, Debug, Default)]
pub struct Perks {
    /// Tenths more fuel.
    pub tanks: u32,
    /// Tenths of the pot that survive a crash.
    pub insurance: u32,
    /// Added to the multiplier at the start of a shift.
    pub head_start: u32,
    /// Seconds more of warning before an arrival.
    pub radar: u32,
    /// Added to the strikes a run takes.
    pub spare: u32,
    /// Added to the cards to pick from.
    pub draft: u32,
    /// Fifths more focus.
    pub focus: u32,
}

/// What a run starts with.
#[derive(Clone, Debug)]
pub struct Setup {
    pub airport: usize,
    pub perks: Perks,
    /// How many cards can turn up.
    pub cards: usize,
    /// Cards to hold from the start.
    pub hand: Vec<Card>,
    /// Whether everyone gets the same run today.
    pub daily: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            airport: 0,
            perks: Perks::default(),
            cards: Card::unlocked(1),
            hand: Vec::new(),
            daily: false,
        }
    }
}

/// What was done in a run. Contracts count these.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub landed: u32,
    pub heavies: u32,
    pub jets: u32,
    pub clean: u32,
    pub shaves: u32,
    pub saves: u32,
    pub vips: u32,
    pub calls: u32,
    /// The most points banked at once.
    pub bank: u32,
    /// The highest multiplier.
    pub multiplier: u32,
    /// Shifts cleared.
    pub shifts: u32,
    /// The longest chain of landings.
    pub chain: u32,
    pub parcels: u32,
    pub intruders: u32,
    pub bosses: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Playing,
    /// The quota was met. Pick one of these before the next shift.
    Drafting(Vec<Card>),
    /// And then the way there.
    Routing(Vec<Route>),
    /// The run ended, for this reason.
    Over(&'static str),
}

/// Something that happened, for the sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Selected,
    Steered,
    /// No order gets through a storm.
    Denied,
    Cleared,
    Clean,
    Called,
    Mayday,
    Landed(u32),
    Shaved,
    Banked,
    /// The next link of a chain.
    Chained(u32),
    Picked,
    FocusOn,
    FocusOff,
    Intruder,
    ShotDown,
    Shielded,
    Conflict,
    Crashed,
    Rush,
    BossUp,
    BossDown,
    Combo,
    ShiftOver,
    Failed,
}

/// Words that rise from a place on the map.
#[derive(Clone, Debug)]
pub struct Popup {
    pub text: String,
    pub tone: Tone,
    pub at: Point,
    /// Goes from 0 to 1.
    pub age: f64,
}

/// Seconds that a [`Popup`] and a banner stay.
const POPUP: f64 = 1.4;
const BANNER: f64 = 2.0;

#[derive(Clone, Debug)]
pub struct Line {
    pub id: usize,
    pub time: f64,
    pub text: String,
    pub tone: Tone,
}

pub struct Game {
    pub setup: Setup,
    pub phase: Phase,
    pub shift: u32,
    /// Seconds left in the shift.
    pub left: f64,
    pub traffic: Vec<Aircraft>,
    pub selected: Option<u8>,
    /// Who comes next, and in how many seconds.
    next: Option<Arrival>,
    next_in: f64,
    /// Points that a crash would take.
    pub pot: f64,
    pub multiplier: u32,
    /// Points safe in this shift, which count towards the quota.
    pub banked: u32,
    /// Points safe in the whole run.
    pub score: u32,
    pub strikes: u32,
    pub stats: Stats,
    pub cards: Vec<Card>,
    pub forecast: Forecast,
    /// The way into this shift.
    pub route: Route,
    /// How many more cards to pick.
    pub picks: u32,
    /// Combos that a card just completed, for the view to announce.
    pub fresh: Vec<Combo>,
    /// Which boss comes first.
    first_boss: usize,
    pub boss: Option<Boss>,
    /// Seconds until the cards, after a boss.
    rest: f64,
    /// Strikes in this shift, and in the ones that were cleared.
    pub shift_strikes: u32,
    pub ledger: Vec<u32>,
    tape: Tape,
    /// The last crash.
    pub crash: Option<Crash>,
    /// Whether nothing hides from the radar, as in a replay.
    all_seen: bool,
    /// Slow motion: its charge from 0 to 1, and whether it is on.
    pub focus: f64,
    pub focusing: bool,
    /// Each takes one collision.
    pub shields: u32,
    /// Landings in a row, and the seconds left for the next.
    pub chain: u32,
    pub chain_left: f64,
    pub parcels: Vec<Parcel>,
    parcel_in: f64,
    pub intruders: Vec<Intruder>,
    intruder_in: f64,
    pub storms: Vec<Storm>,
    pub popups: Vec<Popup>,
    pub rollouts: Vec<Rollout>,
    pub sparks: Vec<Spark>,
    /// Big words across the map, and their age from 0 to 1.
    pub banner: Option<(String, Tone, f64)>,
    pub log: Vec<Line>,
    /// The pot over the last half minute, for its plot.
    pub history: Vec<f64>,
    /// How much of the red flash of a crash is left, from 1 to 0.
    pub flash: f64,
    /// Seconds since the run began, for everything that moves by itself.
    pub time: f64,
    /// For the view to pick up.
    pub shocks: Vec<Shock>,
    pub deliveries: Vec<Delivery>,
    /// Where the radar points, in degrees clockwise from north.
    pub sweep: f64,
    events: Vec<Event>,
    /// The pairs in conflict now, and the ones that already paid for it.
    close: HashSet<(u8, u8)>,
    paid: HashSet<(u8, u8)>,
    /// The pairs that a shield keeps from colliding until they are apart.
    shielded: HashSet<(u8, u8)>,
    box_used: bool,
    rushing: bool,
    cooldown: f64,
    beep: f64,
    trail_in: f64,
    sample_in: f64,
    lines: usize,
    rng: Rng,
}

impl Game {
    /// A run whose first shift starts now.
    pub fn new(setup: Setup, seed: u64) -> Self {
        let mut game = Self {
            setup,
            phase: Phase::Playing,
            shift: 1,
            left: SHIFT,
            traffic: Vec::new(),
            selected: None,
            next: None,
            next_in: 0.0,
            pot: 0.0,
            multiplier: 1,
            banked: 0,
            score: 0,
            strikes: 0,
            stats: Stats::default(),
            cards: Vec::new(),
            forecast: Forecast::Clear,
            route: Route::default(),
            picks: 0,
            fresh: Vec::new(),
            first_boss: 0,
            boss: None,
            rest: 0.0,
            shift_strikes: 0,
            ledger: Vec::new(),
            tape: Tape::default(),
            crash: None,
            all_seen: false,
            focus: 0.5,
            focusing: false,
            shields: 0,
            chain: 0,
            chain_left: 0.0,
            parcels: Vec::new(),
            parcel_in: 0.0,
            intruders: Vec::new(),
            intruder_in: 0.0,
            storms: Vec::new(),
            popups: Vec::new(),
            rollouts: Vec::new(),
            sparks: Vec::new(),
            banner: None,
            log: Vec::new(),
            history: Vec::new(),
            flash: 0.0,
            time: 0.0,
            shocks: Vec::new(),
            deliveries: Vec::new(),
            sweep: 0.0,
            events: Vec::new(),
            close: HashSet::new(),
            paid: HashSet::new(),
            shielded: HashSet::new(),
            box_used: false,
            rushing: false,
            cooldown: 0.0,
            beep: 0.0,
            trail_in: 0.0,
            sample_in: 0.0,
            lines: 0,
            rng: Rng::with_seed(seed),
        };
        game.cards.clone_from(&game.setup.hand);
        game.first_boss = game.rng.usize(..BossKind::ALL.len());
        game.begin_shift();
        game
    }

    pub fn airport(&self) -> &'static Airport {
        &AIRPORTS[self.setup.airport]
    }

    /// The runways that are open.
    pub fn runways(&self) -> &'static [Runway] {
        let airport = self.airport();
        &airport.runways[..airport.open[(self.shift as usize - 1).min(2)]]
    }

    /// Points to bank in this shift.
    pub fn quota(&self) -> u32 {
        let quota = 1000.0 * 1.6f64.powi(self.shift as i32 - 1) * self.route.quota();
        (quota / 100.0).round() as u32 * 100
    }

    pub fn has(&self, card: Card) -> bool {
        self.cards.contains(&card)
    }

    pub fn is_playing(&self) -> bool {
        self.phase == Phase::Playing
    }

    pub fn is_rush(&self) -> bool {
        self.rushing && self.is_playing()
    }

    fn can_call(&self) -> bool {
        self.is_playing() && self.cooldown <= 0.0 && self.traffic.len() < MOST
    }

    pub fn most_strikes(&self) -> u32 {
        3 + self.setup.perks.spare
    }

    pub fn most_multiplier(&self) -> u32 {
        if self.has(Card::HighRoller) { 15 } else { 9 }
    }

    pub fn collision(&self) -> f64 {
        if self.has(Card::ThreadTheNeedle) {
            COLLISION * 0.7
        } else {
            COLLISION
        }
    }

    /// How wide the rings are, from their middle.
    pub fn ring(&self) -> f64 {
        if self.has(Card::WideRings) {
            CAPTURE * 1.4
        } else {
            CAPTURE
        }
    }

    /// Who comes next, once the radar sees it.
    pub fn inbound(&self) -> Option<&Arrival> {
        let warning = WARNING + f64::from(self.setup.perks.radar);
        let seen = self.is_playing() && self.next_in <= warning && self.expects_more();
        self.next.as_ref().filter(|_| seen)
    }

    /// An arrival in the last seconds would have no time to land.
    fn expects_more(&self) -> bool {
        match self.boss {
            Some(boss) => boss.kind != BossKind::LightsOut,
            None => self.left > 10.0,
        }
    }

    pub fn in_storm(&self, at: Point) -> bool {
        let mut storms = self.storms.iter();
        storms.any(|storm| distance(storm.at, at) < storm.radius)
    }

    /// Whether aircraft fade between two sweeps of the radar.
    pub fn is_dark(&self) -> bool {
        self.airport().hazard == Hazard::Night || self.forecast == Forecast::Blackout
    }

    /// Whether intruders come all the time.
    fn is_haunted(&self) -> bool {
        self.airport().hazard == Hazard::Visitors || self.forecast == Forecast::Visitors
    }

    /// How long the next landing has to make a chain.
    pub fn chain_window(&self) -> f64 {
        if self.has(Card::ChainReaction) {
            10.0
        } else {
            CHAIN
        }
    }

    /// What a chain does to the points of a landing.
    pub fn chain_factor(&self) -> f64 {
        (1.0 + 0.25 * f64::from(self.chain.saturating_sub(1))).min(3.0)
    }

    /// How near an aircraft has to come to a parcel.
    pub fn grasp(&self) -> f64 {
        if self.has(Card::Magnet) {
            2.0 * REACH
        } else {
            REACH
        }
    }

    /// How well the radar sees an aircraft, from 0 to 1.
    pub fn visibility(&self, aircraft: &Aircraft) -> f64 {
        if self.all_seen {
            return 1.0;
        }
        if let Some(glimpse) = self.glimpse() {
            return glimpse;
        }
        let lit = aircraft.cleared || self.selected == Some(aircraft.id);
        if !self.is_dark() || lit {
            return 1.0;
        }
        let since = self.sweep - bearing(Point::new(0.0, 0.0), aircraft.at);
        (1.0 - since.rem_euclid(360.0) / 330.0).max(0.08)
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn begin_shift(&mut self) {
        self.phase = Phase::Playing;
        self.left = SHIFT;
        self.traffic.clear();
        self.selected = None;
        self.close.clear();
        self.paid.clear();
        self.shielded.clear();
        self.forecast = self.route.forecast;
        self.shift_strikes = 0;
        self.boss = None;
        (self.focusing, self.chain, self.chain_left) = (false, 0, 0.0);
        self.focus = self.focus.max(0.5);
        if self.has(Card::BubbleWrap) {
            self.shield();
        }
        self.parcels.clear();
        self.parcel_in = 8.0 + self.rng.f64() * 6.0;
        self.intruders.clear();
        self.intruder_in = if self.is_haunted() {
            8.0 + self.rng.f64() * 6.0
        } else if self.shift >= 3 {
            15.0 + self.rng.f64() * 40.0
        } else {
            f64::MAX
        };
        self.popups.clear();
        self.rollouts.clear();
        self.history.clear();
        self.banked = 0;
        self.multiplier = 1 + self.setup.perks.head_start;
        self.box_used = false;
        self.rushing = false;
        self.cooldown = 0.0;
        self.roll();
        self.next_in = 0.0;
        self.storms.clear();
        if self.airport().hazard == Hazard::Storms {
            for _ in 0..(1 + self.shift.min(3)) {
                let mut anywhere = || self.rng.f64() * 100.0 - 50.0;
                let at = Point::new(anywhere(), anywhere());
                let way = self.rng.f64() * std::f64::consts::TAU;
                self.storms.push(Storm {
                    at,
                    radius: 9.0 + self.rng.f64() * 5.0,
                    drift: (way.sin() * 2.2, way.cos() * 2.2),
                });
            }
        }
        let quota = self.quota();
        self.banner = Some((format!("SHIFT {}", self.shift), Tone::Paper, 0.0));
        self.say(format!("SHIFT {} / QUOTA {quota}", self.shift), Tone::Blue);
        if self.forecast != Forecast::Clear {
            let name = self.forecast.name();
            self.banner = Some((name.into(), Tone::Blue, 0.0));
            self.say(name.into(), Tone::Pink);
        }
    }

    /// Take one of the offered cards.
    pub fn choose(&mut self, index: usize) {
        let Phase::Drafting(offers) = &self.phase else {
            return;
        };
        let Some(&card) = offers.get(index) else {
            return;
        };
        if card == Card::ReliefCrew {
            self.strikes = self.strikes.saturating_sub(1);
        } else {
            let combo = self.completes(card);
            self.cards.push(card);
            if let Some(combo) = combo {
                self.fresh.push(combo);
                self.events.push(Event::Combo);
            }
        }
        self.events.push(Event::Banked);
        self.picks = self.picks.saturating_sub(1);
        self.phase = if self.picks > 0 {
            Phase::Drafting(self.offers())
        } else {
            Phase::Routing(self.routes())
        };
    }

    /// Take one of the routes, and start the next shift.
    pub fn set_out(&mut self, index: usize) {
        let Phase::Routing(routes) = &self.phase else {
            return;
        };
        let Some(&route) = routes.get(index) else {
            return;
        };
        self.route = route;
        self.shift += 1;
        self.begin_shift();
    }

    fn offers(&mut self) -> Vec<Card> {
        let useful = |card: &Card| match card {
            Card::ReliefCrew => self.strikes > 0,
            _ => !self.has(*card),
        };
        // Whoever holds all of theirs gets to see the others. There is always something to pick.
        let pools = [&Card::ALL[..self.setup.cards], &Card::ALL[..]];
        let mut offers = pools
            .into_iter()
            .map(|pool| pool.iter().copied().filter(useful).collect::<Vec<_>>())
            .find(|offers| !offers.is_empty())
            .unwrap_or_else(|| vec![Card::ReliefCrew]);
        self.rng.shuffle(&mut offers);
        // Every other time, luck helps with a combo.
        if self.rng.bool()
            && let Some(index) = offers.iter().position(|&it| self.completes(it).is_some())
        {
            offers.swap(0, index);
        }
        offers.truncate(3 + self.setup.perks.draft as usize);
        offers
    }

    // What the player does.

    /// Take over the aircraft with this number.
    pub fn select(&mut self, id: u8) {
        if self.is_playing() && self.traffic.iter().any(|it| it.id == id) {
            self.selected = Some(id);
            self.events.push(Event::Selected);
        }
    }

    /// Take over the next aircraft without a clearance.
    pub fn select_next(&mut self) {
        let mut waiting: Vec<u8> = self
            .traffic
            .iter()
            .filter(|it| !it.cleared)
            .map(|it| it.id)
            .collect();
        waiting.sort_unstable();
        let after = waiting.iter().find(|&&id| Some(id) > self.selected);
        if let Some(&id) = after.or(waiting.first()) {
            self.select(id);
        }
    }

    /// Turn the selected aircraft. The way it already goes is faster, and the way back slower.
    pub fn steer(&mut self, to: Direction) {
        if !self.is_playing() {
            return;
        }
        if let Some(at) = self.current().map(|it| it.at)
            && self.in_storm(at)
        {
            self.popup("NO CONTACT".into(), Tone::Muted, at);
            self.events.push(Event::Denied);
            return;
        }
        let Some(aircraft) = self.current_mut() else {
            return;
        };
        let turn = (to.heading() - aircraft.heading).rem_euclid(360.0).round();
        if turn == 0.0 {
            aircraft.gear = match aircraft.gear {
                Gear::Slow => Gear::Cruise,
                Gear::Cruise | Gear::Fast => Gear::Fast,
            };
        } else if turn == 180.0 {
            aircraft.gear = match aircraft.gear {
                Gear::Fast => Gear::Cruise,
                Gear::Cruise | Gear::Slow => Gear::Slow,
            };
        } else {
            // This also breaks off an approach.
            aircraft.heading = to.heading();
            aircraft.route.clear();
            aircraft.cleared = false;
        }
        self.events.push(Event::Steered);
    }

    /// Ask for the next arrival now. More traffic, and a higher multiplier.
    pub fn call(&mut self) {
        if !self.can_call() {
            return;
        }
        self.cooldown = CALL_COOLDOWN;
        self.stats.calls += 1;
        self.raise(if self.has(Card::OpenSkies) { 2 } else { 1 });
        self.events.push(Event::Called);
        if self.combo(Combo::Overtime)
            && self.rng.bool()
            && let Some(next) = &mut self.next
            && next.kind == Kind::Normal
        {
            next.kind = Kind::Vip;
        }
        self.arrive();
    }

    /// Slow time down, or let it go again.
    pub fn toggle_focus(&mut self) {
        if !self.is_playing() {
            return;
        }
        if self.focusing {
            self.focusing = false;
            self.events.push(Event::FocusOff);
        } else if self.focus >= 0.1 {
            self.focusing = true;
            self.events.push(Event::FocusOn);
            let at = self.current().map_or(Point::new(0.0, 0.0), |it| it.at);
            self.shock(at, 0.35);
        } else {
            self.events.push(Event::Denied);
        }
    }

    fn charge(&mut self, by: f64) {
        self.focus = (self.focus + by).min(1.0);
    }

    fn shield(&mut self) {
        self.shields = (self.shields + 1).min(MOST_SHIELDS);
    }

    fn shock(&mut self, at: Point, strength: f64) {
        self.shocks.push(Shock { at, strength });
    }

    fn deliver(&mut self, at: Point, points: f64, tone: Tone) {
        self.pot += points;
        let points = points as u32;
        self.deliveries.push(Delivery { at, points, tone });
    }

    /// Make the pot safe, and start the multiplier over.
    pub fn bank(&mut self) {
        if !self.is_playing() || self.pot < 1.0 {
            return;
        }
        let points = self.settle();
        self.popup(
            format!("BANKED {points}"),
            Tone::Green,
            Point::new(-8.0, 4.0),
        );
        self.multiplier = if self.has(Card::WarmStreak) {
            (self.multiplier / 2).max(1)
        } else {
            1
        };
        self.events.push(Event::Banked);
    }

    /// End the run here, and keep what is banked.
    pub fn go_home(&mut self) {
        if !matches!(self.phase, Phase::Over(_)) {
            self.end("WENT HOME");
        }
    }

    fn settle(&mut self) -> u32 {
        let points = self.pot as u32;
        if points > 0 {
            self.say(format!("BANKED {points}"), Tone::Green);
        }
        self.stats.bank = self.stats.bank.max(points);
        self.banked += points;
        self.score += points;
        self.pot = 0.0;
        points
    }

    fn raise(&mut self, by: u32) {
        self.multiplier = (self.multiplier + by).min(self.most_multiplier());
        self.stats.multiplier = self.stats.multiplier.max(self.multiplier);
    }

    pub fn current(&self) -> Option<&Aircraft> {
        let id = self.selected?;
        self.traffic.iter().find(|aircraft| aircraft.id == id)
    }

    fn current_mut(&mut self) -> Option<&mut Aircraft> {
        let id = self.selected?;
        self.traffic.iter_mut().find(|aircraft| aircraft.id == id)
    }

    // What time does.

    pub fn advance(&mut self, seconds: f64) {
        // After a stall, time does not race to catch up.
        let mut left = seconds.min(0.25);
        if self.focusing && self.is_playing() {
            let deep = if self.has(Card::DeepFocus) { 2.0 } else { 1.0 };
            let lasts = FOCUS * deep * (1.0 + 0.2 * f64::from(self.setup.perks.focus));
            self.focus -= left / lasts;
            left *= SLOW;
            if self.focus <= 0.0 {
                (self.focus, self.focusing) = (0.0, false);
                self.events.push(Event::FocusOff);
            }
        }
        while left > 1e-9 {
            let dt = left.min(STEP);
            left -= dt;
            self.decorate(dt);
            if self.is_playing() {
                self.step(dt);
            }
        }
    }

    /// Move what is only there for the looks.
    fn decorate(&mut self, dt: f64) {
        self.time += dt;
        self.flash = (self.flash - dt * 1.5).max(0.0);
        self.sweep = (self.sweep + SWEEP * dt) % 360.0;
        for popup in &mut self.popups {
            popup.age += dt / POPUP;
        }
        self.popups.retain(|popup| popup.age < 1.0);
        if let Some((_, _, age)) = &mut self.banner {
            *age += dt / BANNER;
        }
        self.banner.take_if(|(_, _, age)| *age >= 1.0);
        for spark in &mut self.sparks {
            spark.age += dt / spark.life;
            spark.at.x += spark.velocity.0 * dt;
            spark.at.y += spark.velocity.1 * dt;
            let drag = 1.0 - 2.5 * dt;
            spark.velocity = (spark.velocity.0 * drag, spark.velocity.1 * drag);
        }
        self.sparks.retain(|spark| spark.age < 1.0);
        for rollout in &mut self.rollouts {
            rollout.age += dt / 2.6;
            rollout.speed *= 1.0 - 0.75 * dt;
            rollout.at = ahead(rollout.at, rollout.heading, rollout.speed * dt);
        }
        self.rollouts.retain(|rollout| rollout.age < 1.0);
    }

    fn step(&mut self, dt: f64) {
        if self.rest > 0.0 {
            // The boss is gone. Nothing can go wrong anymore.
            self.rest -= dt;
            self.fly(dt);
            if self.rest <= 0.0 {
                self.wrap_up();
            }
            return;
        }
        self.record(dt);
        self.left = (self.left - dt).max(0.0);
        self.cooldown -= dt;
        self.next_in -= dt;
        if self.next_in <= 0.0 && self.expects_more() && self.traffic.len() < MOST {
            self.arrive();
        }
        let rush = RUSH + if self.has(Card::NightOwl) { 15.0 } else { 0.0 };
        if !self.rushing && self.left <= rush {
            self.rushing = true;
            self.next_in = self.next_in.min(1.0);
            self.banner = Some(("RUSH HOUR".into(), Tone::Pink, 0.0));
            self.say("RUSH HOUR / LANDINGS RAISE X BY 2".into(), Tone::Pink);
            self.events.push(Event::Rush);
        }
        if self.has(Card::Interest) {
            let growth = if self.combo(Combo::CompoundInterest) {
                0.03
            } else {
                0.02
            };
            self.pot *= 1.0 + growth * dt;
        }
        self.sample_in -= dt;
        if self.sample_in <= 0.0 {
            self.sample_in = 0.5;
            let from = self.history.len().saturating_sub(59);
            self.history.drain(..from);
            self.history.push(self.pot);
        }
        self.drift(dt);
        self.fly(dt);
        self.clear_to_land();
        self.supply(dt);
        self.haunt(dt);
        self.collide(dt);
        self.chain_left -= dt;
        if self.chain_left <= 0.0 {
            self.chain = 0;
        }
        self.land();
        self.starve();
        self.confront(dt);
        if self.current().is_none() {
            self.selected = None;
        }
        if self.strikes >= self.most_strikes() {
            self.end("STRUCK OUT");
        } else if self.left <= 0.0 && self.boss.is_none() && self.rest <= 0.0 {
            match self.boss_of(self.shift) {
                Some(kind) => self.summon(kind),
                None => self.end_shift(),
            }
        }
    }

    /// End the shift after its boss, or the run if that was one strike too many.
    fn wrap_up(&mut self) {
        if self.strikes >= self.most_strikes() {
            self.end("STRUCK OUT");
        } else {
            self.end_shift();
        }
    }

    /// Decide who comes next.
    fn roll(&mut self) {
        let mut pace = 0.9f64.powi(self.shift as i32 - 1) * self.airport().pace;
        if self.route.risk == 2 {
            pace *= 0.88;
        }
        let rush = if self.rushing { 0.6 } else { 1.0 };
        self.next_in = (7.5 * pace).max(2.8) * rush * (0.8 + self.rng.f64() * 0.4);
        // The place with the most room, out of a few.
        let mut best = (f64::MIN, Point::new(0.0, EDGE), Direction::South);
        for _ in 0..8 {
            let along = self.rng.f64() * 100.0 - 50.0;
            let rim = EDGE - 2.0;
            let (place, to) = match self.rng.u8(..4) {
                0 => (Point::new(along, rim), Direction::South),
                1 => (Point::new(along, -rim), Direction::North),
                2 => (Point::new(rim, along), Direction::West),
                _ => (Point::new(-rim, along), Direction::East),
            };
            let others = self.traffic.iter().map(|it| distance(it.at, place));
            let room = others.fold(f64::MAX, f64::min);
            if room > best.0 {
                best = (room, place, to);
            }
        }
        let (_, at, to) = best;
        // Someone has to be able to deal with an intruder.
        let jets = self
            .traffic
            .iter()
            .filter(|it| !it.cleared && it.class == Class::Jet)
            .count();
        let hunted =
            !self.intruders.is_empty() && jets == 0 || self.faces(BossKind::Mothership) && jets < 2;
        let class = match self.rng.u8(..10) {
            _ if hunted => Class::Jet,
            _ if self.forecast == Forecast::HeavyMetal => Class::Heavy,
            0..3 => Class::Heavy,
            3..7 => Class::Medium,
            _ => Class::Jet,
        };
        let vips = if self.forecast == Forecast::GoldenHour {
            40
        } else {
            9
        };
        let kind = match self.rng.u8(..100) {
            part if part < vips => Kind::Vip,
            part if part >= 91 && self.shift > 1 => Kind::Mayday,
            _ => Kind::Normal,
        };
        self.next = Some(Arrival {
            at,
            to,
            class,
            kind,
            runway: self.rng.usize(..self.runways().len()),
        });
    }

    fn arrive(&mut self) {
        let crowded = |at: Point| self.traffic.iter().any(|it| distance(it.at, at) < 14.0);
        if self.next.is_none_or(|it| crowded(it.at)) {
            self.roll();
        }
        let free = (1..=MOST as u8).find(|id| self.traffic.iter().all(|it| it.id != *id));
        let (Some(id), Some(next)) = (free, self.next.take()) else {
            return;
        };
        // A new flight is no longer the one that a pair with this number paid for.
        self.paid.retain(|&(a, b)| a != id && b != id);
        let tanks = if self.has(Card::ReserveTanks) {
            1.5
        } else {
            1.0
        } + f64::from(self.setup.perks.tanks) / 10.0;
        let fuel = match next.kind {
            Kind::Mayday => MAYDAY_FUEL,
            _ => FUEL,
        };
        let runway = self.runways()[next.runway];
        let (class, name) = (next.class.name(), runway.name);
        match next.kind {
            Kind::Normal => self.say(format!("{id} {class} INBOUND RWY {name}"), Tone::Paper),
            Kind::Vip => self.say(format!("{id} IS A VIP. PAYS TRIPLE"), Tone::Pink),
            Kind::Mayday => {
                self.say(format!("{id} MAYDAY. LOW ON FUEL"), Tone::Red);
                self.events.push(Event::Mayday);
            }
        }
        self.traffic.push(Aircraft {
            id,
            class: next.class,
            kind: next.kind,
            runway: next.runway,
            at: next.at,
            heading: next.to.heading(),
            facing: next.to.heading(),
            wind: if self.forecast == Forecast::Tailwind {
                1.3
            } else {
                1.0
            },
            route: Vec::new(),
            cleared: false,
            clean: false,
            away: true,
            gear: Gear::Cruise,
            fuel: fuel * tanks,
            trail: Vec::new(),
        });
        self.roll();
    }

    fn drift(&mut self, dt: f64) {
        for storm in &mut self.storms {
            storm.at.x += storm.drift.0 * dt;
            storm.at.y += storm.drift.1 * dt;
            let rim = EDGE - 6.0;
            if storm.at.x.abs() > rim {
                storm.drift.0 = -storm.drift.0.abs() * storm.at.x.signum();
            }
            if storm.at.y.abs() > rim {
                storm.drift.1 = -storm.drift.1.abs() * storm.at.y.signum();
            }
        }
    }

    fn fly(&mut self, dt: f64) {
        let mut speeds: Vec<f64> = self.traffic.iter().map(Aircraft::speed).collect();
        if self.has(Card::Autothrottle) {
            let mut order: Vec<usize> = (0..self.traffic.len())
                .filter(|&index| self.traffic[index].cleared)
                .collect();
            let remaining = |index: &usize| self.traffic[*index].remaining();
            order.sort_by(|a, b| remaining(a).total_cmp(&remaining(b)));
            for (place, &index) in order.iter().enumerate() {
                let mine = &self.traffic[index];
                let ahead = order[..place].iter().rev().find(|&&other| {
                    let other = &self.traffic[other];
                    other.runway == mine.runway && distance(other.at, mine.at) < SEPARATION
                });
                if let Some(&ahead) = ahead {
                    speeds[index] = speeds[index].min(speeds[ahead]);
                }
            }
        }
        self.trail_in -= dt;
        let mark = self.trail_in <= 0.0;
        if mark {
            self.trail_in = TRAIL_EVERY;
        }
        for (aircraft, speed) in self.traffic.iter_mut().zip(speeds) {
            if mark {
                let from = aircraft.trail.len().saturating_sub(TRAIL - 1);
                aircraft.trail.drain(..from);
                aircraft.trail.push(aircraft.at);
            }
            aircraft.fly(speed * dt);
            let turn = (aircraft.heading - aircraft.facing + 540.0).rem_euclid(360.0) - 180.0;
            let most = TURN * dt;
            aircraft.facing = (aircraft.facing + turn.clamp(-most, most)).rem_euclid(360.0);
            if !aircraft.cleared {
                aircraft.fuel -= dt;
            }
        }
    }

    /// Clear everyone who reaches the ring of their runway.
    fn clear_to_land(&mut self) {
        let (runways, ring) = (self.runways(), self.ring());
        let mut cleared = Vec::new();
        for aircraft in self.traffic.iter_mut().filter(|it| !it.cleared) {
            let runway = runways[aircraft.runway];
            if distance(aircraft.at, runway.fix()) >= ring {
                aircraft.away = true;
            } else if aircraft.away {
                aircraft.clean = (aircraft.heading - runway.heading).abs() < 1.0;
                aircraft.route = vec![runway.fix(), runway.threshold];
                aircraft.cleared = true;
                aircraft.away = false;
                cleared.push((aircraft.id, aircraft.clean, runway));
            }
        }
        for (id, clean, runway) in cleared {
            self.say(format!("{id} CLEARED RWY {}", runway.name), runway.tone);
            if clean {
                self.stats.clean += 1;
                self.charge(0.2);
                self.popup("CLEAN X2".into(), Tone::Paper, runway.fix());
                self.events.push(Event::Clean);
            } else {
                self.events.push(Event::Cleared);
            }
            // The next order is meant for another one.
            if self.selected == Some(id) {
                self.selected = None;
            }
        }
    }

    /// The pairs that are too close to each other.
    pub fn conflicts(&self) -> Vec<(&Aircraft, &Aircraft)> {
        let mut pairs = Vec::new();
        for (index, a) in self.traffic.iter().enumerate() {
            for b in &self.traffic[index + 1..] {
                if distance(a.at, b.at) < SEPARATION {
                    pairs.push((a, b));
                }
            }
        }
        pairs
    }

    /// Parcels come, wait, and are caught.
    fn supply(&mut self, dt: f64) {
        self.parcel_in -= dt;
        if self.parcel_in <= 0.0 {
            let mut every = PARCEL_EVERY;
            for often in [
                self.has(Card::SupplyLine),
                self.forecast == Forecast::SupplyDay,
            ] {
                every *= if often { 0.5 } else { 1.0 };
            }
            self.parcel_in = every * (0.8 + self.rng.f64() * 0.4);
            let mut anywhere = || self.rng.f64() * 88.0 - 44.0;
            let at = Point::new(anywhere(), anywhere());
            let what = match self.rng.u8(..11) {
                0..3 => Supply::Fuel,
                3..5 => Supply::Boost,
                5..7 => Supply::Focus,
                7..9 if self.shields < MOST_SHIELDS => Supply::Shield,
                _ => Supply::Cash,
            };
            let left = PARCEL_LIFE;
            self.parcels.push(Parcel { at, what, left });
        }
        for parcel in &mut self.parcels {
            parcel.left -= dt;
        }
        self.parcels.retain(|it| it.left > 0.0);
        let (reach, traffic) = (self.grasp(), &self.traffic);
        let caught = |it: &mut Parcel| traffic.iter().any(|by| distance(by.at, it.at) < reach);
        let caught: Vec<Parcel> = self.parcels.extract_if(.., caught).collect();
        for Parcel { at, what, .. } in caught {
            self.stats.parcels += 1;
            self.events.push(Event::Picked);
            self.burst(at, what.tone(), 16, 14.0);
            self.shock(at, 0.25);
            let mut text = what.name().to_string();
            match what {
                Supply::Fuel => {
                    text = "FUEL FOR ALL".into();
                    for aircraft in &mut self.traffic {
                        aircraft.fuel = aircraft.fuel.max(0.0) + 20.0;
                    }
                }
                Supply::Cash => {
                    let points = 150.0 * f64::from(self.multiplier);
                    self.deliver(at, points, Tone::Green);
                }
                Supply::Shield => self.shield(),
                Supply::Boost => self.raise(2),
                Supply::Focus => self.focus = 1.0,
            }
            if self.combo(Combo::BlackMarket) && what != Supply::Cash {
                self.deliver(at, 150.0 * f64::from(self.multiplier), Tone::Green);
            }
            self.popup(text, what.tone(), at);
        }
    }

    /// The intruder comes, hunts, takes someone, or is rammed by a jet.
    fn haunt(&mut self, dt: f64) {
        self.intruder_in -= dt;
        if self.intruders.is_empty() && self.intruder_in <= 0.0 && self.left > 15.0 {
            self.intruder_in = if self.is_haunted() {
                20.0 + self.rng.f64() * 10.0
            } else {
                f64::MAX
            };
            // From a corner, where nobody arrives.
            let mut corner = || if self.rng.bool() { 58.0 } else { -58.0 };
            let at = Point::new(corner(), corner());
            self.intruders.push(Intruder { at, age: 0.0 });
            self.roll_jet();
            self.say("INTRUDER / RAM IT WITH A JET".into(), Tone::Red);
            self.banner = Some(("INTRUDER".into(), Tone::Red, 0.0));
            self.events.push(Event::Intruder);
        }
        for intruder in std::mem::take(&mut self.intruders) {
            if let Some(intruder) = self.hunt(intruder, dt) {
                self.intruders.push(intruder);
            }
        }
    }

    /// Move one intruder. Nothing is left of it when it is over.
    fn hunt(&mut self, mut intruder: Intruder, dt: f64) -> Option<Intruder> {
        intruder.age += dt;
        let near = |a: &&Aircraft, b: &&Aircraft| {
            distance(a.at, intruder.at).total_cmp(&distance(b.at, intruder.at))
        };
        let prey = self
            .traffic
            .iter()
            .filter(|it| !it.cleared && !matches!(it.class, Class::Jet | Class::Giant))
            .min_by(near)
            .map(|it| (it.id, it.at));
        let to = prey.map_or(Point::new(0.0, 0.0), |(_, at)| at);
        if distance(to, intruder.at) > 1.0 {
            intruder.at = ahead(intruder.at, bearing(intruder.at, to), HUNT * dt);
        }
        let at = intruder.at;
        let rammed = |it: &Aircraft| it.class == Class::Jet && distance(it.at, at) < REACH;
        if self.traffic.iter().any(rammed) {
            self.stats.intruders += 1;
            self.deliver(at, BOUNTY * f64::from(self.multiplier), Tone::Pink);
            self.raise(1);
            self.charge(1.0);
            self.say("INTRUDER DOWN".into(), Tone::Green);
            self.popup("INTRUDER DOWN".into(), Tone::Green, at);
            self.burst(at, Tone::Pink, 50, 30.0);
            self.burst(at, Tone::Green, 30, 20.0);
            self.shock(at, 0.9);
            self.events.push(Event::ShotDown);
        } else if let Some((id, there)) = prey
            && distance(there, at) < REACH * 0.8
        {
            if self.block(at) {
                return None;
            }
            self.traffic.retain(|it| it.id != id);
            self.incident(at, format!("{id} WAS TAKEN"));
        } else if intruder.age > VISIT {
            self.say("THE INTRUDER LEFT".into(), Tone::Paper);
        } else {
            return Some(intruder);
        }
        None
    }

    /// Make the next arrival a jet.
    fn roll_jet(&mut self) {
        let jets = |it: &Aircraft| !it.cleared && it.class == Class::Jet;
        if self.traffic.iter().any(jets) {
            return;
        }
        if let Some(next) = &mut self.next {
            next.class = Class::Jet;
            self.next_in = self.next_in.min(3.0);
        }
    }

    /// Use a shield up, if there is one.
    fn block(&mut self, at: Point) -> bool {
        if self.shields == 0 {
            return false;
        }
        self.shields -= 1;
        self.popup("SHIELDED".into(), Tone::Blue, at);
        self.say("A SHIELD TOOK IT".into(), Tone::Blue);
        self.burst(at, Tone::Blue, 30, 20.0);
        self.shock(at, 0.6);
        self.events.push(Event::Shielded);
        if self.combo(Combo::BumperCars) {
            self.deliver(at, 500.0 * f64::from(self.multiplier), Tone::Blue);
        }
        true
    }

    fn collide(&mut self, dt: f64) {
        let reach = self.collision();
        let crash = self
            .conflicts()
            .into_iter()
            .filter(|(a, b)| !self.shielded.contains(&(a.id, b.id)))
            .find(|(a, b)| distance(a.at, b.at) < reach)
            .map(|(a, b)| (a.id, b.id, a.at));
        if let Some((a, b, at)) = crash {
            if self.block(at) {
                self.shielded.insert((a, b));
                return;
            }
            self.traffic.retain(|it| it.id != a && it.id != b);
            self.close.clear();
            self.incident(at, format!("{a} AND {b} COLLIDED"));
            return;
        }
        let now: HashSet<(u8, u8)> = self
            .conflicts()
            .into_iter()
            .map(|(a, b)| (a.id, b.id))
            .collect();
        self.shielded.retain(|pair| now.contains(pair));
        // Nerves pay: a pair that got close and came apart, once each.
        let apart: Vec<_> = self.close.difference(&now).copied().collect();
        for pair in apart {
            let place = self.traffic.iter().find(|it| it.id == pair.0);
            let of = |class| {
                let mut pair = self
                    .traffic
                    .iter()
                    .filter(|it| pair.0 == it.id || pair.1 == it.id);
                pair.any(|it| it.class == class)
            };
            // Nobody gets paid for scaring Air Force One.
            let (jet, giant) = (of(Class::Jet), of(Class::Giant));
            if let Some(at) = place.map(|it| it.at)
                && !giant
                && self.paid.insert(pair)
            {
                let nerve = if self.has(Card::Daredevil) { 3.0 } else { 1.0 };
                let points = SHAVE * nerve * f64::from(self.multiplier);
                self.deliver(at, points, Tone::Pink);
                self.charge(0.15);
                self.stats.shaves += 1;
                if self.combo(Combo::BumperCars) && self.stats.shaves.is_multiple_of(3) {
                    self.shield();
                }
                if self.combo(Combo::TopGun) && jet {
                    self.raise(1);
                }
                self.popup("CLOSE".into(), Tone::Pink, at);
                self.events.push(Event::Shaved);
            }
        }
        self.beep -= dt;
        if !now.is_empty() && self.beep <= 0.0 {
            self.beep = 0.5;
            self.events.push(Event::Conflict);
        }
        self.close = now;
    }

    fn land(&mut self) {
        let down = |it: &Aircraft| it.cleared && it.route.is_empty();
        let landed: Vec<Aircraft> = self.traffic.extract_if(.., |it| down(it)).collect();
        for aircraft in landed {
            let heavy = aircraft.class == Class::Heavy;
            let mut points = aircraft.class.points() * f64::from(self.multiplier);
            if heavy && self.has(Card::HeavyDuty) {
                points *= 2.0;
            }
            if aircraft.class == Class::Jet && self.has(Card::Ace) {
                points *= 2.0;
            }
            if aircraft.kind != Kind::Normal {
                points *= 3.0;
            }
            if aircraft.kind == Kind::Mayday && self.combo(Combo::RescueTeam) {
                points *= 2.0;
            }
            if self.focusing && self.combo(Combo::FlowState) {
                points *= 2.0;
            }
            if aircraft.clean {
                points *= if self.has(Card::CleanHands) { 3.0 } else { 2.0 };
            }
            self.chain += if self.combo(Combo::Conveyor) { 2 } else { 1 };
            self.chain_left = self.chain_window();
            self.stats.chain = self.stats.chain.max(self.chain);
            points = (points * self.chain_factor() * self.forecast.pay()).round();
            self.charge(0.06);
            self.stats.landed += 1;
            self.stats.heavies += u32::from(heavy);
            self.stats.jets += u32::from(aircraft.class == Class::Jet);
            self.stats.vips += u32::from(aircraft.kind == Kind::Vip);
            if aircraft.kind == Kind::Mayday {
                self.stats.saves += 1;
                if self.has(Card::Guardian) {
                    self.strikes = self.strikes.saturating_sub(1);
                }
            }
            self.events.push(Event::Landed(self.multiplier));
            let runway = self.runways()[aircraft.runway];
            self.deliver(runway.end(), points, runway.tone);
            if self.chain > 1 {
                let text = format!("CHAIN {}", self.chain);
                self.popup(text, Tone::Pink, runway.end());
                self.events.push(Event::Chained(self.chain));
            }
            self.shock(runway.threshold, 0.15);
            self.burst(runway.threshold, runway.tone, 12, 9.0);
            self.rollouts.push(Rollout {
                class: aircraft.class,
                runway: aircraft.runway,
                at: runway.threshold,
                heading: runway.heading,
                speed: 9.0,
                age: 0.0,
            });
            let jumbo = heavy && self.combo(Combo::JumboJet);
            self.raise(if self.rushing { 2 } else { 1 } + if jumbo { 2 } else { 0 });
            if aircraft.class == Class::Giant {
                self.beat(runway.end());
            }
        }
    }

    fn starve(&mut self) {
        while let Some(index) = self.traffic.iter().position(|it| it.fuel <= 0.0) {
            let aircraft = self.traffic.remove(index);
            self.incident(aircraft.at, format!("{} OUT OF FUEL", aircraft.id));
        }
    }

    /// A strike, which takes the pot with it.
    fn incident(&mut self, at: Point, text: String) {
        self.strikes += 1;
        self.shift_strikes += 1;
        self.keep_tape(at, &text);
        self.flash = 1.0;
        self.focusing = false;
        self.shock(at, 1.0);
        self.events.push(Event::Crashed);
        self.say(text, Tone::Red);
        self.burst(at, Tone::Red, 40, 26.0);
        self.burst(at, Tone::Paper, 24, 16.0);
        self.burst(at, Tone::Pink, 30, 40.0);
        if self.has(Card::BlackBox) && !self.box_used {
            self.box_used = true;
            self.settle();
            self.popup("BLACK BOX".into(), Tone::Green, at);
        } else {
            let safe = self.pot * f64::from(self.setup.perks.insurance) / 10.0;
            let lost = (self.pot - safe) as u32;
            self.pot = safe;
            self.settle();
            let text = if lost > 0 {
                format!("LOST {lost}")
            } else {
                "STRIKE".into()
            };
            self.popup(text, Tone::Red, at);
        }
        self.multiplier = if self.combo(Combo::GoldenParachute) {
            (self.multiplier / 2).max(1)
        } else {
            1
        };
    }

    fn end_shift(&mut self) {
        self.left = 0.0;
        // What survives the shift is yours.
        self.settle();
        if self.banked < self.quota() {
            self.end("QUOTA MISSED");
            return;
        }
        self.stats.shifts += 1;
        self.focusing = false;
        self.ledger.push(self.shift_strikes);
        if self.route.risk == 2 {
            self.strikes = self.strikes.saturating_sub(1);
        }
        self.picks = self.route.picks();
        self.intruders.clear();
        self.traffic.clear();
        self.events.push(Event::ShiftOver);
        let offers = self.offers();
        self.phase = Phase::Drafting(offers);
    }

    fn end(&mut self, reason: &'static str) {
        self.focusing = false;
        self.phase = Phase::Over(reason);
        self.events.push(Event::Failed);
    }

    fn burst(&mut self, at: Point, tone: Tone, count: usize, speed: f64) {
        for _ in 0..count {
            let way = self.rng.f64() * std::f64::consts::TAU;
            let speed = speed * (0.2 + self.rng.f64());
            self.sparks.push(Spark {
                at,
                velocity: (way.sin() * speed, way.cos() * speed),
                tone,
                age: 0.0,
                life: 0.4 + self.rng.f64() * 0.8,
            });
        }
    }

    fn popup(&mut self, text: String, tone: Tone, at: Point) {
        self.popups.push(Popup {
            text,
            tone,
            at,
            age: 0.0,
        });
    }

    fn say(&mut self, text: String, tone: Tone) {
        self.lines += 1;
        let from = self.log.len().saturating_sub(19);
        self.log.drain(..from);
        self.log.push(Line {
            id: self.lines,
            time: SHIFT - self.left,
            text,
            tone,
        });
    }
}

pub fn distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// From `a` to `b`, in degrees clockwise from north.
fn bearing(a: Point, b: Point) -> f64 {
    (b.x - a.x).atan2(b.y - a.y).to_degrees().rem_euclid(360.0)
}

/// The place some miles from `at`, straight on.
pub fn ahead(at: Point, heading: f64, miles: f64) -> Point {
    let (east, north) = heading.to_radians().sin_cos();
    Point::new(at.x + east * miles, at.y + north * miles)
}

fn inside(point: Point) -> Point {
    let edge = EDGE - 1.0;
    Point::new(point.x.clamp(-edge, edge), point.y.clamp(-edge, edge))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Game {
        let mut game = Game::new(Setup::default(), 7);
        (game.next_in, game.parcel_in, game.intruder_in) = (f64::MAX, f64::MAX, f64::MAX);
        game
    }

    fn put(game: &mut Game, id: u8, at: (f64, f64), to: Direction) {
        game.traffic.push(Aircraft {
            id,
            class: Class::Medium,
            kind: Kind::Normal,
            runway: 0,
            at: Point::new(at.0, at.1),
            heading: to.heading(),
            facing: to.heading(),
            wind: 1.0,
            route: Vec::new(),
            cleared: false,
            clean: false,
            away: true,
            gear: Gear::Cruise,
            fuel: FUEL,
            trail: Vec::new(),
        });
    }

    fn wait(game: &mut Game, seconds: f64) {
        for _ in 0..(seconds * 30.0) as usize {
            game.advance(STEP);
        }
    }

    #[test]
    fn an_aircraft_steered_through_its_ring_lands_and_pays() {
        let mut game = playing();
        put(&mut game, 1, (-30.0, 30.0), Direction::East);
        game.select(1);
        game.steer(Direction::South);
        wait(&mut game, 9.0);
        assert!(game.traffic[0].cleared);
        assert_eq!(game.selected, None, "the next order is for another one");
        wait(&mut game, 6.0);
        let stats = game.stats;
        assert_eq!((stats.landed, stats.clean), (1, 0));
        assert_eq!((game.pot, game.multiplier), (100.0, 2));
        game.bank();
        assert_eq!((game.pot, game.score, game.multiplier), (0.0, 100, 1));
    }

    #[test]
    fn a_clean_approach_and_a_vip_pay_more() {
        let mut game = playing();
        put(&mut game, 1, (-50.0, -14.0), Direction::East);
        game.traffic[0].kind = Kind::Vip;
        wait(&mut game, 12.0);
        assert_eq!((game.stats.clean, game.stats.vips), (1, 1));
        assert_eq!(game.pot, 100.0 * 2.0 * 3.0);
    }

    #[test]
    fn a_turn_breaks_off_an_approach() {
        let mut game = playing();
        put(&mut game, 1, (-30.0, 0.0), Direction::South);
        wait(&mut game, 2.5);
        assert!(game.traffic[0].cleared);
        game.select(1);
        game.steer(Direction::West);
        wait(&mut game, 0.2);
        assert!(!game.traffic[0].cleared);
    }

    #[test]
    fn orders_along_the_way_change_the_speed() {
        let mut game = playing();
        put(&mut game, 1, (0.0, 0.0), Direction::East);
        game.select(1);
        let mut press = |to| {
            game.steer(to);
            (game.traffic[0].gear, game.traffic[0].heading)
        };
        assert_eq!(press(Direction::East), (Gear::Fast, 90.0));
        assert_eq!(press(Direction::West), (Gear::Cruise, 90.0));
        assert_eq!(press(Direction::West), (Gear::Slow, 90.0));
        assert_eq!(press(Direction::North), (Gear::Slow, 0.0));
    }

    #[test]
    fn no_order_reaches_into_a_storm() {
        let mut game = playing();
        put(&mut game, 1, (0.0, 0.0), Direction::East);
        game.storms.push(Storm {
            at: Point::new(0.0, 0.0),
            radius: 10.0,
            drift: (0.0, 0.0),
        });
        game.select(1);
        game.steer(Direction::North);
        assert_eq!(game.traffic[0].heading, 90.0);
        game.storms.clear();
        game.steer(Direction::North);
        assert_eq!(game.traffic[0].heading, 0.0);
    }

    #[test]
    fn there_are_never_more_aircraft_than_keys() {
        let mut game = playing();
        for _ in 0..40 {
            game.cooldown = 0.0;
            game.call();
        }
        let ids: HashSet<u8> = game.traffic.iter().map(|it| it.id).collect();
        assert_eq!((ids.len(), game.traffic.len()), (9, 9));
    }

    #[test]
    fn a_collision_takes_the_pot_but_for_what_is_insured() {
        for (insurance, safe) in [(0, 0), (2, 180)] {
            let mut game = playing();
            game.setup.perks.insurance = insurance;
            put(&mut game, 1, (-10.0, 0.0), Direction::East);
            put(&mut game, 2, (10.0, 0.0), Direction::West);
            (game.pot, game.multiplier) = (900.0, 5);
            wait(&mut game, 4.0);
            assert_eq!((game.pot, game.score), (0.0, safe));
            assert_eq!((game.multiplier, game.strikes), (1, 1));
            assert!(game.traffic.is_empty());
        }
    }

    #[test]
    fn the_black_box_saves_one_pot_a_shift() {
        let mut game = playing();
        game.cards.push(Card::BlackBox);
        game.pot = 900.0;
        game.incident(Point::new(0.0, 0.0), String::new());
        assert_eq!((game.pot, game.score), (0.0, 900));
        game.pot = 500.0;
        game.incident(Point::new(0.0, 0.0), String::new());
        assert_eq!((game.pot, game.score), (0.0, 900));
    }

    #[test]
    fn a_close_shave_pays_once() {
        let mut game = playing();
        put(&mut game, 1, (-10.0, 0.0), Direction::East);
        put(&mut game, 2, (10.0, 6.0), Direction::West);
        wait(&mut game, 5.0);
        assert_eq!((game.pot, game.strikes, game.stats.shaves), (SHAVE, 0, 1));
    }

    #[test]
    fn a_run_never_runs_out_of_cards() {
        let mut game = playing();
        for _ in 0..30 {
            game.pot = f64::from(game.quota());
            game.end_shift();
            assert!(matches!(&game.phase, Phase::Drafting(offers) if !offers.is_empty()));
            game.choose(0);
            game.set_out(0);
            assert!(game.is_playing());
        }
    }

    #[test]
    fn a_risky_route_asks_for_more_and_pays_in_cards() {
        let mut game = playing();
        game.end_shift();
        game.phase = Phase::Routing(game.routes());
        game.shift = 1;
        game.set_out(2);
        assert_eq!((game.shift, game.quota()), (2, 3000));
        assert_ne!(game.forecast, Forecast::Clear);
        (game.strikes, game.pot) = (2, 3000.0);
        game.end_shift();
        assert_eq!((game.strikes, game.picks), (1, 2));
        game.choose(0);
        assert!(matches!(game.phase, Phase::Drafting(_)));
        game.choose(0);
        assert!(matches!(game.phase, Phase::Routing(_)));
        assert_eq!(game.cards.len(), 2);
    }

    #[test]
    fn two_cards_make_a_combo() {
        let mut game = playing();
        game.cards = vec![Card::HeavyDuty];
        assert_eq!(game.completes(Card::ReserveTanks), Some(Combo::JumboJet));
        assert!(!game.combo(Combo::JumboJet));
        game.phase = Phase::Drafting(vec![Card::ReserveTanks]);
        game.choose(0);
        assert_eq!(game.fresh, [Combo::JumboJet]);
        assert!(game.combo(Combo::JumboJet));
    }

    #[test]
    fn landings_in_a_row_make_a_chain() {
        let mut game = playing();
        put(&mut game, 1, (-30.0, 0.0), Direction::South);
        put(&mut game, 2, (-30.0, 18.0), Direction::South);
        put(&mut game, 3, (-30.0, 60.0), Direction::South);
        wait(&mut game, 12.0);
        // 100, and then 100 x2 with a quarter more.
        assert_eq!((game.stats.landed, game.chain, game.pot), (2, 2, 350.0));
        wait(&mut game, 10.0);
        assert_eq!((game.stats.landed, game.chain, game.pot), (3, 1, 650.0));
        assert_eq!(game.stats.chain, 2);
    }

    #[test]
    fn focus_slows_time_until_it_runs_out() {
        let mut game = playing();
        (game.focus, game.left) = (0.5, 50.0);
        game.toggle_focus();
        wait(&mut game, 1.0);
        assert!((game.left - (50.0 - SLOW)).abs() < 1e-6 && game.focusing);
        wait(&mut game, 1.5);
        assert!(!game.focusing && game.focus == 0.0);
        game.toggle_focus();
        assert!(!game.focusing, "it needs a charge");
    }

    #[test]
    fn parcels_help_whoever_flies_through() {
        let mut game = playing();
        put(&mut game, 1, (0.0, 0.0), Direction::East);
        let mut drop = |what| {
            let at = game.traffic[0].at;
            let left = PARCEL_LIFE;
            game.parcels.push(Parcel { at, what, left });
            game.advance(STEP);
            assert!(game.parcels.is_empty());
        };
        for what in [Supply::Shield, Supply::Boost, Supply::Cash, Supply::Fuel] {
            drop(what);
        }
        assert_eq!((game.shields, game.multiplier), (1, 3));
        assert_eq!((game.pot, game.stats.parcels), (450.0, 4));
        assert!(game.traffic[0].fuel > FUEL);
    }

    #[test]
    fn a_shield_takes_one_collision() {
        let mut game = playing();
        game.shields = 1;
        put(&mut game, 1, (-10.0, 0.0), Direction::East);
        put(&mut game, 2, (10.0, 0.0), Direction::West);
        wait(&mut game, 4.0);
        assert_eq!((game.strikes, game.shields, game.traffic.len()), (0, 0, 2));
    }

    #[test]
    fn a_jet_rams_the_intruder_that_takes_the_others() {
        for (class, strikes, downed) in [(Class::Jet, 0, 1), (Class::Heavy, 1, 0)] {
            let mut game = playing();
            put(&mut game, 1, (0.0, 0.0), Direction::East);
            game.traffic[0].class = class;
            let at = Point::new(20.0, 0.0);
            game.intruders.push(Intruder { at, age: 0.0 });
            wait(&mut game, 6.0);
            assert_eq!((game.strikes, game.stats.intruders), (strikes, downed));
            assert!(game.intruders.is_empty());
            assert_eq!(game.pot, 400.0 * f64::from(downed));
        }
    }

    #[test]
    fn the_same_seed_is_the_same_run() {
        let play = || {
            let mut game = Game::new(Setup::default(), 5);
            wait(&mut game, 40.0);
            let places = game.traffic.iter().map(|it| (it.id, it.at.x, it.at.y));
            places.collect::<Vec<_>>()
        };
        assert_eq!(play(), play());
    }

    #[test]
    fn nobody_leaves_the_sector() {
        let mut game = playing();
        put(&mut game, 1, (50.0, 50.0), Direction::East);
        for _ in 0..1200 {
            game.advance(STEP);
            assert!(game.traffic.iter().all(|it| it.at.x.abs() <= EDGE));
        }
    }

    #[test]
    fn a_shift_ends_in_a_choice_or_in_the_end() {
        let mut game = playing();
        // The pot is banked at the end of a shift.
        game.pot = f64::from(game.quota());
        game.left = 0.01;
        game.advance(STEP);
        assert!(matches!(&game.phase, Phase::Drafting(offers) if offers.len() == 3));
        assert_eq!(game.stats.shifts, 1);
        game.choose(0);
        assert!(matches!(&game.phase, Phase::Routing(routes) if routes.len() == 3));
        game.set_out(0);
        assert_eq!((game.shift, game.is_playing()), (2, true));
        game.left = 0.01;
        game.advance(STEP);
        assert_eq!(game.phase, Phase::Over("QUOTA MISSED"));
    }

    #[test]
    fn every_runway_and_ring_is_inside_its_sector() {
        for airport in &AIRPORTS {
            for (index, runway) in airport.runways.iter().enumerate() {
                for place in [runway.fix(), runway.end()] {
                    assert!(
                        place.x.abs() < 56.0 && place.y.abs() < 56.0,
                        "{}",
                        airport.name
                    );
                }
                for other in &airport.runways[index + 1..] {
                    assert!(
                        distance(runway.fix(), other.fix()) > 20.0,
                        "{}",
                        airport.name
                    );
                }
            }
        }
    }
}
