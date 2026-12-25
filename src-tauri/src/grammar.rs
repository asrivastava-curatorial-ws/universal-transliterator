//! LanguageTool, the grammar checker: a server on this computer that the app starts
//! with the downloaded Java runtime the first time something is checked, and stops
//! when the app closes. Only 127.0.0.1 is used.

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::models::{self, Store, JAVA_BINARY, LANGUAGETOOL_SERVER};

/// How long the server may take to start (it loads nothing until the first check).
const START_TIMEOUT: Duration = Duration::from_secs(120);
/// The first check in a language loads its rules, which can take several seconds.
const CHECK_TIMEOUT: Duration = Duration::from_secs(120);
pub const MAX_TEXT: usize = 300_000;
const MAX_REPLACEMENTS: usize = 6;

/// LanguageTool's code for a language of the app, when LanguageTool checks it.
pub fn lt_language(code: &str, english: &str) -> Option<&'static str> {
    Some(match code {
        "en" => {
            if english == "en-US" {
                "en-US"
            } else {
                "en-GB"
            }
        }
        "en-GB" => "en-GB",
        "en-US" => "en-US",
        "de" => "de-DE",
        "fr" => "fr",
        "es" => "es",
        "pt" => "pt-PT",
        "it" => "it",
        "nl" => "nl",
        "pl" => "pl-PL",
        "ru" => "ru-RU",
        "uk" => "uk-UA",
        "be" => "be-BY",
        "el" => "el-GR",
        "ar" => "ar",
        "fa" => "fa",
        "ta" => "ta-IN",
        "ja" => "ja-JP",
        "zh" => "zh-CN",
        "km" => "km-KH",
        "ga" => "ga-IE",
        "ca" => "ca-ES",
        "gl" => "gl-ES",
        "sv" => "sv",
        "da" => "da-DK",
        "ro" => "ro-RO",
        "sk" => "sk-SK",
        "sl" => "sl-SI",
        "tl" => "tl-PH",
        "eo" => "eo",
        "br" => "br-FR",
        _ => return None,
    })
}

/// The app's languages LanguageTool checks.
pub const LANGUAGES: &[&str] = &[
    "en", "de", "fr", "es", "pt", "it", "nl", "pl", "ru", "uk", "be", "el", "ar", "fa", "ta", "ja",
    "zh", "km",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrammarIssue {
    /// UTF-16 offsets into the checked text (LanguageTool counts as Java does).
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub short_message: String,
    pub replacements: Vec<String>,
    pub rule: String,
    pub rule_description: String,
    /// misspelling, grammar, style, typographical, uncategorized…
    pub issue_type: String,
    pub category: String,
    /// Found by LanguageTool's spell checker (rather than a grammar or style rule).
    pub spelling: bool,
}

/// Whether a LanguageTool rule is its spell checker (MORFOLOGIK_RULE_EN_GB,
/// GERMAN_SPELLER_RULE, HUNSPELL_RULE, FR_SPELLING_RULE…).
pub fn is_spelling_rule(rule: &str) -> bool {
    let rule = rule.to_ascii_uppercase();
    rule.contains("SPELL") || rule.contains("MORFOLOGIK")
}

#[derive(Deserialize)]
struct Reply {
    matches: Vec<Match>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    message: String,
    #[serde(default)]
    short_message: String,
    #[serde(default)]
    replacements: Vec<Replacement>,
    offset: usize,
    length: usize,
    rule: Rule,
}

#[derive(Deserialize)]
struct Replacement {
    value: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    id: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    issue_type: String,
    category: Option<Category>,
}

#[derive(Deserialize)]
struct Category {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrammarStatus {
    /// Java and LanguageTool are both downloaded.
    pub installed: bool,
    pub running: bool,
    pub starting: bool,
    pub port: Option<u16>,
    pub message: Option<String>,
    pub languages: &'static [&'static str],
}

struct Server {
    child: Child,
    port: u16,
}

/// The server, shared by the window's commands.
#[derive(Default)]
pub struct Grammar {
    /// The running (or starting) server: held here at once, so stopping always reaches it.
    server: std::sync::Mutex<Option<Server>>,
    /// One start at a time.
    starting: tokio::sync::Mutex<()>,
    state: std::sync::Mutex<(bool, Option<u16>, Option<String>)>,
}

/// The Java program and LanguageTool's server, when both are installed.
pub fn installed(models: &Path) -> Option<(PathBuf, PathBuf)> {
    let store = Store::new(models.to_path_buf());
    let java = models::find("java")?;
    let tool = models::find("languagetool")?;
    (store.is_installed(java) && store.is_installed(tool)).then(|| {
        (
            store.folder(java).join(JAVA_BINARY),
            store.folder(tool).join(LANGUAGETOOL_SERVER),
        )
    })
}

fn free_port() -> Result<u16, String> {
    // Port 8081 is LanguageTool's usual one; any free port does.
    for port in [8081u16, 8082, 8083] {
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return Ok(port);
        }
    }
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| format!("No free port for LanguageTool: {error}"))
}

