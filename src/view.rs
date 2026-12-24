//! The console: which screen is open, what the keys do, and time. The panels are in the modules.

mod menus;
mod run;

use std::path::PathBuf;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, SharedString, Styled, Subscription, Window, div, px,
};
use totemui::{
    Alert, Binding, Bindings, BlipKind, Channel, Clock, Face, Fps, Globe, GlobeBlip, GlobeOm,
    GlobeRoute, Header, HeaderOm, Label, LogLevel, Panel, PanelTitleStyle, Scope, ScopeBlip,
    ScopeOm, ScopeSweep, Theme, Tone, Treatment, Value,
};

use crate::airport::AIRPORTS;
use crate::career::{CASINGS, Career, Effects, PARTS, Report, SCREENS, TRAILS, summary, today};
use crate::crt::{self, Glass};
use crate::game::{Direction, Event, Game, Phase, Replay};
use crate::map::{Land, color, land, overlay};
use crate::motion::{Frame, Mood, Motion};
use crate::pilot::Pilot;
use crate::sound::{Music, Sound};

/// On a Mac the window is the casing of a monitor: how thick it is, and how much thicker below.
pub const CASING: [f32; 2] = if cfg!(target_os = "macos") {
    [20.0, 16.0]
} else {
    [0.0; 2]
};
/// How large the game is inside of that. In a larger window everything grows.
pub const ROOM: [f32; 2] = [1120.0, 820.0];
const SIDE: f32 = 320.0;
/// The height of the header.
const TOP: f32 = 44.0;
/// The room inside a panel of the side.
const INSIDE: f32 = SIDE - 12.0;
/// Seconds before a menu listens, so that a key meant for an aircraft picks nothing.
const CALM: f64 = 0.6;
/// Seconds that a message stays.
const TOAST: f64 = 3.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Airports,
    Hangar,
    Run,
}

/// A line of a menu.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Choice {
    Fly,
    Daily,
    Airports,
    Hangar,
    Home,
    Resume,
    GoHome,
    Airport(usize),
    Part(usize),
    Trail(usize),
    Glass(usize),
    Casing(usize),
    Take(usize),
    Route(usize),
    Replay,
    Share,
    Sound,
    Music,
    Effects,
    Quit,
}

struct Toast {
    id: usize,
    title: String,
    text: String,
    level: LogLevel,
    left: f64,
}

pub struct Console {
    /// The run, or the one that plays itself behind the menus.
    pub game: Game,
    pub career: Career,
    pub screen: Screen,
    /// How much larger everything is drawn.
    zoom: f32,
    pub paused: bool,
    pilot: Pilot,
    /// Where the career is kept. Pictures and tests keep none, and are silent.
    file: Option<PathBuf>,
    /// What the run that just ended brought, and for how many seconds it has been shown.
    report: Option<(Report, f64)>,
    /// A crash that is shown again.
    pub replay: Option<Replay>,
    /// How much of the news of the report has been announced.
    told: usize,
    /// The place of the cursor in the open menu.
    cursor: usize,
    /// Seconds until the menu listens.
    calm: f64,
    /// Which menu of a run was open: none, the cards or the report.
    open: u8,
    toasts: Vec<Toast>,
    toasted: usize,
    /// The day of the last daily run.
    flown_on: u64,
    /// What this run already celebrated: its contracts, the last quota, and a new best.
    met: Vec<bool>,
    quota_met: u32,
    beaten: bool,
    lands: Vec<Land>,
    pub motion: Motion,
    sound: Option<Sound>,
    /// The subscription does not keep the clock alive. Without this, time stands still.
    clock: Clock,
    _watching: [Subscription; 3],
}

/// What the keys at the top do, in a run and in menus.
const RUN_KEYS: [(&str, &str, Face); 7] = [
    ("1-9", "SELECT", Face::Blue),
    ("WASD", "STEER", Face::Blue),
    ("Q", "NEXT", Face::Blue),
    ("SPACE", "BANK", Face::Green),
    ("E", "CALL", Face::Pink),
    ("F", "FOCUS", Face::Blue),
    ("ESC", "PAUSE", Face::Red),
];
const MENU_KEYS: [(&str, &str, Face); 4] = [
    ("W S", "MOVE", Face::Blue),
    ("SPACE", "PICK", Face::Green),
    ("M", "SOUND", Face::Pink),
    ("ESC", "BACK", Face::Red),
];
/// Cards and routes lie side by side, and there is no way back from them.
const TABLE_KEYS: [(&str, &str, Face); 3] = [
    ("A D", "MOVE", Face::Blue),
    ("SPACE", "PICK", Face::Green),
    ("M", "SOUND", Face::Pink),
];

