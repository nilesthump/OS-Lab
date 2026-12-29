use super::{Direction::*, Engine, Stats, DOOR_TICKS};

fn advance(e: &mut Engine, n: u64) {
    for _ in 0..n {
        e.tick();
    }
}

fn one_car() -> Engine {
    let mut e = Engine::default();
    for id in 2..=5 {
        e.emergency(id).unwrap();
    }
    e
}

#[test]
fn five_cars_operate_on_the_same_clock() {
    let mut e = Engine::default();
    for (id, target) in [4, 9, 5, 17, 14].into_iter().enumerate() {
        e.select(id as u8 + 1, target).unwrap();
    }
    advance(&mut e, 6);
    let s = e.snapshot();
    assert_eq!(s.cars.each_ref().map(|c| c.floor), [1, 5, 10, 15, 20]);
    assert_eq!(
        s.cars.each_ref().map(|c| c.position),
        [1.6, 5.6, 9.4, 15.6, 19.4]
    );
    advance(&mut e, 54);
    let s = e.snapshot();
    assert_eq!(s.cars.each_ref().map(|c| c.floor), [4, 9, 5, 17, 14]);
    assert!(s.cars.iter().all(|c| c.stops.is_empty()));
}

#[test]
fn invalid_commands_have_no_side_effect() {
    let mut e = Engine::default();
    let initial = e.snapshot();
    for id in [0, 6, 255] {
        assert!(e.select(id, 1).is_err());
        assert!(e.door(id, true).is_err());
        assert!(e.emergency(id).is_err());
    }
    for f in [0, 21, 255] {
        assert!(e.call(f, Up, None).is_err());
        assert!(e.select(1, f).is_err());
        assert!(e.call(8, Up, Some(f)).is_err());
    }
    assert!(e.call(1, Down, None).is_err());
    assert!(e.call(20, Up, None).is_err());
    assert!(e.call(4, Up, Some(4)).is_err());
    assert!(e.call(4, Down, Some(15)).is_err());
    assert_eq!(e.snapshot(), initial);
}

#[test]
fn hall_lamp_is_idempotent_until_boarding_and_duration_is_exact() {
    let mut e = one_car();
    e.call(3, Up, Some(6)).unwrap();
    advance(&mut e, 12);
    e.call(3, Up, None).unwrap();
    let s = e.snapshot();
    assert_eq!(s.calls.len(), 1);
    assert_eq!(s.calls[0].wait_ticks, 12);
    assert!(s.cars[0].stops.is_empty());
    advance(&mut e, 8);
    let s = e.snapshot();
    assert!(s.calls.is_empty());
    assert_eq!(
        s.stats,
        Stats {
            completed: 1,
            total_wait_ticks: 20,
            max_wait_ticks: 20
        }
    );
    assert_eq!(s.cars[0].door_ticks, DOOR_TICKS);
    assert_eq!(s.cars[0].stops, [6]);
    assert_eq!(s.cars[0].direction, Some(Up));
    assert_eq!(s.cars[0].next, Some(6));
    e.select(1, 6).unwrap();
    advance(&mut e, 20);
    assert!(!e.snapshot().cars[0].door_open);
    advance(&mut e, 30);
    let s = e.snapshot();
    assert!(s.cars[0].door_open && s.cars[0].stops.is_empty());
    assert_eq!(s.stats.completed, 1);
}

#[test]
fn compatible_arrival_does_not_extend_door_or_clear_an_opposite_button() {
    let mut e = one_car();
    e.call(4, Up, Some(7)).unwrap();
    e.call(4, Down, Some(2)).unwrap();
    advance(&mut e, 35);
    e.call(4, Up, Some(6)).unwrap();
    let s = e.snapshot();
    assert_eq!(s.stats.completed, 2);
    assert_eq!(s.cars[0].door_ticks, 15);
    assert_eq!(s.cars[0].stops, [6, 7]);
    assert_eq!(s.calls[0].direction, Down);
    assert_eq!(s.cars[0].next, Some(6));
    advance(&mut e, 114);
    assert_eq!(e.snapshot().stats.completed, 2);
    e.tick();
    let s = e.snapshot();
    assert_eq!(s.stats.completed, 3);
    assert_eq!(s.cars[0].direction, Some(Down));
    assert_eq!(s.cars[0].stops, [2]);
    assert_eq!(s.recent[0].wait_ticks, 150);
}

