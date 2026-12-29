use std::collections::BTreeSet;

use super::{Call, CarView, Direction, DOOR_TICKS, TICKS_PER_FLOOR};

impl Direction {
    fn reverse(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    fn between(from: u8, to: u8) -> Self {
        if from < to {
            Self::Up
        } else {
            Self::Down
        }
    }

    fn ahead(self, from: u8, to: u8) -> bool {
        match self {
            Self::Up => to >= from,
            Self::Down => to <= from,
        }
    }
}

#[derive(Clone)]
pub(super) struct Car {
    /// Position in tenths of a floor. Never integrate or compare floats.
    pub position: u8,
    direction: Option<Direction>,
    pub door: u16,
    departing: bool,
    pub emergency: bool,
    pub inside: BTreeSet<u8>,
    pub jobs: Vec<Call>,
}

impl Car {
    pub fn new(floor: u8) -> Self {
        Self {
            position: floor * TICKS_PER_FLOOR,
            direction: None,
            door: 0,
            departing: false,
            emergency: false,
            inside: BTreeSet::new(),
            jobs: Vec::new(),
        }
    }

    pub fn view(&self, id: u8) -> CarView {
        CarView {
            id,
            floor: self.last_floor(),
            position: self.position as f64 / f64::from(TICKS_PER_FLOOR),
            direction: self.direction,
            emergency: self.emergency,
            door_ticks: self.door,
            door_open: self.door > 0,
            stops: self.inside.iter().copied().collect(),
            next: self.plan().map(|(floor, _)| floor),
        }
    }

    pub fn level(&self) -> bool {
        self.position.is_multiple_of(TICKS_PER_FLOOR)
    }

    pub fn is_at(&self, floor: u8) -> bool {
        self.position == floor * TICKS_PER_FLOOR
    }

    fn last_floor(&self) -> u8 {
        if self.direction == Some(Direction::Down) {
            self.position.div_ceil(TICKS_PER_FLOOR)
        } else {
            self.position / TICKS_PER_FLOOR
        }
    }

    fn first_landing(&self) -> u8 {
        if self.departing {
            return if self.direction == Some(Direction::Up) {
                self.last_floor() + 1
            } else {
                self.last_floor() - 1
            };
        }
        if self.direction == Some(Direction::Up) {
            self.position.div_ceil(TICKS_PER_FLOOR)
        } else {
            self.position / TICKS_PER_FLOOR
        }
    }

    pub fn set_door(&mut self, open: bool) {
        if open {
            self.door = DOOR_TICKS;
            self.departing = false;
        } else if self.door > 0 {
            self.door = 0;
            // Once closed for departure, commit to the next segment. Otherwise
            // a hall press on every closing tick can starve the rest of a sweep.
            if let Some((floor, _)) = self.plan() {
                if !self.is_at(floor) {
                    self.direction = Some(Direction::between(self.last_floor(), floor));
                    self.departing = true;
                }
            }
        }
    }

    fn requests(&self) -> impl Iterator<Item = (u8, Option<Direction>)> + '_ {
        self.inside
            .iter()
            .map(|&f| (f, None))
            .chain(self.jobs.iter().map(|j| (j.floor, Some(j.direction))))
    }

    // A LOOK sweep serves cabin stops and compatible calls in order. If only
    // opposite hall buttons are ahead, the farthest becomes the turnaround.
    fn sweep(&self, from: u8, dir: Direction) -> Option<(u8, Option<Direction>)> {
        let mut nearest = None;
        let mut farthest = None;
        for (floor, hall) in self.requests().filter(|(f, _)| dir.ahead(from, *f)) {
            if (hall.is_none() || hall == Some(dir)) && nearest.is_none_or(|n| dir.ahead(floor, n))
            {
                nearest = Some(floor);
            }
            if farthest.is_none_or(|f| dir.ahead(f, floor)) {
                farthest = Some(floor);
            }
        }
        let last = farthest?;
        let target = nearest.unwrap_or(last);
        // At the last stop a cabin passenger can exit and a waiting passenger
        // can board in the reverse direction in the same door cycle.
        let service = if target != last
            || self
                .jobs
                .iter()
                .any(|j| j.floor == target && j.direction == dir)
        {
            Some(dir)
        } else if self.jobs.iter().any(|j| j.floor == target)
            || self.requests().any(|(f, _)| f != target)
        {
            Some(dir.reverse())
        } else {
            None
        };
        Some((target, service))
    }

