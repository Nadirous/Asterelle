//! Missions Coworking : portage de `desktop/claude-desk.mjs` et `claude-options.mjs` (0.8.2).
//!
//! La 0.8.2 passait par le SDK Node de Claude Code. Ici, Asterelle parle directement au
//! client `claude` installé, avec le même protocole que le SDK : messages JSON par lignes
//! sur l’entrée et la sortie standard, et chaque outil demandé (`can_use_tool`) attend
//! ta décision dans Asterelle. Une session garde son processus d’un message à l’autre.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, mpsc};
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{Value, json};

const LIMIT: usize = 48_000;
const MAX_LINES: usize = 48;
const MAX_REQUESTS: usize = 12;
const MAX_DETAILS: usize = 120_000;
const MAX_PROMPT: usize = 12_000;
/// Délai avant de fermer un client qui ne répond plus à l’interruption.
pub const STOP_GRACE: Duration = Duration::from_secs(5);

pub const DENIED: &str = "Autorisation refusée dans Asterelle.";
pub const NO_FOLDER: &str = "Choisis d’abord le dossier du projet.";
pub const BUSY: &str = "Attends la réponse de Claude Code ou interromps la mission.";
pub const BAD_PROMPT: &str = "Écris une consigne de 12 000 caractères maximum.";
pub const BAD_BUDGET: &str = "Choisis un budget entre 0,05 et 10 USD pour la session.";
pub const CHANGE_FOLDER: &str = "Interromps la mission avant de changer de dossier.";
pub const NOT_A_FOLDER: &str = "Choisis le dossier de ton projet.";
pub const NOT_INSTALLED: &str = "Claude Code est introuvable. Installe-le puis connecte ton compte.";

/// Profils de `claude-options.mjs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Eco,
    Balanced,
}

impl Profile {
    pub fn model(self) -> &'static str {
        match self {
            Profile::Eco => "haiku",
            Profile::Balanced => "sonnet",
        }
    }

    pub fn max_turns(self) -> u32 {
        match self {
            Profile::Eco => 8,
            Profile::Balanced => 16,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Profile::Eco => "Éco · Haiku",
            Profile::Balanced => "Équilibré · Sonnet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Options {
    pub profile: Profile,
    pub budget: f64,
    /// Autorise les sous-agents (`Agent`, `Task`, `TeamCreate`).
    pub team: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { profile: Profile::Eco, budget: 0.25, team: false }
    }
}

impl Options {
    pub fn valid(&self) -> bool {
        self.budget.is_finite() && (0.05..=10.0).contains(&self.budget)
    }
}

/// Clés du stockage local de la 0.8.2 (`O.write`).
pub const OPTIONS_KEY: &str = "claude-options";
pub const INBOX_KEY: &str = "claude-inbox";
pub const INBOX_MAX: usize = 40;
pub const DEMAND_MAX: usize = 11_900;
pub const DEFAULT_AGENT: &str = "Claude Code";
pub const DEMAND_TOO_LONG: &str = "Écris une consigne de 11 900 caractères maximum.";
pub const INBOX_FULL: &str = "La boîte contient déjà 40 demandes. Retire celles qui ne sont plus utiles.";
pub const DEMAND_FOLDER: &str = "Choisis le dossier de cette demande avant de la relire.";
pub const DEMAND_SEND_FOLDER: &str = "Choisis le dossier prévu pour cette demande.";
pub const DEMAND_SAVED: &str = "Demande gardée en préparation.";

/// Étape d’une demande préparée : en préparation, à confirmer, envoyée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Draft,
    Confirm,
    Sent,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Stage::Draft => "En préparation",
            Stage::Confirm => "À confirmer",
            Stage::Sent => "Envoyées",
        }
    }
}

/// Demande gardée avant l’envoi, pour un agent (format de `claude-inbox`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Demand {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub agent: String,
    pub stage: Stage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

/// Boîte « Demandes par agent » de la 0.8.2.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inbox {
    pub items: Vec<Demand>,
    /// Demande relue, envoyée au prochain message.
    pub current: Option<String>,
}