fn client() -> Result<reqwest::Client, String> {
    models::install_crypto();
    reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(3))
        .timeout(CHECK_TIMEOUT)
        .build()
        .map_err(|error| error.to_string())
}

/// The last lines of the server's log, to explain a failed start.
fn log_tail(log: &Path) -> String {
    fs::read_to_string(log)
        .map(|text| {
            let lines: Vec<&str> = text
                .lines()
                .filter(|line| !line.trim().is_empty())
                .collect();
            lines[lines.len().saturating_sub(4)..].join(" | ")
        })
        .unwrap_or_default()
}

impl Grammar {
    pub fn status(&self, models: &Path) -> GrammarStatus {
        let (starting, port, message) = self.state.lock().expect("grammar state").clone();
        GrammarStatus {
            installed: installed(models).is_some(),
            running: port.is_some(),
            starting,
            port,
            message,
            languages: LANGUAGES,
        }
    }

    fn set_state(&self, starting: bool, port: Option<u16>, message: Option<String>) {
        *self.state.lock().expect("grammar state") = (starting, port, message);
    }

    /// The port of the server when its process is alive.
    fn alive(&self) -> Option<u16> {
        let mut server = self.server.lock().expect("grammar server");
        let running = server.as_mut()?;
        if matches!(running.child.try_wait(), Ok(None)) {
            Some(running.port)
        } else {
            *server = None;
            None
        }
    }

