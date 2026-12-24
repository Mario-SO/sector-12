//! What stays between runs: rank, credits, stars, contracts and the hangar.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::airport::{AIRPORTS, stars};
use crate::game::{Card, Game, Perks, Setup, Stats};

/// Names of the ranks, lowest first. The last one goes on.
const RANKS: [&str; 12] = [
    "TRAINEE",
    "RAMP HAND",
    "GROUND",
    "TOWER",
    "DEPARTURE",
    "APPROACH",
    "RADAR",
    "SENIOR",
    "SUPERVISOR",
    "CHIEF",
    "DIRECTOR",
    "LEGEND",
];

/// Something to buy once or a few times, for every run after.
pub struct Part {
    pub name: &'static str,
    pub about: &'static str,
    /// The price of each level.
    pub prices: &'static [u32],
}

pub const PARTS: [Part; 8] = [
    Part {
        name: "BIGGER TANKS",
        about: "Aircraft arrive with 10% more fuel per level",
        prices: &[100, 250, 500],
    },
    Part {
        name: "INSURANCE",
        about: "10% of the pot per level survives a crash",
        prices: &[150, 350, 700],
    },
    Part {
        name: "HEAD START",
        about: "Shifts start one multiplier higher per level",
        prices: &[200, 600],
    },
    Part {
        name: "LONG RADAR",
        about: "Arrivals show up one second earlier per level",
        prices: &[80, 200, 400],
    },
    Part {
        name: "SIGNING BONUS",
        about: "10% more credits per level",
        prices: &[120, 300, 600],
    },
    Part {
        name: "FOURTH CARD",
        about: "One more card to pick from after a shift",
        prices: &[450],
    },
    Part {
        name: "SPARE LIFE",
        about: "A run takes one more strike",
        prices: &[1200],
    },
    Part {
        name: "FOCUS CELL",
        about: "Slow motion lasts 20% longer per level",
        prices: &[120, 280, 550],
    },
];

/// How contrails look: a name and a price.
pub const TRAILS: [(&str, u32); 5] = [
    ("PLAIN TRAIL", 0),
    ("DOTTED TRAIL", 60),
    ("TWIN TRAIL", 150),
    ("EMBER TRAIL", 300),
    ("PRISM TRAIL", 600),
];

/// The phosphor of the screen: a name, a price, and its color with how much of it.
pub const SCREENS: [(&str, u32, [f32; 4]); 4] = [
    ("WHITE PHOSPHOR", 0, [1.0, 1.0, 1.0, 0.0]),
    ("AMBER GLASS", 120, [1.0, 0.66, 0.22, 0.9]),
    ("GREEN RADAR", 250, [0.35, 1.0, 0.5, 0.9]),
    ("VAPOR", 500, [0.85, 0.5, 1.0, 0.85]),
];

/// What the monitor is made of: a name, a price, and its color with how far you can look into it.
pub const CASINGS: [(&str, u32, [f32; 4]); 4] = [
    ("GRAPHITE", 0, [0.118, 0.119, 0.131, 0.0]),
    ("OFFICE BEIGE", 150, [0.74, 0.69, 0.57, 0.0]),
    ("ARMY GREEN", 250, [0.25, 0.29, 0.17, 0.0]),
    ("CLEAR PLASTIC", 400, [0.20, 0.27, 0.31, 1.0]),
];

/// Pay for something once. Says whether it is owned now.
fn own(owned: &mut Vec<usize>, credits: &mut u32, index: usize, price: u32) -> bool {
    if owned.contains(&index) {
        return true;
    }
    if price > *credits {
        return false;
    }
    *credits -= price;
    owned.push(index);
    true
}

/// How much the screen does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effects {
    #[default]
    Full,
    /// Without what bends, flashes or tears.
    Soft,
    Off,
}

impl Effects {
    pub fn next(self) -> Self {
        match self {
            Self::Full => Self::Soft,
            Self::Soft => Self::Off,
            Self::Off => Self::Full,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "FULL",
            Self::Soft => "SOFT",
            Self::Off => "OFF",
        }
    }
}

/// Days since 1970, which is what a daily run goes by.
pub fn today() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs() / 86_400)
}

