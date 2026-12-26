#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alarm;
mod event_log;
mod spl_parser;
mod spooler;

use spooler::{start_monitor_thread, EngineState, PrinterSlotConfig, UiSnapshot};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};

struct AppState(Arc<Mutex<EngineState>>);

#[tauri::command]
fn get_initial_state(state: State<AppState>) -> (UiSnapshot, Vec<String>) {
    let st = state.0.lock().unwrap();
    (st.snapshot(), st.get_logs())
}

#[tauri::command]
fn update_slot_config(
    app: AppHandle,
    state: State<AppState>,
    config: PrinterSlotConfig,
) -> UiSnapshot {
    let mut st = state.0.lock().unwrap();
    st.update_slot_config(&app, config)
}

#[tauri::command]
fn toggle_manual_pause(app: AppHandle, state: State<AppState>, slot_id: usize) -> UiSnapshot {
    let mut st = state.0.lock().unwrap();
    st.toggle_manual_pause(&app, slot_id)
}

#[tauri::command]
fn reset_counter(app: AppHandle, state: State<AppState>, slot_id: usize) -> UiSnapshot {
    let mut st = state.0.lock().unwrap();
    st.reset_counter(&app, slot_id)
}

#[tauri::command]
fn test_paper_alarm() {
    alarm::play_paper_out_alarm();
}

#[tauri::command]
fn silence_paper_alarm(app: AppHandle, state: State<AppState>, slot_id: usize) -> UiSnapshot {
    let mut st = state.0.lock().unwrap();
    st.silence_paper_alarm(&app, slot_id)
}

#[tauri::command]
fn refresh_printers(app: AppHandle, state: State<AppState>) -> UiSnapshot {
    let mut st = state.0.lock().unwrap();
    st.refresh_printers(&app)
}

#[tauri::command]
fn clear_logs(state: State<AppState>) {
    let mut st = state.0.lock().unwrap();
    st.clear_logs();
}

#[tauri::command]
fn confirm_exit_resume(app: AppHandle, state: State<AppState>) {
    {
        let mut st = state.0.lock().unwrap();
        st.resume_all_before_exit();
    }
    app.exit(0);
}

#[tauri::command]
fn confirm_exit_force(app: AppHandle) {
    alarm::stop_all_sounds();
    app.exit(0);
}

fn enable_windows_dark_titlebar(window: &tauri::WebviewWindow) {
    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0 as _);
        let dark = BOOL(1);
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const BOOL as *const std::ffi::c_void,
                std::mem::size_of::<BOOL>() as u32,
            );
        }
    }
}

fn main() {
    let engine = Arc::new(Mutex::new(EngineState::load_or_init()));
    let monitor_ref = Arc::clone(&engine);
    let close_ref = Arc::clone(&engine);

    tauri::Builder::default()
        .manage(AppState(engine))
        .setup(move |app| {
            if let Some(win) = app.get_webview_window("main") {
                enable_windows_dark_titlebar(&win);
            }
            start_monitor_thread(monitor_ref, app.handle().clone());
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let is_paused = {
                    let st = close_ref.lock().unwrap();
                    st.has_any_paused()
                };
                if is_paused {
                    api.prevent_close();
                    let _ = window.emit("close-confirm-needed", ());
                } else {
                    alarm::stop_all_sounds();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            update_slot_config,
            toggle_manual_pause,
            reset_counter,
            test_paper_alarm,
            silence_paper_alarm,
            refresh_printers,
            clear_logs,
            confirm_exit_resume,
            confirm_exit_force
        ])
        .run(tauri::generate_context!())
        .expect("Gagal menjalankan COOL PRINT");
}