impl Console {
    /// Send the sound to a film instead of nowhere.
    #[cfg(feature = "screenshot")]
    pub fn record(&mut self) -> crate::sound::Recording {
        let (sound, recording) = Sound::record();
        self.sound = Some(sound);
        recording
    }

    /// A console at the first screen. Without a file it keeps nothing, and is silent.
    pub fn new(file: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let career = file.as_deref().map(Career::load).unwrap_or_default();
        let clock = Clock::new(Fps::Fps60, cx);
        let view = cx.weak_entity();
        let ticking = clock.subscribe(Channel::Motion, cx, move |ms, cx| {
            view.update(cx, |console, cx| {
                console.tick(ms / 1000.0);
                if console.motion.is_out() {
                    cx.quit();
                }
                cx.notify();
            })
            .ok();
        });
        // A change of the window also takes the scale back to that of the display.
        let growing = cx.observe_window_bounds(window, |console, window, cx| {
            let native = window.scale_factor();
            let room = window.viewport_size();
            let casing = casing(window);
            console.zoom = fit(native, [room.width.into(), room.height.into()], casing);
            window.set_scale_factor(native * console.zoom);
            cx.notify();
        });
        // Nobody should lose a run to a message in another window.
        let leaving = cx.observe_window_activation(window, |console, window, _| {
            if !window.is_window_active() && console.is_flying() {
                console.paused = true;
                console.cursor = 0;
            }
        });
        Self {
            game: demo(career.airport),
            screen: Screen::Home,
            zoom: 1.0,
            paused: false,
            pilot: Pilot::new(0.4, 6),
            sound: file.as_ref().and_then(|_| Sound::open()),
            file,
            report: None,
            replay: None,
            told: 0,
            cursor: 0,
            calm: 0.0,
            open: 0,
            toasts: Vec::new(),
            toasted: 0,
            flown_on: 0,
            met: Vec::new(),
            quota_met: 0,
            beaten: false,
            lands: AIRPORTS.iter().map(|it| land(it.land)).collect(),
            career,
            motion: Motion::default(),
            clock,
            _watching: [ticking, leaving, growing],
        }
    }

    /// Whether the keys steer aircraft, and not a menu.
    fn is_flying(&self) -> bool {
        self.screen == Screen::Run && self.game.is_playing() && !self.paused
    }

    // Time.

    fn tick(&mut self, seconds: f64) {
        self.calm -= seconds;
        for toast in &mut self.toasts {
            toast.left -= seconds;
        }
        self.toasts.retain(|toast| toast.left > 0.0);
        if let Some(replay) = &mut self.replay {
            replay.advance(seconds);
            self.motion.collect(&mut replay.game);
            if replay.is_over() {
                self.stop_replay();
            }
        } else if self.screen != Screen::Run {
            self.pilot.play(&mut self.game, seconds);
            self.game.advance(seconds);
            self.game.take_events();
            if matches!(self.game.phase, Phase::Over(_)) {
                self.game = demo(self.game.setup.airport);
            }
        } else if !self.paused {
            let pace = if self.game.flash > 0.5 {
                // A crash gets a moment of slow motion.
                0.35
            } else if self.game.stats.landed == 0 && self.hint().is_some() {
                // So does someone who reads the first hints.
                0.6
            } else {
                1.0
            };
            self.game.advance(seconds * pace);
        }
        if let Some((report, age)) = self.report.as_mut().filter(|_| self.replay.is_none()) {
            *age += seconds;
            let told = menus::news_shown(*age).min(report.news.len());
            if told > self.told {
                self.told = told;
                self.play(Event::Clean);
            }
        }
        self.settle();
        let music = self.band();
        let mood = Mood {
            flying: self.is_flying(),
            paused: self.paused && self.replay.is_none(),
            tempo: if self.is_flying() {
                f64::from(music.speed)
            } else {
                0.0
            },
            replay: self.replay.as_ref().map(Replay::at),
        };
        self.motion.advance(&self.game, mood, seconds);
        if let Some(sound) = &mut self.sound {
            sound.accompany(music);
        }
    }

    /// The music grows with the multiplier, and hurries in rush hour.
    fn band(&self) -> Music {
        if self.career.muted || self.career.no_music {
            return Music::default();
        }
        if !self.is_flying() {
            return Music {
                layers: 1,
                speed: 7.0,
            };
        }
        let multiplier = self.game.multiplier;
        let rush = self.game.is_rush() || self.game.boss.is_some();
        let slow = if self.game.focusing { 0.55 } else { 1.0 };
        Music {
            layers: 2 + u8::from(multiplier >= 3) + u8::from(multiplier >= 6 || rush),
            speed: (7.5 + 0.15 * multiplier as f32 + if rush { 1.5 } else { 0.0 }) * slow,
        }
    }

