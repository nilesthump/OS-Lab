#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod session;

use session::{Action, Session, View};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tauri::State;

type Shared = Arc<Mutex<[Session; 2]>>;

#[tauri::command]
fn intersection(
    state: State<'_, Shared>,
    action: Option<Action>,
    roundabout: Option<bool>,
) -> Result<View, String> {
    let mut scenes = state.lock().map_err(|_| "仿真异常，请重启应用")?;
    let session = &mut scenes[usize::from(roundabout.unwrap_or(false))];
    if let Some(action) = action {
        session.apply(action)?;
    }
    Ok(session.view())
}

fn main() {
    let state = Arc::new(Mutex::new([Session::default(), Session::roundabout()]));
    let clock = Arc::downgrade(&state);
    thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(15));
            let Some(sim) = clock.upgrade() else { break };
            let Ok(mut session) = sim.lock() else { break };
            let now = Instant::now();
            for scene in session.iter_mut() {
                scene.advance(now - last);
            }
            last = now;
        }
    });
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![intersection])
        .run(tauri::generate_context!())
        .expect("交通仿真启动失败");
}
