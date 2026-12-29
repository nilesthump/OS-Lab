//! Route coordinates in metres. Cars move by arc length, never by angular increments.
use super::Turn;
use std::f64::consts::FRAC_PI_2;
use std::sync::OnceLock;

pub const STOP: f64 = 17.3; // Body centre. Front bumper is 15 cm behind the line.
pub const WAIT: f64 = STOP - 6.0;
pub const GAP: f64 = 6.0;
const RIGHT_START: f64 = STOP - 9.3;
const RIGHT_MID: f64 = RIGHT_START + 3.9 * FRAC_PI_2 / 2.0;
const LEFT_END: f64 = WAIT + 7.8 * FRAC_PI_2;
const RIGHT_END: f64 = RIGHT_START + 3.9 * FRAC_PI_2;

// Rotate a north approach (southbound) clockwise to one of the other approaches.
pub fn rotate(arm: usize, x: f64, y: f64) -> (f64, f64) {
    match arm {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub arm: usize,
    pub lane: usize,
    pub turn: Turn,
}

impl Route {
    pub fn exit(self) -> usize {
        let delta = match self.turn {
            Turn::Uturn => unreachable!("U-turns require the dedicated link"),
            Turn::Left => 1,
            Turn::Straight => 2,
            Turn::Right => 3,
        };
        (self.arm + delta) % 4
    }

    // Progress where the outbound straight would meet the intersection centreline.
    fn offset(self) -> f64 {
        match self.turn {
            Turn::Uturn => unreachable!("U-turns require the dedicated link"),
            Turn::Left => LEFT_END - 6.0,
            Turn::Right => RIGHT_END - 9.3,
            Turn::Straight => STOP,
        }
    }

    pub fn finish(self) -> f64 {
        self.offset() + 36.0
    }
    pub fn clear(self) -> f64 {
        self.offset() + 16.0
    }
    pub fn entry_clear(self) -> f64 {
        if self.turn == Turn::Right {
            RIGHT_MID
        } else {
            WAIT
        }
    }
    pub fn hold(self) -> f64 {
        // At the right-turn midpoint the complete body fits between both crossings.
        if self.turn == Turn::Right {
            RIGHT_MID
        } else {
            self.offset() + 7.0
        }
    }

    pub fn pose(self, s: f64) -> (f64, f64, f64) {
        let (x, y, a) = match self.turn {
            Turn::Uturn => unreachable!("U-turns require the dedicated link"),
            Turn::Left if s >= LEFT_END => (s - self.offset(), 1.8, 0.0),
            Turn::Left if s > WAIT => {
                let t = (s - WAIT) / 7.8;
                (6.0 - 7.8 * t.cos(), -6.0 + 7.8 * t.sin(), FRAC_PI_2 - t)
            }
            Turn::Right if s >= RIGHT_END => (self.offset() - s, -5.4, 2.0 * FRAC_PI_2),
            Turn::Right if s > RIGHT_START => {
                let t = (s - RIGHT_START) / 3.9;
                (-9.3 + 3.9 * t.cos(), -9.3 + 3.9 * t.sin(), FRAC_PI_2 + t)
            }
            _ => (-1.8 - 3.6 * self.lane as f64, s - STOP, FRAC_PI_2),
        };
        let (x, y) = rotate(self.arm, x, y);
        (x, y, a + self.arm as f64 * FRAC_PI_2)
    }

    pub fn profile(self, staging: bool) -> usize {
        let index = match self.turn {
            Turn::Uturn => unreachable!("U-turns require the dedicated link"),
            Turn::Left if staging => 4,
            Turn::Left => 0,
            Turn::Straight => 1 + self.lane,
            Turn::Right => 3,
        };
        self.arm * 5 + index
    }
}

#[derive(Clone, Copy)]
pub struct Body {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
}

impl Body {
    pub fn at(route: Route, s: f64) -> Self {
        let (x, y, a) = route.pose(s);
        Self {
            x,
            y,
            dx: a.cos(),
            dy: a.sin(),
        }
    }

    // Separating-axis test for 4.30 m by 1.85 m oriented rectangles.
    pub fn overlaps(self, other: Self, margin: f64) -> bool {
        let x = self.x - other.x;
        let y = self.y - other.y;
        if x.abs() > 6.0 || y.abs() > 6.0 {
            return false;
        }
        let cos = (self.dx * other.dx + self.dy * other.dy).abs();
        let sin = (self.dy * other.dx - self.dx * other.dy).abs();
        let long = 2.15 + margin;
        let short = 0.925 + margin;
        let parallel = long * (1.0 + cos) + short * sin;
        let normal = short * (1.0 + cos) + long * sin;
        [self, other]
            .into_iter()
            .all(|b| (x * b.dx + y * b.dy).abs() < parallel && (x * b.dy - y * b.dx).abs() < normal)
    }
}

// For each pair of movements store how far the existing car must go before
// the requested movement is safe. A staged left only owns the path to WAIT.
// Sampling every 0.4 m shifts the nearest camera pose by <=0.2 m and a
// rotating corner by <=0.121 m extra. Inflate each body by 0.36 m.
const N: usize = 20;
pub fn last_conflict(request: usize, existing: usize) -> f64 {
    static TABLE: OnceLock<[[f64; N]; N]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let samples: [Vec<(f64, Body)>; N] = std::array::from_fn(|i| {
            let route = Route {
                arm: i / 5,
                lane: usize::from(matches!(i % 5, 2 | 3)),
                turn: match i % 5 {
                    0 | 4 => Turn::Left,
                    3 => Turn::Right,
                    _ => Turn::Straight,
                },
            };
            let start = if i % 5 == 0 { WAIT } else { 0.0 };
            let end = if i % 5 == 4 { WAIT } else { route.clear() };
            let steps = ((end - start) / 0.4).ceil() as usize;
            (0..=steps)
                .map(|k| {
                    let s = start + (end - start) * k as f64 / steps as f64;
                    (s, Body::at(route, s))
                })
                .collect()
        });
        let mut table = [[-1.0; N]; N];
        for (a, path) in samples.iter().take(5).enumerate() {
            for (b, other) in samples.iter().enumerate() {
                let last = other
                    .iter()
                    .rev()
                    .find(|(_, body)| path.iter().any(|(_, p)| p.overlaps(*body, 0.36)));
                if let Some((s, _)) = last {
                    for r in [0, 5, 10, 15] {
                        table[a + r][(b + r) % N] = s + 0.21;
                    }
                }
            }
        }
        table
    })[request][existing]
}
