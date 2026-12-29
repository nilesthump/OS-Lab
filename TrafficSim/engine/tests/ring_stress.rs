//! Closed-loop checks on the rendered poses, independent of the engine's
//! junction reservations and internal path distances.
use traffic_engine::{ring::Roundabout, CarView, Snapshot, Spec, Turn, MAX_LANE};

// The scene uses 2.5 drawing units per metre. Use full-size vehicle rectangles
// and a 30 cm radius for pedestrians, even on the curved U-turn.
const SCALE: f64 = 2.5;
const L: f64 = 4.3 * SCALE / 2.;
const W: f64 = 1.85 * SCALE / 2.;
const R: f64 = 0.3 * SCALE;

fn projections(car: &CarView, dx: f64, dy: f64) -> (f64, f64) {
    let (s, c) = car.angle.sin_cos();
    ((dx * c + dy * s).abs(), (dx * s - dy * c).abs())
}

fn overlaps(a: &CarView, b: &CarView) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if dx * dx + dy * dy >= 4. * (L * L + W * W) {
        return false;
    }
    // Test both axes of both oriented rectangles for separation.
    let (sin, cos) = (a.angle - b.angle).sin_cos();
    let long = L * (1. + cos.abs()) + W * sin.abs();
    let short = W * (1. + cos.abs()) + L * sin.abs();
    let (x, y) = projections(a, dx, dy);
    let (u, v) = projections(b, dx, dy);
    x < long && u < long && y < short && v < short
}

fn check_frame(f: &mut Snapshot, seed: u32) {
    // Sweep along the diagonal so neither north-south nor east-west queues
    // collapse into a single bin. Each car projects less than 8.3 units.
    f.cars
        .sort_unstable_by(|a, b| (a.x + a.y).total_cmp(&(b.x + b.y)));
    for (i, a) in f.cars.iter().enumerate() {
        for b in &f.cars[i + 1..] {
            if b.x + b.y - (a.x + a.y) > 17.0 {
                break;
            }
            assert!(
                !overlaps(a, b),
                "seed {seed}, tick {}, {a:?} vs {b:?}",
                f.tick
            );
        }
    }
    for p in f.pedestrians.iter().filter(|p| p.crossing) {
        for car in &f.cars {
            let (dx, dy) = (p.x - car.x, p.y - car.y);
            if dx * dx + dy * dy > 7. * 7. {
                continue;
            }
            let (x, y) = projections(car, dx, dy);
            let (u, v) = ((x - L).max(0.), (y - W).max(0.));
            assert!(
                u * u + v * v >= R * R,
                "seed {seed}, tick {}, {car:?} vs {p:?}",
                f.tick
            );
        }
    }
}

fn mixed(seed: u32, full: bool) -> Vec<Vec<Spec>> {
    use Turn::*;
    let mut state = seed ^ 0xa5e4_3187;
    let mut next = |limit: usize| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as usize % limit
    };
    (0..8)
        .map(|lane| {
            let legal: &[Turn] = match lane {
                2 => &[Left, Straight, Uturn],
                4 => &[Straight],
                5 => &[Right],
                0 | 6 => &[Left, Straight],
                _ => &[Straight, Right],
            };
            let count = if full { MAX_LANE } else { 3 + next(4) };
            (0..count)
                .map(|_| Spec {
                    turn: legal[next(legal.len())],
                    special: next(4) == 0,
                })
                .collect()
        })
        .collect()
}

fn run(seed: u32, full: bool) {
    let plan = mixed(seed, full);
    let total = plan.iter().map(Vec::len).sum::<usize>();
    let mut sim = Roundabout::new(plan, seed).unwrap();
    let mut passed = 0;
    for tick in 0..=60000 {
        let mut frame = sim.snapshot();
        assert_eq!(frame.tick, tick);
        assert_eq!(frame.total, total);
        assert_eq!(frame.cars.len() + frame.passed, total);
        assert!(frame.passed >= passed);
        passed = frame.passed;
        check_frame(&mut frame, seed);
        if sim.finished() {
            assert!(frame.finished);
            assert_eq!(passed, total);
            assert!(frame.walkers > frame.jaywalkers && frame.jaywalkers > 0);
            sim.step();
            assert_eq!(sim.snapshot().tick, tick);
            return;
        }
        sim.step();
    }
    let final_frame = sim.snapshot();
    panic!(
        "seed {seed}, {passed}/{total} passed: {:?}",
        &final_frame.cars[..final_frame.cars.len().min(5)]
    );
}

#[test]
fn mixed_traffic_clears_every_approach() {
    for seed in 0..8 {
        run(seed, false);
    }
}

#[test]
fn all_192_vehicles_clear_the_network() {
    run(19, true);
}

#[test]
#[ignore = "extended sweep: run in release mode"]
fn extended_mixed_sweep() {
    for seed in 0..256 {
        run(seed, false);
    }
    for seed in 0..12 {
        run(seed, true);
    }
}