/// A day since 1970 as year, month and day.
fn date(day: u64) -> String {
    let (mut year, mut left) = (1970, day);
    let leap =
        |year: u64| year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    while left >= 365 + u64::from(leap(year)) {
        left -= 365 + u64::from(leap(year));
        year += 1;
    }
    let february = 28 + u64::from(leap(year));
    let mut month = 1;
    for days in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if left < days {
            break;
        }
        left -= days;
        month += 1;
    }
    format!("{year}-{month:02}-{:02}", left + 1)
}

/// A run in a few lines, to send to someone. A square is a shift: clean, with strikes, or the last.
pub fn summary(game: &Game, day: u64) -> String {
    let mut squares: String = game
        .ledger
        .iter()
        .map(|&strikes| if strikes == 0 { '🟩' } else { '🟨' })
        .collect();
    squares.push('🟥');
    let stats = &game.stats;
    format!(
        "SECTOR 12 / DAILY {}\n{} / {} POINTS\n{squares}\nSHIFT {} / {} LANDED / CHAIN {} / TOP X{}",
        date(day),
        game.airport().name,
        game.score,
        game.shift,
        stats.landed,
        stats.chain,
        stats.multiplier.max(1),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    Land,
    Heavies,
    Jets,
    Clean,
    Shaves,
    Saves,
    Vips,
    Calls,
    Shifts,
    Bank,
    Multiplier,
    Score,
    Chain,
    Parcels,
    Intruders,
    Bosses,
}

impl Goal {
    /// Every goal, with its first target.
    const ALL: [(Self, u32); 16] = [
        (Self::Land, 20),
        (Self::Clean, 6),
        (Self::Bank, 1000),
        (Self::Parcels, 8),
        (Self::Chain, 4),
        (Self::Heavies, 8),
        (Self::Jets, 8),
        (Self::Shaves, 8),
        (Self::Calls, 10),
        (Self::Multiplier, 6),
        (Self::Vips, 3),
        (Self::Shifts, 3),
        (Self::Score, 3000),
        (Self::Saves, 2),
        (Self::Intruders, 1),
        (Self::Bosses, 1),
    ];

    /// Whether it takes one good run, and does not add up over many.
    pub fn at_once(self) -> bool {
        matches!(
            self,
            Self::Bank | Self::Multiplier | Self::Score | Self::Chain
        )
    }

    fn count(self, stats: &Stats, score: u32) -> u32 {
        match self {
            Self::Land => stats.landed,
            Self::Heavies => stats.heavies,
            Self::Jets => stats.jets,
            Self::Clean => stats.clean,
            Self::Shaves => stats.shaves,
            Self::Saves => stats.saves,
            Self::Vips => stats.vips,
            Self::Calls => stats.calls,
            Self::Shifts => stats.shifts,
            Self::Bank => stats.bank,
            Self::Multiplier => stats.multiplier,
            Self::Score => score,
            Self::Chain => stats.chain,
            Self::Parcels => stats.parcels,
            Self::Intruders => stats.intruders,
            Self::Bosses => stats.bosses,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contract {
    pub goal: Goal,
    pub target: u32,
    pub done: u32,
    pub reward: u32,
}

impl Contract {
    pub fn text(&self) -> String {
        let count = self.target;
        match self.goal {
            Goal::Land => format!("LAND {count}"),
            Goal::Heavies => format!("LAND {count} HVY"),
            Goal::Jets => format!("LAND {count} JETS"),
            Goal::Clean => format!("{count} CLEAN APPROACHES"),
            Goal::Shaves => format!("{count} CLOSE SHAVES"),
            Goal::Saves => format!("SAVE {count} MAYDAYS"),
            Goal::Vips => format!("LAND {count} VIPS"),
            Goal::Calls => format!("CALL {count} EARLY"),
            Goal::Shifts => format!("CLEAR {count} SHIFTS"),
            Goal::Bank => format!("BANK {count} AT ONCE"),
            Goal::Multiplier => format!("REACH X{count}"),
            Goal::Score => format!("SCORE {count} IN A RUN"),
            Goal::Chain => format!("CHAIN {count} LANDINGS"),
            Goal::Parcels => format!("CATCH {count} PARCELS"),
            Goal::Intruders if count == 1 => "RAM AN INTRUDER".into(),
            Goal::Bosses if count == 1 => "BEAT A BOSS".into(),
            Goal::Bosses => format!("BEAT {count} BOSSES"),
            Goal::Intruders => format!("RAM {count} INTRUDERS"),
        }
    }

    /// How far it is with what `game` adds.
    pub fn progress(&self, game: Option<&Game>) -> u32 {
        let now = game.map_or(0, |game| self.goal.count(&game.stats, game.score));
        if self.goal.at_once() {
            self.done.max(now).min(self.target)
        } else {
            (self.done + now).min(self.target)
        }
    }

    pub fn is_met(&self, game: Option<&Game>) -> bool {
        self.progress(game) >= self.target
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub best: u32,
    /// The most shifts cleared in one run.
    pub cleared: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Career {
    pub xp: u32,
    pub credits: u32,
    /// The levels of [`PARTS`].
    parts: Vec<u32>,
    /// Which of [`TRAILS`] are owned, and the one in use.
    trails: Vec<usize>,
    pub trail: usize,
    /// One for each of [`AIRPORTS`].
    records: Vec<Record>,
    pub airport: usize,
    pub contracts: Vec<Contract>,
    pub fulfilled: u32,
    pub runs: u32,
    pub landed: u32,
    /// The scores of the last runs, oldest first.
    pub scores: Vec<u32>,
    pub muted: bool,
    pub no_music: bool,
    pub effects: Effects,
    /// Which of [`SCREENS`] are owned, and the one in use.
    screens: Vec<usize>,
    pub screen: usize,
    /// The same for [`CASINGS`].
    casings: Vec<usize>,
    pub casing: usize,
    daily: Daily,
}

impl Default for Career {
    fn default() -> Self {
        let mut career = Self {
            xp: 0,
            credits: 0,
            parts: Vec::new(),
            trails: vec![0],
            trail: 0,
            records: Vec::new(),
            airport: 0,
            contracts: Vec::new(),
            fulfilled: 0,
            runs: 0,
            landed: 0,
            scores: Vec::new(),
            muted: false,
            no_music: false,
            effects: Effects::Full,
            screens: vec![0],
            screen: 0,
            casings: vec![0],
            casing: 0,
            daily: Daily::default(),
        };
        career.sign();
        career
    }
}

/// How the daily run went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Daily {
    pub day: u64,
    pub best: u32,
}

/// What a run changed.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub reason: &'static str,
    pub score: u32,
    /// The best score here before.
    pub best: u32,
    pub xp: u32,
    /// The rank before.
    pub rank: u32,
    /// How full the bar of the rank was, from 0 to 1.
    pub filled: f64,
    pub credits: u32,
    /// What there is to be happy about: contracts, stars, cards and airports.
    pub news: Vec<String>,
}

impl Career {
    /// The highest rank for this experience. The first is 1.
    pub fn rank(&self) -> u32 {
        (1..)
            .take_while(|&rank| Self::needs(rank) <= self.xp)
            .count() as u32
    }

    /// The experience that a rank takes.
    fn needs(rank: u32) -> u32 {
        (150.0 * f64::from(rank - 1).powf(1.6)).round() as u32
    }

    pub fn title(&self) -> &'static str {
        RANKS[(self.rank() as usize - 1).min(RANKS.len() - 1)]
    }

    /// How far it is to the next rank, from 0 to 1.
    pub fn filled(&self) -> f64 {
        let (from, to) = (Self::needs(self.rank()), Self::needs(self.rank() + 1));
        f64::from(self.xp - from) / f64::from(to - from)
    }

    pub fn missing(&self) -> u32 {
        Self::needs(self.rank() + 1) - self.xp
    }

    pub fn record(&self, airport: usize) -> Record {
        self.records.get(airport).copied().unwrap_or_default()
    }

    pub fn stars(&self) -> u32 {
        self.records.iter().map(|it| stars(it.cleared)).sum()
    }

    pub fn is_open(&self, airport: usize) -> bool {
        self.stars() >= AIRPORTS[airport].stars
    }

    pub fn best(&self) -> u32 {
        self.records.iter().map(|it| it.best).max().unwrap_or(0)
    }

    pub fn level(&self, part: usize) -> u32 {
        self.parts.get(part).copied().unwrap_or(0)
    }

    /// The price of the next level, unless there is none.
    pub fn price(&self, part: usize) -> Option<u32> {
        let prices = PARTS[part].prices;
        prices.get(self.level(part) as usize).copied()
    }

    /// Buy the next level. Says whether that worked.
    pub fn buy(&mut self, part: usize) -> bool {
        let Some(price) = self.price(part).filter(|price| *price <= self.credits) else {
            return false;
        };
        self.credits -= price;
        self.parts.resize(PARTS.len(), 0);
        self.parts[part] += 1;
        true
    }

    pub fn owns_trail(&self, trail: usize) -> bool {
        self.trails.contains(&trail)
    }

    /// Use a trail, and buy it first if need be. Says whether that worked.
    pub fn use_trail(&mut self, trail: usize) -> bool {
        let owned = own(&mut self.trails, &mut self.credits, trail, TRAILS[trail].1);
        if owned {
            self.trail = trail;
        }
        owned
    }

    pub fn owns_screen(&self, screen: usize) -> bool {
        self.screens.contains(&screen)
    }

    /// The same for a screen.
    pub fn use_screen(&mut self, screen: usize) -> bool {
        let price = SCREENS[screen].1;
        let owned = own(&mut self.screens, &mut self.credits, screen, price);
        if owned {
            self.screen = screen;
        }
        owned
    }

    pub fn owns_casing(&self, casing: usize) -> bool {
        self.casings.contains(&casing)
    }

    /// The same for a casing.
    pub fn use_casing(&mut self, casing: usize) -> bool {
        let price = CASINGS[casing].1;
        let owned = own(&mut self.casings, &mut self.credits, casing, price);
        if owned {
            self.casing = casing;
        }
        owned
    }

    /// The best score in the daily run of this day.
    pub fn daily_best(&self, day: u64) -> u32 {
        if self.daily.day == day {
            self.daily.best
        } else {
            0
        }
    }

    /// The best score that a run is up against.
    pub fn best_for(&self, setup: &Setup) -> u32 {
        if setup.daily {
            self.daily_best(today())
        } else {
            self.record(setup.airport).best
        }
    }

    /// The same for everyone on a day: an airport and two cards, and nothing from the hangar.
    pub fn daily_setup(day: u64) -> Setup {
        let mut rng = fastrand::Rng::with_seed(day);
        let mut hand: Vec<Card> = Card::ALL.to_vec();
        hand.retain(|card| *card != Card::ReliefCrew);
        rng.shuffle(&mut hand);
        hand.truncate(2);
        Setup {
            airport: rng.usize(..AIRPORTS.len()),
            cards: Card::ALL.len(),
            hand,
            daily: true,
            ..Setup::default()
        }
    }

    /// What the next run starts with.
    pub fn setup(&self) -> Setup {
        let [tanks, insurance, head_start, radar, _, draft, spare, focus] =
            std::array::from_fn(|part| self.level(part));
        Setup {
            airport: self.airport,
            perks: Perks {
                tanks,
                insurance,
                head_start,
                radar,
                spare,
                draft,
                focus,
            },
            cards: Card::unlocked(self.rank()),
            ..Setup::default()
        }
    }

    /// Fill up to three contracts, each with another goal.
    fn sign(&mut self) {
        let mut next = self.fulfilled as usize + self.contracts.len();
        while self.contracts.len() < 3 {
            let (goal, base) = Goal::ALL[next % Goal::ALL.len()];
            next += 1;
            if self.contracts.iter().any(|it| it.goal == goal) {
                continue;
            }
            // Each time around, they ask for more, and pay more.
            let tier = self.fulfilled / 4;
            let target = match goal {
                Goal::Multiplier | Goal::Chain => (base + tier).min(9),
                Goal::Bank | Goal::Score => base * (2 + tier) / 2,
                _ => base + base * tier / 3,
            };
            self.contracts.push(Contract {
                goal,
                target,
                done: 0,
                reward: 60 + 25 * tier,
            });
        }
    }

    /// Add a run that ended.
    pub fn finish(&mut self, game: &Game, reason: &'static str) -> Report {
        let airport = game.setup.airport;
        let (rank, stars_before) = (self.rank(), self.stars());
        let mut report = Report {
            reason,
            score: game.score,
            best: self.best_for(&game.setup),
            xp: game.score / 10 + game.stats.landed * 3,
            rank,
            filled: self.filled(),
            ..Report::default()
        };
        let bonus = 1.0 + f64::from(self.level(4)) / 10.0;
        let pay = f64::from(game.score) / 20.0 * game.airport().pay * bonus;
        report.credits = pay.round() as u32;

        let (met, open): (Vec<_>, Vec<_>) = self
            .contracts
            .drain(..)
            .partition(|contract| contract.is_met(Some(game)));
        for contract in met {
            self.fulfilled += 1;
            report.credits += contract.reward;
            let (text, reward) = (contract.text(), contract.reward);
            report.news.push(format!("CONTRACT: {text} / +{reward} CR"));
        }
        self.contracts = open;
        for contract in &mut self.contracts {
            contract.done = contract.progress(Some(game));
        }
        self.sign();

        if game.setup.daily {
            let day = today();
            let best = self.daily_best(day).max(game.score);
            self.daily = Daily { day, best };
        } else {
            self.records.resize(AIRPORTS.len(), Record::default());
            let record = &mut self.records[airport];
            record.best = record.best.max(game.score);
            record.cleared = record.cleared.max(game.stats.shifts);
        }
        let stars_now = self.stars();
        if stars_now > stars_before {
            let more = stars_now - stars_before;
            report.news.push(format!(
                "{more} NEW {} AT {}",
                if more == 1 { "STAR" } else { "STARS" },
                game.airport().name
            ));
        }
        for airport in &AIRPORTS {
            if (stars_before + 1..=stars_now).contains(&airport.stars) {
                report.news.push(format!("NEW AIRPORT: {}", airport.name));
            }
        }

        self.xp += report.xp;
        self.credits += report.credits;
        self.runs += 1;
        self.landed += game.stats.landed;
        let from = self.scores.len().saturating_sub(23);
        self.scores.drain(..from);
        self.scores.push(game.score);
        if self.rank() > rank {
            report.news.push(format!("PROMOTED TO {}", self.title()));
        }
        for card in &Card::ALL[Card::unlocked(rank)..Card::unlocked(self.rank())] {
            report.news.push(format!("NEW CARD: {}", card.name()));
        }
        report
    }

    pub fn path() -> Option<PathBuf> {
        Some(std::env::home_dir()?.join(".sector-12.json"))
    }

    /// Read a career. One that cannot be read is put aside, and not overwritten.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(mut career) => {
                career.airport = career.airport.min(AIRPORTS.len() - 1);
                career.trail = career.trail.min(TRAILS.len() - 1);
                career.screen = career.screen.min(SCREENS.len() - 1);
                career.casing = career.casing.min(CASINGS.len() - 1);
                career.sign();
                career
            }
            Err(error) => {
                eprintln!("Could not read the career, starting a new one: {error}");
                std::fs::rename(path, path.with_extension("broken.json")).ok();
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        // A crash halfway leaves the old file whole.
        let draft = path.with_extension("json.new");
        std::fs::write(&draft, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(draft, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(score: u32, stats: Stats) -> Game {
        let mut game = Game::new(Setup::default(), 1);
        (game.score, game.stats) = (score, stats);
        game
    }

    #[test]
    fn a_good_run_pays_promotes_and_opens_things() {
        let mut career = Career::default();
        assert_eq!((career.rank(), career.is_open(1)), (1, false));
        let stats = Stats {
            landed: 25,
            shifts: 3,
            bank: 1200,
            ..Stats::default()
        };
        let report = career.finish(&run(5000, stats), "STRUCK OUT");
        // Two contracts, 20 landings and 1000 at once, pay 60 each.
        assert_eq!((report.credits, career.fulfilled), (250 + 120, 2));
        assert_eq!((career.stars(), career.is_open(1)), (2, true));
        assert!(career.rank() > 1);
        assert_eq!(career.contracts.len(), 3);
        let news = report.news.join("\n");
        for part in ["CONTRACT", "STARS", "CAPE THUNDER", "PROMOTED", "NEW CARD"] {
            assert!(news.contains(part), "{part} in {news}");
        }
    }

    #[test]
    fn contracts_add_up_over_runs() {
        let mut career = Career::default();
        let stats = Stats {
            landed: 12,
            bank: 700,
            ..Stats::default()
        };
        career.finish(&run(0, stats), "");
        let done = |career: &Career, goal| {
            let mut contracts = career.contracts.iter();
            contracts.find(|it| it.goal == goal).map(|it| it.done)
        };
        assert_eq!(done(&career, Goal::Land), Some(12));
        assert_eq!(done(&career, Goal::Bank), Some(700), "the best counts");
        career.finish(&run(0, stats), "");
        assert_eq!(done(&career, Goal::Land), None, "it is fulfilled");
        assert_eq!(done(&career, Goal::Bank), Some(700));
    }

    #[test]
    fn contracts_never_run_out_or_repeat() {
        let mut career = Career::default();
        for _ in 0..200 {
            career.contracts.remove(0);
            career.fulfilled += 1;
            career.sign();
            let goals: Vec<Goal> = career.contracts.iter().map(|it| it.goal).collect();
            assert_eq!(goals.len(), 3);
            assert!(goals[0] != goals[1] && goals[1] != goals[2] && goals[0] != goals[2]);
        }
    }

    #[test]
    fn the_hangar_takes_credits_and_changes_the_next_run() {
        let mut career = Career::default();
        assert!(!career.buy(0));
        career.credits = 1660;
        assert!(career.buy(0) && career.buy(0) && career.buy(6));
        assert_eq!((career.credits, career.level(0)), (110, 2));
        assert_eq!((career.price(0), career.price(6)), (Some(500), None));
        let perks = career.setup().perks;
        assert_eq!((perks.tanks, perks.spare), (2, 1));
        assert!(career.use_trail(1) && career.use_trail(0) && career.use_trail(1));
        assert_eq!(career.credits, 50, "a trail is paid for once");
    }

    #[test]
    fn a_daily_run_has_a_record_of_its_own() {
        let mut career = Career::default();
        let setup = Career::daily_setup(today());
        assert_eq!(setup.hand, Career::daily_setup(today()).hand);
        assert_eq!(setup.hand.len(), 2);
        let mut game = Game::new(setup, 1);
        assert_eq!(game.cards.len(), 2);
        (game.score, game.stats.shifts) = (4000, 3);
        career.finish(&game, "");
        assert_eq!((career.best(), career.stars()), (0, 0));
        assert_eq!(career.daily_best(today()), 4000);
        assert_eq!(career.daily_best(today() + 1), 0, "tomorrow is another day");
    }

    #[test]
    fn a_daily_run_fits_in_a_message() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(11_016), "2000-02-29");
        assert_eq!(date(20_811), "2026-12-24");
        let mut game = run(4200, Stats::default());
        (game.ledger, game.shift) = (vec![0, 2], 3);
        let text = summary(&game, 20_811);
        assert!(
            text.starts_with("SECTOR 12 / DAILY 2026-12-24\nSALT HARBOR / 4200 POINTS\n🟩🟨🟥\n")
        );
    }

    #[test]
    fn a_career_survives_the_disk() {
        let folder = std::env::temp_dir().join(format!("sector-12-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("career.json");
        let mut career = Career::default();
        career.finish(&run(5000, Stats::default()), "");
        career.save(&path).unwrap();
        let read = Career::load(&path);
        assert_eq!((read.xp, read.credits), (career.xp, career.credits));
        assert_eq!(read.contracts, career.contracts);
        // A file from an older or newer version still reads.
        std::fs::write(&path, r#"{"xp": 40, "hats": 3}"#).unwrap();
        assert_eq!(Career::load(&path).xp, 40);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Career::load(&path).xp, 0);
        assert!(path.with_extension("broken.json").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
