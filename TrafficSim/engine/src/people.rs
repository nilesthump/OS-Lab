use crate::{road::rotate, PedestrianView, STEP};

struct Person {
    id: usize,
    arm: usize,
    start: f64,
    across: f64,
    stripe: f64,
    speed: f64,
    impatient: bool,
    jaywalking: bool,
    active: bool,
}

impl Person {
    fn view(&self) -> PedestrianView {
        let (x, y) = rotate(self.arm, self.start * (8.0 - self.across), -self.stripe);
        PedestrianView {
            id: self.id,
            approach: self.arm,
            x,
            y,
            jaywalking: self.jaywalking,
            crossing: self.active,
        }
    }
}

pub struct Crowd {
    people: Vec<Person>,
    seed: u32,
    next: u64,
    id: usize,
    // Give each crossing a gap between groups, even for very long queues.
    last_opened: [Option<u64>; 4],
    pub jaywalkers: usize,
    pub walkers: usize,
}

impl Crowd {
    pub fn new(seed: u32) -> Self {
        let mut result = Self {
            people: Vec::new(),
            seed: if seed == 0 { 0x74d32851 } else { seed },
            next: 0,
            id: 0,
            last_opened: [None; 4],
            jaywalkers: 0,
            walkers: 0,
        };
        let green = 1 + result.draw(2) * 2;
        result.spawn(green, false);
        result.next = 7 + result.draw(9) as u64;
        result
    }

    fn draw(&mut self, n: u32) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % n) as usize
    }

    fn spawn(&mut self, arm: usize, impatient: bool) {
        self.id += 1;
        let p = Person {
            id: self.id,
            arm,
            impatient,
            start: if self.draw(2) == 0 { 1.0 } else { -1.0 },
            stripe: 10.0 + self.draw(31) as f64 / 10.0,
            speed: 1.8 + self.draw(6) as f64 / 10.0,
            across: 0.0,
            active: false,
            jaywalking: false,
        };
        self.people.push(p);
    }

    pub fn step(&mut self, tick: u64, walk: [bool; 4], occupied: [bool; 4]) -> [bool; 4] {
        for p in self.people.iter_mut().filter(|p| p.active) {
            p.across += p.speed * STEP;
        }
        self.people.retain(|p| p.across < 16.0);

        if self.next == tick {
            // Both behaviours occur even in a short demonstration. Subsequent
            // arrivals choose a random arm, walking speed and compliance.
            let first_breaker = self.id == 1;
            let arm = if first_breaker {
                2 * self.draw(2)
            } else {
                self.draw(4)
            };
            let impatient = first_breaker || self.draw(4) == 0;
            self.spawn(arm, impatient);
            self.next = tick + 75 + self.draw(56) as u64;
        }

        let mut busy = [false; 4];
        for p in &mut self.people {
            let a = p.arm;
            if !p.active && !occupied[a] && (walk[a] || p.impatient) {
                let new_batch = self.last_opened[a].is_none_or(|t| tick - t >= 245);
                if new_batch || self.last_opened[a].is_some_and(|t| tick - t <= 15) {
                    if new_batch {
                        self.last_opened[a] = Some(tick);
                    }
                    p.active = true;
                    p.jaywalking = !walk[a];
                    self.walkers += 1;
                    self.jaywalkers += usize::from(p.jaywalking);
                }
            }
            busy[a] |= p.active;
        }
        busy
    }

    pub fn views(&self) -> Vec<PedestrianView> {
        self.people.iter().map(Person::view).collect()
    }

    #[cfg(test)]
    pub fn add(&mut self, arm: usize, impatient: bool) {
        self.spawn(arm, impatient);
    }
    #[cfg(test)]
    pub fn disable(&mut self) {
        self.people.clear();
        self.next = u64::MAX;
    }
}
