//! Plays the console with the keys of a player but without a window, and draws moments of it.

use std::sync::Arc;
use std::time::Duration;

use gpui::{AppContext, HeadlessAppContext, Keystroke, WindowHandle, px, size};

use totemui::{Point, Tone};

use crate::career::Effects;
use crate::game::{BossKind, Card, Delivery, Intruder, Kind, Phase};
use crate::view::{Console, Screen};

pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct Player {
    pub cx: HeadlessAppContext,
    pub window: WindowHandle<Console>,
    folder: String,
}

impl Player {
    pub fn press(&mut self, keys: &'static str) -> Result {
        for key in keys.split(' ') {
            let key = Keystroke::parse(key)?;
            self.cx.update_window(self.window.into(), |_, window, cx| {
                window.dispatch_keystroke(key, cx)
            })?;
            self.cx.run_until_parked();
        }
        Ok(())
    }

    /// Let the game run on its own timer.
    pub fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds * 60.0) as usize {
            self.cx.advance_clock(Duration::from_millis(17));
            self.cx.run_until_parked();
        }
    }

    /// Let the bot fly the run for a while.
    pub fn fly(&mut self, seconds: f64) -> Result {
        let mut pilot = crate::pilot::Pilot::new(0.3, 20);
        for _ in 0..(seconds * 10.0) as usize {
            self.look(|it| pilot.play(&mut it.game, 0.1))?;
            self.wait(0.1);
        }
        Ok(())
    }

    pub fn look<T>(&mut self, look: impl FnOnce(&mut Console) -> T) -> Result<T> {
        Ok(self.window.update(&mut self.cx, |console, _, cx| {
            cx.notify();
            look(console)
        })?)
    }

    fn shoot(&mut self, name: &str) -> Result {
        self.cx.run_until_parked();
        // Only pictures are drawn, and the phosphor still glows from the last one.
        for _ in 0..14 {
            self.cx.capture_screenshot(self.window.into())?;
        }
        let picture = self.cx.capture_screenshot(self.window.into())?;
        picture.save(format!("{}/{name}.png", self.folder))?;
        Ok(())
    }
}

impl Player {
    /// The game in a window that is not on any screen, always with the same luck.
    pub fn open(folder: &str) -> Result<Self> {
        crate::crt::install();
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || {
            gpui_platform::current_headless_renderer()
        });
        cx.update(|cx| {
            totemui::init(cx);
            cx.clear_key_bindings();
        });
        let [side, chin] = crate::view::CASING;
        let room = size(px(1120.0 + 2.0 * side), px(820.0 + 2.0 * side + chin));
        let window = cx.open_window(room, |window, cx| {
            cx.new(|cx| Console::new(None, window, cx))
        })?;
        cx.simulate_window_scale_factor_change(window.into(), 2.0);
        let folder = folder.into();
        fastrand::seed(7);
        Ok(Self { cx, window, folder })
    }
}

