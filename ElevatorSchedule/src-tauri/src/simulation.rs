use elevator_engine::{Direction, Engine, Snapshot};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Call { floor: u8, direction: Direction },
    Select { car: u8, floor: u8 },
    Door { car: u8, open: bool },
    Emergency { car: u8 },
    Speed { speed: u8 },
    Pause { paused: bool },
    Traffic { enabled: bool },
    Reset,
}

#[derive(Serialize)]
pub struct View {
    #[serde(flatten)]
    state: Snapshot,
    speed: u8,
    paused: bool,
    traffic: bool,
}

pub struct Simulation {
    engine: Engine,
    speed: u8,
    paused: bool,
    traffic: bool,
    until_arrival: u32,
    random: u32,
    elapsed: Duration,
}

impl Default for Simulation {
    fn default() -> Self {
        Self {
            engine: Engine::default(),
            speed: 1,
            paused: false,
            traffic: false,
            until_arrival: 0,
            random: 0x21_02_25,
            elapsed: Duration::ZERO,
        }
    }
}

impl Simulation {
    pub fn view(&self) -> View {
        View {
            state: self.engine.snapshot(),
            speed: self.speed,
            paused: self.paused,
            traffic: self.traffic,
        }
    }

    pub fn apply(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::Call { floor, direction } => self.engine.call(floor, direction, None)?,
            Action::Select { car, floor } => self.engine.select(car, floor)?,
            Action::Door { car, open } => self.engine.door(car, open)?,
            Action::Emergency { car } => self.engine.emergency(car)?,
            Action::Speed {
                speed: speed @ (1 | 2 | 5),
            } => self.speed = speed,
            Action::Speed { .. } => return Err("仅支持 1、2 或 5 倍速".into()),
            Action::Pause { paused } => self.paused = paused,
            Action::Traffic { enabled } => {
                if enabled && !self.traffic {
                    self.until_arrival = 0;
                }
                self.traffic = enabled;
            }
            Action::Reset => *self = Self::default(),
        }
        Ok(())
    }

    // Keep fractional ticks across frames and speed changes. Suspending the
    // computer suspends the simulation instead of replaying hours on wake.
    pub fn advance(&mut self, dt: Duration) {
        if self.paused {
            return;
        }
        const STEP: Duration = Duration::from_millis(100);
        self.elapsed += dt.min(Duration::from_secs(1)) * u32::from(self.speed);
        while self.elapsed >= STEP {
            self.elapsed -= STEP;
            if self.traffic {
                if self.until_arrival == 0 {
                    self.new_trip();
                    self.until_arrival = 12 + self.draw(12);
                }
                self.until_arrival -= 1;
            }
            self.engine.tick();
        }
    }

    fn draw(&mut self, n: u32) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random % n
    }

    fn new_trip(&mut self) {
        let start = 1 + self.draw(20) as u8;
        let mut end = 1 + self.draw(19) as u8;
        if end >= start {
            end += 1;
        }
        let dir = if end > start {
            Direction::Up
        } else {
            Direction::Down
        };
        // Destination is a passenger's choice and only becomes a cab stop on pickup.
        self.engine
            .call(start, dir, Some(end))
            .expect("valid simulated trip");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_speed_and_partial_time() {
        let mut sim = Simulation::default();
        assert!(sim.apply(Action::Speed { speed: 0 }).is_err());
        sim.advance(Duration::from_millis(50));
        sim.apply(Action::Pause { paused: true }).unwrap();
        sim.advance(Duration::from_secs(3));
        assert_eq!(sim.view().state.tick, 0);
        sim.apply(Action::Speed { speed: 5 }).unwrap();
        sim.apply(Action::Pause { paused: false }).unwrap();
        sim.advance(Duration::from_millis(210));
        assert_eq!(sim.view().state.tick, 11);
    }

    #[test]
    fn traffic_stops_generating_and_clears_then_can_reset() {
        let mut sim = Simulation::default();
        sim.apply(Action::Traffic { enabled: true }).unwrap();
        for _ in 0..300 {
            sim.advance(Duration::from_secs(1));
        }
        assert!(sim.view().state.stats.completed > 50);
        sim.apply(Action::Traffic { enabled: false }).unwrap();
        for _ in 0..300 {
            sim.advance(Duration::from_secs(1));
        }
        let snapshot = sim.view().state;
        assert!(snapshot.calls.is_empty());
        assert!(snapshot
            .cars
            .iter()
            .all(|c| c.stops.is_empty() && c.next.is_none()));
        sim.apply(Action::Reset).unwrap();
        let view = sim.view();
        assert!(!view.traffic && !view.paused);
        assert_eq!(view.state.tick, 0);
        assert_eq!(view.state.stats.completed, 0);
    }
}
