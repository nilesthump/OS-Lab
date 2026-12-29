//! Session for this scene. Queue editing never mutates an active intersection.
use serde::{Deserialize, Serialize};
use std::time::Duration;
use traffic_engine::{Intersection, Snapshot, Spec, Turn, MAX_LANE, STEP};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    #[default]
    Editing,
    Running,
    Paused,
    Finished,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Generate { seed: u32 },
    Replace { queues: Vec<Vec<Spec>> },
    Edit,
    Start,
    Pause,
    Resume,
    Step,
    Speed { speed: u8 },
}

#[derive(Serialize)]
pub struct View {
    stage: Stage,
    speed: u8,
    seed: u32,
    queues: Option<Vec<Vec<Spec>>>,
    frame: Option<Snapshot>,
}

#[derive(Default)]
pub struct Session {
    stage: Stage,
    speed: u8,
    seed: u32,
    queues: Vec<Vec<Spec>>,
    engine: Option<Intersection>,
    elapsed: Duration,
}

fn generate(seed: u32) -> Vec<Vec<Spec>> {
    let mut random = seed.max(1);
    let mut draw = |n| {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random % n
    };
    let mut queues: Vec<Vec<Spec>> = (0..8)
        .map(|lane| {
            (0..3 + draw(4))
                .map(|_| {
                    let turn = if draw(10) < 6 {
                        Turn::Straight
                    } else if lane % 2 == 0 {
                        Turn::Left
                    } else {
                        Turn::Right
                    };
                    Spec {
                        turn,
                        special: draw(14) == 0,
                    }
                })
                .collect()
        })
        .collect();
    if !queues.iter().flatten().any(|car| car.special) {
        queues[draw(8) as usize][0].special = true;
    }
    queues
}

impl Session {
    pub fn view(&self) -> View {
        View {
            stage: self.stage,
            seed: self.seed,
            speed: self.speed,
            queues: (self.stage == Stage::Editing).then(|| self.queues.clone()),
            frame: self.engine.as_ref().map(Intersection::snapshot),
        }
    }

    fn replace(&mut self, queues: Vec<Vec<Spec>>, seed: u32) -> Result<(), String> {
        if queues.len() != 8 || queues.iter().any(|lane| lane.len() > MAX_LANE) {
            return Err(format!("需要 8 条车道，每条至多 {MAX_LANE} 辆车"));
        }
        let preview = if queues.iter().all(Vec::is_empty) {
            None
        } else {
            Some(Intersection::new(queues.clone(), seed)?)
        };
        self.queues = queues;
        self.seed = seed;
        self.engine = preview;
        self.elapsed = Duration::ZERO;
        self.stage = Stage::Editing;
        self.speed = 1;
        Ok(())
    }

    pub fn apply(&mut self, action: Action) -> Result<(), String> {
        use Stage::*;
        match (self.stage, action) {
            (Editing, Action::Generate { seed }) => self.replace(generate(seed), seed)?,
            (Editing, Action::Replace { queues }) => self.replace(queues, self.seed)?,
            (_, Action::Edit) => self.replace(self.queues.clone(), self.seed)?,
            (Editing | Finished, Action::Start) => {
                self.engine = Some(Intersection::new(self.queues.clone(), self.seed)?);
                self.stage = Running;
                self.elapsed = Duration::ZERO;
            }
            (Running, Action::Pause) => self.stage = Paused,
            (Paused, Action::Resume) => self.stage = Running,
            (Paused, Action::Step) => {
                self.elapsed = Duration::ZERO;
                self.step();
            }
            (
                Running | Paused,
                Action::Speed {
                    speed: speed @ (1 | 2 | 4 | 8),
                },
            ) => {
                self.speed = speed;
            }
            _ => return Err("当前阶段不支持该操作".into()),
        }
        Ok(())
    }

    fn step(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.step();
            if engine.finished() {
                self.stage = Stage::Finished;
            }
        }
    }

    pub fn advance(&mut self, delta: Duration) {
        if self.stage != Stage::Running {
            return;
        }
        let step = Duration::from_secs_f64(STEP);
        // Avoid fast-forwarding an entire run after the host resumes from sleep.
        self.elapsed += delta.min(Duration::from_millis(500)) * u32::from(self.speed);
        while self.elapsed >= step && self.stage == Stage::Running {
            self.elapsed -= step;
            self.step();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_queues_are_random_but_replayable_and_lanes_are_legal() {
        for seed in 0..100 {
            let queues = generate(seed);
            assert_eq!(queues, generate(seed));
            assert_eq!(queues.len(), 8);
            assert!(queues.iter().flatten().any(|v| v.special));
            assert!(queues.iter().all(|q| (3..=6).contains(&q.len())));
            Intersection::new(queues, seed).unwrap();
        }
        assert_ne!(generate(1), generate(2));
    }

    #[test]
    fn invalid_edit_is_atomic_and_empty_plan_cannot_start() {
        let mut session = Session::default();
        session.apply(Action::Generate { seed: 2233 }).unwrap();
        let saved = session.queues.clone();
        let mut bad = saved.clone();
        bad[0][0].turn = Turn::Right;
        assert!(session.apply(Action::Replace { queues: bad }).is_err());
        assert_eq!(session.queues, saved);
        session
            .apply(Action::Replace {
                queues: vec![vec![]; 8],
            })
            .unwrap();
        assert!(session.apply(Action::Start).is_err());
        assert_eq!(session.stage, Stage::Editing);
    }

    #[test]
    fn pause_step_and_replay_preserve_the_plan_and_stop_at_last_car() {
        let mut session = Session::default();
        session.apply(Action::Generate { seed: 813 }).unwrap();
        let plan = session.queues.clone();
        session.apply(Action::Start).unwrap();
        assert!(session.apply(Action::Generate { seed: 101 }).is_err());
        session.apply(Action::Speed { speed: 4 }).unwrap();
        session.advance(Duration::from_millis(200));
        session.apply(Action::Pause).unwrap();
        session.advance(Duration::from_secs(1));
        assert_eq!(session.view().frame.unwrap().tick, 16);
        session.apply(Action::Step).unwrap();
        assert_eq!(session.view().frame.unwrap().tick, 17);
        session.apply(Action::Resume).unwrap();
        let mut ticks = Vec::new();
        for pass in 0..2 {
            if pass == 1 {
                session.apply(Action::Start).unwrap();
            }
            for _ in 0..1000 {
                if session.stage == Stage::Finished {
                    break;
                }
                session.advance(Duration::from_millis(500));
            }
            let result = session.view().frame.unwrap();
            assert_eq!(session.stage, Stage::Finished);
            assert_eq!(result.passed, result.total);
            ticks.push(result.tick);
            session.advance(Duration::from_secs(1));
            assert_eq!(session.view().frame.unwrap().tick, result.tick);
        }
        assert_eq!(ticks[0], ticks[1]);
        session.apply(Action::Edit).unwrap();
        assert_eq!(session.queues, plan);
        assert_eq!(session.view().frame.unwrap().tick, 0);
    }
}
