//! Deterministic, single-clock simulation. One tick is 100 ms. Car IDs and floors
//! are one-based on both sides of the desktop IPC boundary.

mod car;
use car::Car;

pub const FLOORS: u8 = 20;
pub const CARS: usize = 5;
pub const TICKS_PER_FLOOR: u8 = 10;
pub const DOOR_TICKS: u16 = 20;
const REASSIGN_GAIN: u64 = 10;
const PIN_AFTER: u64 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Direction {
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Snapshot {
    pub tick: u64,
    pub cars: [CarView; CARS],
    pub calls: Vec<CallView>,
    pub stats: Stats,
    pub recent: Vec<PickupView>,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CarView {
    pub id: u8,
    pub position: f64,
    pub floor: u8,
    pub direction: Option<Direction>,
    pub door_open: bool,
    pub door_ticks: u16,
    pub emergency: bool,
    /// Cabin buttons only. Assigned hall calls are in Snapshot::calls.
    pub stops: Vec<u8>,
    /// Next actual stop, not the next floor passed.
    pub next: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PickupView {
    pub floor: u8,
    pub direction: Direction,
    pub car: u8,
    pub wait_ticks: u64,
    pub tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CallView {
    pub floor: u8,
    pub direction: Direction,
    pub car: Option<u8>,
    pub wait_ticks: u64,
    pub destination: Option<u8>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Stats {
    pub completed: u64,
    pub total_wait_ticks: u64,
    pub max_wait_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Call {
    floor: u8,
    direction: Direction,
    since: u64,
    destination: Option<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Policy {
    Insertion,
    Nearest,
}

pub struct Engine {
    now: u64,
    cars: [Car; CARS],
    unassigned: Vec<Call>,
    stats: Stats,
    recent: Vec<PickupView>,
    policy: Policy,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new([1, 5, 10, 15, 20])
    }
}

impl Engine {
    /// Start with closed doors. Clamp invalid starting positions to the building.
    pub fn new(floors: [u8; CARS]) -> Self {
        Self {
            now: 0,
            cars: floors.map(|floor| Car::new(floor.clamp(1, FLOORS))),
            unassigned: Vec::new(),
            stats: Stats::default(),
            recent: Vec::new(),
            policy: Policy::Insertion,
        }
    }

    /// Comparison policy: dispatch to the nearest active car by physical distance.
    /// Movement, turn rules, door times and request handling stay identical.
    pub fn nearest() -> Self {
        Self {
            policy: Policy::Nearest,
            ..Self::default()
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut calls = Vec::new();
        let mut append = |call: &Call, car| {
            calls.push(CallView {
                floor: call.floor,
                direction: call.direction,
                car,
                wait_ticks: self.now - call.since,
                destination: call.destination,
            })
        };
        let cars = std::array::from_fn(|i| {
            let car = &self.cars[i];
            let id = i as u8 + 1;
            for call in &car.jobs {
                append(call, Some(id));
            }
            car.view(id)
        });
        for call in &self.unassigned {
            append(call, None);
        }
        calls.sort_by_key(|c| std::cmp::Reverse(c.wait_ticks));
        Snapshot {
            tick: self.now,
            cars,
            calls,
            stats: self.stats,
            recent: self.recent.clone(),
        }
    }

    pub fn tick(&mut self) {
        self.now += 1;
        for car in &mut self.cars {
            car.advance(1);
        }
        self.settle();
        if self.now.is_multiple_of(10) && self.policy == Policy::Insertion {
            self.rebalance(false);
        }
    }

    /// Register one illuminated hall button. Repeated presses preserve its age.
    /// A scripted passenger's destination becomes an inside stop only at pickup.
    pub fn call(
        &mut self,
        floor: u8,
        direction: Direction,
        destination: Option<u8>,
    ) -> Result<(), String> {
        check_floor(floor)?;
        let is_ahead = |to| match direction {
            Direction::Up => to > floor,
            Direction::Down => to < floor,
        };
        if !is_ahead(1) && !is_ahead(FLOORS) {
            return Err("该楼层没有此呼叫方向".into());
        }
        if let Some(to) = destination {
            check_floor(to)?;
            if !is_ahead(to) {
                return Err("目的层与呼叫方向不符".into());
            }
        }
        if self
            .unassigned
            .iter()
            .chain(self.cars.iter().flat_map(|c| &c.jobs))
            .any(|c| (c.floor, c.direction) == (floor, direction))
        {
            return Ok(());
        }
        self.assign(Call {
            floor,
            direction,
            since: self.now,
            destination,
        });
        self.settle();
        Ok(())
    }

    pub fn select(&mut self, id: u8, floor: u8) -> Result<(), String> {
        check_floor(floor)?;
        let car = self.active_car(id)?;
        if !car.is_at(floor) || car.door == 0 {
            car.inside.insert(floor);
        }
        self.settle();
        Ok(())
    }

    pub fn door(&mut self, id: u8, open: bool) -> Result<(), String> {
        let car = self.active_car(id)?;
        if open && !car.level() {
            return Err("电梯未平层，无法开门".into());
        }
        car.set_door(open);
        self.settle();
        Ok(())
    }

    /// Freeze position, cabin queue and door timer. Hall buttons belong to the
    /// building, so they are reassigned immediately with their original timestamp.
    pub fn emergency(&mut self, id: u8) -> Result<(), String> {
        let car = self.car_mut(id)?;
        car.emergency = !car.emergency;
        let resuming = !car.emergency;
        let mut pending = if resuming {
            std::mem::take(&mut self.unassigned)
        } else {
            std::mem::take(&mut car.jobs)
        };
        pending.sort_by_key(|c| c.since);
        for call in pending {
            self.assign(call);
        }
        self.settle();
        if resuming && self.policy == Policy::Insertion {
            self.rebalance(true);
        }
        Ok(())
    }

    fn car_mut(&mut self, id: u8) -> Result<&mut Car, String> {
        self.cars
            .get_mut((id as usize).wrapping_sub(1))
            .ok_or_else(|| "电梯编号应为 1 至 5".into())
    }

    fn active_car(&mut self, id: u8) -> Result<&mut Car, String> {
        let car = self.car_mut(id)?;
        if car.emergency {
            Err("电梯已急停，请先恢复运行".into())
        } else {
            Ok(car)
        }
    }

    fn settle(&mut self) {
        for (index, car) in self.cars.iter_mut().enumerate() {
            if let Some(call) = car.settle() {
                let wait = self.now - call.since;
                self.recent.insert(
                    0,
                    PickupView {
                        floor: call.floor,
                        direction: call.direction,
                        car: index as u8 + 1,
                        wait_ticks: wait,
                        tick: self.now,
                    },
                );
                self.recent.truncate(30);
                self.stats.completed += 1;
                self.stats.total_wait_ticks += wait;
                self.stats.max_wait_ticks = self.stats.max_wait_ticks.max(wait);
            }
        }
    }

    fn assign(&mut self, call: Call) {
        let candidate = self
            .cars
            .iter()
            .enumerate()
            .filter(|(_, car)| !car.emergency)
            .min_by_key(|(_, car)| {
                let distance = car.position.abs_diff(call.floor * TICKS_PER_FLOOR);
                match self.policy {
                    Policy::Nearest => (0, 0, distance),
                    Policy::Insertion => {
                        let (cost, eta) = car.insertion_cost(call, self.now);
                        (cost, eta, distance)
                    }
                }
            })
            .map(|(index, _)| index);
        match candidate {
            Some(i) => self.cars[i].jobs.push(call),
            None => self.unassigned.push(call),
        }
    }

    // Re-evaluate after route changes. Require both a faster pickup and a net
    // gain for the group. Pin older requests to their LOOK sweep so changing
    // traffic cannot bounce the same request between cars indefinitely.
    fn rebalance(&mut self, recovered: bool) {
        let mut queue: Vec<_> = self
            .cars
            .iter()
            .enumerate()
            .flat_map(|(i, car)| car.jobs.iter().map(move |&call| (i, call)))
            .filter(|(_, call)| recovered || self.now - call.since < PIN_AFTER)
            .collect();
        queue.sort_by_key(|(_, call)| call.since);
        for (owner, call) in queue {
            let mut without = self.cars[owner].clone();
            without.jobs.retain(|c| *c != call);
            let (cost, eta) = without.insertion_cost(call, self.now);
            if eta <= REASSIGN_GAIN {
                continue;
            }
            let best = self
                .cars
                .iter()
                .enumerate()
                .filter(|(i, car)| *i != owner && !car.emergency)
                .map(|(i, car)| (i, car.insertion_cost(call, self.now)))
                .filter(|(_, (price, time))| {
                    price + REASSIGN_GAIN < cost && time + REASSIGN_GAIN < eta
                })
                .min_by_key(|(_, score)| *score);
            if let Some((i, _)) = best {
                self.cars[owner].jobs.retain(|c| *c != call);
                self.cars[i].jobs.push(call);
            }
        }
        self.settle();
    }
}

fn check_floor(floor: u8) -> Result<(), String> {
    if (1..=FLOORS).contains(&floor) {
        Ok(())
    } else {
        Err("楼层应为 1 至 20".into())
    }
}

#[cfg(test)]
mod tests;