#[test]
fn look_skips_opposite_calls_until_turnaround() {
    let mut e = one_car();
    e.select(1, 9).unwrap();
    e.call(3, Down, None).unwrap();
    e.call(9, Down, None).unwrap();
    e.call(6, Up, None).unwrap();
    assert_eq!(e.snapshot().cars[0].next, Some(6));
    advance(&mut e, 50);
    let s = e.snapshot();
    assert_eq!(s.recent[0].floor, 6);
    assert_eq!(s.cars[0].next, Some(9));
    advance(&mut e, 50);
    let s = e.snapshot();
    assert_eq!(s.cars[0].direction, Some(Down));
    assert_eq!(s.recent[0].floor, 9);
    assert!(s.cars[0].stops.is_empty());
    assert_eq!(s.cars[0].next, Some(3));
    advance(&mut e, 80);
    let s = e.snapshot();
    assert_eq!(s.recent[0].floor, 3);
    assert_eq!(s.stats.total_wait_ticks, 50 + 100 + 180);
}

#[test]
fn eta_prefers_available_car_over_nearer_one_heading_away() {
    let mut e = Engine::default();
    e.select(2, 20).unwrap();
    e.call(6, Down, None).unwrap();
    let s = e.snapshot();
    assert_eq!(s.calls[0].car, Some(3));
    advance(&mut e, 40);
    assert_eq!(e.snapshot().stats.total_wait_ticks, 40);
}

#[test]
fn new_cabin_stop_can_trigger_a_better_assignment() {
    let mut e = Engine::default();
    e.call(7, Down, None).unwrap();
    assert_eq!(e.snapshot().calls[0].car, Some(2));
    e.select(2, 20).unwrap();
    advance(&mut e, 10);
    assert_eq!(e.snapshot().calls[0].car, Some(3));
    advance(&mut e, 30);
    assert_eq!(e.snapshot().stats.total_wait_ticks, 40);
}

#[test]
fn brake_freezes_between_floors_preserves_cabin_and_transfers_button() {
    let mut e = Engine::default();
    e.select(1, 8).unwrap();
    e.call(2, Up, Some(4)).unwrap();
    advance(&mut e, 6);
    assert!(e.door(1, true).is_err());
    assert_eq!(e.snapshot().calls[0].car, Some(1));
    e.emergency(1).unwrap();
    let stopped = e.snapshot();
    assert_eq!(stopped.cars[0].position, 1.6);
    assert_eq!(stopped.calls[0].car, Some(2));
    assert_eq!(stopped.calls[0].wait_ticks, 6);
    assert!(e.door(1, false).is_err());
    assert!(e.select(1, 10).is_err());
    advance(&mut e, 30);
    let s = e.snapshot();
    assert_eq!(s.cars[0], stopped.cars[0]);
    assert_eq!(s.stats.total_wait_ticks, 36);
    assert!(s.calls.is_empty());
    assert_eq!(s.cars[1].stops, [4]);
    e.emergency(1).unwrap();
    e.tick();
    assert_eq!(e.snapshot().cars[0].position, 1.7);
    advance(&mut e, 63);
    let s = e.snapshot();
    assert_eq!(s.cars[0].floor, 8);
    assert!(s.cars[0].door_open);
    assert_eq!(s.stats.completed, 1);
}

#[test]
fn brake_without_any_cabin_stop_finishes_segment_after_resume() {
    let mut e = Engine::default();
    e.call(18, Down, None).unwrap();
    advance(&mut e, 4);
    e.emergency(5).unwrap();
    advance(&mut e, 60);
    assert_eq!(e.snapshot().cars[4].position, 19.6);
    e.emergency(5).unwrap();
    advance(&mut e, 6);
    let s = e.snapshot();
    assert_eq!(s.cars[4].position, 19.0);
    assert_eq!(s.cars[4].direction, None);
    assert_eq!(s.stats.completed, 1);
}

#[test]
fn brake_freezes_door_countdown_and_manual_controls_work_at_landing() {
    let mut e = Engine::default();
    e.door(1, true).unwrap();
    advance(&mut e, 7);
    e.emergency(1).unwrap();
    advance(&mut e, 50);
    assert_eq!(e.snapshot().cars[0].door_ticks, 13);
    e.emergency(1).unwrap();
    e.tick();
    assert_eq!(e.snapshot().cars[0].door_ticks, 12);
    e.door(1, true).unwrap();
    assert_eq!(e.snapshot().cars[0].door_ticks, DOOR_TICKS);
    e.door(1, false).unwrap();
    assert!(!e.snapshot().cars[0].door_open);
}