    fn play(&mut self, event: Event) {
        if let Some(sound) = self.sound.as_mut().filter(|_| !self.career.muted) {
            sound.play(event);
        }
    }

    /// Follow up on what just happened in the run.
    fn settle(&mut self) {
        if self.screen != Screen::Run {
            self.game.shocks.clear();
            self.game.deliveries.clear();
            return;
        }
        for event in self.game.take_events() {
            self.play(event);
        }
        self.motion.collect(&mut self.game);
        self.celebrate();
        let open = match self.game.phase {
            Phase::Playing => 0,
            Phase::Drafting(_) => 1,
            Phase::Over(_) => 2,
            Phase::Routing(_) => 3,
        };
        if open != self.open {
            self.open = open;
            self.cursor = 0;
            self.calm = CALM;
            self.motion.open();
        }
        if let Phase::Over(reason) = self.game.phase
            && self.report.is_none()
        {
            self.report = Some((self.career.finish(&self.game, reason), 0.0));
            self.told = 0;
            self.save();
            // See what went wrong before the report.
            if reason == "STRUCK OUT" {
                self.watch();
            }
        }
    }

    /// Show the last crash again.
    fn watch(&mut self) -> bool {
        let Some(crash) = self.game.crash.clone() else {
            return false;
        };
        self.replay = Some(Replay::new(crash, self.game.setup.clone()));
        self.motion.cut();
        true
    }

    fn stop_replay(&mut self) {
        self.replay = None;
        self.calm = CALM;
        self.motion.cut();
        self.motion.open();
    }

    /// Say when a contract, a quota or a record falls.
    fn celebrate(&mut self) {
        if matches!(self.game.phase, Phase::Over(_)) {
            return;
        }
        for combo in std::mem::take(&mut self.game.fresh) {
            let text = combo.effect().into();
            self.toast(combo.name(), text, LogLevel::Good);
            self.motion.cheer();
        }
        for index in 0..self.career.contracts.len() {
            let contract = &self.career.contracts[index];
            if !self.met[index] && contract.is_met(Some(&self.game)) {
                self.met[index] = true;
                self.motion.cheer();
                let text = format!("{} / +{} CR", contract.text(), contract.reward);
                self.toast("CONTRACT DONE", text, LogLevel::Good);
                self.play(Event::Clean);
            }
        }
        if self.game.banked >= self.game.quota() && self.quota_met < self.game.shift {
            self.quota_met = self.game.shift;
            let text = "Everything from here on is extra".into();
            self.toast("QUOTA MET", text, LogLevel::Good);
            self.play(Event::Clean);
        }
        let best = self.career.best_for(&self.game.setup);
        if !self.beaten && best > 0 && self.game.score > best {
            self.beaten = true;
            self.toast("NEW BEST", format!("{best} is history"), LogLevel::Good);
            self.play(Event::Clean);
        }
    }

    fn toast(&mut self, title: &str, text: String, level: LogLevel) {
        self.toasted += 1;
        self.toasts.push(Toast {
            id: self.toasted,
            title: title.into(),
            text,
            level,
            left: TOAST,
        });
        let from = self.toasts.len().saturating_sub(3);
        self.toasts.drain(..from);
    }

    fn save(&mut self) {
        if let Some(path) = &self.file
            && let Err(error) = self.career.save(path)
        {
            eprintln!("Could not keep the career: {error}");
            let text = "Your progress could not be written to disk".into();
            self.toast("NOT SAVED", text, LogLevel::Error);
        }
    }

    // Menus.

