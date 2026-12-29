use super::*;
use road::Body;
use Turn::{Left, Right, Straight};

fn car(turn: Turn, special: bool) -> Spec {
    Spec { turn, special }
}
fn scenario(data: &[(usize, Turn, bool)]) -> Intersection {
    let mut q = vec![vec![]; 8];
    for &(lane, turn, special) in data {
        q[lane].push(car(turn, special));
    }
    let mut sim = Intersection::new(q, 8).unwrap();
    sim.crowd.disable();
    sim
}
fn advance(s: &mut Intersection, n: usize) {
    for _ in 0..n {
        s.step()
    }
}

#[test]
fn validates_lane_and_queue_input() {
    assert!(Intersection::new(vec![], 0).is_err());
    assert!(Intersection::new(vec![vec![]; 8], 0).is_err());
    for (lane, turn, count) in [(0, Right, 1), (5, Left, 1), (6, Straight, MAX_LANE + 1)] {
        let mut q = vec![vec![]; 8];
        q[lane] = vec![car(turn, true); count];
        assert!(Intersection::new(q, 0).is_err());
    }
}

#[test]
fn all_routes_keep_right_and_turn_on_tangent_arcs() {
    for arm in 0..4 {
        for (lane, turn) in [(0, Left), (0, Straight), (1, Straight), (1, Right)] {
            let route = Route { arm, lane, turn };
            let (x0, y0, _) = route.pose(0.);
            let offset = 1.8 + 3.6 * lane as f64;
            assert_eq!((x0, y0), road::rotate(arm, -offset, -17.3));
            let (x, y, _) = route.pose(route.finish());
            let (ex, ey) = road::rotate(route.exit(), offset, -36.);
            assert!((x - ex).hypot(y - ey) < 1e-9);
            let mut s = 0.;
            while s < route.finish() {
                let (x, y, a) = route.pose(s);
                let (xx, yy, b) = route.pose(s + 0.05);
                assert!(((xx - x).hypot(yy - y) - 0.05).abs() < 1e-5);
                assert!((a - b).abs() < 0.014);
                s += 0.05;
            }
        }
    }
}

#[test]
fn a_complete_light_cycle_and_pedestrian_clearance() {
    let lights = Lights::at(0);
    assert_eq!(
        lights.signals,
        [Signal::Green, Signal::Red, Signal::Green, Signal::Red]
    );
    assert_eq!(lights.walk, [false, true, false, true]);
    assert_eq!(lights.remaining, 12.);
    assert_eq!(Lights::at(140).walk, [false; 4]);
    assert_eq!(Lights::at(240).signals[0], Signal::Yellow);
    assert_eq!(Lights::at(301).signals, [Signal::Red; 4]);
    assert_eq!(Lights::at(340).signals[1], Signal::Green);
    assert_eq!(Lights::at(680).walk, lights.walk);
}

#[test]
fn exceptions_to_red_and_free_driving_speed() {
    for (lane, turn, special, go) in [
        (2, Straight, false, false),
        (2, Left, false, false),
        (2, Left, true, true),
        (3, Right, false, true),
        (2, Straight, true, true),
    ] {
        let mut s = scenario(&[(lane, turn, special)]);
        s.step();
        let c = s.snapshot().cars[0];
        let expected = if !go {
            0.
        } else if special {
            NORMAL_SPEED * 1.5
        } else {
            NORMAL_SPEED
        };
        assert!((c.speed - expected).abs() < 1e-7);
        assert_eq!(c.state == State::Signal, !go);
    }
}

#[test]
fn no_new_entry_on_yellow_and_admitted_cars_clear() {
    let mut s = scenario(&[(0, Straight, false), (0, Straight, false)]);
    s.now = 238;
    advance(&mut s, 30);
    assert_eq!(s.cars[0].stage, Stage::Crossing);
    assert_eq!(s.cars[1].stage, Stage::Queue);
    assert_eq!(s.cars[1].s, 0.);
    assert_eq!(s.cars[1].state, State::Signal);
}

