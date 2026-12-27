use crate::{
    main_window,
    native::{self, Capture},
    types::*,
    Backend,
};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

struct Throttle {
    interval: Duration,
    last_emit: Option<Instant>,
    first_answered_sent: bool,
    pending: Option<SolveState>,
}
enum ThrottleAction {
    EmitNow(Box<SolveState>),
    FlushAt(Instant),
}
impl Throttle {
    fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_emit: None,
            first_answered_sent: false,
            pending: None,
        }
    }
    fn push(&mut self, state: SolveState, now: Instant) -> ThrottleAction {
        if !self.first_answered_sent && state.phase == "answered" {
            self.first_answered_sent = true;
            self.last_emit = Some(now);
            self.pending = None;
            return ThrottleAction::EmitNow(Box::new(state));
        }
        let due = self.last_emit.map_or(now, |t| t + self.interval);
        if now >= due {
            self.last_emit = Some(now);
            self.pending = None;
            ThrottleAction::EmitNow(Box::new(state))
        } else {
            self.pending = Some(state);
            ThrottleAction::FlushAt(due)
        }
    }
    fn take_pending(&mut self, now: Instant) -> Option<SolveState> {
        let state = self.pending.take()?;
        self.last_emit = Some(now);
        Some(state)
    }
}

fn finalize_solve(state: &mut SolveState, result: Result<Solution>) -> bool {
    match result {
        Ok(solution) => {
            state.solution = solution;
            state.phase = "done";
            true
        }
        Err(e) => {
            state.error = Some(e);
            if state.phase == "answered" {
                state.phase = "done";
                true
            } else {
                state.phase = "error";
                false
            }
        }
    }
}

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
            // hide() is only queued; this answer comes after it has run.
            bar.is_visible().map_err(storage)?;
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

