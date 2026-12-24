//! Films clips of the game for the README, with its sound. `packaging/film.sh` runs this and cuts them.

use std::fs::File;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::career::Effects;
use crate::game::{BossKind, Card, ahead};
use crate::pilot::Pilot;
use crate::screenshot::{Player, Result};
use crate::sound::Recording;
use crate::view::Screen;

/// Milliseconds and samples in a frame.
const FRAME: u64 = 17;
const SAMPLES: usize = 48 * FRAME as usize;

struct Film {
    player: Player,
    pilot: Pilot,
    ffmpeg: Child,
    recording: Recording,
    sound: File,
}

impl Film {
    fn new(mut player: Player, path: &str) -> Result<Self> {
        let picture = player.cx.capture_screenshot(player.window.into())?;
        let size = format!("{}x{}", picture.width(), picture.height());
        let ffmpeg = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo"])
            .args(["-pix_fmt", "rgba", "-s", &size, "-framerate", "1000/17"])
            .args(["-i", "-", "-vf", "scale=1740:-2:flags=area"])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "10"])
            .arg(format!("{path}.mkv"))
            .stdin(Stdio::piped())
            .spawn()?;
        Ok(Self {
            recording: player.look(|it| it.record())?,
            player,
            pilot: Pilot::new(0.22, 9),
            ffmpeg,
            sound: File::create(format!("{path}.f32"))?,
        })
    }

    fn roll(&mut self, seconds: f64, flown: bool) -> Result {
        let step = FRAME as f64 / 1000.0;
        for _ in 0..(seconds / step) as usize {
            if flown {
                let pilot = &mut self.pilot;
                self.player.look(|it| pilot.play(&mut it.game, step))?;
            }
            self.player.cx.advance_clock(Duration::from_millis(FRAME));
            self.player.cx.run_until_parked();
            let window = self.player.window.into();
            let picture = self.player.cx.capture_screenshot(window)?;
            let pipe = self.ffmpeg.stdin.as_mut().ok_or("ffmpeg takes no frames")?;
            pipe.write_all(&picture)?;
            let mut samples = [0f32; SAMPLES];
            self.recording.take(&mut samples);
            let bytes: Vec<u8> = samples.iter().flat_map(|it| it.to_le_bytes()).collect();
            self.sound.write_all(&bytes)?;
        }
        Ok(())
    }

    /// Press keys with a pause after each.
    fn press(&mut self, keys: &[(&'static str, f64)]) -> Result {
        for &(key, seconds) in keys {
            self.player.press(key)?;
            self.roll(seconds, false)?;
        }
        Ok(())
    }

    fn cut(mut self) -> Result {
        drop(self.ffmpeg.stdin.take());
        let done = self.ffmpeg.wait()?;
        done.success().then_some(()).ok_or("ffmpeg failed".into())
    }
}

/// A run at an airport, some shifts in.
fn run(player: &mut Player, airport: usize, shift: u32, cards: usize) -> Result {
    player.look(|it| {
        it.career.airport = airport;
        it.show(Screen::Home);
    })?;
    player.press("space")?;
    player.look(|it| {
        it.game.shift = shift;
        it.game.cards = Card::ALL[..cards].to_vec();
    })
}

/// Film one clip into a folder.
pub fn shoot(folder: &str, clip: &str) -> Result {
    let mut player = Player::open(folder)?;
    let path = format!("{folder}/{clip}");
    if clip == "start" {
        let mut film = Film::new(player, &path)?;
        film.roll(3.6, false)?;
        return film.cut();
    }
    player.wait(2.5);
    player.look(|it| it.career.effects = Effects::Full)?;
    match clip {
        "play" => {
            run(&mut player, 2, 7, 5)?;
            player.look(|it| it.career.trail = 4)?;
            player.fly(26.0)?;
            let mut film = Film::new(player, &path)?;
            film.roll(12.0, true)?;
            film.cut()
        }
        "cards" => {
            run(&mut player, 0, 1, 0)?;
            player.fly(14.0)?;
            player.look(|it| (it.game.pot, it.game.left) = (1300.0, 0.6))?;
            let mut film = Film::new(player, &path)?;
            film.roll(2.2, false)?;
            film.press(&[("d", 0.5), ("d", 0.6), ("space", 1.3)])?;
            film.press(&[("d", 0.5), ("d", 0.8), ("space", 1.2)])?;
            film.cut()
        }
        "mothership" | "blackout" | "president" => {
            let kind = match clip {
                "mothership" => BossKind::Mothership,
                "blackout" => BossKind::LightsOut,
                _ => BossKind::AirForceOne,
            };
            run(&mut player, 0, 1, 0)?;
            player.look(|it| {
                let mut shifts = (3..).step_by(3);
                let shift = shifts.find(|&shift| it.game.boss_of(shift) == Some(kind));
                it.game.shift = shift.expect("each comes up in nine shifts");
                it.career.trail = 3;
            })?;
            player.fly(12.0)?;
            player.look(|it| it.game.left = 0.8)?;
            let mut film = Film::new(player, &path)?;
            film.roll(12.0, true)?;
            film.cut()
        }
        "crash" => {
            run(&mut player, 1, 2, 3)?;
            player.fly(12.0)?;
            player.look(|it| {
                (it.game.pot, it.game.shields, it.game.strikes) = (2400.0, 0, 2);
                let waits = it.game.traffic.iter().find(|it| !it.cleared);
                let mut twin = waits.expect("someone waits").clone();
                twin.id = 9;
                twin.at = ahead(twin.at, twin.heading, 22.0);
                twin.heading = (twin.heading + 180.0) % 360.0;
                it.game.traffic.push(twin);
            })?;
            let mut film = Film::new(player, &path)?;
            film.roll(13.0, false)?;
            film.cut()
        }
        "casings" => {
            player.look(|it| {
                it.career.credits = 1271;
                it.show(Screen::Hangar);
            })?;
            // Down to the last list.
            player.press("w w w w")?;
            player.wait(0.5);
            let mut film = Film::new(player, &path)?;
            film.roll(0.8, false)?;
            film.press(&[("s", 0.5), ("space", 1.1), ("s", 0.5), ("space", 1.1)])?;
            film.press(&[("s", 0.5), ("space", 1.8)])?;
            film.cut()
        }
        "airports" => {
            player.look(|it| it.show(Screen::Airports))?;
            let mut film = Film::new(player, &path)?;
            film.roll(1.2, false)?;
            film.press(&[("s", 1.2), ("s", 1.2), ("s", 1.2), ("s", 1.4)])?;
            film.cut()
        }
        other => Err(format!("there is no clip {other}").into()),
    }
}
