use crate::{api, main_window, menu_text, native, session, store::*, types::*, Backend};
use serde::Serialize;
use std::{sync::atomic::Ordering, time::Instant};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
type Data<'a> = State<'a, Backend>;

#[tauri::command]
pub fn get_settings(data: Data<'_>) -> Settings {
    data.store.lock().unwrap().settings.clone()
}
#[derive(Serialize)]
pub struct HotkeyStatus {
    hotkey: String,
    registered: bool,
}
#[tauri::command]
pub fn get_hotkey_status(data: Data<'_>) -> HotkeyStatus {
    HotkeyStatus {
        hotkey: data.store.lock().unwrap().settings.hotkey.clone(),
        registered: data.registered.load(Ordering::Acquire),
    }
}
/// The system keeps this choice, so turning it off in Task Manager shows here too.
#[tauri::command]
pub fn get_autostart(app: AppHandle) -> Result<bool> {
    app.autolaunch().is_enabled().map_err(storage)
}
#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool> {
    let auto = app.autolaunch();
    if enabled {
        auto.enable().map_err(storage)?
    } else if auto.is_enabled().map_err(storage)? {
        auto.disable().map_err(storage)?
    }
    get_autostart(app)
}
#[tauri::command]
pub fn save_settings(app: AppHandle, data: Data<'_>, settings: Settings) -> Result<Settings> {
    let saved = {
        let mut store = data.store.lock().unwrap();
        let old = store.settings.hotkey.clone();
        data.hotkeys.register(&settings.hotkey)?;
        if let Err(e) = store.settings(settings.clone()) {
            data.registered
                .store(data.hotkeys.register(&old).is_ok(), Ordering::Release);
            return Err(e);
        }
        data.registered.store(true, Ordering::Release);
        settings
    };
    let _ = app.emit("settings-changed", &saved);
    for (item, text) in data.items.iter().zip(menu_text(saved.language)) {
        item.set_text(text).map_err(storage)?;
    }
    Ok(saved)
}
#[tauri::command]
pub fn list_providers(data: Data<'_>) -> Vec<Provider> {
    let db = data.store.lock().unwrap();
    data.service.rotation.lock().unwrap().snapshot(&db)
}
fn schedule_retry_emit(app: &AppHandle) {
    let data = app.state::<Backend>();
    let next = data.service.rotation.lock().unwrap().next_retry_at();
    let mut timer = data.retry_timer.lock().unwrap();
    if let Some(handle) = timer.take() {
        handle.abort();
    }
    if let Some(until) = next {
        let wait = (until - chrono::Utc::now()).to_std().unwrap_or_default()
            + std::time::Duration::from_millis(100);
        let handle_app = app.clone();
        *timer = Some(tauri::async_runtime::spawn(async move {
            tokio::time::sleep(wait).await;
            changed(&handle_app);
        }));
    }
}
pub fn changed(app: &AppHandle) -> Vec<Provider> {
    let list = list_providers(app.state::<Backend>());
    let _ = app.emit("providers-changed", &list);
    schedule_retry_emit(app);
    list
}
fn edit(app: &AppHandle, update: impl FnOnce(&mut Store) -> Result<Provider>) -> Result<Provider> {
    let data = app.state::<Backend>();
    let modified = update(&mut data.store.lock().unwrap())?;
    changed(app)
        .into_iter()
        .find(|p| p.input.id == modified.input.id)
        .ok_or(err("not_found"))
}
#[tauri::command]
pub fn save_provider(
    app: AppHandle,
    provider: ProviderInput,
    api_key: Option<String>,
) -> Result<Provider> {
    edit(&app, |db| db.save(provider, api_key))
}
#[tauri::command]
pub fn delete_provider(app: AppHandle, data: Data<'_>, id: String) -> Result {
    data.store.lock().unwrap().delete_provider(&id)?;
    changed(&app);
    Ok(())
}
#[tauri::command]
pub fn reorder_providers(
    app: AppHandle,
    data: Data<'_>,
    ids: Vec<String>,
) -> Result<Vec<Provider>> {
    data.store.lock().unwrap().reorder(ids)?;
    Ok(changed(&app))
}
#[tauri::command]
pub fn add_key(
    app: AppHandle,
    provider_id: String,
    name: String,
    api_key: String,
) -> Result<Provider> {
    edit(&app, |db| db.add_key(&provider_id, name, &api_key))
}
#[tauri::command]
pub fn update_key(
    app: AppHandle,
    provider_id: String,
    key_id: String,
    name: String,
    enabled: bool,
) -> Result<Provider> {
    edit(&app, |db| {
        db.update_key(&provider_id, &key_id, name, enabled)
    })
}
#[tauri::command]
pub fn delete_key(app: AppHandle, provider_id: String, key_id: String) -> Result<Provider> {
    edit(&app, |db| db.delete_key(&provider_id, &key_id))
}
#[tauri::command]
pub fn reorder_keys(app: AppHandle, provider_id: String, ids: Vec<String>) -> Result<Provider> {
    edit(&app, |db| db.reorder_keys(&provider_id, ids))
}
#[tauri::command]
pub async fn list_models(
    data: Data<'_>,
    provider: ProviderInput,
    api_key: Option<String>,
    key_id: Option<String>,
) -> Result<Vec<String>> {
    let endpoint = data
        .store
        .lock()
        .unwrap()
        .endpoint(provider, api_key, key_id)?;
    data.service.models(endpoint).await
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTest {
    ok: bool,
    vision: bool,
    latency_ms: u64,
    error: Option<AppError>,
}
#[tauri::command]
pub async fn test_provider(
    app: AppHandle,
    data: Data<'_>,
    provider: ProviderInput,
    api_key: Option<String>,
    key_id: Option<String>,
) -> Result<ProviderTest> {
    let target = data
        .store
        .lock()
        .unwrap()
        .endpoint(provider, api_key, key_id)?;
    let settings = Settings {
        answer_only: true,
        ..data.store.lock().unwrap().settings.clone()
    };
    let png = native::test_image_png()?;
    let now = Instant::now();
    let result = data.service.test(target, &settings, &png).await;
    changed(&app);
    Ok(match result {
        Ok(solution) => ProviderTest {
            ok: true,
            vision: api::matches_test_answer(&solution),
            latency_ms: now.elapsed().as_millis() as u64,
            error: None,
        },
        Err(error) => ProviderTest {
            ok: false,
            vision: false,
            latency_ms: now.elapsed().as_millis() as u64,
            error: Some(error),
        },
    })
}
#[tauri::command]
pub async fn start_capture(app: AppHandle) -> Result {
    session::capture(app, true)
}
// Off the main thread: session holders wait for the event loop (hwnd, is_visible).
#[tauri::command(async)]
pub fn get_solve_state(data: Data<'_>) -> Option<SolveState> {
    data.session.lock().unwrap().state.clone()
}
#[tauri::command]
pub async fn retry_solve(app: AppHandle) -> Result {
    session::retry(app)
}
#[tauri::command(async)]
pub fn cancel_solve(app: AppHandle, data: Data<'_>) {
    data.session.lock().unwrap().cancel(&app)
}
#[tauri::command]
pub async fn resize_answer(window: WebviewWindow, data: Data<'_>, height: f64) -> Result {
    if window.label() != "answer" {
        return Err(err("bad_request"));
    }
    data.session.lock().unwrap().resize(&window, height)
}
#[tauri::command]
pub async fn close_answer(app: AppHandle, data: Data<'_>) -> Result {
    data.session.lock().unwrap().hide(&app)
}
#[tauri::command]
pub async fn open_main(app: AppHandle, view: String) -> Result {
    if !matches!(view.as_str(), "history" | "providers" | "settings") {
        return Err(err("bad_request"));
    }
    main_window(&app, &view)
}

#[tauri::command]
pub async fn list_history(
    data: Data<'_>,
    query: String,
    subject: Option<String>,
    limit: u32,
    offset: u32,
) -> Result<Page> {
    data.store
        .lock()
        .unwrap()
        .history(&query, subject, limit, offset)
}
#[tauri::command]
pub fn get_history(data: Data<'_>, id: String) -> Result<Detail> {
    data.store.lock().unwrap().detail(&id)
}
#[tauri::command]
pub async fn get_history_image(data: Data<'_>, id: String) -> Result<tauri::ipc::Response> {
    data.store
        .lock()
        .unwrap()
        .image(&id)
        .map(tauri::ipc::Response::new)
}
#[tauri::command]
pub fn list_subjects(data: Data<'_>) -> Result<Vec<String>> {
    data.store.lock().unwrap().subjects()
}
#[tauri::command]
pub async fn delete_history(app: AppHandle, data: Data<'_>, id: String) -> Result {
    data.store.lock().unwrap().remove(Some(&id))?;
    app.emit("history-changed", ()).map_err(storage)
}
#[tauri::command]
pub async fn clear_history(app: AppHandle, data: Data<'_>) -> Result {
    data.store.lock().unwrap().remove(None)?;
    app.emit("history-changed", ()).map_err(storage)
}
fn legacy(app: &AppHandle, import: bool) -> Result<LegacyStatus> {
    let root = app.path().config_dir().map_err(storage)?.join("QSolver");
    let data = app.state::<Backend>();
    let mut db = data.store.lock().unwrap();
    let previous = db.settings.answer_only;
    let result = db.legacy(&root, import);
    if import {
        if db.settings.answer_only != previous {
            let _ = app.emit("settings-changed", &db.settings);
        }
        let _ = app.emit("history-changed", ());
        drop(db);
        changed(app);
    }
    result
}
#[tauri::command]
pub async fn get_legacy_status(app: AppHandle) -> Result<LegacyStatus> {
    legacy(&app, false)
}
#[tauri::command]
pub async fn import_legacy(app: AppHandle) -> Result<LegacyStatus> {
    legacy(&app, true)
}

const RELEASES: &str = "https://github.com/emi-ran/QSolver/releases/latest";
#[derive(Serialize)]
pub struct UpdateInfo {
    current: &'static str,
    latest: Option<String>,
    newer: bool,
    url: Option<&'static str>,
}
#[tauri::command]
pub async fn check_update(data: Data<'_>) -> Result<UpdateInfo> {
    let current = env!("CARGO_PKG_VERSION");
    let latest = match data.service.latest().await {
        Ok(v) => Some(v),
        Err(e) if e.code == "model_not_found" => None,
        Err(e) => return Err(e),
    };
    let newer = latest.as_ref().is_some_and(|v| {
        semver::Version::parse(v)
            .is_ok_and(|version| version > semver::Version::parse(current).unwrap())
    });
    Ok(UpdateInfo {
        current,
        newer,
        url: latest.as_ref().map(|_| RELEASES),
        latest,
    })
}
#[tauri::command]
pub fn open_release_page(app: AppHandle) -> Result {
    app.opener()
        .open_url(RELEASES, None::<&str>)
        .map_err(|_| err("unknown"))
}
#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> Result {
    app.clipboard().write_text(text).map_err(|_| err("unknown"))
}