#[test]
fn left_waits_in_box_then_passes_after_oncoming_straight() {
    let mut s = scenario(&[
        (0, Left, false),
        (4, Straight, false),
        (4, Straight, false),
        (4, Straight, false),
    ]);
    advance(&mut s, 49);
    let c = s.snapshot().cars[0];
    assert_eq!((c.x, c.y), (-1.8, -6.));
    assert_eq!(c.state, State::WaitingLeft);
    assert_eq!(c.speed, 0.);
    advance(&mut s, 350);
    assert!(s.finished());
    assert_eq!(s.snapshot().passed, 4);
}

#[test]
fn both_red_exceptions_yield_on_either_crossing() {
    for (lane, turn, special) in [(3, Right, false), (2, Straight, true), (2, Left, true)] {
        let exit = scenario(&[(lane, turn, special)]).cars[0].route.exit();
        for crossing in [1, exit] {
            let mut s = scenario(&[(lane, turn, special)]);
            s.crowd.add(crossing, true);
            advance(&mut s, 20);
            assert_eq!(s.cars[0].state, State::Yielding);
            assert_eq!(s.cars[0].s, 0.);
            assert_eq!(s.yields, 1);
            advance(&mut s, 500);
            assert!(s.finished());
        }
    }
}

#[test]
fn pedestrian_arriving_mid_route_stops_even_a_priority_car() {
    let mut s = scenario(&[(0, Straight, true)]);
    advance(&mut s, 15);
    s.crowd.add(2, true);
    advance(&mut s, 55);
    assert_eq!(s.cars[0].state, State::Yielding);
    assert_eq!(s.cars[0].s, s.cars[0].route.hold());
    assert_eq!(s.snapshot().jaywalkers, 1);
    assert_eq!(s.yields, 1);
    advance(&mut s, 200);
    assert!(s.finished());
}

#[test]
fn no_pedestrian_is_spawned_inside_an_occupied_crossing() {
    let mut s = scenario(&[(0, Straight, false)]);
    advance(&mut s, 17);
    s.crowd.add(0, true);
    s.step();
    assert!(!s.snapshot().pedestrians[0].crossing);
    advance(&mut s, 20);
    let p = s.snapshot().pedestrians[0];
    assert!(p.crossing && p.jaywalking);
}

fn invariant(s: &Intersection) {
    let cars: Vec<_> = s
        .cars
        .iter()
        .filter(|c| c.s >= -12.0)
        .map(|c| (c, Body::at(c.route, c.s)))
        .collect();
    let peds = s.crowd.views();
    for (i, (c, a)) in cars.iter().enumerate() {
        for (d, b) in &cars[i + 1..] {
            assert!(
                !a.overlaps(*b, 0.01),
                "tick {} {:?} {:?} s={},{}",
                s.now,
                c.view(),
                d.view(),
                c.s,
                d.s
            );
        }
        let (x, y, angle) = c.route.pose(c.s);
        for p in peds.iter().filter(|p| p.crossing) {
            let dx = p.x - x;
            let dy = p.y - y;
            let along = dx * angle.cos() + dy * angle.sin();
            let side = dy * angle.cos() - dx * angle.sin();
            assert!(
                along.abs() > 2.45 || side.abs() > 1.225,
                "tick {} {:?} {:?} s={}",
                s.now,
                c.view(),
                p,
                c.s
            );
        }
    }
}

fn run(mut s: Intersection, limit: usize, heavy: bool) -> u64 {
    for t in 0..limit {
        if s.finished() {
            break;
        }
        if heavy && t % 80 == 0 {
            for arm in 0..4 {
                s.crowd.add(arm, true);
            }
        }
        s.step();
        invariant(&s);
    }
    assert!(
        s.finished(),
        "tick {} active: {:?}",
        s.now,
        &s.snapshot().cars[..s.cars.len().min(8)]
    );
    let last = s.tick();
    s.step();
    assert_eq!(last, s.tick());
    assert_eq!(s.snapshot().passed, s.total);
    last
}