    fn plan(&self) -> Option<(u8, Option<Direction>)> {
        let from = self.first_landing();
        let dir = match self.direction {
            Some(dir) => dir,
            None => {
                let (floor, hall) = self.requests().min_by_key(|(f, _)| f.abs_diff(from))?;
                if from == floor {
                    hall.unwrap_or(Direction::Up)
                } else {
                    Direction::between(from, floor)
                }
            }
        };
        self.sweep(from, dir)
            .or_else(|| self.sweep(from, dir.reverse()))
    }

    /// Resolve all zero-time transitions at a landing. One button per direction
    /// is possible here. An open door can admit a matching arrival immediately
    /// without restarting the timer on every press.
    pub fn settle(&mut self) -> Option<Call> {
        if self.emergency || self.departing || !self.level() {
            return None;
        }
        let here = self.last_floor();
        if self.door == 0 {
            let Some((target, service)) = self.plan() else {
                self.direction = None;
                return None;
            };
            if target != here {
                self.direction = Some(Direction::between(here, target));
                return None;
            }
            self.inside.remove(&here);
            self.direction = service;
            self.door = DOOR_TICKS;
        }

        let index = self.jobs.iter().position(|job| {
            job.floor == here && self.direction.is_none_or(|d| job.direction == d)
        })?;
        let call = self.jobs.remove(index);
        self.direction = Some(call.direction);
        if let Some(to) = call.destination {
            self.inside.insert(to);
        }
        Some(call)
    }

    /// Advance at most to the next door-close or landing event. Real time uses
    /// a budget of one. Route forecasts jump to each event using the same code.
    pub fn advance(&mut self, budget: u16) -> u16 {
        if self.emergency {
            return 0;
        }
        if self.door > 0 {
            let elapsed = self.door.min(budget);
            if elapsed == self.door {
                self.set_door(false);
            } else {
                self.door -= elapsed;
            }
            return elapsed;
        }
        let Some(dir) = self.direction else { return 0 };
        let distance = if self.level() {
            TICKS_PER_FLOOR
        } else {
            self.position
                .abs_diff(self.first_landing() * TICKS_PER_FLOOR)
        };
        self.departing = false;
        let elapsed = budget.min(u16::from(distance));
        match dir {
            Direction::Up => self.position += elapsed as u8,
            Direction::Down => self.position -= elapsed as u8,
        }
        elapsed
    }

    fn forecast(mut self, now: u64, focus: Call) -> (u64, u64) {
        let mut elapsed = 0;
        let mut total = 0;
        let mut eta = 0;
        while !self.jobs.is_empty() {
            if let Some(served) = self.settle() {
                if served == focus {
                    eta = elapsed;
                }
                // Increase the cost of delaying a passenger already waiting.
                let weight = 1 + ((now - served.since) / 100).min(2);
                total += weight * elapsed;
            }
            elapsed += u64::from(self.advance(u16::MAX));
        }
        (total, eta)
    }

    pub fn insertion_cost(&self, call: Call, now: u64) -> (u64, u64) {
        let before = self.clone().forecast(now, call).0;
        let mut route = self.clone();
        route.jobs.push(call);
        let (after, eta) = route.forecast(now, call);
        // Prioritize immediate service, then minimize the marginal group wait.
        if eta == 0 {
            (0, 0)
        } else {
            (after.saturating_sub(before).max(1), eta)
        }
    }
}
