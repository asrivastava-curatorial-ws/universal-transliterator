//! IndicXlit on this computer. The window talks to a worker process (the same
//! executable started with `--ai-worker`, see `worker.rs`) from one background
//! thread; the command line runs the model in its own process instead.

pub mod protocol;
pub mod worker;
pub mod xlit;

use std::collections::HashMap;
use std::io::{BufReader, BufWriter};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use protocol::{read_frame, write_frame, Frame};

/// Alternatives asked of the model for each word.
pub const CANDIDATE_COUNT: usize = 5;
/// Words sent in one request.
pub const MAX_WORDS_PER_REQUEST: usize = 256;
/// The worker exits after this long without work, giving its memory back.
const IDLE: Duration = Duration::from_secs(600);

/// The installed files the worker needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XlitFiles {
    pub runtime: PathBuf,
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub vocab: PathBuf,
}

/// The model's answer for a batch of words in one language.
pub struct Answer {
    pub lang: String,
    pub words: Vec<String>,
    /// Spellings by word, or why the model could not answer.
    pub result: Result<HashMap<String, Vec<String>>, String>,
}

struct Job {
    lang: String,
    words: Vec<String>,
    files: XlitFiles,
}

struct Worker {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    files: XlitFiles,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spawn_worker(files: &XlitFiles) -> Result<Worker, String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("Cannot find the app executable: {error}"))?;
    let mut command = Command::new(exe);
    command
        .arg("--ai-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("The AI worker could not start: {error}"))?;
    let stdin = BufWriter::new(child.stdin.take().ok_or("no worker stdin")?);
    let stdout = BufReader::new(child.stdout.take().ok_or("no worker stdout")?);
    Ok(Worker {
        child,
        stdin,
        stdout,
        files: files.clone(),
    })
}

fn request_frame(files: &XlitFiles, lang: &str, words: &[String]) -> Frame {
    Frame::new(json!({
        "op": "xlit",
        "runtime": files.runtime,
        "encoder": files.encoder,
        "decoder": files.decoder,
        "vocab": files.vocab,
        "options": {"lang": lang, "words": words, "count": CANDIDATE_COUNT},
    }))
}

fn parse_answer(frame: &Frame) -> Result<HashMap<String, Vec<String>>, String> {
    if frame.header.get("type").and_then(Value::as_str) == Some("error") {
        return Err(frame
            .header
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("the AI model failed")
            .to_string());
    }
    let words = frame
        .header
        .get("words")
        .and_then(Value::as_object)
        .ok_or("the AI model gave no words")?;
    Ok(words
        .iter()
        .map(|(word, spellings)| {
            let list = spellings
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            (word.clone(), list)
        })
        .collect())
}

fn ask(worker: &mut Worker, job: &Job) -> Result<HashMap<String, Vec<String>>, String> {
    write_frame(
        &mut worker.stdin,
        &request_frame(&job.files, &job.lang, &job.words),
    )
    .map_err(|error| format!("the AI worker stopped ({error})"))?;
    loop {
        match read_frame(&mut worker.stdout) {
            Ok(Some(frame)) => {
                if frame.header.get("type").and_then(Value::as_str) == Some("progress") {
                    continue;
                }
                return parse_answer(&frame);
            }
            Ok(None) => return Err("the AI worker stopped".into()),
            Err(error) => return Err(format!("the AI worker stopped ({error})")),
        }
    }
}

/// Words asked for at a time, so the newest words are answered quickly.
const WORDS_PER_TURN: usize = 8;

/// Of the words waiting to be asked for, those still in the text (the others are
/// dropped and forgotten as pending, so they are asked for again if they come back).
pub type Triage = Arc<dyn Fn(&str, Vec<String>) -> Vec<String> + Send + Sync>;

/// The window's connection to the worker: requests go to a background thread
/// that starts the worker when needed and calls `on_answer` with each answer.
pub struct XlitClient {
    sender: Sender<Job>,
}

impl XlitClient {
    pub fn start(on_answer: Arc<dyn Fn(Answer) + Send + Sync>, triage: Triage) -> Self {
        let (sender, receiver) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("indicxlit-client".into())
            .spawn(move || client_loop(receiver, on_answer, triage))
            .expect("start the IndicXlit thread");
        XlitClient { sender }
    }

