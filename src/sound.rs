//! Square waves, static and a small band, through the default output. Without a device the game is silent.
//!
//! The way samples reach the device follows the synth template of the TOTEMui gallery.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    Device, FromSample, I24, OutputCallbackInfo, SampleFormat, SizedSample, Stream, StreamConfig,
};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::game::Event;

const VOICES: usize = 24;
const QUEUE: usize = 256;

#[derive(Clone, Copy)]
struct Note {
    /// In hertz. Static has none.
    pitch: Option<f32>,
    /// Seconds until it starts, and how long it takes to die away.
    after: f32,
    length: f32,
    level: f32,
}

fn tone(pitch: f32, after: f32, length: f32, level: f32) -> Note {
    Note {
        pitch: Some(pitch),
        after,
        length,
        level,
    }
}

fn hiss(after: f32, length: f32, level: f32) -> Note {
    Note {
        pitch: None,
        after,
        length,
        level,
    }
}

/// The steps of a pentatonic scale, so that any run of landings is a melody.
fn step(index: u32) -> f32 {
    const SCALE: [i32; 5] = [0, 2, 4, 7, 9];
    let semitones = SCALE[index as usize % 5] + 12 * (index as i32 / 5);
    330.0 * 2f32.powf(semitones as f32 / 12.0)
}

fn notes(event: Event) -> Vec<Note> {
    match event {
        Event::Selected => vec![tone(880.0, 0.0, 0.03, 0.10)],
        Event::Steered => vec![tone(660.0, 0.0, 0.025, 0.09)],
        Event::Denied => vec![hiss(0.0, 0.12, 0.2), tone(140.0, 0.0, 0.08, 0.12)],
        Event::Clean => vec![
            tone(784.0, 0.0, 0.05, 0.12),
            tone(1047.0, 0.05, 0.05, 0.12),
            tone(1568.0, 0.10, 0.12, 0.12),
        ],
        Event::Mayday => (0..4)
            .map(|index| {
                let pitch = if index % 2 == 0 { 988.0 } else { 740.0 };
                tone(pitch, index as f32 * 0.12, 0.11, 0.16)
            })
            .collect(),
        Event::Rush => (0..8)
            .map(|index| tone(step(index), index as f32 * 0.045, 0.12, 0.15))
            .collect(),
        Event::Cleared => vec![tone(523.0, 0.0, 0.05, 0.12), tone(784.0, 0.05, 0.08, 0.12)],
        Event::Called => vec![tone(262.0, 0.0, 0.06, 0.14), tone(392.0, 0.07, 0.10, 0.14)],
        // Every landing of a streak sounds higher than the one before.
        Event::Landed(multiplier) => {
            let root = step(multiplier - 1);
            vec![
                tone(root, 0.0, 0.10, 0.18),
                tone(root * 1.5, 0.07, 0.22, 0.16),
            ]
        }
        Event::Shaved => vec![
            tone(1175.0, 0.0, 0.04, 0.12),
            tone(1568.0, 0.04, 0.10, 0.12),
        ],
        Event::Banked => (0..5)
            .map(|index| tone(step(index + 2), index as f32 * 0.05, 0.14, 0.15))
            .collect(),
        Event::Chained(chain) => (0..3)
            .map(|index| {
                tone(
                    step(chain + index + 3),
                    0.12 + index as f32 * 0.04,
                    0.07,
                    0.10,
                )
            })
            .collect(),
        Event::BossUp => (0..8)
            .map(|index| {
                let pitch = if index % 2 == 0 { 110.0 } else { 82.0 };
                tone(pitch, index as f32 * 0.13, 0.2, 0.22)
            })
            .collect(),
        Event::BossDown => (0..10)
            .map(|index| tone(step(index + 1), index as f32 * 0.06, 0.25, 0.14))
            .collect(),
        Event::Combo => (0..6)
            .map(|index| tone(step(index * 2 + 3), index as f32 * 0.05, 0.2, 0.12))
            .collect(),
        Event::Picked => vec![tone(988.0, 0.0, 0.05, 0.13), tone(1319.0, 0.05, 0.14, 0.13)],
        Event::FocusOn => (0..5)
            .map(|index| tone(660.0 * 0.75f32.powi(index), index as f32 * 0.04, 0.12, 0.13))
            .collect(),
        Event::FocusOff => (0..4)
            .map(|index| tone(220.0 * 1.35f32.powi(index), index as f32 * 0.03, 0.07, 0.11))
            .collect(),
        Event::Intruder => (0..6)
            .map(|index| {
                let pitch = if index % 2 == 0 { 311.0 } else { 440.0 };
                tone(pitch, index as f32 * 0.09, 0.09, 0.16)
            })
            .collect(),
        Event::ShotDown => {
            let mut notes: Vec<Note> = (0..6)
                .map(|index| tone(step(index + 4), 0.15 + index as f32 * 0.05, 0.16, 0.13))
                .collect();
            notes.push(hiss(0.0, 0.4, 0.3));
            notes
        }
        Event::Shielded => vec![
            hiss(0.0, 0.15, 0.2),
            tone(196.0, 0.0, 0.3, 0.18),
            tone(587.0, 0.05, 0.3, 0.12),
        ],
        Event::Conflict => vec![tone(233.0, 0.0, 0.10, 0.16)],
        Event::Crashed => vec![
            hiss(0.0, 0.7, 0.35),
            tone(82.0, 0.0, 0.5, 0.25),
            tone(58.0, 0.1, 0.8, 0.25),
        ],
        Event::ShiftOver => (0..4)
            .map(|index| tone(step(index * 2), index as f32 * 0.12, 0.35, 0.16))
            .collect(),
        Event::Failed => (0..4)
            .map(|index| tone(220.0 * 0.84f32.powi(index), index as f32 * 0.2, 0.4, 0.18))
            .collect(),
    }
}

