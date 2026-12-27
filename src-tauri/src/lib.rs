mod api;
mod commands;
#[cfg(test)]
mod mock;
mod native;
mod rotation;
mod session;
mod store;
mod stream;
mod types;

use commands::*;
use std::sync::{atomic::AtomicBool, Mutex};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder,
};
use types::*;

struct Backend {
    store: Mutex<store::Store>,
    session: Mutex<session::Session>,
    hotkeys: native::Hotkeys,
    registered: AtomicBool,
    retry_timer: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    items: Vec<MenuItem<tauri::Wry>>,
    service: api::Service,
}

fn main_window(app: &AppHandle, view: &str) -> Result {
    if let Some(window) = app.get_webview_window("main") {
        window.emit("navigate", view).map_err(storage)?;
        window.unminimize().map_err(storage)?;
        window.show().map_err(storage)?;
        window.set_focus().map_err(storage)?;
    } else {
        WebviewWindowBuilder::new(
            app,
            "main",
            WebviewUrl::App(format!("index.html#/{view}").into()),
        )
        .title("QSolver")
        .inner_size(980., 680.)
        .min_inner_size(720., 500.)
        .build()
        .map_err(storage)?;
    }
    Ok(())
}
fn open(app: &AppHandle, view: &'static str) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = main_window(&handle, view) {
            handle.state::<Backend>().store.lock().unwrap().log(&e);
        }
    });
}
fn capture(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = session::capture(handle.clone(), false) {
            handle.state::<Backend>().store.lock().unwrap().log(&e);
        }
    });
}
fn menu_text(language: Language) -> [&'static str; 4] {
    match language {
        Language::Tr => ["Soru seç", "Çözümler", "Ayarlar", "Çıkış"],
        Language::En => ["Select question", "Solutions", "Settings", "Exit"],
    }
}
fn setup(app: &mut tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    let first_run = !dir.join("settings.json").exists();
    let mut data = store::Store::open(dir, Box::new(store::Vault))?;
    if first_run {
        if let Some(language) = store::old_language() {
            data.settings.language = language
        }
    }
    let show_settings = data.providers.is_empty();
    let settings = data.settings.clone();
    let handle = app.handle().clone();
    let hotkeys = native::Hotkeys::new(move || capture(&handle))?;
    let registered = hotkeys.register(&settings.hotkey);
    if let Err(e) = &registered {
        data.log(e)
    }
    let menu = Menu::new(app)?;
    let mut items = vec![];
    for (id, text) in ["capture", "history", "settings", "exit"]
        .into_iter()
        .zip(menu_text(settings.language))
    {
        let item = MenuItem::with_id(app, id, text, true, None::<&str>)?;
        menu.append(&item)?;
        items.push(item);
    }
    app.manage(Backend {
        store: Mutex::new(data),
        session: Mutex::default(),
        hotkeys,
        registered: AtomicBool::new(registered.is_ok()),
        retry_timer: Mutex::default(),
        items,
        service: api::Service::new()?,
    });
    let bar = WebviewWindowBuilder::new(app, "answer", WebviewUrl::App("answer.html".into()))
        .title("QSolver")
        .inner_size(380., 78.)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false)
        .build()?;
    native::window_animation(&bar, false);
    TrayIconBuilder::new()
        .icon(app.default_window_icon().ok_or(err("unknown"))?.clone())
        .tooltip("QSolver")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "capture" => capture(app),
            "history" => open(app, "history"),
            "settings" => open(app, "settings"),
            "exit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                open(tray.app_handle(), "history")
            }
        })
        .build(app)?;
    if show_settings {
        open(app.handle(), "providers")
    }
    Ok(())
}

fn handler(
    f: impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool,
) -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool {
    f
}
pub fn run() {
    let main = handler(tauri::generate_handler![
        get_settings,
        save_settings,
        get_hotkey_status,
        get_autostart,
        set_autostart,
        list_providers,
        save_provider,
        delete_provider,
        reorder_providers,
        add_key,
        update_key,
        delete_key,
        reorder_keys,
        list_models,
        test_provider,
        start_capture,
        get_solve_state,
        retry_solve,
        cancel_solve,
        resize_answer,
        open_main,
        close_answer,
        list_history,
        get_history,
        get_history_image,
        list_subjects,
        delete_history,
        clear_history,
        get_legacy_status,
        import_legacy,
        check_update,
        open_release_page,
        copy_text
    ]);
    let answer = handler(tauri::generate_handler![
        get_settings,
        get_solve_state,
        retry_solve,
        cancel_solve,
        resize_answer,
        open_main,
        close_answer,
        copy_text
    ]);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            open(app, "history")
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(setup)
        .invoke_handler(move |invoke| match invoke.message.webview_ref().label() {
            "main" => main(invoke),
            "answer" => answer(invoke),
            _ => false,
        })
        .build(tauri::generate_context!())
        .expect("QSolver initialization failed")
        .run(|_, event| {
            if let tauri::RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                api.prevent_exit()
            }
        });
}