    /// Queues words; false when the background thread has gone.
    pub fn request(&self, files: XlitFiles, lang: &str, words: Vec<String>) -> bool {
        self.sender
            .send(Job {
                lang: lang.to_string(),
                words,
                files,
            })
            .is_ok()
    }
}

/// Words waiting to be asked for, newest first, by language and model files.
#[derive(Default)]
struct Queue {
    waiting: Vec<(String, XlitFiles, Vec<String>)>,
}

impl Queue {
    /// Adds a job's words in front: what was typed last is answered first.
    fn push(&mut self, job: Job) {
        match self
            .waiting
            .iter_mut()
            .find(|(lang, files, _)| *lang == job.lang && *files == job.files)
        {
            Some((_, _, words)) => {
                words.retain(|word| !job.words.contains(word));
                let mut merged = job.words;
                merged.append(words);
                *words = merged;
            }
            None => self.waiting.insert(0, (job.lang, job.files, job.words)),
        }
    }

    /// The next words to ask for (at most `limit`), with their language and files.
    fn take(&mut self, limit: usize) -> Option<(String, XlitFiles, Vec<String>)> {
        let (lang, files, words) = self.waiting.first_mut()?;
        let taken: Vec<String> = words.drain(..words.len().min(limit)).collect();
        let next = (lang.clone(), files.clone(), taken);
        if words.is_empty() {
            self.waiting.remove(0);
        }
        Some(next)
    }
}

fn client_loop(
    receiver: Receiver<Job>,
    on_answer: Arc<dyn Fn(Answer) + Send + Sync>,
    triage: Triage,
) {
    let mut worker: Option<Worker> = None;
    let mut queue = Queue::default();
    loop {
        if queue.waiting.is_empty() {
            match receiver.recv_timeout(IDLE) {
                Ok(job) => queue.push(job),
                Err(RecvTimeoutError::Timeout) => {
                    worker = None;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        // Everything asked for meanwhile goes in front of what is still waiting.
        while let Ok(job) = receiver.try_recv() {
            queue.push(job);
        }
        let Some((lang, files, words)) = queue.take(WORDS_PER_TURN) else {
            continue;
        };
        let words = triage(&lang, words);
        if words.is_empty() {
            continue;
        }
        let job = Job { lang, words, files };
        if worker
            .as_ref()
            .is_some_and(|w| w.files.runtime != job.files.runtime)
        {
            worker = None;
        }
        let mut result = Err(String::new());
        // One retry: a worker that died since the last job is started again.
        for _attempt in 0..2 {
            if worker.is_none() {
                match spawn_worker(&job.files) {
                    Ok(started) => worker = Some(started),
                    Err(error) => {
                        result = Err(error);
                        break;
                    }
                }
            }
            let Some(active) = worker.as_mut() else { break };
            result = ask(active, &job);
            match &result {
                Err(error) if error.starts_with("the AI worker stopped") => worker = None,
                _ => break,
            }
        }
        on_answer(Answer {
            lang: job.lang,
            words: job.words,
            result,
        });
    }
}

/// Runs the model in this process (the command line): spellings by word.
pub fn run_inline(
    files: &XlitFiles,
    lang: &str,
    words: &[String],
) -> Result<HashMap<String, Vec<String>>, String> {
    let mut engine = None;
    let mut all = HashMap::new();
    for chunk in words.chunks(MAX_WORDS_PER_REQUEST) {
        let frame = worker::handle(&mut engine, request_frame(files, lang, chunk))?;
        all.extend(parse_answer(&frame)?);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> XlitFiles {
        XlitFiles {
            runtime: "r".into(),
            encoder: "e".into(),
            decoder: "d".into(),
            vocab: "v".into(),
        }
    }

    #[test]
    fn newest_words_are_asked_for_first_without_repeats() {
        let mut queue = Queue::default();
        let job = |words: &[&str]| Job {
            lang: "hi".into(),
            words: words.iter().map(|w| w.to_string()).collect(),
            files: files(),
        };
        queue.push(job(&["k", "ka"]));
        queue.push(job(&["kar", "ka"]));
        let (lang, _, words) = queue.take(2).unwrap();
        assert_eq!(lang, "hi");
        assert_eq!(words, ["kar", "ka"]);
        assert_eq!(queue.take(8).unwrap().2, ["k"]);
        assert!(queue.take(8).is_none());
    }
}
