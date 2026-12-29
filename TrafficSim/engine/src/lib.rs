//! A deterministic, finite intersection simulation in metres and 50 ms ticks.
use serde::{Deserialize, Serialize};

pub const STEP: f64 = 0.05;
pub const NORMAL_SPEED: f64 = 7.2;
pub const MAX_LANE: usize = 24;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Turn {
    Left,
    Straight,
    Right,
    Uturn,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Spec {
    pub turn: Turn,
    pub special: bool,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Signal {
    Red,
    Yellow,
    Green,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Queued,
    Moving,
    WaitingLeft,
    Yielding,
    Signal,
    Blocked,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct CarView {
    pub id: usize,
    pub approach: usize,
    pub lane: usize,
    pub turn: Turn,
    pub special: bool,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub speed: f64,
    pub state: State,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct PedestrianView {
    pub id: usize,
    pub approach: usize,
    pub x: f64,
    pub y: f64,
    pub jaywalking: bool,
    pub crossing: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub tick: u64,
    pub finished: bool,
    pub total: usize,
    pub passed: usize,
    pub signals: [Signal; 4],
    pub walk: [bool; 4],
    pub remaining: f64,
    pub cars: Vec<CarView>,
    pub pedestrians: Vec<PedestrianView>,
    pub yields: usize,
    pub jaywalkers: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<ring::Light>,
    pub walkers: usize,
}

mod people;
pub mod ring;
mod road;
use people::Crowd;
use road::{last_conflict, Route, GAP, WAIT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Queue,
    Staging,
    Crossing,
}

struct Car {
    id: usize,
    route: Route,
    special: bool,
    stage: Stage,
    s: f64,
    speed: f64,
    state: State,
    arrived: u64,
}

impl Car {
    fn view(&self) -> CarView {
        let (x, y, angle) = self.route.pose(self.s);
        CarView {
            id: self.id,
            approach: self.route.arm,
            lane: self.route.lane,
            turn: self.route.turn,
            special: self.special,
            x,
            y,
            angle,
            speed: self.speed,
            state: self.state,
        }
    }

    fn profile(&self) -> usize {
        self.route.profile(self.stage == Stage::Staging)
    }
    fn lane(&self) -> usize {
        self.route.arm * 2 + self.route.lane
    }

    fn move_one(&mut self, limit: f64, waiting: State) {
        let v = if self.special {
            NORMAL_SPEED * 1.5
        } else {
            NORMAL_SPEED
        };
        let ds = (limit - self.s).clamp(0.0, v * STEP);
        self.speed = ds / STEP;
        self.s += ds;
        self.state = if ds > 1e-8 { State::Moving } else { waiting };
    }
}

struct Lights {
    signals: [Signal; 4],
    walk: [bool; 4],
    remaining: f64,
}
impl Lights {
    fn at(tick: u64) -> Self {
        let half = tick % 340;
        let axis = (tick / 340 % 2) as usize;
        let (signal, bound) = match half {
            0..240 => (Signal::Green, 240),
            240..300 => (Signal::Yellow, 300),
            _ => (Signal::Red, 340),
        };
        Self {
            signals: std::array::from_fn(|a| if a % 2 == axis { signal } else { Signal::Red }),
            walk: std::array::from_fn(|a| a % 2 != axis && half < 140),
            remaining: (bound - half) as f64 * STEP,
        }
    }
}

pub struct Intersection {
    now: u64,
    total: usize,
    cars: Vec<Car>,
    crowd: Crowd,
    yields: usize,
}

impl Intersection {
    pub fn new(queues: Vec<Vec<Spec>>, seed: u32) -> Result<Self, String> {
        if queues.len() != 8 {
            return Err("需要北、东、南、西各两条进口车道".into());
        }
        let mut cars = Vec::new();
        for (lane, q) in queues.into_iter().enumerate() {
            if q.len() > MAX_LANE {
                return Err(format!("每条车道最多 {MAX_LANE} 辆车"));
            }
            for (n, spec) in q.into_iter().enumerate() {
                if spec.turn == Turn::Uturn {
                    return Err("十字路口不支持掉头".into());
                }
                if matches!((lane % 2, spec.turn), (0, Turn::Right) | (1, Turn::Left)) {
                    return Err("左转车须在内侧车道，右转车须在外侧车道".into());
                }
                cars.push(Car {
                    id: cars.len() + 1,
                    route: Route {
                        arm: lane / 2,
                        lane: lane % 2,
                        turn: spec.turn,
                    },
                    special: spec.special,
                    stage: Stage::Queue,
                    s: -(n as f64) * GAP,
                    speed: 0.0,
                    state: State::Queued,
                    arrived: 0,
                });
            }
        }
        if cars.is_empty() {
            return Err("请至少添加一辆车".into());
        }
        Ok(Self {
            now: 0,
            total: cars.len(),
            cars,
            crowd: Crowd::new(seed),
            yields: 0,
        })
    }

    pub fn tick(&self) -> u64 {
        self.now
    }
    pub fn finished(&self) -> bool {
        self.cars.is_empty()
    }

    pub fn snapshot(&self) -> Snapshot {
        let lights = Lights::at(self.now);
        Snapshot {
            tick: self.now,
            finished: self.finished(),
            total: self.total,
            passed: self.total - self.cars.len(),
            signals: lights.signals,
            walk: lights.walk,
            remaining: lights.remaining,
            cars: self.cars.iter().map(Car::view).collect(),
            pedestrians: self.crowd.views(),
            yields: self.yields,
            jaywalkers: self.crowd.jaywalkers,
            lights: Vec::new(),
            walkers: self.crowd.walkers,
        }
    }

    fn crossings_in_use(&self) -> [bool; 4] {
        let mut occupied = [false; 4];
        for c in self.cars.iter().filter(|c| c.stage != Stage::Queue) {
            if c.s < c.route.entry_clear() {
                occupied[c.route.arm] = true;
            }
            if c.s > c.route.hold() && c.s < c.route.clear() {
                occupied[c.route.exit()] = true;
            }
        }
        occupied
    }

    // A movement is admitted only if it can clear every other reserved route.
    // A following vehicle on exactly the same route instead observes a gap.
    fn conflicting(&self, index: usize, staging: bool) -> bool {
        let car = &self.cars[index];
        let request = car.route.profile(staging);
        self.cars.iter().enumerate().any(|(i, other)| {
            if i == index || other.stage == Stage::Queue || other.s >= other.route.clear() {
                return false;
            }
            let profile = other.profile();
            if profile == request && !staging {
                return other.s - car.s < GAP;
            }
            if other.stage == Stage::Staging {
                // No perpendicular waiting box may obstruct a left-turn exit.
                if staging && car.route.arm % 2 != other.route.arm % 2 {
                    return true;
                }
                // Retain clearance for a vehicle already in the waiting box.
                if car.stage == Stage::Queue
                    && other.s >= WAIT
                    && self.now - other.arrived >= 80
                    && last_conflict(request, other.route.profile(false)) >= 0.0
                {
                    return true;
                }
            }
            last_conflict(request, profile) >= other.s
        })
    }

    fn permit(&self, i: usize, lights: &Lights, busy: [bool; 4]) -> Result<Stage, State> {
        let car = &self.cars[i];
        let arm = car.route.arm;
        let left = car.route.turn == Turn::Left;
        let staging = left && car.stage == Stage::Queue;
        if car.stage == Stage::Queue {
            match lights.signals[arm] {
                Signal::Green => {}
                Signal::Red if car.special || car.route.turn == Turn::Right => {}
                _ => return Err(State::Signal),
            }
            if busy[arm] || (lights.signals[arm] == Signal::Red && busy[car.route.exit()]) {
                return Err(State::Yielding);
            }
        } else {
            // Left turns stop in the marked box before claiming the turn.
            if self.now - car.arrived < 14 {
                return Err(State::WaitingLeft);
            }
            if busy[car.route.exit()] {
                return Err(State::Yielding);
            }
        }
        if self.conflicting(i, staging) {
            return Err(if car.stage == Stage::Staging {
                State::WaitingLeft
            } else {
                State::Blocked
            });
        }
        Ok(if staging {
            Stage::Staging
        } else {
            Stage::Crossing
        })
    }

    pub fn step(&mut self) {
        if self.finished() {
            return;
        }
        self.now += 1;
        let lights = Lights::at(self.now);
        // Decide pedestrian arrivals before any vehicle gets the right of way.
        let busy = self
            .crowd
            .step(self.now, lights.walk, self.crossings_in_use());
        let mut requests: Vec<_> = self
            .cars
            .iter()
            .enumerate()
            .filter(|(_, c)| match c.stage {
                Stage::Queue => c.s >= 0.0,
                Stage::Staging => c.s >= WAIT,
                Stage::Crossing => false,
            })
            .map(|(i, c)| {
                let priority = if c.stage == Stage::Staging && self.now - c.arrived >= 80 {
                    0
                } else if c.special {
                    1
                } else if c.route.turn == Turn::Straight {
                    2
                } else if c.stage == Stage::Staging {
                    3
                } else {
                    4
                };
                (priority, c.arrived, i)
            })
            .collect();
        requests.sort_unstable();
        for (_, _, i) in requests {
            let decision = self.permit(i, &lights, busy);
            let car = &mut self.cars[i];
            match decision {
                Ok(next) => car.stage = next,
                Err(wait) => {
                    if wait == State::Yielding && car.state != State::Yielding {
                        self.yields += 1
                    }
                    car.state = wait;
                }
            }
        }
        // Cars stay in original lane order, so each follower sees the updated
        // position of its leader. Reservations prevent conflicting merges.
        let mut ahead = [f64::INFINITY; 8];
        for car in &mut self.cars {
            let lane = car.lane();
            let limit = ahead[lane] - GAP;
            let before = car.s;
            let (target, wait) = match car.stage {
                Stage::Queue => (
                    0.0,
                    if before < 0.0 {
                        State::Queued
                    } else {
                        car.state
                    },
                ),
                Stage::Staging => (
                    WAIT,
                    if before < WAIT {
                        State::WaitingLeft
                    } else {
                        car.state
                    },
                ),
                Stage::Crossing if busy[car.route.exit()] && before <= car.route.hold() => {
                    (car.route.hold(), State::Yielding)
                }
                Stage::Crossing => (car.route.finish(), State::Moving),
            };
            let previous = car.state;
            if limit < target {
                car.move_one(limit, State::Blocked)
            } else {
                car.move_one(target, wait);
            }
            if car.state == State::Yielding && previous != State::Yielding {
                self.yields += 1;
            }
            if before < target && car.s >= target {
                car.arrived = self.now;
            }
            ahead[lane] = car.s;
        }
        self.cars.retain(|c| c.s < c.route.finish());
    }
}

#[cfg(test)]
mod tests;