#[test]
fn opposing_and_perpendicular_left_turns_finish() {
    for special in [false, true] {
        let q = (0..8)
            .map(|i| {
                if i % 2 == 0 {
                    vec![car(Left, special); 4]
                } else {
                    vec![]
                }
            })
            .collect();
        run(Intersection::new(q, 117).unwrap(), 8000, false);
    }
}

#[test]
fn seeded_mixed_traffic_is_collision_free_and_finite() {
    for seed in 0..12 {
        let q = (0..8)
            .map(|i| {
                (0..4)
                    .map(|j| {
                        let turn = if (i + j + seed) % 3 == 0 {
                            Straight
                        } else if i % 2 == 0 {
                            Left
                        } else {
                            Right
                        };
                        car(turn, (i * 5 + j + seed) % 4 == 0)
                    })
                    .collect()
            })
            .collect();
        run(Intersection::new(q, seed).unwrap(), 10000, false);
    }
}

#[test]
fn dense_pedestrian_traffic_cannot_deadlock_all_priority_vehicles() {
    let q = (0..8)
        .map(|i| {
            (0..4)
                .map(|j| {
                    car(
                        if j % 2 == 0 {
                            Straight
                        } else if i % 2 == 0 {
                            Left
                        } else {
                            Right
                        },
                        true,
                    )
                })
                .collect()
        })
        .collect();
    run(Intersection::new(q, 909).unwrap(), 12000, true);
}

#[test]
fn priority_followers_never_hit_a_slow_leader_on_the_same_or_merged_exit() {
    for arm in 0..4 {
        // A left into the inner lane and a right into the outer lane share
        // their exit with straight traffic from another approach.
        for (lane, turn, delta) in [(0, Left, 1), (1, Right, 3)] {
            let straight_lane = ((arm + delta + 2) % 4) * 2 + lane;
            let turning_lane = arm * 2 + lane;
            for first_special in [false, true] {
                let mut s = scenario(&[
                    (straight_lane, Straight, first_special),
                    (straight_lane, Straight, !first_special),
                    (turning_lane, turn, !first_special),
                    (turning_lane, turn, first_special),
                ]);
                s.now = if straight_lane / 2 % 2 == 0 { 0 } else { 340 };
                run(s, 2100, false);
            }
        }
    }
}

#[test]
fn at_capacity_all_192_cars_exit_without_overlaps() {
    let queues = (0..8)
        .map(|i| {
            (0..MAX_LANE)
                .map(|j| {
                    let turn = if (i + j) % 3 == 0 {
                        Straight
                    } else if i % 2 == 0 {
                        Left
                    } else {
                        Right
                    };
                    car(turn, (i * 3 + j) % 5 == 0)
                })
                .collect()
        })
        .collect();
    let ticks = run(Intersection::new(queues, 381).unwrap(), 40000, false);
    eprintln!("maximum queue drained in {} ticks", ticks);
}

#[test]
fn deterministic_walkers_use_both_compliant_and_illegal_crossings() {
    let queues = vec![vec![car(Straight, false); 4]; 8];
    let mut a = Intersection::new(queues.clone(), 999).unwrap();
    let mut b = Intersection::new(queues, 999).unwrap();
    for _ in 0..1200 {
        a.step();
        b.step();
        let f = a.snapshot();
        let r = b.snapshot();
        assert_eq!(f.cars.len(), r.cars.len());
        assert_eq!(f.pedestrians.len(), r.pedestrians.len());
        for (x, y) in f.pedestrians.iter().zip(r.pedestrians.iter()) {
            assert_eq!((x.x, x.y, x.jaywalking), (y.x, y.y, y.jaywalking));
        }
        if a.finished() {
            break;
        }
    }
    let f = a.snapshot();
    assert!(f.walkers > f.jaywalkers && f.jaywalkers > 0);
}