    fn menu(&self) -> Vec<Choice> {
        if self.replay.is_some() {
            return vec![];
        }
        let crashed = self.game.crash.is_some();
        match (self.screen, &self.game.phase) {
            (Screen::Home, _) => vec![
                Choice::Fly,
                Choice::Daily,
                Choice::Airports,
                Choice::Hangar,
                Choice::Sound,
                Choice::Music,
                Choice::Effects,
                Choice::Quit,
            ],
            (Screen::Airports, _) => (0..AIRPORTS.len()).map(Choice::Airport).collect(),
            (Screen::Hangar, _) => {
                let parts = (0..PARTS.len()).map(Choice::Part);
                let trails = (0..TRAILS.len()).map(Choice::Trail);
                let screens = (0..SCREENS.len()).map(Choice::Glass);
                let casings = (0..CASINGS.len()).filter(|_| CASING[0] > 0.0);
                let looks = screens.chain(casings.map(Choice::Casing));
                parts.chain(trails).chain(looks).collect()
            }
            (Screen::Run, Phase::Drafting(offers)) => (0..offers.len()).map(Choice::Take).collect(),
            (Screen::Run, Phase::Routing(routes)) => (0..routes.len()).map(Choice::Route).collect(),
            (Screen::Run, Phase::Over(_)) => {
                let mut menu = vec![Choice::Fly];
                menu.extend(self.game.setup.daily.then_some(Choice::Share));
                menu.extend([Choice::Hangar, Choice::Airports, Choice::Home]);
                menu.extend(crashed.then_some(Choice::Replay));
                menu
            }
            (Screen::Run, Phase::Playing) if self.paused => {
                let mut menu = vec![
                    Choice::Resume,
                    Choice::Sound,
                    Choice::Music,
                    Choice::Effects,
                    Choice::GoHome,
                ];
                menu.extend(crashed.then_some(Choice::Replay));
                menu
            }
            (Screen::Run, Phase::Playing) => vec![],
        }
    }

    fn here(&self) -> Option<Choice> {
        self.menu().get(self.cursor).copied()
    }