/// How the band plays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Music {
    /// How many instruments: bass, drums, and then two voices.
    pub layers: u8,
    /// Sixteenths a second.
    pub speed: f32,
}

#[derive(Clone, Copy)]
enum Command {
    Note(Note),
    Music(Music),
}

pub struct Sound {
    /// The sound stops when this is dropped. A recording has none.
    _stream: Option<Stream>,
    commands: Producer<Command>,
    music: Music,
}

impl Sound {
    pub fn open() -> Option<Self> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let config = supported.config();
        let (commands, queue) = RingBuffer::new(QUEUE);
        let synth = Synth::new(
            queue,
            config.sample_rate as f32,
            usize::from(config.channels),
        );
        let stream = match supported.sample_format() {
            SampleFormat::F32 => synth.play::<f32>(&device, config),
            SampleFormat::F64 => synth.play::<f64>(&device, config),
            SampleFormat::I16 => synth.play::<i16>(&device, config),
            SampleFormat::I24 => synth.play::<I24>(&device, config),
            SampleFormat::I32 => synth.play::<i32>(&device, config),
            SampleFormat::U8 => synth.play::<u8>(&device, config),
            SampleFormat::U16 => synth.play::<u16>(&device, config),
            _ => None,
        }?;
        Some(Self {
            _stream: Some(stream),
            commands,
            music: Music::default(),
        })
    }

    /// Sound for a film, and what to take its samples from.
    #[cfg(feature = "screenshot")]
    pub fn record() -> (Self, Recording) {
        let (commands, queue) = RingBuffer::new(QUEUE);
        let sound = Self {
            _stream: None,
            commands,
            music: Music::default(),
        };
        (sound, Recording(Synth::new(queue, 48_000.0, 1)))
    }

    pub fn play(&mut self, event: Event) {
        for note in notes(event) {
            // The queue only fills up when the device is gone, and then nobody listens.
            self.commands.push(Command::Note(note)).ok();
        }
    }

    /// Change how the band plays, from the next note on.
    pub fn accompany(&mut self, music: Music) {
        if music != self.music && self.commands.push(Command::Music(music)).is_ok() {
            self.music = music;
        }
    }
}

/// Sound that nobody hears, at 48 kHz.
#[cfg(feature = "screenshot")]
pub struct Recording(Synth);

#[cfg(feature = "screenshot")]
impl Recording {
    pub fn take(&mut self, buffer: &mut [f32]) {
        self.0.fill(buffer);
    }
}

#[derive(Clone, Copy)]
struct Voice {
    note: Note,
    /// Seconds since it was asked for.
    age: f32,
    phase: f32,
}

/// What the audio thread owns.
struct Synth {
    queue: Consumer<Command>,
    voices: [Option<Voice>; VOICES],
    rate: f32,
    channels: usize,
    noise: u32,
    music: Music,
    /// How much of the current sixteenth has passed, and its place in the loop.
    sixteenth: f32,
    place: usize,
}

/// Semitones above A for each bar of the loop.
const CHORDS: [[i32; 3]; 4] = [[0, 3, 7], [-4, 0, 3], [3, 7, 10], [-2, 2, 5]];

impl Synth {
    fn new(queue: Consumer<Command>, rate: f32, channels: usize) -> Self {
        Self {
            queue,
            voices: [None; VOICES],
            rate,
            channels,
            noise: 0x2545_F491,
            music: Music::default(),
            sixteenth: 0.0,
            place: 0,
        }
    }

