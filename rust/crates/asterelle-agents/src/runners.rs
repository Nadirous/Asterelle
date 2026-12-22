//! Lancement des agents : portage de `natif/os/native/runners.mjs` (branche `codex/asterelle-os`).
//!
//! Un dossier temporaire vide par consultation. Le texte approuvé passe par l’entrée standard,
//! jamais en argument, et aucun shell n’est utilisé. Claude Code tourne sans outils, en un tour,
//! avec un budget ; Codex en lecture seule, éphémère, sans configuration utilisateur.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::Value;

pub const MAX_OUTPUT: usize = 48_000;
pub const MAX_STREAM: usize = 2 * 1024 * 1024;
pub const CONNECTION_ERROR: &str = "Connecte ton compte dans le logiciel de l’agent, puis réessaie";
pub const LIMIT: &str = "Le fournisseur indique que la limite d’utilisation a été atteinte";
pub const GENERIC: &str = "L’agent n’a pas pu terminer. Vérifie sa connexion et sa version";
pub const UPDATE: &str = "Mets à jour le client de l’agent. Cette version ne prend pas en charge les options requises";
pub const NETWORK: &str = "Connexion interrompue. Vérifie ton réseau puis réessaie";

static AUTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)authentication|401\b|unauth|log(ged)?[ -]?in|api[_ ]key|sign[ -]?in").unwrap());
static QUOTA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)too many requests|quota|rate[_ -]?limit|429\b").unwrap());
static OPTIONS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)unknown (argument|option)|unexpected argument|unrecognized|invalid value").unwrap());
static NET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)fetch failed|ECONN|ENOTFOUND|network|timed? out").unwrap());

/// `reason` : un message en français, sans jamais recopier le texte technique (jetons compris).
pub fn reason(value: &str) -> &'static str {
    if AUTH.is_match(value) {
        CONNECTION_ERROR
    } else if QUOTA.is_match(value) {
        LIMIT
    } else if OPTIONS.is_match(value) {
        UPDATE
    } else if NET.is_match(value) {
        NETWORK
    } else {
        GENERIC
    }
}

/// Arrêt demandé ou délai dépassé ; consulté par les lanceurs pendant leur travail.
#[derive(Debug)]
pub struct Cancel {
    stopped: AtomicBool,
    deadline: Instant,
}

impl Cancel {
    pub fn new(limit: Duration) -> Self {
        Self { stopped: AtomicBool::new(false), deadline: Instant::now() + limit }
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }

    pub fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }

    pub fn aborted(&self) -> bool {
        self.stopped.load(Ordering::SeqCst) || self.expired()
    }
}

/// Ce que reçoit un lanceur.
pub struct RunRequest<'a> {
    pub file: &'a Path,
    pub request: &'a str,
    pub dir: &'a Path,
    pub cancel: &'a Cancel,
    pub notify: &'a (dyn Fn(&str) + Sync),
    pub model: Option<&'a str>,
    pub budget: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub text: String,
    pub cost: Option<f64>,
    pub tokens: Option<u64>,
}

/// `isolated` : un dossier vide, effacé après usage même en cas d’erreur.
pub fn isolated<R>(work: impl FnOnce(&Path) -> Result<R, String>) -> Result<R, String> {
    let dir = tempfile::Builder::new().prefix("asterelle-consultation-").tempdir().map_err(|_| GENERIC.to_owned())?;
    let result = work(dir.path());
    let _ = dir.close();
    result
}

pub const CODEX_ARGS: [&str; 26] = [
    "exec",
    "--json",
    "--ephemeral",
    "--ignore-user-config",
    "--sandbox",
    "read-only",
    "--skip-git-repo-check",
    "--color",
    "never",
    "-c",
    "features.shell_tool=false",
    "-c",
    "features.unified_exec=false",
    "-c",
    "features.shell_snapshot=false",
    "-c",
    "features.multi_agent=false",
    "-c",
    "features.plugins=false",
    "-c",
    "features.enable_mcp_apps=false",
    "-c",
    "web_search=\"disabled\"",
    "-c",
    "project_doc_max_bytes=0",
    "-",
];