    pub fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.paused = false;
        self.report = None;
        self.replay = None;
        self.cursor = 0;
        self.motion.cut();
        if screen == Screen::Airports {
            self.cursor = self.career.airport;
        }
        if screen != Screen::Run {
            self.game = demo(self.career.airport);
        }
    }

    fn fly(&mut self, daily: bool) {
        self.show(Screen::Run);
        self.flown_on = today();
        self.game = if daily {
            Game::new(Career::daily_setup(self.flown_on), self.flown_on)
        } else {
            Game::new(self.career.setup(), fastrand::u64(..))
        };
        self.met = vec![false; self.career.contracts.len()];
        self.quota_met = 0;
        self.beaten = false;
        self.open = 0;
        self.toasts.clear();
    }

    fn pick(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let worked = match choice {
            Choice::Fly => {
                // One more of the same.
                self.fly(self.screen == Screen::Run && self.game.setup.daily);
                true
            }
            Choice::Daily => {
                self.fly(true);
                true
            }
            Choice::Airports => {
                self.show(Screen::Airports);
                true
            }
            Choice::Hangar => {
                self.show(Screen::Hangar);
                true
            }
            Choice::Home => {
                self.show(Screen::Home);
                true
            }
            Choice::Resume => {
                self.paused = false;
                true
            }
            Choice::GoHome => {
                self.paused = false;
                self.game.go_home();
                true
            }
            Choice::Airport(airport) => {
                let open = self.career.is_open(airport);
                if open {
                    self.career.airport = airport;
                    self.save();
                    self.fly(false);
                }
                open
            }
            Choice::Part(part) => self.career.buy(part),
            Choice::Trail(trail) => self.career.use_trail(trail),
            Choice::Glass(screen) => self.career.use_screen(screen),
            Choice::Casing(casing) => self.career.use_casing(casing),
            Choice::Effects => {
                self.career.effects = self.career.effects.next();
                true
            }
            Choice::Take(card) => {
                self.game.choose(card);
                // The next cards are dealt, or the routes.
                (self.cursor, self.calm) = (0, CALM);
                self.motion.open();
                return;
            }
            Choice::Route(route) => {
                self.game.set_out(route);
                self.motion.cut();
                return;
            }
            Choice::Replay => self.watch(),
            Choice::Share => {
                let text = summary(&self.game, self.flown_on);
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                let text = "Your result is on the clipboard".into();
                self.toast("COPIED", text, LogLevel::Good);
                true
            }
            Choice::Sound => {
                self.career.muted = !self.career.muted;
                true
            }
            Choice::Music => {
                self.career.no_music = !self.career.no_music;
                true
            }
            Choice::Quit => {
                if self.career.effects == Effects::Off {
                    cx.quit();
                }
                // The tube goes dark first.
                self.motion.switch_off();
                true
            }
        };
        self.play(if worked {
            Event::Selected
        } else {
            Event::Denied
        });
        let kept = matches!(
            choice,
            Choice::Part(_)
                | Choice::Trail(_)
                | Choice::Glass(_)
                | Choice::Casing(_)
                | Choice::Sound
                | Choice::Music
                | Choice::Effects
        );
        if worked && kept {
            self.save();
        }
        if worked && matches!(choice, Choice::Part(_)) {
            self.play(Event::Banked);
        }
    }

    // Keys.

    fn steer(&mut self, to: Direction) {
        if self.is_flying() {
            self.game.steer(to);
            return;
        }
        let lines = self.menu().len();
        if lines == 0 {
            return;
        }
        self.cursor = match to {
            Direction::North | Direction::West => (self.cursor + lines - 1) % lines,
            Direction::South | Direction::East => (self.cursor + 1) % lines,
        };
        self.play(Event::Steered);
    }

    fn number(&mut self, number: u8, cx: &mut Context<Self>) {
        if self.is_flying() {
            self.game.select(number);
            return;
        }
        let index = usize::from(number) - 1;
        if self.calm <= 0.0
            && let Some(&choice @ (Choice::Take(_) | Choice::Route(_))) = self.menu().get(index)
        {
            self.pick(choice, cx);
        }
    }

    fn bank(&mut self) {
        let before = self.game.score;
        self.game.bank();
        if self.game.score > before {
            self.motion.bank(self.game.score - before);
        }
    }

    /// Pick the line under the cursor.
    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.replay.is_some() {
            self.stop_replay();
            return;
        }
        if self.calm <= 0.0
            && let Some(choice) = self.here()
        {
            self.pick(choice, cx);
        }
    }

    fn escape(&mut self) {
        if self.replay.is_some() {
            self.stop_replay();
            return;
        }
        match (self.screen, &self.game.phase) {
            (Screen::Home, _) | (Screen::Run, Phase::Drafting(_) | Phase::Routing(_)) => {}
            (Screen::Airports | Screen::Hangar, _) => self.show(Screen::Home),
            (Screen::Run, Phase::Over(_)) => {
                if self.calm <= 0.0 {
                    self.show(Screen::Home);
                }
            }
            (Screen::Run, Phase::Playing) => {
                self.paused = !self.paused;
                self.cursor = 0;
            }
        }
    }

    fn keys(&self, cx: &Context<Self>) -> Bindings {
        let mut keys = Bindings::new("game").whole_window();
        for (names, to) in [
            (["W", "Up"], Direction::North),
            (["D", "Right"], Direction::East),
            (["S", "Down"], Direction::South),
            (["A", "Left"], Direction::West),
        ] {
            for name in names {
                keys = keys.on(name, pressed(cx, move |console, _| console.steer(to)));
            }
        }
        for number in 1..=9u8 {
            let select = pressed(cx, move |console, cx| console.number(number, cx));
            keys = keys.on(&number.to_string(), select);
        }
        for name in ["Q", "Tab"] {
            let next = pressed(cx, |console, _| {
                if console.is_flying() {
                    console.game.select_next();
                }
            });
            keys = keys.on(name, next);
        }
        for name in ["E", "Enter"] {
            let call = pressed(cx, move |console, cx| {
                if console.is_flying() {
                    console.game.call();
                } else {
                    console.confirm(cx);
                }
            });
            keys = keys.on(name, call);
        }
        let share = pressed(cx, |console, cx| {
            if console.menu().contains(&Choice::Share) {
                console.pick(Choice::Share, cx);
            }
        });
        let bank = pressed(cx, |console, cx| {
            if console.is_flying() {
                console.bank();
            } else {
                console.confirm(cx);
            }
        });
        let mute = pressed(cx, |console, cx| console.pick(Choice::Sound, cx));
        let effects = pressed(cx, |console, cx| console.pick(Choice::Effects, cx));
        let focus = pressed(cx, |console, _| {
            if console.is_flying() {
                console.game.toggle_focus();
            }
        });
        keys.on("Space", bank)
            .on("Escape", pressed(cx, |console, _| console.escape()))
            .on("M", mute)
            .on("C", effects)
            .on("F", focus)
            .on("X", share)
            .on(
                "Mod+Q",
                pressed(cx, |console, cx| console.pick(Choice::Quit, cx)),
            )
            .on(
                "Mod+W",
                pressed(cx, |console, cx| console.pick(Choice::Quit, cx)),
            )
            .on("Mod+M", |_, window, _| window.minimize_window())
            .on("Mod+F", |_, window, _| window.toggle_fullscreen())
            .on("F11", |_, window, _| window.toggle_fullscreen())
    }

    // Looks.

    /// The game that the map shows.
    fn stage(&self) -> &Game {
        self.replay.as_ref().map_or(&self.game, |it| &it.game)
    }

    /// Words beside a crash that is shown again.
    fn caption(&self, theme: &Theme, frame: Frame) -> Option<Div> {
        let replay = self.replay.as_ref()?;
        let (x, y) = frame.project(replay.at());
        let (x, y) = (x - frame.left, y - frame.top);
        let blink = (self.motion.time() * 2.0) as i32 % 2 == 0;
        let below = if y > frame.side / 2.0 { -92.0 } else { 46.0 };
        let lamp = div()
            .size(px(10.0))
            .bg(theme.red.opacity(if blink { 1.0 } else { 0.2 }));
        let title = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(lamp)
            .child(big("REPLAY", 2));
        Some(
            div()
                .absolute()
                .left(px((x - 90.0).clamp(6.0, frame.side - 230.0)))
                .top(px(y + below))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(6.0))
                .bg(theme.ink.opacity(0.75))
                .child(title)
                .child(line(replay.text().to_string(), Tone::Red))
                .child(line("SPACE SKIPS", Tone::Muted)),
        )
    }

    fn map(&self, side: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        // The hangar tries the trail under the cursor on.
        let trail = match self.here() {
            Some(Choice::Trail(trail)) => trail,
            _ => self.career.trail,
        };
        // The aircraft are pictures, which the overlay draws.
        let scope = Scope::new("sector", Vec::<ScopeBlip>::new()).size(side);
        let stage = self.stage();
        let scope = if stage.is_dark() {
            scope.sweep(ScopeSweep::Scanning).angle(stage.sweep)
        } else {
            scope.sweep(ScopeSweep::Off)
        };
        scope
            .overlay(move |plot, _, cx| {
                let console = view.read(cx);
                let stage = console.stage();
                let land = &console.lands[stage.setup.airport];
                overlay(stage, land, trail, plot, cx)
            })
            .om(ScopeOm::none())
    }

    /// The airports of the world, turned to the one under the cursor.
    fn globe(&self, side: f32) -> Globe {
        let blips: Vec<GlobeBlip> = AIRPORTS
            .iter()
            .enumerate()
            .map(|(index, airport)| {
                let open = self.career.is_open(index);
                GlobeBlip::new(airport.name, airport.place)
                    .tag((index + 1).to_string())
                    .label(if open { airport.name } else { "LOCKED" })
                    .kind(if open {
                        BlipKind::Plus
                    } else {
                        BlipKind::Cross
                    })
                    .tone(if open { Tone::Green } else { Tone::Red })
            })
            .collect();
        let routes = AIRPORTS.windows(2).enumerate().map(|(index, pair)| {
            let open = self.career.is_open(index + 1);
            GlobeRoute::new(pair[0].name, pair[1].name).tone(if open {
                Tone::Blue
            } else {
                Tone::Muted
            })
        });
        let here = &AIRPORTS[self.cursor.min(AIRPORTS.len() - 1)];
        Globe::new("world")
            .clock(&self.clock)
            .size(side)
            .blips(blips)
            .routes(routes)
            .selected(Some(here.name))
            .region(Some(here.country))
            .om(GlobeOm::new().dial(true).tags(true))
    }

    /// Points in flight, over everything.
    fn flyers(&self, theme: &Theme, frame: Frame) -> Vec<AnyElement> {
        let pot = (frame.left + frame.side + 34.0, frame.top + 158.0);
        let quota = (frame.left + frame.side + 60.0, frame.top + 72.0);
        let mut flyers = Vec::new();
        for flyer in &self.motion.flyers {
            let (from, to) = match flyer.from {
                Some(at) => (frame.project(at), pot),
                None => (pot, quota),
            };
            let place = |age: f32| {
                // It hesitates, and then rushes there in an arc.
                let part = age * age * (1.6 * age - 0.6).max(age * 0.4);
                let arc = (part * std::f32::consts::PI).sin() * -46.0;
                (
                    from.0 + (to.0 - from.0) * part,
                    from.1 + (to.1 - from.1) * part + arc,
                )
            };
            let age = flyer.age as f32;
            let tone = color(theme, flyer.tone);
            for ghost in 1..7 {
                let before = age - ghost as f32 * 0.022;
                if before <= 0.0 {
                    break;
                }
                let (x, y) = place(before);
                let side = 9.0 - ghost as f32;
                let dot = div()
                    .absolute()
                    .left(px((x + 14.0).round()))
                    .top(px((y + 10.0).round()))
                    .size(px(side))
                    .bg(tone.opacity(0.7 - 0.1 * ghost as f32));
                flyers.push(dot.into_any_element());
            }
            let (x, y) = place(age);
            let text = div()
                .absolute()
                .left(px(x.round()))
                .top(px(y.round()))
                .text_size(px(22.0))
                .line_height(px(24.0))
                .px(px(3.0))
                .bg(theme.ink.opacity(0.7))
                .text_color(tone)
                .child(format!("+{}", flyer.points));
            flyers.push(text.into_any_element());
        }
        flyers
    }

    fn header(&self) -> Div {
        let status = if self.screen == Screen::Run {
            let best = self.career.best_for(&self.game.setup);
            format!(
                "{}{}  /  SCORE {}  /  BEST {}",
                if self.game.setup.daily {
                    "DAILY  /  "
                } else {
                    ""
                },
                self.game.airport().name,
                self.game.score,
                best.max(self.game.score)
            )
        } else {
            format!(
                "{}  /  RANK {}  /  {} CR",
                self.career.title(),
                self.career.rank(),
                self.career.credits
            )
        };
        let drafting = matches!(self.game.phase, Phase::Drafting(_) | Phase::Routing(_));
        let keys = if self.is_flying() {
            &RUN_KEYS[..]
        } else if self.screen == Screen::Run && drafting {
            &TABLE_KEYS[..]
        } else if self.screen == Screen::Home {
            // There is no way back from here.
            &MENU_KEYS[..3]
        } else {
            &MENU_KEYS[..]
        };
        div()
            .flex()
            .flex_none()
            .h(px(TOP))
            .items_start()
            .justify_between()
            .child(Header::new("SECTOR 12").om(HeaderOm::new().status(status)))
            .child(
                div().flex().gap(px(12.0)).children(
                    keys.iter()
                        .map(|&(key, action, face)| keyed(key, action, face)),
                ),
            )
    }

    fn messages(&self) -> Div {
        let alerts = self.toasts.iter().map(|toast| {
            // In from the left, and out by fading.
            let age = (TOAST - toast.left) as f32;
            let slide = (1.0 - age / 0.15).max(0.0) * -60.0;
            div()
                .relative()
                .left(px(slide))
                .opacity((toast.left as f32 / 0.4).min(1.0))
                .child(
                    Alert::new(("toast", toast.id), toast.title.clone())
                        .level(toast.level)
                        .message(toast.text.clone())
                        .width(300.0),
                )
        });
        div()
            .absolute()
            .left(px(8.0))
            .bottom(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(alerts)
    }
}