#[test]
fn all_stopped_retains_unassigned_calls_and_restores_service() {
    let mut e = one_car();
    e.call(5, Down, None).unwrap();
    e.emergency(1).unwrap();
    advance(&mut e, 70);
    e.call(7, Up, None).unwrap();
    let s = e.snapshot();
    assert!(s.calls.iter().all(|c| c.car.is_none()));
    assert_eq!(s.calls.len(), 2);
    e.emergency(2).unwrap();
    let s = e.snapshot();
    assert_eq!(s.stats.total_wait_ticks, 70);
    assert_eq!(s.calls[0].car, Some(2));
    advance(&mut e, 40);
    let s = e.snapshot();
    assert!(s.calls.is_empty());
    assert_eq!(s.stats.completed, 2);
    assert_eq!(s.stats.total_wait_ticks, 110);
}

#[test]
fn saturated_group_with_one_available_car_drains_all_38_buttons() {
    let mut e = one_car();
    e.emergency(1).unwrap();
    for from in 1..=20 {
        if from < 20 {
            e.call(from, Up, Some(20)).unwrap();
        }
        if from > 1 {
            e.call(from, Down, Some(1)).unwrap();
        }
    }
    assert_eq!(e.snapshot().calls.len(), 38);
    advance(&mut e, 30);
    e.emergency(3).unwrap();
    advance(&mut e, 2000);
    let s = e.snapshot();
    assert_eq!(s.stats.completed, 38);
    assert_eq!(s.recent.len(), 30);
    assert!(s.recent.windows(2).all(|w| w[0].tick >= w[1].tick));
    assert!(s.calls.is_empty());
    assert!(s
        .cars
        .iter()
        .all(|c| c.stops.is_empty() && c.next.is_none()));
}

#[test]
fn repeated_origin_calls_cannot_hold_the_only_car_at_a_floor() {
    let mut e = one_car();
    e.call(1, Up, None).unwrap();
    e.call(20, Down, None).unwrap();
    for _ in 0..260 {
        e.call(1, Up, None).unwrap();
        e.tick();
    }
    assert!(!e.snapshot().calls.iter().any(|c| c.floor == 20));
}

#[test]
fn mixed_input_conserves_requests_and_never_moves_an_open_or_braked_car() {
    let mut e = Engine::default();
    let mut seed = 0x51_cab_u32;
    let mut draw = |n: u8| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % u32::from(n)) as u8
    };
    let mut accepted = 0;
    for t in 0..2000 {
        if t % 11 == 0 {
            let from = 1 + draw(20);
            let to = 1 + draw(19);
            let to = to + u8::from(to >= from);
            let dir = if to > from { Up } else { Down };
            if !e
                .snapshot()
                .calls
                .iter()
                .any(|c| c.floor == from && c.direction == dir)
            {
                accepted += 1;
            }
            e.call(from, dir, Some(to)).unwrap();
        }
        if t % 23 == 0 {
            let id = 1 + draw(5);
            match draw(4) {
                0 => e.emergency(id).unwrap(),
                1 => {
                    let _ = e.door(id, draw(2) == 1);
                }
                _ => {
                    let _ = e.select(id, 1 + draw(20));
                }
            }
        }
        let before = e.snapshot();
        e.tick();
        let state = e.snapshot();
        assert_eq!(state.stats.completed + state.calls.len() as u64, accepted);
        for (car, old) in state.cars.iter().zip(before.cars) {
            assert!((1.0..=20.0).contains(&car.position));
            if car.emergency {
                assert_eq!(car, &old);
            }
            if old.door_open {
                assert_eq!(car.position, old.position);
            }
            if car.door_open {
                assert_eq!(car.position, f64::from(car.floor));
            }
        }
        for call in &state.calls {
            if let Some(id) = call.car {
                assert!(!state.cars[usize::from(id) - 1].emergency);
            } else {
                assert!(state.cars.iter().all(|c| c.emergency));
            }
        }
    }
    for car in e.snapshot().cars {
        if car.emergency {
            e.emergency(car.id).unwrap();
        }
    }
    advance(&mut e, 2400);
    let s = e.snapshot();
    assert_eq!(s.stats.completed, accepted);
    assert!(s.calls.is_empty());
    assert!(s.cars.iter().all(|c| c.direction.is_none() && !c.door_open));
}
