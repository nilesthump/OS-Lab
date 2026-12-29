#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod simulation;
use simulation::{Action, Simulation, View};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tauri::State;

type Shared = Arc<Mutex<Simulation>>;

#[tauri::command]
fn control(state: State<'_, Shared>, action: Option<Action>) -> Result<View, String> {
    let mut sim = state.lock().map_err(|_| "模拟器状态异常，请重启应用")?;
    if let Some(action) = action {
        sim.apply(action)?;
    }
    Ok(sim.view())
}

fn main() {
    let sim = Arc::new(Mutex::new(Simulation::default()));
    let clock = Arc::downgrade(&sim);
    thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(20));
            let Some(state) = clock.upgrade() else { break };
            let Ok(mut simulation) = state.lock() else {
                break;
            };
            let now = Instant::now();
            simulation.advance(now - last);
            last = now;
        }
    });
    tauri::Builder::default()
        .manage(sim)
        .invoke_handler(tauri::generate_handler![control])
        .run(tauri::generate_context!())
        .expect("无法启动云梯");
}