impl Render for Console {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let casing = casing(window);
        let [edge, chin] = casing;
        let room = window
            .viewport_size()
            .map(|side| px(f32::from(side) / self.zoom));
        let (width, height) = (
            f32::from(room.width) - 2.0 * edge,
            f32::from(room.height) - 2.0 * edge - chin,
        );
        let side = (width - SIDE - 24.0).min(height - TOP - 20.0);
        // A whole number of pixels, and never too small to play on.
        let side = side.max(320.0).floor();
        let scale = window.scale_factor();
        let wide = side + 8.0 + SIDE;
        let frame = Frame {
            left: edge + 8.0 + ((width - 16.0 - wide) / 2.0).max(0.0),
            top: edge + 8.0 + TOP + 4.0,
            side,
        };
        // The hangar tries the screen under the cursor on.
        let screen = match self.here() {
            Some(Choice::Glass(screen)) => screen,
            _ => self.career.screen,
        };
        let tint = SCREENS[screen].2;
        let glass = self
            .motion
            .glass(self.career.effects, tint, frame, scale, casing);
        let casing = match self.here() {
            Some(Choice::Casing(casing)) => casing,
            _ => self.career.casing,
        };
        let glass = glass.map(|glass| Glass {
            plastic: CASINGS[casing].2,
            ..glass
        });
        crt::show(glass.as_ref());
        let map = if self.screen == Screen::Airports {
            self.globe(side).into_any_element()
        } else {
            self.map(side, cx).into_any_element()
        };
        let card = self.card(&theme, side).map(|card| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.ink.opacity(0.55))
                .child(div().flex_none().child(card))
        });
        let panels = match self.screen {
            Screen::Run => self.run_panels(),
            Screen::Home => self.home_panels(),
            Screen::Airports => self.airport_panels(&theme),
            Screen::Hangar => self.hangar_panels(&theme),
        };
        let panels = panels.into_iter().enumerate().map(|(index, panel)| {
            let away = self.motion.slide(index);
            let left = px((away * 90.0).round());
            panel.relative().left(left).opacity(1.0 - away)
        });
        let panels = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .w(px(SIDE))
            .h(px(side))
            .flex_none()
            .overflow_hidden()
            .children(panels);
        self.keys(cx)
            .relative()
            .w(room.width)
            .h(room.height)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(edge + 8.0))
            .pb(px(edge + chin + 8.0))
            .overflow_hidden()
            .bg(theme.ink)
            .text_color(theme.paper)
            .font_family(theme.font.clone())
            .text_size(px(11.0))
            .line_height(px(13.0))
            .children((edge > 0.0).then(|| casing_print(&theme, edge + chin)))
            .child(self.header())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .relative()
                            .size(px(side))
                            .flex_none()
                            .overflow_hidden()
                            .border(px(1.0))
                            .border_color(theme.line)
                            .child(map)
                            .children(self.hint().map(|hint| {
                                div()
                                    .absolute()
                                    .top(px(8.0))
                                    .left(px(8.0))
                                    .child(Value::new(hint).treatment(Treatment::Inverse))
                            }))
                            .children(self.streak())
                            .children(self.boss())
                            .children(self.caption(&theme, frame))
                            .children(card)
                            .child(self.messages()),
                    )
                    .child(panels),
            )
            .children(self.flyers(&theme, frame))
    }
}