impl Inbox {
    /// Reprend le stockage : demandes valides seulement, les 40 dernières.
    pub fn load(stored: Option<Value>) -> Self {
        let items: Vec<Demand> = stored
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| serde_json::from_value::<Demand>(v).ok())
            .filter(|d| d.text.chars().count() <= DEMAND_MAX)
            .collect();
        let skip = items.len().saturating_sub(INBOX_MAX);
        Self { items: items.into_iter().skip(skip).collect(), current: None }
    }

    pub fn keep(&mut self, text: &str, agent: &str, folder: Option<&Path>) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > DEMAND_MAX {
            return Err(DEMAND_TOO_LONG.into());
        }
        if self.items.len() >= INBOX_MAX {
            return Err(INBOX_FULL.into());
        }
        let agent = agent.trim();
        let agent: String = if agent.is_empty() { DEFAULT_AGENT.into() } else { agent.chars().take(60).collect() };
        self.items.push(Demand { id: session_id(), text: text.into(), agent, stage: Stage::Draft, folder: folder.map(|f| f.to_string_lossy().into_owned()) });
        self.current = None;
        Ok(())
    }

    /// « Relire cette demande » : le texte revient dans le champ, la demande passe à confirmer.
    pub fn review(&mut self, id: &str, folder: Option<&Path>) -> Result<String, String> {
        let folder = folder.map(|f| f.to_string_lossy().into_owned());
        let d = self.items.iter_mut().find(|d| d.id == id).ok_or(DEMAND_FOLDER)?;
        if d.folder.is_some() && folder.is_some() && d.folder != folder {
            return Err(DEMAND_FOLDER.into());
        }
        d.stage = Stage::Confirm;
        self.current = Some(d.id.clone());
        Ok(d.text.clone())
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|d| d.id != id);
        if self.current.as_deref() == Some(id) {
            self.current = None;
        }
    }

    fn confirmed(&self) -> Option<&Demand> {
        self.items.iter().find(|d| Some(&d.id) == self.current.as_ref() && d.stage == Stage::Confirm)
    }

    /// Message envoyé pour ce texte : préfixé de l’agent demandé s’il n’est pas Claude Code.
    pub fn message(&self, text: &str, folder: Option<&Path>) -> Result<String, String> {
        let Some(d) = self.confirmed() else {
            return Ok(text.into());
        };
        if d.folder.is_some() && d.folder != folder.map(|f| f.to_string_lossy().into_owned()) {
            return Err(DEMAND_SEND_FOLDER.into());
        }
        Ok(if d.agent != DEFAULT_AGENT && !d.agent.is_empty() { format!("Agent demandé · {}\n\n{text}", d.agent) } else { text.into() })
    }

    /// Après l’envoi : la demande relue passe dans « Envoyées ».
    pub fn sent(&mut self, text: &str, folder: Option<&Path>) {
        let Some(id) = self.confirmed().map(|d| d.id.clone()) else {
            return;
        };
        if let Some(d) = self.items.iter_mut().find(|d| d.id == id) {
            d.text = text.into();
            d.stage = Stage::Sent;
            d.folder = folder.map(|f| f.to_string_lossy().into_owned());
        }
        self.current = None;
    }
}

/// Arguments donnés au client, ceux que le SDK de la 0.8.2 passait.
/// Réglages et serveurs MCP de l’utilisateur ignorés : chaque outil passe par Asterelle.
pub fn args(session: &str, options: &Options) -> Vec<String> {
    let mut args: Vec<String> = [
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        "--input-format",
        "stream-json",
        "--permission-prompt-tool=stdio",
        "--permission-mode",
        "default",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--include-partial-messages",
        "--no-session-persistence",
    ]
    .map(String::from)
    .to_vec();
    args.extend(["--model".into(), options.profile.model().into()]);
    args.extend(["--max-turns".into(), options.profile.max_turns().to_string()]);
    args.extend(["--max-budget-usd".into(), format!("{}", options.budget)]);
    args.extend(["--session-id".into(), session.into()]);
    if !options.team {
        args.extend(["--disallowedTools".into(), "Agent,Task,TeamCreate".into()]);
    }
    args
}

static AUTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)API[_ ]key|not logged in|authentication|oauth|unauthenticated|401|invalid bearer").unwrap());
static QUOTA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)rate[_ -]limit|quota|too many requests|\b429\b").unwrap());
static NET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)connection|network|ECONN|ENOTFOUND|fetch|timed? out").unwrap());

/// `outputError` : message français, jamais le texte technique.
pub fn output_error(problem: &str) -> &'static str {
    if AUTH.is_match(problem) {
        "Connecte ton compte depuis le panneau Claude Code, puis renvoie ta consigne."
    } else if QUOTA.is_match(problem) {
        "Claude Code indique que la limite d’utilisation est atteinte."
    } else if NET.is_match(problem) {
        "Claude Code ne répond pas. Vérifie la connexion et réessaie."
    } else {
        "Claude Code a interrompu la session. Vérifie qu’il fonctionne dans ton terminal, puis réessaie."
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    Starting,
    Working,
    Stopping,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    /// Outil lancé par Claude Code, pour suivre la mission.
    Tool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: u64,
    pub role: Role,
    pub text: String,
}

/// Outil qui attend ta décision.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: String,
    pub tool: String,
    pub description: String,
    pub details: String,
    input: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub revision: u64,
    pub folder: Option<PathBuf>,
    pub state: State,
    pub error: String,
    pub cost: Option<f64>,
    pub options: Option<Options>,
    pub lines: Vec<Line>,
    pub requests: Vec<Request>,
}

/// Lien avec un client : écrire une ligne, l’arrêter.
pub trait Link: Send {
    fn write(&mut self, line: &str) -> std::io::Result<()>;
    fn kill(&mut self);
}

/// Client lancé : renvoie le lien et les lignes reçues (fermées à la fin du processus).
pub type Launch = Arc<dyn Fn(&Path, &[String]) -> Result<(Box<dyn Link>, mpsc::Receiver<String>), String> + Send + Sync>;

struct ProcessLink {
    stdin: ChildStdin,
    child: Child,
}

