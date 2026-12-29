//! The ring is a network of nine local junctions. Mutex-like node reservations
//! and a downstream space check keep stopped queues out of the conflict areas.
mod geometry;
mod walk;
use crate::{CarView, Signal, Snapshot, Spec, State, MAX_LANE, NORMAL_SPEED, STEP};
pub use geometry::{map, Map};
use geometry::{path, Gate, Path, Point, GAP, HOLD, SCALE};
use serde::Serialize;
use walk::Crowd;

const ZEBRAS: usize = 29;
const CYCLE: u64 = 680;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Light {
    pub signal: Signal,
    pub walk: bool,
}

fn lights(tick: u64) -> [Light; ZEBRAS] {
    // Offset the nine controllers. At a two-input junction opposing requests
    // get disjoint 12 s green, 3 s yellow, 2 s all-red phases. A one-way exit
    // gets a longer green, then yellow and a protected pedestrian interval.
    const PHASE: [u64; 9] = [0, 100, 408, 215, 46, 150, 25, 42, 180];
    std::array::from_fn(|i| {
        let z = &map().crossings[i];
        let t = (tick + PHASE[z.node - 1] + if z.second { 340 } else { 0 }) % CYCLE;
        let green = if z.inbound && !matches!(z.node, 6 | 7 | 9) {
            240
        } else {
            440
        };
        let signal = if t < green {
            Signal::Green
        } else if t < green + 60 {
            Signal::Yellow
        } else {
            Signal::Red
        };
        Light {
            signal,
            walk: t >= green + 80 && t < CYCLE - 100,
        }
    })
}

struct Car {
    id: usize,
    origin: usize,
    spec: Spec,
    route: &'static Path,
    s: f64,
    speed: f64,
    state: State,
    next: usize,
    inside: bool,
    arrived: u64,
    wait_until: Option<u64>,
}
impl Car {
    fn gate(&self) -> Option<&'static Gate> {
        self.route.gates.get(self.next)
    }
    fn lane(&self) -> usize {
        self.origin % 2
    }
    fn view(&self) -> CarView {
        let (Point(x, y), angle) = self.route.pose(self.s);
        CarView {
            id: self.id,
            approach: self.origin / 2,
            lane: self.lane(),
            turn: self.spec.turn,
            special: self.spec.special,
            x,
            y,
            angle,
            speed: self.speed,
            state: self.state,
        }
    }
    fn position_on_link(&self) -> (usize, f64) {
        if self.next == 0 {
            (self.origin, self.s - self.route.gates[0].entry)
        } else {
            let last = &self.route.gates[self.next - 1];
            (2 * last.departure + self.lane(), self.s - last.exit)
        }
    }
    fn crossing_occupied(&self, occupied: &mut [bool; ZEBRAS]) {
        if !self.inside {
            return;
        }
        let g = self.gate().unwrap();
        for (z, s) in [(g.input, g.entry), (g.output, g.exit)] {
            if let Some(i) = z {
                if (self.s - s).abs() < HOLD {
                    occupied[i] = true;
                }
            }
        }
    }
    fn can_cross(
        &self,
        index: Option<usize>,
        right: bool,
        other: Option<usize>,
        lights: &[Light; ZEBRAS],
        busy: &[bool; ZEBRAS],
    ) -> Result<(), State> {
        if let Some(i) = index {
            match lights[i].signal {
                Signal::Green => {}
                Signal::Red if self.spec.special || right => {
                    if other.is_some_and(|j| busy[j]) {
                        return Err(State::Yielding);
                    }
                }
                _ => return Err(State::Signal),
            }
            if busy[i] {
                return Err(State::Yielding);
            }
        }
        Ok(())
    }
}