/// The casing around the picture now.
fn casing(window: &Window) -> [f32; 2] {
    if window.is_fullscreen() {
        [0.0; 2]
    } else {
        CASING
    }
}

/// How much larger to draw everything in a window of this size. Pixel art wants whole pixels, so it
/// goes in steps of half a pixel of the display.
fn fit(native: f32, room: [f32; 2], [edge, chin]: [f32; 2]) -> f32 {
    let wide = room[0] / (ROOM[0] + 2.0 * edge);
    let high = room[1] / (ROOM[1] + 2.0 * edge + chin);
    let scale = (native * wide.min(high) * 2.0).floor() / 2.0;
    (scale / native).max(1.0)
}

/// What is printed on the casing below the glass. The window has no title bar, so any part moves it.
fn casing_print(theme: &Theme, height: f32) -> Div {
    let faint = theme.paper.opacity(0.45);
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_end()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(18.0))
                .w_full()
                .h(px(height))
                .px(px(34.0))
                .text_color(faint)
                .child(div().flex_1().child("SECTOR 12"))
                .child("CMD F  FULL SCREEN")
                .child("CMD Q  OFF")
                .child(div().size(px(5.0)).bg(color(theme, Tone::Green))),
        )
}

/// A run for behind the menus, with some traffic already.
fn demo(airport: usize) -> Game {
    let setup = crate::game::Setup {
        airport,
        ..Default::default()
    };
    let mut game = Game::new(setup, fastrand::u64(..));
    let mut pilot = Pilot::new(0.4, 6);
    for _ in 0..500 {
        pilot.play(&mut game, 1.0 / 30.0);
        game.advance(1.0 / 30.0);
    }
    game
}