/// Arguments de Claude Code : sans outils, sans réglages ni MCP, un tour, budget plafonné, rien d’enregistré.
pub fn claude_args(model: Option<&str>, budget: f64) -> Vec<String> {
    let mut args: Vec<String> = [
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        "--tools",
        "",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--permission-mode",
        "dontAsk",
        "--max-turns",
        "1",
        "--no-session-persistence",
        "--max-budget-usd",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    args.push(format!("{budget}"));
    if let Some(m) = model {
        args.push("--model".into());
        args.push(m.into());
    }
    args
}

fn command(file: &Path, dir: &Path) -> Command {
    let mut c = Command::new(file);
    c.current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW, comme `windowsHide` de la 0.8.3.
        c.creation_flags(0x0800_0000);
    }
    c
}

enum Line {
    Text(String),
    TooLong,
    End,
}

/// Lance le processus, écrit la demande sur son entrée et lit sa sortie ligne à ligne.
/// `on_line` renvoie `Err(message)` pour couper le processus.
fn drive(mut child: Child, request: &str, cancel: &Cancel, mut on_line: impl FnMut(&str) -> Result<(), String>) -> Result<(bool, String), String> {
    let mut stdin = child.stdin.take().ok_or(GENERIC)?;
    let request = request.to_owned();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(request.as_bytes());
    });
    let stdout = child.stdout.take().ok_or(GENERIC)?;
    let mut stderr = child.stderr.take().ok_or(GENERIC)?;
    let errors = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        let s = String::from_utf8_lossy(&buf).into_owned();
        let cut = s.len().saturating_sub(4000);
        s[s.ceil_char_boundary(cut)..].to_owned()
    });
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut total = 0usize;
        loop {
            // En octets : un texte illisible ne coupe pas la réponse.
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => {
                    let _ = tx.send(Line::End);
                    break;
                }
                Ok(n) => {
                    total += n;
                    if total > MAX_STREAM {
                        let _ = tx.send(Line::TooLong);
                        break;
                    }
                    if tx.send(Line::Text(String::from_utf8_lossy(&line).into_owned())).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let mut problem: Option<String> = None;
    loop {
        if cancel.aborted() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Consultation arrêtée".into());
        }
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Line::Text(line)) => {
                if problem.is_none()
                    && let Err(e) = on_line(line.trim_end())
                {
                    problem = Some(e);
                    let _ = child.kill();
                }
            }
            Ok(Line::TooLong) => {
                problem.get_or_insert_with(|| "Le flux de réponse est trop long".into());
                let _ = child.kill();
            }
            Ok(Line::End) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    let status = child.wait().map_err(|_| GENERIC.to_owned())?;
    let _ = writer.join();
    let stderr = errors.join().unwrap_or_default();
    match problem {
        Some(p) => Err(p),
        None => Ok((status.success(), stderr)),
    }
}

/// `runCodex` : une ligne JSON à la fois ; les sorties techniques ne sont jamais transmises.
pub fn run_codex(req: &RunRequest) -> Result<Answer, String> {
    if req.cancel.aborted() {
        return Err("Consultation arrêtée".into());
    }
    let child = command(req.file, req.dir).args(CODEX_ARGS).spawn().map_err(|e| reason(&e.to_string()).to_owned())?;
    let (mut answer, mut completed, mut usage, mut failure, mut last_error) = (String::new(), false, None, None::<String>, String::new());
    let (ok, stderr) = drive(child, req.request, req.cancel, |line| {
        let Ok(event) = serde_json::from_str::<Value>(line) else { return Ok(()) };
        let kind = event["type"].as_str().unwrap_or("");
        let item = &event["item"];
        match kind {
            "turn.started" => (req.notify)("thinking"),
            "item.started" if item["type"] == "command_execution" => return Err("Une commande a été refusée pendant la consultation".into()),
            "item.completed" if item["type"] == "agent_message" => {
                if let Some(text) = item["text"].as_str() {
                    answer = text.to_owned();
                    if answer.encode_utf16().count() > MAX_OUTPUT {
                        return Err("La réponse dépasse la limite de lecture".into());
                    }
                }
            }
            "turn.completed" => {
                completed = true;
                usage = event["usage"]["output_tokens"].as_u64();
            }
            "turn.failed" => failure = Some(reason(&event["error"].to_string()).to_owned()),
            "error" => last_error = event["message"].as_str().unwrap_or("").to_owned(),
            _ => {}
        }
        Ok(())
    })?;
    if let Some(f) = failure {
        return Err(f);
    }
    if !ok || !completed || answer.trim().is_empty() {
        return Err(reason(if last_error.is_empty() { &stderr } else { &last_error }).to_owned());
    }
    Ok(Answer { text: answer, cost: None, tokens: usage })
}