impl Link for ProcessLink {
    fn write(&mut self, line: &str) -> std::io::Result<()> {
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.write_all(b"\n")?;
        self.stdin.flush()
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Lance le vrai client `claude` dans le dossier du projet.
pub fn process(executable: PathBuf) -> Launch {
    Arc::new(move |folder, args| {
        let mut c = Command::new(&executable);
        c.args(args).current_dir(folder).env("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        let mut child = c.spawn().map_err(|_| NOT_INSTALLED.to_owned())?;
        let stdin = child.stdin.take().ok_or(NOT_INSTALLED)?;
        let stdout = child.stdout.take().ok_or(NOT_INSTALLED)?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = Vec::new();
            loop {
                line.clear();
                // Lignes de 2 Mo au plus : au-delà, la ligne est ignorée. Lues en octets : un texte illisible ne coupe pas la mission.
                match reader.by_ref().take(2 * 1024 * 1024).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => return,
                    Ok(_) => {
                        if tx.send(String::from_utf8_lossy(&line).trim_end().to_owned()).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        Ok((Box::new(ProcessLink { stdin, child }) as Box<dyn Link>, rx))
    })
}

struct Run {
    session: String,
    options: Options,
    link: Box<dyn Link>,
    draft: Option<u64>,
    replied: bool,
    stop_at: Option<Instant>,
}

struct Inner {
    revision: u64,
    folder: Option<PathBuf>,
    state: State,
    error: String,
    cost: Option<f64>,
    lines: VecDeque<Line>,
    requests: Vec<Request>,
    run: Option<Run>,
    next_line: u64,
    /// Numéro de la session en cours : un lecteur d’une ancienne session ne touche plus à rien.
    generation: u64,
}

/// Bureau des missions : un dossier, une session à la fois.
#[derive(Clone)]
pub struct Desk {
    inner: Arc<Mutex<Inner>>,
    launch: Launch,
}

fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{prefix}{:x}{:x}", nanos, N.fetch_add(1, Ordering::Relaxed))
}

/// Identifiant de session au format UUID v4 exigé par `--session-id`.
fn session_id() -> String {
    let mut bytes = [0u8; 16];
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()) ^ (std::process::id() as u128) << 64;
    let mut x = seed | 1;
    for b in &mut bytes {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = x as u8;
    }
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = f.read_exact(&mut bytes);
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let h: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

fn clip(text: &str) -> String {
    if text.len() <= LIMIT {
        return text.to_owned();
    }
    let mut end = LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

fn deny_line(id: &str, message: &str) -> String {
    json!({"type": "control_response", "response": {"subtype": "success", "request_id": id, "response": {"behavior": "deny", "message": message}}}).to_string()
}

/// Ligne courte qui décrit un outil lancé (le moniteur de la 0.8.2 suivait les mêmes outils).
fn tool_summary(name: &str, input: &Value) -> String {
    let key = ["command", "file_path", "path", "pattern", "url", "description"].into_iter().find_map(|k| input.get(k).and_then(Value::as_str));
    match key {
        Some(v) => format!("{name} · {}", v.chars().take(160).collect::<String>()),
        None => name.to_owned(),
    }
}

impl Inner {
    fn signal(&mut self) {
        self.revision += 1;
    }

    fn busy(&self) -> bool {
        matches!(self.state, State::Starting | State::Working | State::Stopping)
    }

    fn append(&mut self, role: Role, text: &str) -> u64 {
        let id = self.next_line;
        self.next_line += 1;
        self.lines.push_back(Line { id, role, text: clip(text) });
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
        id
    }

    fn line_mut(&mut self, id: u64) -> Option<&mut Line> {
        self.lines.iter_mut().find(|l| l.id == id)
    }

    fn deny_all(&mut self, message: &str) {
        let requests = std::mem::take(&mut self.requests);
        if let Some(run) = self.run.as_mut() {
            for r in requests {
                let _ = run.link.write(&deny_line(&r.id, message));
            }
        }
    }

    fn finish(&mut self, state: State) {
        self.deny_all("La session Claude Code est fermée.");
        if let Some(mut run) = self.run.take() {
            run.link.kill();
        }
        self.generation += 1;
        self.state = state;
    }

    fn receive(&mut self, message: &Value) {
        let kind = message.get("type").and_then(Value::as_str).unwrap_or("");
        let top = message.get("parent_tool_use_id").is_none_or(Value::is_null);
        match kind {
            "stream_event" if top => {
                let event = &message["event"];
                match event.get("type").and_then(Value::as_str) {
                    Some("message_start") => {
                        if let Some(run) = self.run.as_mut() {
                            run.draft = None;
                        }
                    }
                    Some("content_block_delta") if event.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta") => {
                        let Some(text) = event.pointer("/delta/text").and_then(Value::as_str).filter(|t| !t.is_empty()) else {
                            return;
                        };
                        let draft = self.run.as_ref().and_then(|r| r.draft);
                        let id = match draft.filter(|d| self.lines.iter().any(|l| l.id == *d)) {
                            Some(d) => d,
                            None => self.append(Role::Assistant, ""),
                        };
                        if let Some(line) = self.line_mut(id) {
                            line.text = clip(&(line.text.clone() + text));
                        }
                        if let Some(run) = self.run.as_mut() {
                            run.draft = Some(id);
                            run.replied = true;
                        }
                    }
                    _ => return,
                }
            }
            "assistant" if top => {
                let blocks = message.pointer("/message/content").and_then(Value::as_array).cloned().unwrap_or_default();
                let text: Vec<&str> = blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
                let text = text.join("\n\n");
                let draft = self.run.as_ref().and_then(|r| r.draft);
                if !text.is_empty() {
                    match draft.and_then(|d| self.line_mut(d)) {
                        Some(line) => line.text = clip(&text),
                        None => {
                            self.append(Role::Assistant, &text);
                        }
                    }
                    if let Some(run) = self.run.as_mut() {
                        run.replied = true;
                    }
                }
                for b in blocks.iter().filter(|b| b["type"] == "tool_use") {
                    let summary = tool_summary(b["name"].as_str().unwrap_or("Outil"), &b["input"]);
                    self.append(Role::Tool, &summary);
                }
                if let Some(run) = self.run.as_mut() {
                    run.draft = None;
                }
                if let Some(e) = message.get("error").filter(|e| !e.is_null()) {
                    self.error = output_error(&e.to_string()).into();
                }
            }
            "result" => {
                if let Some(cost) = message.get("total_cost_usd").and_then(Value::as_f64) {
                    self.cost = Some(cost);
                }
                self.deny_all("La mission est terminée.");
                if self.state == State::Stopping {
                    self.state = State::Ready;
                    if let Some(run) = self.run.as_mut() {
                        run.stop_at = None;
                    }
                } else if message.get("is_error").and_then(Value::as_bool) == Some(true) {
                    let subtype = message.get("subtype").and_then(Value::as_str).unwrap_or("");
                    self.error = match subtype {
                        "error_max_budget_usd" => "Budget estimé atteint. La session s’est arrêtée.".into(),
                        "error_max_turns" => "Limite d’étapes atteinte. La session s’est arrêtée.".into(),
                        _ if !self.error.is_empty() => self.error.clone(),
                        _ => {
                            let mut parts: Vec<String> = message.get("result").and_then(Value::as_str).map(str::to_owned).into_iter().collect();
                            if let Some(errors) = message.get("errors").and_then(Value::as_array) {
                                parts.extend(errors.iter().map(|e| e.as_str().map_or_else(|| e.to_string(), str::to_owned)));
                            }
                            output_error(&parts.join(" ")).into()
                        }
                    };
                    self.finish(State::Error);
                } else {
                    let replied = self.run.as_ref().is_some_and(|r| r.replied);
                    if let Some(result) = message.get("result").and_then(Value::as_str).filter(|r| !replied && !r.is_empty()) {
                        self.append(Role::Assistant, result);
                    }
                    self.state = State::Ready;
                }
            }
            "control_request" => {
                let id = message.get("request_id").and_then(Value::as_str).unwrap_or("").to_owned();
                let request = &message["request"];
                if request.get("subtype").and_then(Value::as_str) != Some("can_use_tool") {
                    // Demande que le bureau ne sait pas traiter : réponse d’erreur, jamais de silence.
                    if let Some(run) = self.run.as_mut() {
                        let _ = run.link.write(
                            &json!({"type": "control_response", "response": {"subtype": "error", "request_id": id, "error": "Non pris en charge par Asterelle"}}).to_string(),
                        );
                    }
                    return;
                }
                let mut input = request.get("input").cloned().unwrap_or(json!({}));
                let tool = request.get("tool_name").and_then(Value::as_str).unwrap_or("Outil").to_owned();
                let shown = match request.get("blocked_path").and_then(Value::as_str) {
                    Some(p) => {
                        let mut v = input.clone();
                        if let Some(o) = v.as_object_mut() {
                            o.insert("blockedPath".into(), p.into());
                        }
                        v
                    }
                    None => input.clone(),
                };
                let details = serde_json::to_string_pretty(&shown).unwrap_or_default();
                let refused = !matches!(self.state, State::Starting | State::Working) || self.run.is_none();
                if refused || details.len() > MAX_DETAILS || self.requests.len() >= MAX_REQUESTS {
                    let message = if refused { "La mission est interrompue." } else { "La demande dépasse la capacité d’affichage d’Asterelle." };
                    if let Some(run) = self.run.as_mut() {
                        let _ = run.link.write(&deny_line(&id, message));
                    }
                    return;
                }
                if input.is_null() {
                    input = json!({});
                }
                let description = request.get("description").and_then(Value::as_str).unwrap_or("").to_owned();
                self.requests.push(Request { id, tool, description, details, input });
            }
            "control_cancel_request" => {
                let id = message.get("request_id").and_then(Value::as_str).unwrap_or("");
                self.requests.retain(|r| r.id != id);
            }
            _ => return,
        }
        self.signal();
    }
}

impl Desk {
    pub fn new(launch: Launch) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                revision: 0,
                folder: None,
                state: State::Ready,
                error: String::new(),
                cost: None,
                lines: VecDeque::new(),
                requests: Vec::new(),
                run: None,
                next_line: 1,
                generation: 0,
            })),
            launch,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut i = self.lock();
        // Interruption sans réponse depuis 5 s : le client est fermé.
        if i.state == State::Stopping && i.run.as_ref().and_then(|r| r.stop_at).is_some_and(|t| Instant::now() >= t) {
            i.finish(State::Ready);
            i.signal();
        }
        Snapshot {
            revision: i.revision,
            folder: i.folder.clone(),
            state: i.state,
            error: i.error.clone(),
            cost: i.cost,
            options: i.run.as_ref().map(|r| r.options),
            lines: i.lines.iter().cloned().collect(),
            requests: i.requests.clone(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    pub fn busy(&self) -> bool {
        self.lock().busy()
    }

    /// Dossier du projet : un vrai dossier, et pas pendant une mission.
    pub fn choose(&self, directory: &Path) -> Result<PathBuf, String> {
        if self.busy() {
            return Err(CHANGE_FOLDER.into());
        }
        let folder = std::fs::canonicalize(directory).map_err(|_| NOT_A_FOLDER.to_owned())?;
        if !folder.is_dir() {
            return Err(NOT_A_FOLDER.into());
        }
        let mut i = self.lock();
        if i.busy() {
            return Err("Une mission vient de démarrer.".into());
        }
        if i.folder.as_deref() != Some(folder.as_path()) {
            Self::reset(&mut i);
            i.folder = Some(folder.clone());
        }
        i.signal();
        Ok(folder)
    }

    fn reset(i: &mut Inner) {
        if i.run.is_some() {
            i.finish(State::Ready);
        }
        i.lines.clear();
        i.error.clear();
        i.cost = None;
        i.state = State::Ready;
    }

    /// Envoie une consigne ; la première ouvre la session dans le dossier du projet.
    pub fn send(&self, text: &str, options: Options) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > MAX_PROMPT {
            return Err(BAD_PROMPT.into());
        }
        let mut i = self.lock();
        let Some(folder) = i.folder.clone() else {
            return Err(NO_FOLDER.into());
        };
        if i.busy() {
            return Err(BUSY.into());
        }
        if !options.valid() {
            return Err(BAD_BUDGET.into());
        }
        i.error.clear();
        let turn = i.append(Role::User, text);
        if i.run.is_none() {
            i.cost = None;
            i.state = State::Starting;
            let session = session_id();
            let (mut link, lines) = match (self.launch)(&folder, &args(&session, &options)) {
                Ok(r) => r,
                Err(e) => {
                    i.lines.retain(|l| l.id != turn);
                    i.state = State::Error;
                    i.error = e.clone();
                    i.signal();
                    return Err(e);
                }
            };
            let init = json!({"type": "control_request", "request_id": new_id("init-"), "request": {"subtype": "initialize", "hooks": null}});
            let _ = link.write(&init.to_string());
            i.generation += 1;
            let generation = i.generation;
            i.run = Some(Run { session, options, link, draft: None, replied: false, stop_at: None });
            let inner = self.inner.clone();
            std::thread::spawn(move || Self::read(inner, lines, generation));
        }
        i.state = State::Working;
        let run = i.run.as_mut().expect("session ouverte");
        run.draft = None;
        run.replied = false;
        let message = json!({"type": "user", "session_id": run.session, "message": {"role": "user", "content": text}, "parent_tool_use_id": null});
        if run.link.write(&message.to_string()).is_err() {
            i.finish(State::Error);
            i.error = output_error("").into();
        }
        i.signal();
        Ok(())
    }

    fn read(inner: Arc<Mutex<Inner>>, lines: mpsc::Receiver<String>, generation: u64) {
        for line in lines.iter() {
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let mut i = inner.lock().unwrap_or_else(|e| e.into_inner());
            if i.generation != generation {
                return;
            }
            i.receive(&value);
        }
        let mut i = inner.lock().unwrap_or_else(|e| e.into_inner());
        if i.generation != generation {
            return;
        }
        // Fin du processus : attendue après une interruption, une erreur sinon.
        let unexpected = !matches!(i.state, State::Ready | State::Stopping);
        i.finish(if unexpected { State::Error } else { State::Ready });
        if unexpected {
            i.error = output_error("").into();
        }
        i.signal();
    }

    /// Ta décision sur un outil demandé.
    pub fn decide(&self, id: &str, allow: bool) -> Result<(), String> {
        let mut i = self.lock();
        let Some(pos) = i.requests.iter().position(|r| r.id == id) else {
            return Err("Cette demande a déjà été traitée.".into());
        };
        let request = i.requests.remove(pos);
        let line = if allow {
            json!({"type": "control_response", "response": {"subtype": "success", "request_id": request.id, "response": {"behavior": "allow", "updatedInput": request.input}}}).to_string()
        } else {
            deny_line(&request.id, DENIED)
        };
        if let Some(run) = i.run.as_mut() {
            let _ = run.link.write(&line);
        }
        i.signal();
        Ok(())
    }

    /// Interrompt la mission ; le client est fermé s’il ne répond pas en 5 s.
    pub fn interrupt(&self) {
        let mut i = self.lock();
        if i.run.is_none() || !i.busy() || i.state == State::Stopping {
            return;
        }
        i.state = State::Stopping;
        i.deny_all("Mission interrompue dans Asterelle.");
        let request = json!({"type": "control_request", "request_id": new_id("stop-"), "request": {"subtype": "interrupt"}});
        let ok = i.run.as_mut().is_some_and(|r| r.link.write(&request.to_string()).is_ok());
        if ok {
            if let Some(run) = i.run.as_mut() {
                run.stop_at = Some(Instant::now() + STOP_GRACE);
            }
        } else {
            i.finish(State::Ready);
        }
        i.signal();
    }

    /// Ferme la session et efface la conversation.
    pub fn close(&self) {
        let mut i = self.lock();
        Self::reset(&mut i);
        i.signal();
    }
}

/// Client simulé qui joue une mission : lit un fichier, demande à en écrire un,
/// puis répond. Sert aux tests et à l’aperçu ; aucun processus, aucun appel.
pub fn simulated() -> Launch {
    struct Fake {
        tx: mpsc::Sender<String>,
    }
    impl Link for Fake {
        fn write(&mut self, line: &str) -> std::io::Result<()> {
            self.tx.send(line.to_owned()).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
        }
        fn kill(&mut self) {}
    }
    Arc::new(|folder: &Path, args: &[String]| {
        let (to_client, from_desk) = mpsc::channel::<String>();
        let (to_desk, lines) = mpsc::channel::<String>();
        let project = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let budget = args.iter().position(|a| a == "--max-budget-usd").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
        std::thread::spawn(move || {
            let send = |v: Value| to_desk.send(v.to_string()).is_ok();
            let mut turn = 0;
            for line in from_desk.iter() {
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                // Interruption hors d’un tour : rien ne tourne, rien à répondre.
                if v["type"].as_str() == Some("user") {
                    {
                        turn += 1;
                        let words = format!("Je regarde le projet {project}. ");
                        for w in words.split_inclusive(' ') {
                            std::thread::sleep(Duration::from_millis(15));
                            send(
                                json!({"type": "stream_event", "parent_tool_use_id": null, "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": w}}}),
                            );
                        }
                        send(json!({"type": "assistant", "parent_tool_use_id": null, "message": {"content": [
                            {"type": "text", "text": words.trim_end()},
                            {"type": "tool_use", "name": "Read", "input": {"file_path": "README.md"}}
                        ]}}));
                        let id = format!("outil-{turn}");
                        send(json!({"type": "control_request", "request_id": id, "request": {
                            "subtype": "can_use_tool", "tool_name": "Write",
                            "description": "Créer le plan de la mission",
                            "input": {"file_path": "PLAN.md", "content": "# Plan\n\n1. Lire le projet\n2. Proposer les étapes"}
                        }}));
                        // Attend ta décision.
                        let mut allowed = None;
                        for answer in from_desk.iter() {
                            let Ok(a) = serde_json::from_str::<Value>(&answer) else {
                                continue;
                            };
                            if a["type"] == "control_response" && a["response"]["request_id"] == id.as_str() {
                                allowed = Some(a["response"]["response"]["behavior"] == "allow");
                                break;
                            }
                            if a["type"] == "control_request" && a["request"]["subtype"] == "interrupt" {
                                break;
                            }
                        }
                        // Un refus suivi d’une interruption : le tour s’arrête là.
                        std::thread::sleep(Duration::from_millis(20));
                        let interrupted = from_desk.try_iter().any(|l| l.contains("\"interrupt\""));
                        if interrupted {
                            allowed = None;
                        }
                        let text = match allowed {
                            Some(true) => {
                                format!("Réponse simulée : PLAN.md serait écrit avec ton accord. Aucun appel n’a été fait, budget prévu {budget} USD.")
                            }
                            Some(false) => "Réponse simulée : tu as refusé l’écriture, je n’ai rien modifié.".to_owned(),
                            None => {
                                send(json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "total_cost_usd": 0.0}));
                                continue;
                            }
                        };
                        send(json!({"type": "assistant", "parent_tool_use_id": null, "message": {"content": [{"type": "text", "text": text}]}}));
                        send(json!({"type": "result", "subtype": "success", "is_error": false, "result": text, "total_cost_usd": 0.0}));
                    }
                }
            }
        });
        Ok((Box::new(Fake { tx: to_client }) as Box<dyn Link>, lines))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(desk: &Desk, until: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let start = Instant::now();
        loop {
            let s = desk.snapshot();
            if until(&s) {
                return s;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "attente trop longue : {s:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn options_and_arguments_follow_claude_options_mjs() {
        assert!(Options::default().valid());
        assert!(!Options { budget: 0.04, ..Options::default() }.valid());
        assert!(!Options { budget: 10.5, ..Options::default() }.valid());
        assert!(!Options { budget: f64::NAN, ..Options::default() }.valid());
        let a = args("s", &Options::default());
        let joined = a.join(" ");
        for part in [
            "--input-format stream-json",
            "--permission-prompt-tool=stdio",
            "--model haiku",
            "--max-turns 8",
            "--max-budget-usd 0.25",
            "--disallowedTools Agent,Task,TeamCreate",
            "--session-id s",
            "--no-session-persistence",
        ] {
            assert!(joined.contains(part), "{part} manque dans {joined}");
        }
        let team = args("s", &Options { profile: Profile::Balanced, budget: 1.0, team: true });
        assert!(team.join(" ").contains("--model sonnet --max-turns 16 --max-budget-usd 1"));
        assert!(!team.iter().any(|a| a == "--disallowedTools"));
        let id = session_id();
        assert_eq!((id.len(), &id[14..15]), (36, "4"));
    }

    #[test]
    fn a_mission_waits_for_each_tool_and_keeps_the_session_between_messages() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Desk::new(simulated());
        assert_eq!(desk.send("Bonjour", Options::default()), Err(NO_FOLDER.into()));
        desk.choose(dir.path()).unwrap();
        assert_eq!(desk.send(" ", Options::default()), Err(BAD_PROMPT.into()));
        assert_eq!(desk.send("x", Options { budget: 20.0, ..Options::default() }), Err(BAD_BUDGET.into()));
        desk.send("Prépare le plan", Options::default()).unwrap();
        assert_eq!(desk.send("Encore", Options::default()), Err(BUSY.into()));
        assert_eq!(desk.choose(dir.path()), Err(CHANGE_FOLDER.into()));
        let s = wait(&desk, |s| !s.requests.is_empty());
        assert_eq!(s.requests[0].tool, "Write");
        assert!(s.requests[0].details.contains("PLAN.md"));
        assert!(s.lines.iter().any(|l| l.role == Role::Tool && l.text == "Read · README.md"), "outil suivi : {:?}", s.lines);
        desk.decide(&s.requests[0].id.clone(), true).unwrap();
        assert!(desk.decide(&s.requests[0].id, true).is_err(), "une décision par demande");
        let s = wait(&desk, |s| s.state == State::Ready);
        assert!(s.lines.last().unwrap().text.contains("PLAN.md serait écrit"));
        assert_eq!(s.cost, Some(0.0));
        // Deuxième message dans la même session : refus.
        desk.send("Et maintenant", Options::default()).unwrap();
        let s = wait(&desk, |s| !s.requests.is_empty());
        desk.decide(&s.requests[0].id.clone(), false).unwrap();
        let s = wait(&desk, |s| s.state == State::Ready);
        assert!(s.lines.last().unwrap().text.contains("tu as refusé"));
        assert_eq!(s.lines.iter().filter(|l| l.role == Role::User).count(), 2);
    }

    #[test]
    fn interrupting_denies_pending_tools_and_closing_clears_everything() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Desk::new(simulated());
        desk.choose(dir.path()).unwrap();
        desk.send("Prépare le plan", Options::default()).unwrap();
        wait(&desk, |s| !s.requests.is_empty());
        desk.interrupt();
        let s = desk.snapshot();
        assert_eq!(s.state, State::Stopping);
        assert!(s.requests.is_empty(), "les demandes en attente sont refusées");
        let s = wait(&desk, |s| s.state == State::Ready);
        assert!(s.error.is_empty());
        desk.close();
        let s = desk.snapshot();
        assert!(s.lines.is_empty() && s.cost.is_none());
    }