/// Runs `act` on a key, and shows and plays what came of it.
fn pressed(
    cx: &Context<Console>,
    act: impl Fn(&mut Console, &mut Context<Console>) + 'static,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |console, _, _, cx| {
        act(console, cx);
        console.settle();
        cx.notify();
    })
}

fn panel(title: impl Into<SharedString>) -> Panel {
    Panel::new(title)
        .title_style(PanelTitleStyle::Bar)
        .fill(true)
}

/// A panel as wide as the side, and as high as it needs.
fn fixed(panel: Panel) -> Div {
    div().flex().flex_none().child(panel)
}

/// A panel that takes the height that is left.
fn flexible(panel: Panel) -> Div {
    div().flex().flex_1().min_h_0().child(panel)
}

fn column() -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .p(px(4.0))
}

/// Two things at the ends of a row.
fn spread() -> Div {
    div().flex().w(px(INSIDE)).items_center().justify_between()
}

/// A key, and what it does.
fn keyed(key: &'static str, action: &'static str, face: Face) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.0))
        .child(Binding::key(key).face(face))
        .child(Label::new(action))
}

fn line(text: impl Into<SharedString>, tone: Tone) -> Label {
    Label::new(text).tone(tone)
}

/// Text that breaks into lines, which a label does not.
fn prose(text: impl Into<SharedString>) -> Div {
    div().w_full().line_height(px(15.0)).child(text.into())
}

fn big(text: impl Into<SharedString>, scale: u8) -> Value {
    Value::new(text.into())
        .scale(scale)
        .treatment(Treatment::Plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_grows_with_the_window() {
        assert_eq!(fit(2.0, [1160.0, 876.0], [20.0, 16.0]), 1.0);
        assert_eq!(fit(2.0, [2056.0, 1290.0], [0.0; 2]), 1.5);
        assert_eq!(fit(1.0, [2560.0, 1440.0], [0.0; 2]), 1.5);
        assert_eq!(fit(2.0, [860.0, 700.0], [0.0; 2]), 1.0, "never smaller");
        assert_eq!(fit(1.25, [1120.0, 820.0], [0.0; 2]), 1.0);
    }
}
