use crate::{
    main_window,
    native::{self, Capture},
    types::*,
    Backend,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

#[derive(Default)]
pub struct Session {
    selecting: bool,
    pub state: Option<SolveState>,
    image: Option<Arc<Capture>>,
    running: Option<tauri::async_runtime::JoinHandle<()>>,
}
fn emit(app: &AppHandle, s: &SolveState) {
    let _ = app.emit("solve-state", s);
}
impl Session {
    pub fn cancel(&mut self, app: &AppHandle) {
        if let Some(task) = self.running.take() {
            task.abort();
        }
        if let Some(s) = &mut self.state {
            if matches!(s.phase, "solving" | "answered") {
                s.phase = "cancelled";
                s.error = Some(err("cancelled"));
                emit(app, s)
            }
        }
    }
    pub fn hide(&mut self, app: &AppHandle) -> Result {
        self.cancel(app);
        self.state = None;
        self.image = None;
        if let Some(bar) = app.get_webview_window("answer") {
            bar.hide().map_err(storage)?;
        }
        Ok(())
    }
    pub fn resize(&self, bar: &WebviewWindow, height: f64) -> Result {
        if !height.is_finite() || height <= 0. {
            return Err(err("bad_request"));
        }
        if let Some(image) = &self.image {
            let r = image.anchor.place(height);
            let handle = windows::Win32::Foundation::HWND(bar.hwnd().map_err(storage)?.0);
            use windows::Win32::UI::WindowsAndMessaging::*;
            unsafe {
                SetWindowPos(
                    handle,
                    Some(HWND_TOPMOST),
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    SWP_NOACTIVATE,
                )
                .map_err(storage)?;
            }
            if !bar.is_visible().map_err(storage)? {
                bar.show().map_err(storage)?;
            }
        }
        Ok(())
    }
}

pub fn capture(app: AppHandle) -> Result {
    let backend = app.state::<Backend>();
    {
        let mut session = backend.session.lock().unwrap();
        if session.selecting {
            return Ok(());
        }
        if !backend.store.lock().unwrap().providers.iter().any(|p| {
            p.input.enabled
                && (p.keys.iter().any(|k| k.enabled)
                    || (p.input.kind == Api::Openai && p.keys.is_empty()))
        }) {
            drop(session);
            return main_window(&app, "settings");
        }
        session.hide(&app)?;
        session.selecting = true;
    }
    let owner = app.clone();
    let started = std::thread::Builder::new()
        .name("selection".into())
        .spawn(move || {
            let result = native::select();
            let backend = owner.state::<Backend>();
            let mut session = backend.session.lock().unwrap();
            session.selecting = false;
            let result = match result {
                Ok(Some(image)) => begin(&owner, &mut session, Arc::new(image)),
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                backend.store.lock().unwrap().log(&error);
                drop(session);
                let _ = main_window(&owner, "settings");
            }
        });
    if started.is_err() {
        backend.session.lock().unwrap().selecting = false;
        return Err(err("capture_failed"));
    }
    Ok(())
}

pub fn retry(app: AppHandle) -> Result {
    let backend = app.state::<Backend>();
    let mut session = backend.session.lock().unwrap();
    let image = session.image.clone().ok_or(err("not_found"))?;
    begin(&app, &mut session, image)
}
fn begin(app: &AppHandle, session: &mut Session, image: Arc<Capture>) -> Result {
    session.cancel(app);
    let backend = app.state::<Backend>();
    let (settings, providers) = {
        let store = backend.store.lock().unwrap();
        let providers = backend.service.rotation.lock().unwrap().plan(&store);
        (store.settings.clone(), providers)
    };
    let id = uuid();
    let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let state = SolveState {
        id: id.clone(),
        phase: "solving",
        solution: Solution::default(),
        provider_name: String::new(),
        model: String::new(),
        answer_only: settings.answer_only,
        error: None,
        history_id: None,
    };
    let bar = app.get_webview_window("answer").ok_or(err("unknown"))?;
    bar.hide().map_err(storage)?;
    let r = image.anchor.place(78.);
    bar.set_position(tauri::PhysicalPosition::new(r.x, r.y))
        .map_err(storage)?;
    bar.set_size(tauri::PhysicalSize::new(r.w as u32, r.h as u32))
        .map_err(storage)?;
    session.image = Some(image.clone());
    session.state = Some(state.clone());
    // The fresh keyed bar measures itself with resize_answer before becoming visible.
    emit(app, &state);
    let app = app.clone();
    session.running = Some(tauri::async_runtime::spawn(async move {
        let backend = app.state::<Backend>();
        let mut last = Instant::now();
        let mut state = state;
        let mut notify = |p: &ProviderInput, solution: Solution| {
            state.provider_name.clone_from(&p.name);
            state.model.clone_from(&p.model);
            if solution.answers.is_empty() {
                return;
            }
            state.solution = solution;
            state.phase = "answered";
            if last.elapsed() < Duration::from_millis(50) {
                return;
            }
            let mut session = backend.session.lock().unwrap();
            if session
                .state
                .as_ref()
                .is_some_and(|s| s.id == id && matches!(s.phase, "solving" | "answered"))
            {
                session.state = Some(state.clone());
                emit(&app, &state);
                last = Instant::now();
            }
        };
        let result = match providers {
            Ok(list) => {
                backend
                    .service
                    .solve(list, &settings, &image.png, &mut notify)
                    .await
            }
            Err(e) => Err(e),
        };
        // Cancellation and finalization use the same lock. Even a queued completion
        // must still own the active id before it can touch history or the UI.
        let mut session = backend.session.lock().unwrap();
        if !session
            .state
            .as_ref()
            .is_some_and(|s| s.id == id && matches!(s.phase, "solving" | "answered"))
        {
            return;
        }
        match result {
            Ok(solution) => {
                state.solution = solution;
                state.phase = "done";
                let mut db = backend.store.lock().unwrap();
                match db.add(&state, Some(&image.png), &created, None) {
                    Ok(history_id) => {
                        state.history_id = history_id;
                        if state.history_id.is_some() {
                            let _ = app.emit("history-changed", ());
                        }
                    }
                    Err(e) => {
                        db.log(&e);
                        state.error = Some(e)
                    }
                }
            }
            Err(e) => {
                backend.store.lock().unwrap().log(&e);
                state.error = Some(e);
                state.phase = "error";
            }
        }
        crate::commands::changed(&app);
        session.running = None;
        session.state = Some(state.clone());
        emit(&app, &state);
    }));
    Ok(())
}