    fn start(&mut self, note: Note) {
        if let Some(slot) = self.voices.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(Voice {
                note,
                age: 0.0,
                phase: 0.0,
            });
        }
    }

    /// Play the next sixteenth of the loop when it is time.
    fn band(&mut self) {
        let Music { layers, speed } = self.music;
        if layers == 0 {
            (self.sixteenth, self.place) = (0.0, 0);
            return;
        }
        self.sixteenth += speed / self.rate;
        if self.sixteenth < 1.0 {
            return;
        }
        self.sixteenth -= 1.0;
        let (bar, beat) = (self.place / 16 % 4, self.place % 16);
        self.place += 1;
        let chord = CHORDS[bar];
        let pitch = |semitones: i32| 110.0 * 2f32.powf(semitones as f32 / 12.0);
        if matches!(beat, 0 | 3 | 6 | 8 | 11 | 14) {
            let octave = if beat == 6 || beat == 14 { 0 } else { -12 };
            self.start(tone(pitch(chord[0] + octave), 0.0, 0.18, 0.11));
        }
        if layers >= 2 {
            if beat % 8 == 0 {
                self.start(tone(55.0, 0.0, 0.09, 0.16));
            }
            if beat % 8 == 4 {
                self.start(hiss(0.0, 0.08, 0.07));
            } else if beat % 2 == 0 {
                self.start(hiss(0.0, 0.02, 0.05));
            }
        }
        if layers >= 3 {
            let note = chord[beat % 3] + 24;
            self.start(tone(pitch(note), 0.0, 0.07, 0.045));
        }
        if layers >= 4 && beat % 4 == 2 {
            let note = chord[(bar + beat / 4) % 3] + 36;
            self.start(tone(pitch(note), 0.0, 0.16, 0.05));
        }
    }

    fn sample(&mut self) -> f32 {
        self.band();
        // A xorshift step of static, shared by every voice.
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let grain = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let mut sum = 0.0;
        for slot in &mut self.voices {
            let Some(voice) = slot else { continue };
            let Note {
                pitch,
                after,
                length,
                level,
            } = voice.note;
            voice.age += 1.0 / self.rate;
            let at = voice.age - after;
            if at < 0.0 {
                continue;
            }
            if at >= length {
                *slot = None;
                continue;
            }
            let fade = 1.0 - at / length;
            let wave = match pitch {
                Some(pitch) => {
                    voice.phase = (voice.phase + pitch / self.rate).fract();
                    if voice.phase < 0.5 { 1.0 } else { -1.0 }
                }
                None => grain,
            };
            sum += wave * level * fade * fade;
        }
        (sum * 0.6).clamp(-1.0, 1.0)
    }

    /// Fill a buffer. The device is waiting, so this must not lock, allocate or block.
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, buffer: &mut [T]) {
        while let Ok(command) = self.queue.pop() {
            match command {
                Command::Note(note) => self.start(note),
                Command::Music(music) => self.music = music,
            }
        }
        for frame in buffer.chunks_mut(self.channels) {
            frame.fill(T::from_sample(self.sample()));
        }
    }

    fn play<T: SizedSample + FromSample<f32>>(
        mut self,
        device: &Device,
        config: StreamConfig,
    ) -> Option<Stream> {
        let fill = move |buffer: &mut [T], _: &OutputCallbackInfo| self.fill(buffer);
        let stream = device
            .build_output_stream(config, fill, |_| (), None)
            .ok()?;
        stream.play().ok()?;
        Some(stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loudest sample, and the mean power, of a few seconds of the band.
    fn listen(music: Music) -> (f32, f32) {
        let mut synth = Synth::new(RingBuffer::new(1).1, 48_000.0, 1);
        synth.music = music;
        let count = 48_000 * 8;
        let (mut peak, mut power) = (0f32, 0f32);
        for _ in 0..count {
            let sample = synth.sample();
            peak = peak.max(sample.abs());
            power += sample * sample / count as f32;
        }
        (peak, power.sqrt())
    }

    #[test]
    fn the_band_is_heard_grows_and_leaves_room_for_effects() {
        let mut quieter = 0.0;
        for layers in 1..=4 {
            let (peak, level) = listen(Music { layers, speed: 9.0 });
            assert!(peak < 0.5, "{layers} layers peak at {peak}");
            assert!(level > quieter, "{layers} layers are fuller");
            quieter = level;
        }
        assert_eq!(listen(Music::default()), (0.0, 0.0));
    }
}
