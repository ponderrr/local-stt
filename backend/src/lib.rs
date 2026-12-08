//! `WhisperType`: press a hotkey, speak, press it again, and the words are typed
//! into whatever app has focus. Everything runs locally.

mod audio;
mod models;
mod settings;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use enigo::{Enigo, Keyboard};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::ShortcutState;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use models::Model;
use settings::Settings;

const HOTKEY: &str = "ctrl+shift+space";
/// Presses closer together than this are key bounce or auto-repeat, not a real stop.
const MIN_RECORDING: Duration = Duration::from_millis(300);
/// Whisper invents text for near-empty clips, so shorter recordings are dropped.
const MIN_SAMPLES: usize = audio::WHISPER_RATE / 2;

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Recording {
        recording: audio::Recording,
        since: Instant,
    },
    Transcribing,
}

/// Sent to the UI on the `status` event whenever dictation changes phase.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Status {
    Recording,
    Transcribing,
    Done { text: String },
    Failed { message: String },
}

/// Sent over a download's channel.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Download {
    Progress { done: u64, total: u64 },
    Done,
    Failed { message: String },
}

#[derive(Default)]
struct App {
    phase: Mutex<Phase>,
    settings: Mutex<Settings>,
    /// The last model used, kept loaded because loading a large one takes seconds.
    whisper: Mutex<Option<(Model, WhisperContext)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn emit(app: &AppHandle, status: Status) {
    if let Err(e) = app.emit("status", status) {
        eprintln!("emit: {e}");
    }
}

/// Starts recording when idle, finishes when recording, and ignores presses while transcribing.
#[tauri::command]
fn toggle(app: AppHandle) {
    let state = app.state::<App>();
    let mic = lock(&state.settings).mic.clone();
    let mut phase = lock(&state.phase);
    *phase = match std::mem::take(&mut *phase) {
        Phase::Idle => match audio::start(mic.as_deref()) {
            Ok(recording) => {
                emit(&app, Status::Recording);
                Phase::Recording {
                    recording,
                    since: Instant::now(),
                }
            }
            Err(message) => {
                emit(&app, Status::Failed { message });
                Phase::Idle
            }
        },
        Phase::Recording { recording, since } if since.elapsed() < MIN_RECORDING => {
            Phase::Recording { recording, since }
        }
        Phase::Recording { recording, .. } => {
            emit(&app, Status::Transcribing);
            let app = app.clone();
            std::thread::spawn(move || {
                let status = match transcribe(&app.state(), &recording.finish()).and_then(type_text)
                {
                    Ok(text) => Status::Done { text },
                    Err(message) => Status::Failed { message },
                };
                *lock(&app.state::<App>().phase) = Phase::Idle;
                emit(&app, status);
            });
            Phase::Transcribing
        }
        Phase::Transcribing => Phase::Transcribing,
    };
}

fn transcribe(state: &App, audio: &[f32]) -> Result<String, String> {
    if audio.len() < MIN_SAMPLES {
        return Ok(String::new());
    }
    let Settings {
        model, language, ..
    } = lock(&state.settings).clone();
    let model = model.ok_or("Pick a model first")?;
    let mut run = match &mut *lock(&state.whisper) {
        Some((loaded, whisper)) if *loaded == model => whisper.create_state(),
        slot => {
            *slot = None; // free the old model before loading the next
            let path = model.path().to_string_lossy().into_owned();
            let whisper =
                WhisperContext::new_with_params(&path, WhisperContextParameters::default())
                    .map_err(|e| format!("Could not load {model:?}: {e}"))?;
            slot.insert((model, whisper)).1.create_state()
        }
    }
    .map_err(|e| e.to_string())?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(language.as_deref().unwrap_or("auto")));
    params.set_no_context(true);
    params.set_suppress_nst(true);
    params.set_print_progress(false);
    run.full(params, audio).map_err(|e| e.to_string())?;
    let text: Vec<String> = run.as_iter().map(|segment| segment.to_string()).collect();
    Ok(text.concat().trim().to_owned())
}

fn type_text(text: String) -> Result<String, String> {
    if !text.is_empty() {
        let mut keyboard = Enigo::new(&enigo::Settings::default()).map_err(|e| e.to_string())?;
        keyboard.text(&text).map_err(|e| e.to_string())?;
    }
    Ok(text)
}

#[tauri::command]
fn settings(state: State<'_, App>) -> Settings {
    lock(&state.settings).clone()
}

#[tauri::command]
fn save_settings(settings: Settings, state: State<'_, App>) -> Result<(), String> {
    settings.save()?;
    *lock(&state.settings) = settings;
    Ok(())
}

#[tauri::command]
fn models() -> Vec<models::Row> {
    Model::ALL.into_iter().map(Model::row).collect()
}

#[tauri::command]
fn mics() -> Vec<String> {
    audio::mics()
}

/// Returns at once; progress and the outcome arrive on `channel`.
#[tauri::command]
fn download(model: Model, channel: Channel<Download>) {
    std::thread::spawn(move || {
        let send = |message| {
            if let Err(e) = channel.send(message) {
                eprintln!("download: {e}");
            }
        };
        send(
            match model.download(|done, total| send(Download::Progress { done, total })) {
                Ok(()) => Download::Done,
                Err(message) => Download::Failed { message },
            },
        );
    });
}

#[tauri::command]
fn delete(model: Model, state: State<'_, App>) -> Result<(), String> {
    lock(&state.whisper).take_if(|(loaded, _)| *loaded == model);
    std::fs::remove_file(model.path()).map_err(|e| e.to_string())
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let hotkey = tauri_plugin_global_shortcut::Builder::new()
        .with_shortcut(HOTKEY)?
        .with_handler(|app, _, event| {
            if event.state() == ShortcutState::Pressed {
                toggle(app.clone());
            }
        })
        .build();
    tauri::Builder::default()
        .plugin(hotkey)
        .manage(App {
            settings: Mutex::new(Settings::load()),
            ..App::default()
        })
        .invoke_handler(tauri::generate_handler![
            toggle,
            settings,
            save_settings,
            models,
            mics,
            download,
            delete
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