    /// The port of a running server, starting one when there is none.
    async fn ensure(&self, models: &Path) -> Result<u16, String> {
        let _one_at_a_time = self.starting.lock().await;
        if let Some(port) = self.alive() {
            if self.state.lock().expect("grammar state").1 == Some(port) {
                return Ok(port);
            }
            // A server that never answered: start afresh rather than leave it running.
            self.stop();
        }
        let (java, jar) = installed(models)
            .ok_or("LanguageTool is not installed: download it in Setup → Spelling and grammar.")?;
        self.set_state(true, None, None);
        let (child, port, log) = spawn(&java, &jar)?;
        *self.server.lock().expect("grammar server") = Some(Server { child, port });
        let deadline = Instant::now() + START_TIMEOUT;
        let client = client()?;
        loop {
            if self.alive().is_none() {
                let error = format!("LanguageTool stopped while starting. {}", log_tail(&log));
                self.set_state(false, None, Some(error.clone()));
                return Err(error);
            }
            let ready = client
                .get(format!("http://127.0.0.1:{port}/v2/languages"))
                .timeout(Duration::from_secs(2))
                .send()
                .await
                .is_ok_and(|response| response.status().is_success());
            if ready {
                self.set_state(false, Some(port), None);
                return Ok(port);
            }
            if Instant::now() > deadline {
                self.stop();
                let error = format!("LanguageTool did not start in time. {}", log_tail(&log));
                self.set_state(false, None, Some(error.clone()));
                return Err(error);
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    /// Checks `text` in LanguageTool's language `language` (such as "en-GB").
    pub async fn check(
        &self,
        models: &Path,
        language: &str,
        text: &str,
    ) -> Result<Vec<GrammarIssue>, String> {
        if text.len() > MAX_TEXT {
            return Err("The text is too long for one grammar check (300 KB at most).".into());
        }
        let port = self.ensure(models).await?;
        let response = client()?
            .post(format!("http://127.0.0.1:{port}/v2/check"))
            .form(&[("text", text), ("language", language), ("level", "default")])
            .send()
            .await
            .map_err(|error| format!("LanguageTool did not answer: {error}"))?;
        let status = response.status();
        let body = response.text().await.map_err(|error| error.to_string())?;
        if !status.is_success() {
            let detail: String = body.chars().take(300).collect();
            return Err(format!("LanguageTool answered {status}: {detail}"));
        }
        let reply: Reply = serde_json::from_str(&body)
            .map_err(|error| format!("LanguageTool's answer was not understood: {error}"))?;
        Ok(reply
            .matches
            .into_iter()
            .map(|m| GrammarIssue {
                start: m.offset,
                end: m.offset + m.length,
                message: m.message,
                short_message: m.short_message,
                replacements: m
                    .replacements
                    .into_iter()
                    .take(MAX_REPLACEMENTS)
                    .map(|r| r.value)
                    .collect(),
                spelling: is_spelling_rule(&m.rule.id),
                rule: m.rule.id,
                rule_description: m.rule.description,
                issue_type: m.rule.issue_type,
                category: m.rule.category.map(|c| c.name).unwrap_or_default(),
            })
            .collect())
    }

    /// Stops the server (it starts again on the next check).
    pub fn stop(&self) {
        if let Some(mut running) = self.server.lock().expect("grammar server").take() {
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
        self.set_state(false, None, None);
    }
}

/// Starts LanguageTool's HTTP server on a free port of 127.0.0.1; returns its log file too.
fn spawn(java: &Path, jar: &Path) -> Result<(Child, u16, PathBuf), String> {
    let port = free_port()?;
    let folder = jar.parent().unwrap_or(Path::new("."));
    // The log goes next to LanguageTool, or to the temporary folder if that is read-only.
    let mut log_path = folder.join("server.log");
    let log = match fs::File::create(&log_path) {
        Ok(file) => file,
        Err(_) => {
            log_path = std::env::temp_dir().join("universal-transliterator-languagetool.log");
            fs::File::create(&log_path)
                .map_err(|error| format!("Cannot write {}: {error}", log_path.display()))?
        }
    };
    let mut command = Command::new(java);
    command
        .args([
            "-Xms128m",
            "-Xmx1g",
            "-XX:+UseSerialGC",
            "-Djava.awt.headless=true",
        ])
        .args(["-Dfile.encoding=UTF-8", "-cp"])
        .arg(jar)
        .args([
            "org.languagetool.server.HTTPServer",
            "--port",
            &port.to_string(),
        ])
        .current_dir(folder)
        // Options meant for other Java programs are not passed on, nor the libraries an
        // AppImage points its own programs to (Java brings its own).
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("_JAVA_OPTIONS")
        .env_remove("JDK_JAVA_OPTIONS")
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("LD_PRELOAD")
        .stdin(Stdio::null())
        .stdout(Stdio::from(
            log.try_clone().map_err(|error| error.to_string())?,
        ))
        .stderr(Stdio::from(log));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window.
        command.creation_flags(0x0800_0000);
    }
    let child = command
        .spawn()
        .map_err(|error| format!("Could not start Java ({}): {error}", java.display()))?;
    Ok((child, port, log_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_map_to_languagetool_codes() {
        assert_eq!(lt_language("en", "en-GB"), Some("en-GB"));
        assert_eq!(lt_language("en", "en-US"), Some("en-US"));
        assert_eq!(lt_language("ta", "en-GB"), Some("ta-IN"));
        assert_eq!(lt_language("hi", "en-GB"), None);
        for code in LANGUAGES {
            assert!(lt_language(code, "en-GB").is_some(), "{code}");
        }
    }

    #[test]
    fn matches_become_issues() {
        let body = r#"{"matches":[{"message":"Possible spelling mistake found.","shortMessage":"Spelling mistake","replacements":[{"value":"exhibit"}],"offset":30,"length":6,"rule":{"id":"MORFOLOGIK_RULE_EN_GB","description":"Possible spelling mistake","issueType":"misspelling","category":{"id":"TYPOS","name":"Possible Typo"}}}]}"#;
        let reply: Reply = serde_json::from_str(body).unwrap();
        assert_eq!(reply.matches.len(), 1);
        assert_eq!(reply.matches[0].offset, 30);
        assert_eq!(
            reply.matches[0].rule.category.as_ref().unwrap().name,
            "Possible Typo"
        );
    }

    #[test]
    fn nothing_is_installed_in_an_empty_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(installed(dir.path()).is_none());
        let status = Grammar::default().status(dir.path());
        assert!(!status.installed && !status.running);
    }
}
