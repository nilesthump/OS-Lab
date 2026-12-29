//! Run with cargo run -p elevator-engine --release --example traffic.
//! Identical scripts, starting positions, doors and motion for both policies.
//! Distinct origins within each burst avoid merging requests into one button.
use elevator_engine::{Direction, Engine, Stats};

const WAVES: usize = 50;
const TRIPS: usize = 10;
const INTERVAL: usize = 15;
const WAVE_TICKS: usize = 1200;

#[derive(Clone, Copy, Debug)]
enum Traffic {
    Mixed,
    LowerToUpper,
    UpperToLobby,
}

fn script(pattern: Traffic) -> Vec<(u8, u8)> {
    let mut seed = 0x2026_1230_u32;
    let mut draw = |n: u8| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % u32::from(n)) as u8
    };
    let mut trips = Vec::new();
    for _ in 0..WAVES {
        let mut origins: Vec<u8> = match pattern {
            Traffic::Mixed => (1..=20).collect(),
            Traffic::LowerToUpper => (1..=10).collect(),
            Traffic::UpperToLobby => (11..=20).collect(),
        };
        for _ in 0..TRIPS {
            let from = origins.swap_remove(draw(origins.len() as u8) as usize);
            let to = match pattern {
                Traffic::Mixed => {
                    let f = 1 + draw(19);
                    f + u8::from(f >= from)
                }
                Traffic::LowerToUpper => 11 + draw(10),
                Traffic::UpperToLobby => 1,
            };
            trips.push((from, to));
        }
    }
    trips
}

fn run(mut group: Engine, trips: &[(u8, u8)]) -> Stats {
    for (index, wave) in trips.chunks(TRIPS).enumerate() {
        for &(from, to) in wave {
            let direction = if to > from {
                Direction::Up
            } else {
                Direction::Down
            };
            group.call(from, direction, Some(to)).unwrap();
            for _ in 0..INTERVAL {
                group.tick();
            }
        }
        for _ in TRIPS * INTERVAL..WAVE_TICKS {
            group.tick();
        }
        let state = group.snapshot();
        assert_eq!(state.stats.completed, ((index + 1) * TRIPS) as u64);
        assert!(state.calls.is_empty());
        assert!(state.cars.iter().all(|c| c.next.is_none() && !c.door_open));
    }
    group.snapshot().stats
}

fn main() {
    let mut total = [0_u64; 2];
    for pattern in [Traffic::Mixed, Traffic::LowerToUpper, Traffic::UpperToLobby] {
        let trips = script(pattern);
        let baseline = run(Engine::nearest(), &trips);
        let eta = run(Engine::default(), &trips);
        let n = trips.len() as f64;
        let [a, b] = [baseline, eta].map(|s| s.total_wait_ticks as f64 / n);
        println!("{pattern:?} (n={}): mean {a:.3} -> {b:.3} ticks ({:.2}% reduction); max {} -> {} ticks",
            trips.len(), 100.0 * (1.0 - b/a), baseline.max_wait_ticks, eta.max_wait_ticks);
        total[0] += baseline.total_wait_ticks;
        total[1] += eta.total_wait_ticks;
    }
    let [a, b] = total.map(|ticks| ticks as f64 / (3 * WAVES * TRIPS) as f64);
    println!(
        "Combined: mean {a:.3} -> {b:.3} ticks ({:.2}% reduction)",
        100.0 * (1.0 - b / a)
    );
}
