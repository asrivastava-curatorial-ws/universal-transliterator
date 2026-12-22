// Adapted from Benchtop (MIT, (c) 2026 Abhisht Srivastava).
//! The AI worker: the same executable started with `--ai-worker`. It loads ONNX
//! Runtime from the downloaded library, keeps the IndicXlit sessions warm, and
//! answers one framed request at a time on stdin/stdout. Running the model in its
//! own process means a crash never takes the window down, and the memory it uses
//! is given back when the worker exits.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use serde_json::{json, Value};

use super::protocol::{read_frame, write_frame, Frame};

static ENVIRONMENT: OnceLock<Result<(PathBuf, ort::environment::Environment), String>> =
    OnceLock::new();

pub struct Engine {
    sessions: HashMap<PathBuf, Session>,
}

impl Engine {
    pub fn init(runtime: &Path) -> Result<Self, String> {
        let result = ENVIRONMENT.get_or_init(|| {
            let builder = ort::init_from(runtime).map_err(|error| {
                format!(
                    "Could not load ONNX Runtime from {}: {error}",
                    runtime.display()
                )
            })?;
            let environment = builder
                .with_name("universal-transliterator")
                .build()
                .map_err(|error| format!("ONNX Runtime did not start: {error}"))?;
            Ok((runtime.to_path_buf(), environment))
        });
        match result {
            Ok((loaded, _)) if loaded == runtime => Ok(Engine {
                sessions: HashMap::new(),
            }),
            Ok((loaded, _)) => Err(format!(
                "This worker already loaded {}; restart it to switch runtimes.",
                loaded.display()
            )),
            Err(error) => Err(error.clone()),
        }
    }

    /// A cached session for `model`, created on first use.
    pub fn session(&mut self, model: &Path) -> Result<&mut Session, String> {
        if !self.sessions.contains_key(model) {
            if !model.is_file() {
                return Err(format!("The model {} is not installed.", model.display()));
            }
            let environment = match ENVIRONMENT.get() {
                Some(Ok((_, environment))) => environment,
                _ => return Err("ONNX Runtime is not loaded.".into()),
            };
            let prepare =
                |error: &dyn std::fmt::Display| format!("Could not prepare the model: {error}");
            // One thread: IndicXlit is small, and typing should never make the computer busy.
            let session = Session::builder(environment)
                .map_err(|error| prepare(&error))?
                .with_optimization_level(GraphOptimizationLevel::All)
                .map_err(|error| prepare(&error))?
                .with_intra_threads(1)
                .map_err(|error| prepare(&error))?
                .commit_from_file(model)
                .map_err(|error| format!("Could not load {}: {error}", model.display()))?;
            self.sessions.insert(model.to_path_buf(), session);
        }
        Ok(self.sessions.get_mut(model).expect("session just inserted"))
    }
}

fn path_option(header: &Value, key: &str) -> Option<PathBuf> {
    header
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(PathBuf::from)
}

/// Runs one request. The worker process and the command line both come through here.
pub fn handle(engine: &mut Option<Engine>, frame: Frame) -> Result<Frame, String> {
    let header = &frame.header;
    let op = header
        .get("op")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if engine.is_none() {
        let runtime = path_option(header, "runtime").ok_or("ONNX Runtime is not installed.")?;
        *engine = Some(Engine::init(&runtime)?);
    }
    let engine = engine.as_mut().expect("engine initialised");
    let options = header.get("options").cloned().unwrap_or(Value::Null);
    match op.as_str() {
        "probe" => Ok(Frame::new(json!({"ok": true}))),
        "xlit" => super::xlit::transliterate(
            engine,
            &path_option(header, "encoder").ok_or("The IndicXlit encoder is not installed.")?,
            &path_option(header, "decoder").ok_or("The IndicXlit decoder is not installed.")?,
            &path_option(header, "vocab").ok_or("The IndicXlit vocabulary is not installed.")?,
            &options,
        ),
        other => Err(format!("Unknown AI operation \"{other}\".")),
    }
    .map(|mut result| {
        if let Some(object) = result.header.as_object_mut() {
            object.insert("type".into(), json!("result"));
        }
        result
    })
}

/// Entry point for `universal-transliterator --ai-worker`: serve requests until stdin closes.
pub fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(&mut stdin.lock(), &mut stdout.lock());
}

/// Answers framed requests from `input` until it ends or the reader goes away.
pub fn serve(input: &mut dyn Read, out: &mut dyn Write) {
    let mut engine: Option<Engine> = None;
    loop {
        let frame = match read_frame(input) {
            Ok(Some(frame)) => frame,
            Ok(None) => return,
            Err(error) => {
                let _ = writeln!(io::stderr(), "universal-transliterator ai worker: {error}");
                return;
            }
        };
        let response = match handle(&mut engine, frame) {
            Ok(result) => result,
            Err(message) => Frame::new(json!({"type": "error", "message": message})),
        };
        if write_frame(out, &response).is_err() {
            return;
        }
    }
}
