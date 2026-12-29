use super::{map, Light, SCALE, ZEBRAS};
use crate::{PedestrianView, STEP};

struct Person {
    id: usize,
    zebra: usize,
    from: f64,
    offset: f64,
    speed: f64,
    distance: f64,
    impatient: bool,
    active: bool,
    jaywalking: bool,
}

impl Person {
    fn half_width(&self) -> f64 {
        if map().crossings[self.zebra].node == 9 {
            6.
        } else {
            10.5
        }
    }
    fn view(&self) -> PedestrianView {
        let z = &map().crossings[self.zebra];
        let across = self.from * (self.half_width() - self.distance);
        let (sin, cos) = z.angle.sin_cos();
        PedestrianView {
            id: self.id,
            approach: self.zebra,
            crossing: self.active,
            jaywalking: self.jaywalking,
            x: z.x + self.offset * cos - across * sin,
            y: z.y + self.offset * sin + across * cos,
        }
    }
}

pub(super) struct Crowd {
    people: Vec<Person>,
    serial: usize,
    seed: u32,
    next: u64,
    opened: [Option<u64>; ZEBRAS],
    pub walkers: usize,
    pub jaywalkers: usize,
}

impl Crowd {
    pub fn new(seed: u32) -> Self {
        let mut c = Self {
            people: vec![],
            serial: 0,
            seed: seed.max(1),
            next: 12,
            opened: [None; ZEBRAS],
            walkers: 0,
            jaywalkers: 0,
        };
        let lights = super::lights(0);
        let open: Vec<_> = (0..ZEBRAS).filter(|&i| lights[i].walk).collect();
        let start = c.value(open.len());
        c.add(open[start], false);
        c
    }

    fn value(&mut self, n: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as usize % n
    }
    pub(super) fn add(&mut self, zebra: usize, impatient: bool) {
        self.serial += 1;
        let p = Person {
            id: self.serial,
            zebra,
            impatient,
            from: if self.value(2) == 0 { 1. } else { -1. },
            offset: self.value(5) as f64 - 2.,
            speed: (1.8 + self.value(6) as f64 / 10.) * SCALE,
            distance: 0.,
            active: false,
            jaywalking: false,
        };
        self.people.push(p);
    }
    pub fn views(&self) -> Vec<PedestrianView> {
        self.people.iter().map(Person::view).collect()
    }
    pub fn step(
        &mut self,
        tick: u64,
        lights: &[Light; ZEBRAS],
        occupied: &[bool; ZEBRAS],
    ) -> [bool; ZEBRAS] {
        for p in &mut self.people {
            if p.active {
                p.distance += p.speed * STEP;
            }
        }
        self.people.retain(|p| p.distance < 2. * p.half_width());
        if tick >= self.next {
            let first = self.serial == 1;
            let impatient = first || self.value(4) == 0;
            let mut z = self.value(ZEBRAS);
            if first {
                // Show a red-light pedestrian early, outside an occupied crossing.
                for _ in 0..ZEBRAS {
                    if !lights[z].walk && !occupied[z] {
                        break;
                    }
                    z = (z + 1) % ZEBRAS;
                }
            }
            self.add(z, impatient);
            self.next = tick + 21 + self.value(23) as u64;
        }
        let mut busy = [false; ZEBRAS];
        for p in &mut self.people {
            let i = p.zebra;
            if !p.active && !occupied[i] && (lights[i].walk || p.impatient) {
                // Start in groups. Leave clearance for a waiting vehicle between groups.
                if self.opened[i].is_none_or(|t| tick - t >= 160 || tick - t <= 12) {
                    if self.opened[i].is_none_or(|t| tick - t > 12) {
                        self.opened[i] = Some(tick);
                    }
                    p.active = true;
                    p.jaywalking = !lights[i].walk;
                    self.walkers += 1;
                    self.jaywalkers += usize::from(p.jaywalking);
                }
            }
            busy[i] |= p.active;
        }
        busy
    }
    #[cfg(test)]
    pub fn disable(&mut self) {
        self.next = u64::MAX;
        self.people.clear();
    }
}