pub struct Roundabout {
    tick: u64,
    total: usize,
    cars: Vec<Car>,
    crowd: Crowd,
    yields: usize,
}
impl Roundabout {
    pub fn new(queues: Vec<Vec<Spec>>, seed: u32) -> Result<Self, String> {
        if queues.len() != 8 || queues.iter().any(|q| q.len() > MAX_LANE) {
            return Err(format!("环岛需要 8 条车道，每条至多 {MAX_LANE} 辆车"));
        }
        let mut cars = Vec::new();
        for (origin, queue) in queues.into_iter().enumerate() {
            for (n, spec) in queue.into_iter().enumerate() {
                let route = path(origin, spec.turn).ok_or("此车道无法按指定方向驶出环岛")?;
                cars.push(Car {
                    id: cars.len() + 1,
                    origin,
                    spec,
                    route,
                    s: route.gates[0].stop() - GAP * n as f64,
                    speed: 0.,
                    state: State::Queued,
                    next: 0,
                    inside: false,
                    arrived: 0,
                    wait_until: None,
                });
            }
        }
        if cars.is_empty() {
            return Err("请至少添加一辆车".into());
        }
        Ok(Self {
            tick: 0,
            total: cars.len(),
            cars,
            crowd: Crowd::new(seed),
            yields: 0,
        })
    }
    pub fn finished(&self) -> bool {
        self.cars.is_empty()
    }
    pub fn snapshot(&self) -> Snapshot {
        let states = lights(self.tick);
        Snapshot {
            tick: self.tick,
            finished: self.finished(),
            total: self.total,
            passed: self.total - self.cars.len(),
            cars: self.cars.iter().map(Car::view).collect(),
            pedestrians: self.crowd.views(),
            signals: std::array::from_fn(|i| states[i].signal),
            walk: std::array::from_fn(|i| states[i].walk),
            remaining: 0.,
            lights: states.to_vec(),
            yields: self.yields,
            jaywalkers: self.crowd.jaywalkers,
            walkers: self.crowd.walkers,
        }
    }

    pub fn step(&mut self) {
        if self.finished() {
            return;
        }
        self.tick += 1;
        let lights = lights(self.tick);
        let mut occupied = [false; ZEBRAS];
        let mut owned = [false; 10];
        let mut links = Vec::with_capacity(self.cars.len());
        let mut requests = Vec::new();
        for (i, c) in self.cars.iter().enumerate() {
            c.crossing_occupied(&mut occupied);
            let (key, s) = c.position_on_link();
            links.push((key, s, i));
            if let Some(g) = c.gate() {
                if c.inside {
                    owned[g.node] = true;
                } else if c.s >= g.stop() {
                    let priority = if self.tick - c.arrived > CYCLE {
                        0
                    } else if c.spec.special {
                        1
                    } else if g.left {
                        3
                    } else {
                        2
                    };
                    requests.push((priority, c.arrived, i));
                }
            }
        }
        let busy = self.crowd.step(self.tick, &lights, &occupied);

        // Order by actual position after merges, not by the initial queue id.
        links.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        let mut tail = [f64::INFINITY; 40];
        let mut limits = vec![f64::INFINITY; self.cars.len()];
        for (key, s, i) in links {
            limits[i] = self.cars[i].s + (tail[key] - s) - GAP;
            tail[key] = s;
        }
        requests.sort_unstable();
        let mut stops = vec![State::Queued; self.cars.len()];
        for (_, _, i) in requests {
            let c = &mut self.cars[i];
            let g = c.gate().unwrap();
            if let Err(reason) = c.can_cross(g.input, g.right, g.output, &lights, &busy) {
                stops[i] = reason;
            } else if owned[g.node] || tail[2 * g.departure + c.lane()] < HOLD + GAP {
                stops[i] = State::Blocked;
            } else {
                owned[g.node] = true;
                c.inside = true;
            }
        }

        for (i, c) in self.cars.iter_mut().enumerate() {
            let before = c.s;
            let mut target = c.route.len();
            let mut reason = stops[i];
            if let Some(g) = c.gate() {
                if !c.inside {
                    target = g.stop();
                } else {
                    let bay = g.entry + HOLD;
                    if g.left
                        && (before < bay || self.tick < *c.wait_until.get_or_insert(self.tick + 14))
                    {
                        target = bay;
                        reason = State::WaitingLeft;
                    } else if before <= g.exit - HOLD && g.output.is_some() {
                        if let Err(wait) = c.can_cross(g.output, g.right, g.input, &lights, &busy) {
                            target = g.exit - HOLD;
                            reason = wait;
                        }
                    }
                    // Even the shortest connector must leave room for the next stop.
                    target = target.min(g.clear());
                }
            }
            if limits[i] < target {
                target = limits[i];
                reason = State::Blocked;
            }
            let speed = NORMAL_SPEED * if c.spec.special { 1.5 } else { 1. };
            let ds = (target - before).clamp(0., speed * SCALE * STEP);
            c.s += ds;
            c.speed = ds / (SCALE * STEP);
            if ds > 1e-8 {
                reason = State::Moving;
            }
            if reason == State::Yielding && c.state != State::Yielding {
                self.yields += 1;
            }
            c.state = reason;
            if let Some(g) = c.gate() {
                if c.inside && c.s >= g.clear() {
                    c.inside = false;
                    c.next += 1;
                    c.wait_until = None;
                    c.arrived = self.tick;
                } else if before < g.stop() && c.s >= g.stop() {
                    c.arrived = self.tick;
                }
            }
        }
        self.cars.retain(|c| c.s < c.route.len());
    }
}

#[cfg(test)]
mod tests;
