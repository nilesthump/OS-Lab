#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod crossroads;

use crossroads::{Action, Session, View};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tauri::State;

type Shared = Arc<Mutex<Session>>;

#[tauri::command]
fn intersection(state: State<'_, Shared>, action: Option<Action>) -> Result<View, String> {
    let mut session = state.lock().map_err(|_| "仿真异常，请重启应用")?;
    if let Some(action) = action {
        session.apply(action)?;
    }
    Ok(session.view())
}

fn main() {
    let state = Arc::new(Mutex::new(Session::default()));
    let clock = Arc::downgrade(&state);
    thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(15));
            let Some(sim) = clock.upgrade() else { break };
            let Ok(mut session) = sim.lock() else { break };
            let now = Instant::now();
            session.advance(now - last);
            last = now;
        }
    });
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![intersection])
        .run(tauri::generate_context!())
        .expect("交通仿真启动失败");
}
