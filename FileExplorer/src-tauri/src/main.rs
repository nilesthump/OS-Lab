#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use explorer_engine::{Answer, Request, Volume};
use std::sync::Mutex;
use tauri::{
    async_runtime::{channel, spawn_blocking, Sender},
    AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

type Disk = Mutex<Result<Volume, String>>;
type Choice = Mutex<Option<Sender<Option<String>>>>;

#[tauri::command]
async fn explore(app: AppHandle, action: Request) -> Result<Answer, String> {
    // Keep compression, sync and other disk work off the WebView event loop.
    spawn_blocking(move || {
        let state = app.state::<Disk>();
        let mut disk = state.lock().map_err(|_| "分区异常，请重启应用")?;
        disk.as_mut().map_err(|e| e.clone())?.execute(action)
    })
    .await
    .map_err(|_| "分区操作未完成")?
}

#[tauri::command]
async fn pick_folder(app: AppHandle, path: String) -> Result<Option<String>, String> {
    let (sender, mut rx) = channel(1);
    let choice = app.state::<Choice>();
    {
        let mut guard = choice.lock().map_err(|_| "无法打开选择窗口")?;
        if guard.is_some() {
            return Err("请先完成当前目录选择".into());
        }
        *guard = Some(sender);
    }
    let mut url = tauri::Url::parse("tauri://localhost/index.html").unwrap();
    url.query_pairs_mut()
        .append_pair("picker", "1")
        .append_pair("path", &path);
    let page = format!("index.html?{}", url.query().unwrap());
    if let Err(e) = WebviewWindowBuilder::new(&app, "picker", WebviewUrl::App(page.into()))
        .title("选择目标目录 · 文件资源管理器")
        .inner_size(860., 590.)
        .min_inner_size(680., 465.)
        .center()
        .build()
    {
        choice.lock().map_err(|_| "无法打开选择窗口")?.take();
        return Err(format!("无法打开目录选择器：{e}"));
    }
    Ok(rx.recv().await.flatten())
}

#[tauri::command]
async fn chosen(
    window: WebviewWindow,
    choice: State<'_, Choice>,
    path: Option<String>,
) -> Result<(), String> {
    if window.label() != "picker" {
        return Err("请在目录选择窗口确认".into());
    }
    if let Some(tx) = choice.lock().map_err(|_| "无法返回目录")?.take() {
        let _ = tx.try_send(path);
    }
    window.destroy().map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .manage(Choice::default())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?.join("volume");
            app.manage(Disk::new(Volume::open(&dir)));
            Ok(())
        })
        .on_window_event(|win, event| {
            if matches!(event, WindowEvent::Destroyed) {
                match win.label() {
                    "picker" => {
                        if let Ok(mut cb) = win.state::<Choice>().lock() {
                            cb.take();
                        }
                        if let Some(main) = win.get_webview_window("main") {
                            let _ = main.set_focus();
                        }
                    }
                    "main" => {
                        if let Some(w) = win.get_webview_window("picker") {
                            let _ = w.destroy();
                        }
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![explore, pick_folder, chosen])
        .run(tauri::generate_context!())
        .expect("无法启动文件资源管理器");
}
