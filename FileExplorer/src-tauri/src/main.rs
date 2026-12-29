#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod launch;

use explorer_engine::{Answer, Request, Volume};
use std::{
    collections::{hash_map::Entry, HashMap},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};
use tauri::{
    async_runtime::{channel, spawn_blocking, Sender},
    AppHandle, Emitter, Manager, Monitor, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

type Disk = Mutex<Result<Volume, String>>;
type Choices = Mutex<HashMap<String, Sender<Option<String>>>>;
const PICKER: &str = "picker-";

#[tauri::command]
async fn explore(app: AppHandle, action: Request) -> Result<Answer, String> {
    // Keep compression, sync and other disk work off the WebView event loop.
    spawn_blocking(move || {
        let state = app.state::<Disk>();
        let mut disk = state.lock().map_err(|_| "分区异常，请重启应用")?;
        let answer = disk.as_mut().map_err(|e| e.clone())?.execute(action)?;
        if let Some(seq) = answer.changed() {
            // Preserve commit order. The mutation has already succeeded even
            // if a closing webview can no longer receive the notification.
            let _ = app.emit("volume-changed", seq);
        }
        Ok(answer)
    })
    .await
    .map_err(|_| "分区操作未完成")?
}

fn page(path: &str, picker: bool) -> WebviewUrl {
    let mut url = tauri::Url::parse("tauri://localhost/index.html").unwrap();
    if picker {
        url.query_pairs_mut().append_pair("picker", "1");
    }
    url.query_pairs_mut().append_pair("path", path);
    WebviewUrl::App(format!("index.html?{}", url.query().unwrap()).into())
}

fn open_explorer(app: &AppHandle, monitor: Option<Monitor>, path: &str) -> tauri::Result<()> {
    static NEXT_WINDOW: AtomicU64 = AtomicU64::new(1);
    let id = NEXT_WINDOW.fetch_add(1, Ordering::Relaxed);
    let mut config = app.config().app.windows[0].clone();
    config.label = format!("explorer-{id}");
    config.url = page(path, false);
    // Stagger siblings on the initiating monitor, accounting for display scale.
    if let Some(monitor) = monitor.or_else(|| app.primary_monitor().ok().flatten()) {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let origin = area.position.to_logical::<f64>(scale);
        let size = area.size.to_logical::<f64>(scale);
        let offset = [0., 26., -26., 52., -52.][(id % 5) as usize];
        config.center = false;
        config.width = config
            .width
            .min((size.width - 80.).max(config.min_width.unwrap_or(0.)));
        config.height = config
            .height
            .min((size.height - 96.).max(config.min_height.unwrap_or(0.)));
        config.x = Some(origin.x + ((size.width - config.width) * 0.5 + offset).max(0.));
        config.y = Some(origin.y + ((size.height - config.height) * 0.5 + offset * 0.65).max(0.));
    }
    WebviewWindowBuilder::from_config(app, &config)?.build()?;
    Ok(())
}

#[tauri::command]
async fn new_window(window: WebviewWindow, path: String) -> Result<(), String> {
    open_explorer(
        window.app_handle(),
        window.current_monitor().ok().flatten(),
        &path,
    )
    .map_err(|e| format!("无法打开新窗口：{e}"))
}

#[tauri::command]
async fn pick_folder(window: WebviewWindow, path: String) -> Result<Option<String>, String> {
    let owner = window.label();
    if owner.starts_with(PICKER) {
        return Err("请从资源管理器打开目录选择窗口".into());
    }
    let (sender, mut rx) = channel(1);
    let choices = window.state::<Choices>();
    {
        let mut pending = choices.lock().map_err(|_| "无法打开选择窗口")?;
        match pending.entry(owner.to_owned()) {
            Entry::Occupied(_) => return Err("请先完成当前窗口的目录选择".into()),
            Entry::Vacant(v) => v.insert(sender),
        };
    }
    let label = format!("{PICKER}{owner}");
    let picker = WebviewWindowBuilder::new(window.app_handle(), label, page(&path, true))
        .title("选择目标目录 · 文件资源管理器")
        .inner_size(860., 590.)
        .min_inner_size(680., 465.)
        .center()
        .parent(&window)
        .and_then(|builder| builder.build());
    match picker {
        Err(e) => {
            choices
                .lock()
                .map_err(|_| "无法打开选择窗口")?
                .remove(owner);
            Err(format!("无法打开目录选择器：{e}"))
        }
        Ok(w) if window.get_webview_window(owner).is_none() => {
            // The owner closed while its webview was being created.
            let _ = w.destroy();
            Ok(None)
        }
        Ok(_) => Ok(rx.recv().await.flatten()),
    }
}

#[tauri::command]
async fn chosen(
    window: WebviewWindow,
    choices: State<'_, Choices>,
    path: Option<String>,
) -> Result<(), String> {
    let owner = window
        .label()
        .strip_prefix(PICKER)
        .ok_or("请在目录选择窗口确认")?;
    if let Some(tx) = choices.lock().map_err(|_| "无法返回目录")?.get(owner) {
        let _ = tx.try_send(path);
    }
    window.destroy().map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .manage(Choices::default())
        .setup(|app| {
            let profile = app.path().app_local_data_dir()?;
            let Some(inbox) = launch::Inbox::claim(&profile)? else {
                app.handle().exit(0);
                return Ok(());
            };
            app.manage(Disk::new(Volume::open(&profile.join("volume"))));
            WebviewWindowBuilder::from_config(app.handle(), &app.config().app.windows[0])?
                .build()?;
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("window-launch".into())
                .spawn(move || loop {
                    match inbox.wait() {
                        Ok(()) => {
                            if let Err(e) = open_explorer(&handle, None, "/") {
                                eprintln!("无法打开新窗口：{e}");
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(e) => {
                            eprintln!("无法接收窗口请求：{e}");
                            break;
                        }
                    }
                })?;
            Ok(())
        })
        .on_window_event(|win, event| {
            if !matches!(event, WindowEvent::Destroyed) {
                return;
            }
            let owner = win.label().strip_prefix(PICKER);
            // Dropping the sender also resolves cancellation via the OS close button.
            if let Ok(mut pending) = win.state::<Choices>().lock() {
                pending.remove(owner.unwrap_or(win.label()));
            }
            if let Some(owner) = owner {
                if let Some(parent) = win.get_webview_window(owner) {
                    let _ = parent.set_focus();
                }
            } else if let Some(picker) = win.get_webview_window(&format!("{PICKER}{}", win.label()))
            {
                let _ = picker.destroy();
            }
        })
        .invoke_handler(tauri::generate_handler![
            explore,
            new_window,
            pick_folder,
            chosen
        ])
        .run(tauri::generate_context!())
        .expect("无法启动文件资源管理器");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_paths_without_changing_window_mode() {
        let path = "/资料/研发&picker=1 + #100%";
        for picker in [false, true] {
            let WebviewUrl::App(page) = page(path, picker) else {
                panic!()
            };
            let url = tauri::Url::parse(&format!("tauri://localhost/{}", page.display())).unwrap();
            let query: HashMap<_, _> = url.query_pairs().collect();
            assert_eq!(query["path"], path);
            assert_eq!(query.contains_key("picker"), picker);
        }
    }
}