/// `runClaude` : Claude Code en mode `-p`, sortie `stream-json`, sans outils et en un tour.
pub fn run_claude(req: &RunRequest) -> Result<Answer, String> {
    if req.cancel.aborted() {
        return Err("Consultation arrêtée".into());
    }
    let child = command(req.file, req.dir)
        .args(claude_args(req.model, req.budget))
        .env("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1")
        .spawn()
        .map_err(|e| reason(&e.to_string()).to_owned())?;
    let (mut result, mut last_text, mut cost, mut done) = (String::new(), String::new(), None, false);
    let (_, stderr) = drive(child, req.request, req.cancel, |line| {
        let Ok(msg) = serde_json::from_str::<Value>(line) else { return Ok(()) };
        match msg["type"].as_str().unwrap_or("") {
            "system" if msg["subtype"] == "init" => (req.notify)("thinking"),
            "assistant" => {
                let blocks = msg["message"]["content"].as_array().cloned().unwrap_or_default();
                if blocks.iter().any(|b| b["type"] == "tool_use") {
                    return Err("Une demande d’outil a été refusée".into());
                }
                last_text = blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n\n");
            }
            "result" => {
                if msg["subtype"] == "error_max_budget_usd" {
                    return Err("Budget estimé de Claude Code atteint".into());
                }
                if msg["is_error"] == true || msg["subtype"] != "success" {
                    let detail = msg["result"].as_str().map(str::to_owned).unwrap_or_else(|| msg["errors"].to_string());
                    return Err(reason(&detail).to_owned());
                }
                cost = msg["total_cost_usd"].as_f64();
                result = msg["result"].as_str().filter(|s| !s.is_empty()).map(str::to_owned).unwrap_or_else(|| last_text.clone());
                done = true;
            }
            _ => {}
        }
        Ok(())
    })?;
    if !done || result.trim().is_empty() || result.encode_utf16().count() > MAX_OUTPUT {
        return Err(if done || stderr.is_empty() { "Pas de réponse exploitable de Claude Code".into() } else { reason(&stderr).to_owned() });
    }
    Ok(Answer { text: result, cost, tokens: None })
}

