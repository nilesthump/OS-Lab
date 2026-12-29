use super::*;
use crate::Turn::{self, *};

fn one(lane: usize, turn: Turn, special: bool) -> Roundabout {
    let mut q = vec![vec![]; 8];
    q[lane].push(Spec { turn, special });
    let mut sim = Roundabout::new(q, 32).unwrap();
    sim.crowd.disable();
    sim
}

#[test]
fn every_zebra_has_vehicle_and_pedestrian_phases() {
    let mut counts = [0; 9];
    for z in &map().crossings {
        counts[z.node - 1] += 1;
    }
    assert_eq!(counts, [4, 4, 4, 4, 3, 3, 3, 3, 1]);
    let mut seen = [0; ZEBRAS];
    for tick in 0..CYCLE {
        let mut green = [false; 9];
        for (i, light) in lights(tick).into_iter().enumerate() {
            let z = &map().crossings[i];
            if light.walk {
                assert_eq!(light.signal, Signal::Red);
                seen[i] |= 8;
            }
            if light.signal == Signal::Green && z.inbound {
                assert!(!green[z.node - 1]);
                green[z.node - 1] = true;
            }
            seen[i] |= match light.signal {
                Signal::Green => 1,
                Signal::Yellow => 2,
                Signal::Red => 4,
            }
        }
    }
    assert_eq!(seen, [15; ZEBRAS]);
}

#[test]
fn all_routes_respect_the_lane_and_reach_their_crossings_in_order() {
    let mut used = [false; ZEBRAS];
    let mut count = 0;
    for lane in 0..8 {
        for turn in [Left, Straight, Right, Uturn] {
            let p = path(lane, turn);
            let legal = match turn {
                Left => [0, 2, 6].contains(&lane),
                Straight => lane != 5,
                Right => lane % 2 == 1,
                Uturn => lane == 2,
            };
            assert_eq!(p.is_some(), legal);
            let Some(p) = p else { continue };
            count += 1;
            let mut prev = 0.;
            for g in &p.gates {
                assert!(g.stop() >= prev, "lane {lane}, {turn:?}, gate {g:?}");
                assert!(g.entry + HOLD < g.exit - HOLD);
                prev = g.clear();
                for z in [g.input, g.output].into_iter().flatten() {
                    assert_eq!(map().crossings[z].node, g.node);
                    used[z] = true;
                }
            }
            assert!(prev < p.len());
        }
    }
    assert_eq!(count, 15);
    assert!(used.into_iter().all(|yes| yes));
}

#[test]
fn only_clear_right_turns_and_special_vehicles_can_enter_on_red() {
    for (lane, turn, special) in [(0, Straight, false), (1, Right, false), (0, Straight, true)] {
        let mut sim = one(lane, turn, special);
        sim.tick = 240;
        sim.step();
        assert_eq!(sim.cars[0].state, State::Signal, "yellow");
        sim.tick = 340;
        sim.step();
        if !special && turn == Straight {
            assert_eq!(sim.cars[0].state, State::Signal);
            continue;
        }
        assert_eq!(sim.cars[0].state, State::Moving);
        let speed = NORMAL_SPEED * if special { 1.5 } else { 1. };
        assert!((sim.cars[0].speed - speed).abs() < 1e-9);
        let gate = sim.cars[0].gate().unwrap();
        for z in [gate.input.unwrap(), gate.output.unwrap()] {
            let mut sim = one(lane, turn, special);
            sim.tick = 340;
            sim.crowd.add(z, true);
            sim.step();
            assert_eq!(sim.cars[0].state, State::Yielding);
            assert_eq!(sim.yields, 1);
        }
    }
}

#[test]
fn cars_already_inside_a_junction_yield_at_its_exit() {
    let mut sim = one(0, Straight, false);
    let gate = sim.cars[0].gate().unwrap();
    sim.cars[0].inside = true;
    sim.cars[0].s = gate.exit - HOLD;
    sim.crowd.add(gate.output.unwrap(), true);
    sim.step();
    assert_eq!(sim.crowd.jaywalkers, 1);
    assert_eq!(sim.cars[0].state, State::Yielding);
    assert_eq!(sim.cars[0].s, gate.exit - HOLD);
    for _ in 0..110 {
        sim.step();
    }
    assert!(sim.cars[0].s > gate.exit - HOLD);
    assert_eq!(sim.yields, 1);
}

#[test]
fn east_uturn_stages_then_yields_at_the_only_zebra_on_the_bend() {
    let mut sim = one(2, Uturn, true);
    let gates = &sim.cars[0].route.gates;
    assert_eq!(gates.iter().map(|g| g.node).collect::<Vec<_>>(), [6, 7, 9]);
    assert_eq!(gates[1].output, None);
    assert!(gates[1].left);
    let mut waiting = 0;
    for _ in 0..800 {
        let c = &sim.cars[0];
        if c.state == State::WaitingLeft {
            assert_eq!(c.s, gates[1].entry + HOLD);
            waiting += 1;
        }
        if c.s == gates[2].stop() {
            break;
        }
        sim.step();
    }
    assert!(waiting >= 14);
    assert_eq!(sim.cars[0].s, gates[2].stop());
    sim.crowd.add(gates[2].input.unwrap(), true);
    sim.step();
    assert_eq!(sim.cars[0].state, State::Yielding);
    for _ in 0..800 {
        sim.step();
    }
    assert!(sim.finished());
    assert_eq!(sim.snapshot().passed, 1);
}
