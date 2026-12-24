//! The airports: where their runways lie, and what makes each one hard.

use totemui::{Point, Tone};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runway {
    pub name: &'static str,
    pub tone: Tone,
    pub threshold: Point,
    pub heading: f64,
}

impl Runway {
    const fn new(name: &'static str, tone: Tone, x: f64, y: f64, heading: f64) -> Self {
        Self {
            name,
            tone,
            threshold: Point::new(x, y),
            heading,
        }
    }

    fn along(&self, miles: f64) -> Point {
        let (east, north) = self.heading.to_radians().sin_cos();
        Point::new(
            self.threshold.x + east * miles,
            self.threshold.y + north * miles,
        )
    }

    /// The middle of its ring, where final approach starts.
    pub fn fix(&self) -> Point {
        self.along(-20.0)
    }

    pub fn end(&self) -> Point {
        self.along(14.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    None,
    /// Clouds drift by. No order reaches an aircraft inside.
    Storms,
    /// Aircraft fade until the sweep passes them again.
    Night,
    /// Intruders come all the time.
    Visitors,
}

pub struct Airport {
    pub name: &'static str,
    pub about: &'static str,
    /// Stars it takes to fly here.
    pub stars: u32,
    pub hazard: Hazard,
    /// How many runways are open in the first, second and later shifts.
    pub open: [usize; 3],
    /// Shorter is busier.
    pub pace: f64,
    /// What it pays, as a share of the usual.
    pub pay: f64,
    pub runways: &'static [Runway],
    /// Picks the shape of the land.
    pub land: f64,
    /// Whether the streets shine at night.
    pub lights: bool,
    /// Where it is on the globe: its latitude and longitude, and the code of its country.
    pub place: (f64, f64),
    pub country: &'static str,
}

pub const AIRPORTS: [Airport; 5] = [
    Airport {
        name: "SALT HARBOR",
        about: "Clear skies and one runway. The second opens in shift 2",
        stars: 0,
        hazard: Hazard::None,
        open: [1, 2, 2],
        pace: 1.1,
        pay: 1.0,
        runways: &[
            Runway::new("09", Tone::Blue, -10.0, -14.0, 90.0),
            Runway::new("18", Tone::Green, 22.0, 20.0, 180.0),
        ],
        land: 3.0,
        place: (36.5, -6.3),
        country: "ESP",
        lights: false,
    },
    Airport {
        name: "CAPE THUNDER",
        about: "No order reaches an aircraft inside a storm",
        stars: 2,
        hazard: Hazard::Storms,
        open: [2, 2, 2],
        pace: 1.0,
        pay: 1.4,
        runways: &[
            Runway::new("27", Tone::Blue, 12.0, 8.0, 270.0),
            Runway::new("36", Tone::Green, -26.0, -24.0, 0.0),
        ],
        land: 11.0,
        place: (-34.0, 18.4),
        country: "ZAF",
        lights: false,
    },
    Airport {
        name: "NEON CITY",
        about: "Heavy traffic. The third runway opens in shift 2",
        stars: 5,
        hazard: Hazard::None,
        open: [2, 3, 3],
        pace: 0.85,
        pay: 1.8,
        runways: &[
            Runway::new("09", Tone::Blue, -14.0, 24.0, 90.0),
            Runway::new("18", Tone::Green, 34.0, 6.0, 180.0),
            Runway::new("27", Tone::Pink, -2.0, -30.0, 270.0),
        ],
        land: 23.0,
        place: (35.6, 139.7),
        country: "JPN",
        lights: true,
    },
    Airport {
        name: "POLAR NIGHT",
        about: "Aircraft fade between two sweeps of the radar",
        stars: 8,
        hazard: Hazard::Night,
        open: [2, 2, 3],
        pace: 0.95,
        pay: 2.4,
        runways: &[
            Runway::new("36", Tone::Blue, 4.0, -22.0, 0.0),
            Runway::new("09", Tone::Green, -26.0, 26.0, 90.0),
            Runway::new("18", Tone::Pink, 38.0, 14.0, 180.0),
        ],
        land: 37.0,
        place: (69.6, 18.9),
        country: "NOR",
        lights: false,
    },
    Airport {
        name: "GROOM LAKE",
        about: "It is not on any chart. Something here hunts aircraft",
        stars: 10,
        hazard: Hazard::Visitors,
        open: [2, 2, 3],
        pace: 0.95,
        pay: 3.0,
        runways: &[
            Runway::new("27", Tone::Blue, 4.0, 26.0, 270.0),
            Runway::new("36", Tone::Green, -32.0, -20.0, 0.0),
            Runway::new("09", Tone::Pink, 14.0, -28.0, 90.0),
        ],
        land: 53.0,
        place: (37.2, -115.8),
        country: "USA",
        lights: false,
    },
];

/// The shifts to clear for the first, second and third star.
pub const STARS: [u32; 3] = [1, 3, 5];

pub fn stars(cleared: u32) -> u32 {
    STARS.iter().filter(|&&shift| cleared >= shift).count() as u32
}