/// Emplacements où chercher un exécutable installé par l’utilisateur, comme `candidates()`.
pub fn candidates(name: &str, path_var: Option<&str>, home: Option<&Path>) -> Vec<PathBuf> {
    let win = cfg!(windows);
    let exe = if win { format!("{name}.exe") } else { name.to_owned() };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(h) = home {
        dirs.push(h.join(".local").join("bin"));
    }
    if let Some(p) = path_var {
        dirs.extend(std::env::split_paths(p).filter(|d| d.is_absolute()));
    }
    if win {
        for (var, tail) in [("APPDATA", &["npm"][..]), ("LOCALAPPDATA", &["Microsoft", "WinGet", "Links"][..])] {
            if let Some(base) = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()) {
                dirs.push(tail.iter().fold(base, |p, t| p.join(t)));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut list = Vec::new();
    for dir in dirs {
        if !seen.insert(dir.clone()) {
            continue;
        }
        list.push(dir.join(&exe));
        if win && name == "codex" {
            let (triple, pkg) = if cfg!(target_arch = "aarch64") {
                ("aarch64-pc-windows-msvc", "codex-win32-arm64")
            } else {
                ("x86_64-pc-windows-msvc", "codex-win32-x64")
            };
            let modules = dir.join("node_modules").join("@openai");
            for root in [modules.join("codex").join("node_modules").join("@openai").join(pkg), modules.join(pkg), modules.join("codex")] {
                list.push(root.join("vendor").join(triple).join("codex").join("codex.exe"));
            }
        }
    }
    list
}

/// Premier exécutable trouvé, jamais à l’intérieur du coffre.
pub fn find(name: &str, blocked_root: Option<&Path>) -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let path = std::env::var("PATH").ok();
    let blocked = blocked_root.and_then(dunce_canonical);
    candidates(name, path.as_deref(), home.as_deref()).into_iter().find_map(|c| {
        let real = dunce_canonical(&c)?;
        if blocked.as_ref().is_some_and(|b| real.starts_with(b)) || !real.is_file() {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if real.metadata().ok()?.permissions().mode() & 0o111 == 0 {
                return None;
            }
        }
        Some(real)
    })
}

fn dunce_canonical(p: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(p).ok()?;
    #[cfg(windows)]
    {
        let s = real.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\")
            && !rest.starts_with("UNC\\")
        {
            return Some(PathBuf::from(rest));
        }
    }
    Some(real)
}

/// `codexLogin` : compte Codex connecté (`codex login status`, 8 secondes au plus).
pub fn codex_logged_in(file: &Path) -> bool {
    let Ok(mut child) = Command::new(file).args(["login", "status"]).current_dir(std::env::temp_dir()).stdout(Stdio::null()).stderr(Stdio::null()).stdin(Stdio::null()).spawn() else {
        return false;
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed() < Duration::from_secs(8) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Faux agent : enregistre ses arguments et son entrée, puis écrit les lignes données.
    fn fake(dir: &Path, name: &str, lines: &[&str], code: i32) -> PathBuf {
        let out: String = lines.iter().map(|l| format!("printf '%s\\n' '{}'\n", l.replace('\'', "'\\''"))).collect();
        let script = format!(
            "#!/bin/sh\nfor a in \"$@\"; do printf '[%s]\\n' \"$a\"; done > \"{d}/{name}.args\"\ncat > \"{d}/{name}.stdin\"\npwd > \"{d}/{name}.cwd\"\n{out}exit {code}\n",
            d = dir.display()
        );
        let file = dir.join(name);
        std::fs::write(&file, script).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    fn run(runner: fn(&RunRequest) -> Result<Answer, String>, file: &Path, work: &Path) -> Result<Answer, String> {
        let cancel = Cancel::new(Duration::from_secs(10));
        let notify = |_: &str| {};
        runner(&RunRequest { file, request: "extrait privé", dir: work, cancel: &cancel, notify: &notify, model: Some("haiku"), budget: 0.25 })
    }

    #[test]
    fn codex_reads_one_json_line_at_a_time_without_technical_output() {
        let bin = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let file = fake(
            bin.path(),
            "codex",
            &[
                "banner",
                r#"{"type":"item.completed","item":{"type":"reasoning","text":"caché"}}"#,
                r#"{"type":"item.completed","item":{"type":"agent_message","text":"réponse"}}"#,
                r#"{"type":"turn.completed","usage":{"output_tokens":43}}"#,
            ],
            0,
        );
        assert_eq!(run(run_codex, &file, work.path()), Ok(Answer { text: "réponse".into(), cost: None, tokens: Some(43) }));
        let args = std::fs::read_to_string(bin.path().join("codex.args")).unwrap();
        assert!(args.contains("[--ephemeral]") && args.contains("[read-only]") && !args.contains("extrait privé"));
        assert_eq!(std::fs::read_to_string(bin.path().join("codex.stdin")).unwrap(), "extrait privé");
        assert_eq!(std::fs::read_to_string(bin.path().join("codex.cwd")).unwrap().trim(), work.path().canonicalize().unwrap().to_str().unwrap());

        let failed = fake(bin.path(), "codex-401", &[r#"{"type":"turn.failed","error":{"message":"401 SECRET"}}"#], 1);
        let err = run(run_codex, &failed, work.path()).unwrap_err();
        assert!(err.starts_with("Connecte") && !err.contains("SECRET"));
        let unfinished = fake(bin.path(), "codex-court", &[r#"{"type":"item.completed","item":{"type":"agent_message","text":"interrompue"}}"#], 0);
        assert!(run(run_codex, &unfinished, work.path()).is_err());
        let command = fake(bin.path(), "codex-cmd", &[r#"{"type":"item.started","item":{"type":"command_execution"}}"#], 0);
        assert_eq!(run(run_codex, &command, work.path()).unwrap_err(), "Une commande a été refusée pendant la consultation");
        assert!(!reason("Bearer TOKEN-SECRET").contains("TOKEN"));
    }

    #[test]
    fn claude_runs_without_tools_in_one_turn_with_the_chosen_budget() {
        let bin = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let file = fake(
            bin.path(),
            "claude",
            &[
                r#"{"type":"system","subtype":"init"}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Texte"}]}}"#,
                r#"{"type":"result","subtype":"success","is_error":false,"result":"Texte","total_cost_usd":0.01}"#,
            ],
            0,
        );
        assert_eq!(run(run_claude, &file, work.path()), Ok(Answer { text: "Texte".into(), cost: Some(0.01), tokens: None }));
        let args = std::fs::read_to_string(bin.path().join("claude.args")).unwrap();
        for expected in ["[-p]", "[--tools]\n[]\n", "[--setting-sources]\n[]\n", "[--strict-mcp-config]", "[--permission-mode]\n[dontAsk]", "[--max-turns]\n[1]", "[--max-budget-usd]\n[0.25]", "[--no-session-persistence]", "[--model]\n[haiku]"] {
            assert!(args.contains(expected), "{expected} absent de\n{args}");
        }
        assert!(!args.contains("extrait privé"));
        assert_eq!(std::fs::read_to_string(bin.path().join("claude.stdin")).unwrap(), "extrait privé");

        let budget = fake(bin.path(), "claude-budget", &[r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true}"#], 1);
        assert!(run(run_claude, &budget, work.path()).unwrap_err().starts_with("Budget"));
        let tool = fake(bin.path(), "claude-outil", &[r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash"}]}}"#], 0);
        assert_eq!(run(run_claude, &tool, work.path()).unwrap_err(), "Une demande d’outil a été refusée");
    }

    /// Une ligne illisible avant la réponse ne fait pas perdre la réponse.
    #[test]
    fn unreadable_bytes_before_the_answer_do_not_lose_it() {
        let (bin, work) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let file = fake(
            bin.path(),
            "codex",
            &[r#"{"type":"item.completed","item":{"type":"agent_message","text":"réponse"}}"#, r#"{"type":"turn.completed","usage":{"output_tokens":4}}"#],
            0,
        );
        let script = std::fs::read_to_string(&file).unwrap().replacen("printf '%s\\n' '{", "printf '\\377\\376\\n'\nprintf '%s\\n' '{", 1);
        assert!(script.contains("377"));
        std::fs::write(&file, script).unwrap();
        assert_eq!(run(run_codex, &file, work.path()), Ok(Answer { text: "réponse".into(), cost: None, tokens: Some(4) }));
    }

    #[test]
    fn a_stopped_consultation_kills_the_process() {
        let bin = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let file = bin.path().join("lent");
        std::fs::write(&file, "#!/bin/sh\ncat > /dev/null\nsleep 30\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cancel = Cancel::new(Duration::from_millis(200));
        let notify = |_: &str| {};
        let start = Instant::now();
        let r = run_codex(&RunRequest { file: &file, request: "x", dir: work.path(), cancel: &cancel, notify: &notify, model: None, budget: 0.25 });
        assert!(r.is_err());
        assert!(start.elapsed() < Duration::from_secs(5), "le processus doit être coupé au délai");
    }

    #[test]
    fn isolated_folder_is_empty_and_removed_even_on_error() {
        let mut seen = PathBuf::new();
        let r: Result<(), String> = isolated(|dir| {
            seen = dir.to_owned();
            assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
            std::fs::write(dir.join("trace"), "exemple").unwrap();
            Err("fin".into())
        });
        assert!(r.is_err());
        assert!(!seen.exists());
    }

    #[test]
    fn executables_inside_the_vault_are_never_used() {
        let vault = tempfile::tempdir().unwrap();
        let bin = vault.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        fake(&bin, "codex", &[], 0);
        let list = candidates("codex", Some(bin.to_str().unwrap()), None);
        assert_eq!(list, [bin.join("codex")]);
        // Trouvé dans PATH mais refusé s’il est dans le coffre ouvert.
        let saved = std::env::var_os("PATH");
        // SAFETY : test isolé, seule lecture de PATH dans ce module.
        unsafe { std::env::set_var("PATH", &bin) };
        let outside = find("codex", None);
        let inside = find("codex", Some(vault.path()));
        match saved {
            // SAFETY : rétablit la valeur d’origine.
            Some(p) => unsafe { std::env::set_var("PATH", p) },
            None => unsafe { std::env::remove_var("PATH") },
        }
        assert!(outside.is_some());
        assert_eq!(inside, None);
    }
}