pub fn draw(folder: &str) -> Result {
    let mut player = Player::open(folder)?;
    player.wait(0.75);
    player.shoot("0-power")?;
    player.wait(1.5);
    player.shoot("1-home")?;

    // Around the menu and back to the first line.
    player.press("s s down w w up space")?;
    let screen = player.look(|it| (it.screen, it.game.is_playing()))?;
    assert_eq!(screen, (Screen::Run, true), "Space starts a run");
    let before = player.look(|it| it.game.left)?;
    player.wait(1.0);
    let passed = before - player.look(|it| it.game.left)?;
    assert!(
        (0.5..0.7).contains(&passed),
        "time passes, and slower while the first hints show, not {passed}"
    );

    player.press("1")?;
    let heading = player.look(|it| it.game.current().expect("1 selects").heading)?;
    let aside = heading == 0.0 || heading == 180.0;
    player.press(if aside { "d" } else { "w" })?;
    let turned = player.look(|it| it.game.current().map(|it| it.heading))?;
    assert_eq!(turned, Some(if aside { 90.0 } else { 0.0 }), "WASD turns");
    player.press("e")?;
    let called = player.look(|it| (it.game.multiplier, it.game.traffic.len()))?;
    assert_eq!(called, (2, 2), "E calls");
    player.press("q")?;
    assert_eq!(player.look(|it| it.game.selected)?, Some(2), "Q is next");
    player.wait(0.5);
    player.shoot("2-hint")?;

    player.press("escape")?;
    let before = player.look(|it| it.game.left)?;
    player.wait(0.5);
    assert_eq!(player.look(|it| it.game.left)?, before, "Escape pauses");
    player.shoot("3-paused")?;
    player.press("space")?;
    assert!(!player.look(|it| it.paused)?, "Space goes on");
    player.look(|it| it.game.pot = 500.0)?;
    player.press("space")?;
    assert_eq!(player.look(|it| it.game.score)?, 500, "Space banks");
    player.fly(18.0)?;
    player.press("q")?;
    player.shoot("4-first-shift")?;

    player.look(|it| {
        it.game.pot = 1300.0;
        it.game.left = 0.05;
    })?;
    player.wait(0.2);
    player.press("space")?;
    let waits = player.look(|it| matches!(it.game.phase, Phase::Drafting(_)))?;
    assert!(waits, "a menu that just opened takes no key");
    player.wait(0.8);
    player.press("d")?;
    player.shoot("5-cards")?;
    player.press("space")?;
    let routing = player.look(|it| matches!(it.game.phase, Phase::Routing(_)))?;
    assert!(routing, "Space takes a card, and then there are routes");
    player.wait(0.9);
    player.press("d")?;
    player.shoot("5-routes")?;
    player.press("a space")?;
    let next = player.look(|it| (it.game.shift, it.game.is_playing()))?;
    assert_eq!(next, (2, true), "Space takes a route");

    // A crash, and then three strikes.
    player.fly(14.0)?;
    player.look(|it| {
        (it.game.pot, it.game.shields) = (900.0, 0);
        let at = it.game.traffic[0].at;
        let mut twin = it.game.traffic[0].clone();
        twin.id = 9;
        twin.at = at;
        it.game.traffic.push(twin);
    })?;
    player.wait(0.25);
    player.shoot("6-crash")?;
    let strikes = player.look(|it| {
        let strikes = it.game.strikes;
        it.game.strikes = 9;
        strikes
    })?;
    assert!(strikes > 0, "a crash is a strike");
    player.wait(0.2);
    assert!(
        player.look(|it| it.replay.is_some())?,
        "the end is replayed"
    );
    player.wait(5.2);
    player.shoot("6-replay")?;
    player.press("space")?;
    assert!(player.look(|it| it.replay.is_none())?, "Space skips it");
    player.wait(3.5);
    player.shoot("7-report")?;
    let runs = player.look(|it| (it.career.runs, it.career.credits > 0, it.career.xp > 0))?;
    assert_eq!(runs, (1, true, true), "the career grows");

    player.press("s space")?;
    assert_eq!(player.look(|it| it.screen)?, Screen::Hangar);
    player.look(|it| it.career.credits = 700)?;
    player.press("space s space s s s s s s s s s")?;
    let bought = player.look(|it| (it.career.level(0), it.career.level(1)))?;
    assert_eq!(bought, (1, 1), "Space buys");
    player.press("s space")?;
    assert_eq!(player.look(|it| it.career.trail)?, 3, "and trails");
    player.wait(3.0);
    player.shoot("8-hangar")?;
    if crate::view::CASING[0] > 0.0 {
        player.look(|it| it.career.credits = 800)?;
        player.press("s s s s s s")?;
        for name in ["casing-beige", "casing-green", "casing-clear"] {
            player.press("s space")?;
            player.wait(0.5);
            player.shoot(name)?;
        }
        assert_eq!(
            player.look(|it| (it.career.casing, it.career.credits))?,
            (3, 0)
        );
        player.look(|it| it.career.use_casing(0))?;
    }

    player.press("escape s s space")?;
    assert_eq!(player.look(|it| it.screen)?, Screen::Airports);
    player.press("s space")?;
    let stays = player.look(|it| it.screen)?;
    assert_eq!(stays, Screen::Airports, "a locked airport stays shut");
    player.shoot("9-airports")?;

    // The same moment with and without the shader.
    let bright = |player: &mut Player, effects| -> Result<u64> {
        player.look(|it| it.career.effects = effects)?;
        player.cx.run_until_parked();
        let picture = player.cx.capture_screenshot(player.window.into())?;
        // Between the panels there is nothing but black, unless the glass adds to it.
        let dark = (400..800).map(|y| u64::from(picture.get_pixel(1550, y).0[2]));
        Ok(dark.sum())
    };
    let plain = bright(&mut player, Effects::Off)?;
    let glass = bright(&mut player, Effects::Full)?;
    assert!(glass > plain + 800, "the shader runs: {plain}, {glass}");

    // The hard airports, late in a long run.
    let hard = [(1, "storms"), (2, "neon"), (3, "night"), (4, "intruder")];
    for (airport, name) in hard {
        player.look(|it| {
            it.career.airport = airport;
            it.show(Screen::Home);
        })?;
        player.press("space")?;
        player.look(|it| {
            it.game.shift = 3;
            it.game.cards = Card::ALL[..7].to_vec();
            it.career.trail = airport + 1;
        })?;
        player.fly(24.0)?;
        player.look(|it| {
            if let Some(it) = it.game.traffic.iter_mut().find(|it| !it.cleared) {
                it.kind = Kind::Mayday;
            }
        })?;
        player.press("q")?;
        if airport == 4 {
            // The bot rammed the first one.
            player.look(|it| {
                it.career.use_screen(1);
                it.career.screen = 2;
                it.game.intruders = vec![Intruder {
                    at: Point::new(-6.0, 2.0),
                    age: 0.0,
                }];
                (it.game.focus, it.game.chain, it.game.chain_left) = (1.0, 4, 5.0);
                it.game.pot = 2450.0;
                it.game.shields = 2;
            })?;
            player.press("f")?;
            player.wait(0.4);
            assert!(player.look(|it| it.game.focusing)?, "F slows time down");
        }
        player.shoot(name)?;
    }

    // Points in flight, at the calm setting.
    player.press("f c")?;
    player.look(|it| {
        assert_eq!(it.career.effects, Effects::Soft, "C changes the effects");
        it.career.screen = 0;
        for (x, y) in [(20.0, 26.0), (-30.0, 0.0)] {
            it.game.deliveries.push(Delivery {
                at: Point::new(x, y),
                points: 900,
                tone: Tone::Blue,
            });
        }
    })?;
    player.wait(0.3);
    player.shoot("soft")?;

    // The bosses.
    player.look(|it| {
        it.career.effects = Effects::Full;
        it.career.airport = 0;
    })?;
    for (kind, name) in [
        (BossKind::AirForceOne, "boss-1"),
        (BossKind::Mothership, "boss-2"),
        (BossKind::LightsOut, "boss-3"),
    ] {
        player.look(|it| it.show(Screen::Home))?;
        player.press("space")?;
        player.look(|it| {
            // The shift whose boss this is.
            let shifts = (1..=3).map(|it| it * 3);
            let mut shifts = shifts.filter(|&shift| it.game.boss_of(shift) == Some(kind));
            it.game.shift = shifts.next().expect("each comes up in nine shifts");
        })?;
        player.fly(12.0)?;
        player.look(|it| it.game.left = 0.05)?;
        player.fly(if kind == BossKind::LightsOut {
            8.7
        } else {
            9.0
        })?;
        assert!(player.look(|it| it.game.boss.is_some())?, "{name}");
        player.shoot(name)?;
    }

    // The daily run, and its result on the clipboard.
    player.look(|it| it.show(Screen::Home))?;
    player.press("s space")?;
    player.look(|it| {
        assert!(it.game.setup.daily, "the second line is the daily run");
        it.game.score = 5150;
        it.game.go_home();
    })?;
    player.wait(3.0);
    player.press("x")?;
    let copied = player.cx.update(|cx| cx.read_from_clipboard());
    let copied = copied.and_then(|it| it.text()).unwrap_or_default();
    assert!(copied.contains("5150 POINTS"), "X copies, not {copied:?}");
    println!("{copied}");
    player.wait(0.4);
    player.shoot("daily")?;

    // A window as large as a screen shows the same, but larger.
    let large = player
        .cx
        .open_window(size(px(2056.0), px(1290.0)), |window, cx| {
            cx.new(|cx| Console::new(None, window, cx))
        })?;
    player.window = large;
    player
        .cx
        .simulate_window_scale_factor_change(large.into(), 2.0);
    player.wait(2.0);
    player.shoot("large")?;
    println!("input works");
    Ok(())
}