    #[test]
    fn errors_from_the_client_become_french_messages() {
        assert!(output_error("Invalid API key · Please run /login").starts_with("Connecte ton compte"));
        assert!(output_error("429 Too Many Requests").contains("limite"));
        assert!(output_error("ECONNRESET").contains("ne répond pas"));
        let dir = tempfile::tempdir().unwrap();
        let script: Launch = Arc::new(|_, _| {
            let (tx, rx) = mpsc::channel();
            struct Sink;
            impl Link for Sink {
                fn write(&mut self, _: &str) -> std::io::Result<()> {
                    Ok(())
                }
                fn kill(&mut self) {}
            }
            tx.send(json!({"type": "result", "subtype": "error_max_budget_usd", "is_error": true, "total_cost_usd": 0.26}).to_string()).unwrap();
            Ok((Box::new(Sink) as Box<dyn Link>, rx))
        });
        let desk = Desk::new(script);
        desk.choose(dir.path()).unwrap();
        desk.send("x", Options::default()).unwrap();
        let s = wait(&desk, |s| s.state == State::Error);
        assert_eq!(s.error, "Budget estimé atteint. La session s’est arrêtée.");
        assert_eq!(s.cost, Some(0.26));
        // Un client introuvable : la consigne est retirée et l’erreur affichée.
        let missing = Desk::new(process(dir.path().join("pas-de-claude")));
        missing.choose(dir.path()).unwrap();
        assert_eq!(missing.send("x", Options::default()), Err(NOT_INSTALLED.into()));
        assert!(missing.snapshot().lines.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn the_real_process_gets_the_arguments_initialize_and_answers_on_stdin() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("projet");
        std::fs::create_dir(&project).unwrap();
        let log = dir.path().join("journal");
        let fake = dir.path().join("claude");
        // Faux client : note ses arguments et son dossier, demande un outil, attend la réponse, conclut.
        std::fs::write(
            &fake,
            format!(
                r#"#!/bin/sh
echo "$@" > "{log}"
pwd >> "{log}"
read init; echo "$init" >> "{log}"
read user; echo "$user" >> "{log}"
echo '{{"type":"control_request","request_id":"r1","request":{{"subtype":"can_use_tool","tool_name":"Bash","input":{{"command":"ls"}}}}}}'
read answer; echo "$answer" >> "{log}"
echo '{{"type":"assistant","parent_tool_use_id":null,"message":{{"content":[{{"type":"text","text":"Fini"}}]}}}}'
echo '{{"type":"result","subtype":"success","is_error":false,"result":"Fini","total_cost_usd":0.01}}'
read rest
"#,
                log = log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let desk = Desk::new(process(fake));
        desk.choose(&project).unwrap();
        desk.send("Liste les fichiers", Options::default()).unwrap();
        let s = wait(&desk, |s| !s.requests.is_empty());
        assert_eq!(s.requests[0].tool, "Bash");
        desk.decide("r1", true).unwrap();
        let s = wait(&desk, |s| s.state == State::Ready && s.cost.is_some());
        assert_eq!(s.lines.last().unwrap().text, "Fini");
        let journal = std::fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = journal.lines().collect();
        assert!(lines[0].contains("--permission-prompt-tool=stdio") && lines[0].contains("--max-budget-usd 0.25"));
        assert_eq!(std::fs::canonicalize(lines[1]).unwrap(), std::fs::canonicalize(&project).unwrap(), "lancé dans le dossier du projet");
        assert!(lines[2].contains("\"initialize\""));
        assert!(lines[3].contains("Liste les fichiers"));
        let answer: Value = serde_json::from_str(lines[4]).unwrap();
        assert_eq!(answer["response"]["response"]["behavior"], "allow");
        assert_eq!(answer["response"]["response"]["updatedInput"]["command"], "ls");
        desk.close();
    }

    /// A11.06 : messages coupés, abîmés et hors ordre ; rien n’arrête la lecture, l’erreur finale reste visible.
    #[cfg(unix)]
    #[test]
    fn broken_and_out_of_order_output_never_hides_the_final_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("projet");
        std::fs::create_dir(&project).unwrap();
        let fake = dir.path().join("claude");
        let script = r#"#!/bin/sh
read init
read user
printf '\377\376 octets illisibles\n'
echo 'ceci n’est pas du JSON'
echo '{"type":"stream_event","event":'
echo '[]'
echo '{"type":"control_cancel_request","request_id":"jamais-vu"}'
echo '{"type":"assistant","message":"mal formé"}'
printf '{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","delta":{"type":"text_'
sleep 0.05
printf 'delta","text":"Début"}}}\n'
echo '{"type":"stream_event","event":{"type":"content_block_stop"}}'
echo '{"type":"result","subtype":"error_max_turns","is_error":true,"total_cost_usd":0.02}'
echo '{"type":"control_request","request_id":"tard","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"ls"}}}'
read rest
"#;
        std::fs::write(&fake, script).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let desk = Desk::new(process(fake));
        desk.choose(&project).unwrap();
        desk.send("Vas-y", Options::default()).unwrap();
        let s = wait(&desk, |s| s.state == State::Error);
        assert_eq!(s.error, "Limite d’étapes atteinte. La session s’est arrêtée.");
        assert_eq!(s.cost, Some(0.02));
        assert!(s.lines.iter().any(|l| l.role == Role::Assistant && l.text == "Début"), "{:?}", s.lines);
        std::thread::sleep(Duration::from_millis(80));
        let s = desk.snapshot();
        assert!(s.requests.is_empty(), "une demande arrivée après la fin n’est pas proposée");
        assert_eq!(s.error, "Limite d’étapes atteinte. La session s’est arrêtée.");
    }

    #[test]
    fn the_inbox_keeps_demands_per_agent_like_the_0_8_2() {
        let stored = json!([
            { "id": "a", "text": "Relis le projet", "agent": "Codex", "stage": "draft", "folder": "/p" },
            { "id": "b", "text": "x".repeat(DEMAND_MAX + 1), "stage": "draft" },
            { "id": "c", "text": "Inconnue", "stage": "plus-tard" }
        ]);
        let mut inbox = Inbox::load(Some(stored));
        assert_eq!(inbox.items.len(), 1, "demandes invalides écartées");
        assert_eq!(inbox.review("a", Some(Path::new("/autre"))).unwrap_err(), DEMAND_FOLDER);
        assert_eq!(inbox.review("a", Some(Path::new("/p"))).unwrap(), "Relis le projet");
        assert_eq!(inbox.items[0].stage, Stage::Confirm);
        assert_eq!(inbox.message("Relis le projet", Some(Path::new("/q"))).unwrap_err(), DEMAND_SEND_FOLDER);
        assert_eq!(inbox.message("Relis le projet", Some(Path::new("/p"))).unwrap(), "Agent demandé · Codex\n\nRelis le projet");
        inbox.sent("Relis le projet", Some(Path::new("/p")));
        assert_eq!(inbox.items[0].stage, Stage::Sent);
        assert_eq!(inbox.message("Autre chose", None).unwrap(), "Autre chose", "plus de demande relue");

        assert_eq!(inbox.keep("  ", "", None).unwrap_err(), DEMAND_TOO_LONG);
        inbox.keep("Prépare le plan", "  ", None).unwrap();
        assert_eq!(inbox.items[1].agent, DEFAULT_AGENT);
        for i in 2..INBOX_MAX {
            inbox.keep(&format!("n° {i}"), "Claude Code", None).unwrap();
        }
        assert_eq!(inbox.keep("de trop", "", None).unwrap_err(), INBOX_FULL);
        let id = inbox.items[1].id.clone();
        inbox.remove(&id);
        assert_eq!(inbox.items.len(), INBOX_MAX - 1);
        let saved = serde_json::to_value(&inbox.items).unwrap();
        assert_eq!(saved[0]["stage"], "sent");
        assert_eq!(serde_json::to_value(Options::default()).unwrap(), json!({ "profile": "eco", "budget": 0.25, "team": false }));
    }
}