pub fn capture(app: AppHandle, hide_main: bool) -> Result {
    let backend = app.state::<Backend>();
    let hid_main = {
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
            return main_window(&app, "providers");
        }
        session.hide(&app)?;
        session.selecting = true;
        app.get_webview_window("main")
            .filter(|main| hide_main && main.is_visible().unwrap_or(false))
    };
    if let Some(main) = &hid_main {
        native::window_animation(main, false);
        let _ = main.hide();
        // hide() is only queued; this answer comes after it has run.
        let _ = main.is_visible();
    }
    // Ensure the compositor has presented the hidden answer bar (and main window)
    // before the desktop screenshot is grabbed.
    native::flush_compositor();
    if let Some(main) = &hid_main {
        native::window_animation(main, true);
    }
    let hidden = hid_main.clone();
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
                Ok(None) => {
                    drop(session);
                    if let Some(main) = hidden {
                        let _ = main.show();
                        let _ = main.set_focus();
                    }
                    return;
                }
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
        if let Some(main) = hid_main {
            let _ = main.show();
            let _ = main.set_focus();
        }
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
        let throttle = Arc::new(Mutex::new(Throttle::new(Duration::from_millis(50))));
        let flush_handle: Arc<Mutex<Option<tauri::async_runtime::JoinHandle<()>>>> =
            Arc::new(Mutex::new(None));
        let mut state = state;
        let asked = Instant::now();
        let mut answered_after = None;
        let emit_active = |target_app: &AppHandle, s: &SolveState| {
            let backend = target_app.state::<Backend>();
            let mut session = backend.session.lock().unwrap();
            if session
                .state
                .as_ref()
                .is_some_and(|cur| cur.id == id && matches!(cur.phase, "solving" | "answered"))
            {
                session.state = Some(s.clone());
                emit(target_app, s);
            }
        };
        let mut notify = |p: &ProviderInput, solution: Solution| {
            state.provider_name.clone_from(&p.name);
            state.model.clone_from(&p.model);
            if solution.answers.is_empty() {
                return;
            }
            state.solution = solution;
            state.phase = "answered";
            answered_after.get_or_insert_with(|| asked.elapsed().as_millis() as u64);
            let action = throttle.lock().unwrap().push(state.clone(), Instant::now());
            match action {
                ThrottleAction::EmitNow(s) => emit_active(&app, &s),
                ThrottleAction::FlushAt(due) => {
                    let mut guard = flush_handle.lock().unwrap();
                    if guard.is_none() {
                        let flush_throttle = throttle.clone();
                        let flush_app = app.clone();
                        let flush_id = id.clone();
                        let flush_slot = flush_handle.clone();
                        *guard = Some(tauri::async_runtime::spawn(async move {
                            let delay = due.saturating_duration_since(Instant::now());
                            if !delay.is_zero() {
                                tokio::time::sleep(delay).await;
                            }
                            *flush_slot.lock().unwrap() = None;
                            let pending =
                                flush_throttle.lock().unwrap().take_pending(Instant::now());
                            if let Some(s) = pending {
                                let backend = flush_app.state::<Backend>();
                                let mut session = backend.session.lock().unwrap();
                                if session.state.as_ref().is_some_and(|cur| {
                                    cur.id == flush_id
                                        && matches!(cur.phase, "solving" | "answered")
                                }) {
                                    session.state = Some(s.clone());
                                    emit(&flush_app, &s);
                                }
                            }
                        }));
                    }
                }
            }
        };
        let status_app = app.clone();
        let mut on_status_change = || {
            crate::commands::changed(&status_app);
        };
        let result = match providers {
            Ok(list) => {
                backend
                    .service
                    .solve(
                        list,
                        &settings,
                        &image.png,
                        &mut notify,
                        &mut on_status_change,
                    )
                    .await
            }
            Err(e) => Err(e),
        };
        if let Some(handle) = flush_handle.lock().unwrap().take() {
            handle.abort();
        }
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
        if let Err(e) = &result {
            backend.store.lock().unwrap().log(e);
        }
        let save_history = finalize_solve(&mut state, result);
        if save_history {
            let mut db = backend.store.lock().unwrap();
            match db.add(&state, Some(&image.png), &created, None, answered_after) {
                Ok(history_id) => {
                    state.history_id = history_id;
                    if state.history_id.is_some() {
                        let _ = app.emit("history-changed", ());
                    }
                }
                Err(e) => {
                    db.log(&e);
                    if state.error.is_none() {
                        state.error = Some(e);
                    }
                }
            }
        }
        crate::commands::changed(&app);
        session.running = None;
        session.state = Some(state.clone());
        emit(&app, &state);
    }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_state(phase: &'static str, text: &str) -> SolveState {
        SolveState {
            id: "s1".into(),
            phase,
            solution: Solution {
                kind: Some(Kind::Open),
                answers: vec![Answer {
                    label: None,
                    choice: None,
                    text: text.into(),
                }],
                title: "T".into(),
                subject: "S".into(),
                explanation: String::new(),
            },
            provider_name: "P".into(),
            model: "M".into(),
            answer_only: false,
            error: None,
            history_id: None,
        }
    }

    #[test]
    fn throttle_emits_first_answered_and_flushes_pending() {
        let mut t = Throttle::new(Duration::from_millis(50));
        let t0 = Instant::now();

        // First answered goes out immediately even right at t0.
        match t.push(sample_state("answered", "first"), t0) {
            ThrottleAction::EmitNow(s) => assert_eq!(s.solution.answers[0].text, "first"),
            ThrottleAction::FlushAt(_) => panic!("first answered must emit immediately"),
        }

        // Subsequent update inside 50ms is queued for flush, not dropped.
        match t.push(
            sample_state("answered", "second"),
            t0 + Duration::from_millis(10),
        ) {
            ThrottleAction::FlushAt(due) => assert_eq!(due, t0 + Duration::from_millis(50)),
            ThrottleAction::EmitNow(_) => panic!("update inside window must be throttled"),
        }

        // Newer update replaces pending while preserving the flush deadline.
        match t.push(
            sample_state("answered", "third"),
            t0 + Duration::from_millis(20),
        ) {
            ThrottleAction::FlushAt(due) => assert_eq!(due, t0 + Duration::from_millis(50)),
            ThrottleAction::EmitNow(_) => panic!("update inside window must be throttled"),
        }

        // Flush emits the latest pending update even if no new chunk arrives.
        let flushed = t.take_pending(t0 + Duration::from_millis(50)).unwrap();
        assert_eq!(flushed.solution.answers[0].text, "third");
        assert!(t.take_pending(t0 + Duration::from_millis(60)).is_none());
    }

    #[test]
    fn finalize_after_answered_keeps_done_and_saves() {
        let mut answered = sample_state("answered", "42");
        let save = finalize_solve(&mut answered, Err(err("network")));
        assert!(save);
        assert_eq!(answered.phase, "done");
        assert_eq!(answered.solution.answers[0].text, "42");
        assert_eq!(answered.error.unwrap().code, "network");

        let mut solving = sample_state("solving", "");
        let save = finalize_solve(&mut solving, Err(err("network")));
        assert!(!save);
        assert_eq!(solving.phase, "error");
        assert_eq!(solving.error.unwrap().code, "network");
    }
}
