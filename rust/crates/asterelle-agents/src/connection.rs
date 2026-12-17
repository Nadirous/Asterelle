//! Connexion à Claude Code : détection, compte, installation (portage de `claude-connection.mjs`).
//!
//! Rien ne passe par Asterelle : la connexion se fait avec la commande officielle
//! `claude auth login --claudeai`, dans le navigateur. Asterelle lit seulement l’état
//! (`claude auth status --json`) et transmet le code collé par l’utilisateur.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const HELP_URL: &str = "https://code.claude.com/docs/en/setup";
pub const STATUS_TIMEOUT: Duration = Duration::from_secs(8);
pub const LOGIN_TIMEOUT: Duration = Duration::from_secs(240);
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(240);

pub const UNVERIFIED: &str = "Impossible de vérifier le compte. Mets Claude Code à jour ou choisis une autre installation.";
pub const BUSY: &str = "Attends la fin de la configuration en cours.";
pub const EXPIRED: &str = "La connexion a expiré. Tu peux la relancer.";
pub const STILL_SIGNED_OUT: &str = "Claude Code attend encore la connexion au compte. Tu peux réessayer.";
pub const BAD_CODE: &str = "Copie le code affiché par Claude dans le navigateur.";
pub const NOT_FOUND: &str = "Ce fichier Claude Code est introuvable.";
pub const NOT_RECOGNIZED: &str = "Asterelle n’a pas reconnu ce fichier comme une installation de Claude Code.";
pub const INSTALL_FAILED: &str = "L’installation Windows n’a pas abouti. Ouvre les instructions officielles ou choisis claude.exe si tu l’as déjà.";
pub const INSTALL_PENDING: &str = "Claude Code n’a pas encore été détecté. Clique sur Vérifier l’installation.";

const EXECUTABLE: &str = if cfg!(windows) { "claude.exe" } else { "claude" };

pub fn wrong_file() -> String {
    format!("Sélectionne le fichier {EXECUTABLE} de ton installation Claude Code.")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    Unknown,
    Checking,
    Missing,
    SignedOut,
    Connecting,
    Installing,
    Ready,
    Error,
}

impl Account {
    /// Textes de la 0.8.2 (`Rh`).
    pub fn label(self) -> &'static str {
        match self {
            Account::Unknown => "Vérifie si Claude Code est prêt sur cet ordinateur.",
            Account::Checking => "Recherche de Claude Code…",
            Account::Missing => "Installe Claude Code pour connecter ton propre compte.",
            Account::Installing => "Installation de Claude Code en cours…",
            Account::SignedOut => "Connecte ton propre compte Claude dans ton navigateur.",
            Account::Connecting => "Termine la connexion dans ton navigateur.",
            Account::Ready => "Compte Claude Code connecté.",
            Account::Error => "Vérifie l’installation de Claude Code.",
        }
    }

    /// L’envoi d’une consigne attend un compte prêt (ou à vérifier).
    pub fn blocks_sending(self) -> bool {
        matches!(self, Account::Missing | Account::SignedOut | Account::Connecting | Account::Installing)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub revision: u64,
    pub account: Account,
    pub error: String,
    pub can_install: bool,
    /// Lien officiel de connexion, quand le client l’a affiché.
    pub login_url: Option<String>,
    pub needs_code: bool,
}

/// Premier lien `https://claude.ai/oauth/authorize` complet (ligne terminée), sans identifiants.
pub fn auth_url(text: &str) -> Option<String> {
    let done = &text[..text.rfind('\n').map_or(0, |i| i + 1)];
    done.split(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>')).find_map(|word| {
        let rest = word.strip_prefix("https://claude.ai/oauth/authorize")?;
        (rest.is_empty() || rest.starts_with('?') || rest.starts_with('#')).then(|| word.to_owned())
    })
}

/// Code collé depuis le navigateur : caractères d’un code OAuth, 2048 au plus.
pub fn valid_code(code: &str) -> bool {
    let c = code.trim();
    !c.is_empty() && c.len() <= 2048 && c.chars().all(|ch| ch.is_ascii_alphanumeric() || "._~+%/=#-".contains(ch))
}

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

fn command(file: &Path) -> Command {
    let mut c = Command::new(file);
    c.current_dir(home()).env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Lance une commande courte et rend (réussite, sortie), 64 Ko au plus.
fn run(file: &Path, args: &[&str], timeout: Duration) -> (bool, String) {
    let Ok(mut child) = command(file).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return (false, String::new());
    };
    let mut stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(s) = stdout.as_mut() {
            let _ = s.take(65_536).read_to_end(&mut out);
        }
        String::from_utf8_lossy(&out).into_owned()
    });
    let start = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    (ok, reader.join().unwrap_or_default())
}

fn executable_file(candidate: &Path) -> Option<PathBuf> {
    if !candidate.is_absolute() {
        return None;
    }
    let real = std::fs::canonicalize(candidate).ok()?;
    if !real.is_file() {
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
}

struct Login {
    child: Child,
    stdin: Option<ChildStdin>,
    url: Option<String>,
    needs_code: bool,
    started: Instant,
    id: u64,
}

struct Inner {
    revision: u64,
    account: Account,
    error: String,
    login: Option<Login>,
    checking: bool,
    next_login: u64,
}

/// État partagé de la connexion. Chaque opération longue tourne dans son propre fil.
#[derive(Clone)]
pub struct Connection {
    inner: Arc<Mutex<Inner>>,
    preferred: Arc<Mutex<Option<PathBuf>>>,
    /// Dossier du coffre : un exécutable qui s’y trouve n’est jamais lancé.
    blocked: Option<PathBuf>,
}

impl Connection {
    pub fn new(preferred: Option<PathBuf>, blocked: Option<PathBuf>) -> Self {
        let inner = Inner { revision: 0, account: Account::Unknown, error: String::new(), login: None, checking: false, next_login: 0 };
        Self { inner: Arc::new(Mutex::new(inner)), preferred: Arc::new(Mutex::new(preferred)), blocked }
    }

    pub fn status(&self) -> Status {
        let i = self.inner.lock().unwrap();
        Status {
            revision: i.revision,
            account: i.account,
            error: i.error.clone(),
            can_install: cfg!(windows),
            login_url: i.login.as_ref().and_then(|l| l.url.clone()),
            needs_code: i.login.as_ref().is_some_and(|l| l.needs_code),
        }
    }

    pub fn revision(&self) -> u64 {
        self.inner.lock().unwrap().revision
    }

    /// Une vérification, une connexion ou une installation est en cours.
    pub fn busy(&self) -> bool {
        let i = self.inner.lock().unwrap();
        i.checking || i.login.is_some() || i.account == Account::Installing
    }

    fn set(&self, account: Account, error: impl Into<String>) {
        let mut i = self.inner.lock().unwrap();
        i.account = account;
        i.error = error.into();
        i.revision += 1;
    }

    pub fn set_preferred(&self, file: Option<PathBuf>) {
        *self.preferred.lock().unwrap() = file;
    }

    /// `findClaude` : variable d’environnement, choix de l’utilisateur, puis dossiers habituels.
    pub fn executable(&self) -> Option<PathBuf> {
        let blocked = self.blocked.as_ref().and_then(|b| std::fs::canonicalize(b).ok());
        let outside = |p: PathBuf| (!blocked.as_ref().is_some_and(|b| p.starts_with(b))).then_some(p);
        let from_env = std::env::var_os("ASTERELLE_CLAUDE_BIN").map(PathBuf::from);
        let preferred = self.preferred.lock().unwrap().clone();
        from_env
            .into_iter()
            .chain(preferred)
            .find_map(|c| executable_file(&c).and_then(outside))
            .or_else(|| crate::runners::find("claude", self.blocked.as_deref()))
    }

    /// Relit l’installation et le compte en arrière-plan.
    pub fn check(&self) {
        {
            let mut i = self.inner.lock().unwrap();
            if i.login.is_some() || i.account == Account::Installing || i.checking {
                return;
            }
            i.checking = true;
            i.account = Account::Checking;
            i.error.clear();
            i.revision += 1;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            me.detect();
            me.inner.lock().unwrap().checking = false;
        });
    }

    /// `detect` : installé ? connecté ? (bloquant, 8 secondes au plus).
    pub fn detect(&self) -> Account {
        let Some(file) = self.executable() else {
            self.set(Account::Missing, "");
            return Account::Missing;
        };
        let (_, stdout) = run(&file, &["auth", "status", "--json"], STATUS_TIMEOUT);
        let logged = serde_json::from_str::<serde_json::Value>(stdout.trim()).ok().and_then(|v| v.get("loggedIn").and_then(|b| b.as_bool()));
        let account = match logged {
            Some(true) => Account::Ready,
            Some(false) => Account::SignedOut,
            None => Account::Error,
        };
        self.set(account, if account == Account::Error { UNVERIFIED } else { "" });
        account
    }

    /// `validate` : le fichier choisi est bien Claude Code (`--version`).
    pub fn validate(&self, file: &Path) -> Result<PathBuf, String> {
        if self.busy() {
            return Err(BUSY.into());
        }
        let name = file.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if name != EXECUTABLE {
            return Err(wrong_file());
        }
        let real = executable_file(file).ok_or(NOT_FOUND)?;
        if self.blocked.as_ref().and_then(|b| std::fs::canonicalize(b).ok()).is_some_and(|b| real.starts_with(b)) {
            return Err(NOT_FOUND.into());
        }
        let (ok, stdout) = run(&real, &["--version"], STATUS_TIMEOUT);
        let recognized = ok
            && stdout.lines().any(|l| {
                l.to_lowercase().contains("claude code")
                    && l.split(|c: char| !c.is_ascii_digit() && c != '.').any(|w| w.split('.').count() >= 3 && w.split('.').all(|p| !p.is_empty()))
            });
        if !recognized {
            return Err(NOT_RECOGNIZED.into());
        }
        Ok(file.to_path_buf())
    }

    /// `start` : `claude auth login --claudeai`, le lien s’ouvre ensuite dans le navigateur.
    pub fn login(&self) {
        if self.busy() {
            return;
        }
        let Some(file) = self.executable() else {
            self.set(Account::Missing, "");
            return;
        };
        let child = command(&file).args(["auth", "login", "--claudeai"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let Ok(mut child) = child else {
            self.set(Account::Missing, "");
            return;
        };
        let (stdout, stderr, stdin) = (child.stdout.take(), child.stderr.take(), child.stdin.take());
        let id = {
            let mut i = self.inner.lock().unwrap();
            i.next_login += 1;
            let id = i.next_login;
            i.login = Some(Login { child, stdin, url: None, needs_code: false, started: Instant::now(), id });
            i.account = Account::Connecting;
            i.error.clear();
            i.revision += 1;
            id
        };
        let tail = Arc::new(Mutex::new(String::new()));
        for stream in [stdout.map(|s| Box::new(s) as Box<dyn Read + Send>), stderr.map(|s| Box::new(s) as Box<dyn Read + Send>)].into_iter().flatten() {
            let (me, tail) = (self.clone(), tail.clone());
            std::thread::spawn(move || me.read_login(stream, tail, id));
        }
        let me = self.clone();
        std::thread::spawn(move || me.watch_login(id));
    }

    fn read_login(&self, mut stream: Box<dyn Read + Send>, tail: Arc<Mutex<String>>, id: u64) {
        let mut buf = [0u8; 4096];
        while let Ok(n) = stream.read(&mut buf) {
            if n == 0 {
                return;
            }
            let text = {
                let mut t = tail.lock().unwrap();
                t.push_str(&String::from_utf8_lossy(&buf[..n]));
                if t.len() > 16_000 {
                    let cut = t.len() - 16_000;
                    let cut = (cut..t.len()).find(|&i| t.is_char_boundary(i)).unwrap_or(t.len());
                    t.drain(..cut);
                }
                t.clone()
            };
            let mut i = self.inner.lock().unwrap();
            let Some(login) = i.login.as_mut().filter(|l| l.id == id) else {
                return;
            };
            let url = login.url.clone().or_else(|| auth_url(&text));
            let needs_code = login.needs_code || text.to_lowercase().contains("paste code here");
            if url != login.url || needs_code != login.needs_code {
                login.url = url;
                login.needs_code = needs_code;
                i.revision += 1;
            }
        }
    }

    fn watch_login(&self, id: u64) {
        loop {
            std::thread::sleep(Duration::from_millis(50));
            let mut i = self.inner.lock().unwrap();
            let Some(login) = i.login.as_mut().filter(|l| l.id == id) else {
                return;
            };
            let exited = !matches!(login.child.try_wait(), Ok(None));
            if !exited && login.started.elapsed() < LOGIN_TIMEOUT {
                continue;
            }
            let mut login = i.login.take().unwrap();
            if !exited {
                let _ = login.child.kill();
                let _ = login.child.wait();
                i.account = Account::SignedOut;
                i.error = EXPIRED.into();
                i.revision += 1;
                return;
            }
            drop(i);
            if self.detect() == Account::SignedOut {
                self.set(Account::SignedOut, STILL_SIGNED_OUT);
            }
            return;
        }
    }

    /// `submitCode` : transmet au client le code copié depuis le navigateur.
    pub fn submit_code(&self, code: &str) -> Result<(), String> {
        let mut i = self.inner.lock().unwrap();
        let Some(login) = i.login.as_mut().filter(|l| l.needs_code) else {
            return Err(BAD_CODE.into());
        };
        if !valid_code(code) {
            return Err(BAD_CODE.into());
        }
        let stdin = login.stdin.as_mut().ok_or(BAD_CODE)?;
        stdin.write_all(format!("{}\n", code.trim()).as_bytes()).and_then(|_| stdin.flush()).map_err(|_| BAD_CODE.to_owned())
    }

    pub fn cancel(&self) {
        let mut i = self.inner.lock().unwrap();
        if let Some(mut login) = i.login.take() {
            let _ = login.child.kill();
            let _ = login.child.wait();
            i.account = Account::SignedOut;
            i.error.clear();
            i.revision += 1;
        }
    }

    /// `install` : Windows seulement, par winget, sans fenêtre.
    pub fn install(&self) {
        if !cfg!(windows) || self.busy() {
            return;
        }
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute());
        let Some(local) = local else {
            self.set(Account::Missing, "Ouvre les instructions officielles pour installer Claude Code.");
            return;
        };
        self.set(Account::Installing, "");
        let me = self.clone();
        std::thread::spawn(move || {
            let winget = local.join("Microsoft").join("WindowsApps").join("winget.exe");
            let (ok, _) = run(
                &winget,
                &["install", "--exact", "--id", "Anthropic.ClaudeCode", "--source", "winget", "--silent", "--disable-interactivity"],
                INSTALL_TIMEOUT,
            );
            if me.detect() == Account::Missing {
                me.set(Account::Missing, if ok { INSTALL_PENDING } else { INSTALL_FAILED });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_link_and_code_are_read_strictly() {
        assert_eq!(auth_url("Ouvre https://claude.ai/oauth/authorize?code=1&x=2\n"), Some("https://claude.ai/oauth/authorize?code=1&x=2".into()));
        assert_eq!(auth_url("lien incomplet https://claude.ai/oauth/authorize?code=1"), None, "ligne pas encore terminée");
        assert_eq!(auth_url("https://evil.example/oauth/authorize?x\n"), None);
        assert_eq!(auth_url("https://claude.ai@evil.example/oauth/authorize\n"), None);
        assert_eq!(auth_url("https://claude.ai/oauth/authorizer\n"), None);
        assert!(valid_code(" abc-DEF_1.2~3+4%5/6=7#8 "));
        assert!(!valid_code("a b") && !valid_code("") && !valid_code("rm;ls") && !valid_code(&"a".repeat(2049)));
    }

    #[cfg(unix)]
    fn fake(dir: &Path, script: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let file = dir.join("claude");
        std::fs::write(&file, format!("#!/bin/sh\n{script}")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    #[cfg(unix)]
    fn wait(c: &Connection, until: impl Fn(&Status) -> bool) -> Status {
        for _ in 0..400 {
            let s = c.status();
            if until(&s) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("état jamais atteint : {:?}", c.status());
    }

    #[cfg(unix)]
    #[test]
    fn status_validation_and_the_official_login_with_a_pasted_code() {
        let dir = tempfile::tempdir().unwrap();
        let flag = dir.path().join("connecte");
        let file = fake(
            dir.path(),
            &format!(
                r#"case "$1 $2" in
  "--version ") echo "2.1.348 (Claude Code)";;
  "auth status") if [ -f "{flag}" ]; then echo '{{"loggedIn":true}}'; else echo '{{"loggedIn":false}}'; fi;;
  "auth login") [ "$3" = "--claudeai" ] || exit 3
    echo "Ouvre https://claude.ai/oauth/authorize?code=true&state=abc"
    printf "Paste code here if prompted > "
    read code; [ "$code" = "code-42" ] && touch "{flag}";;
esac
"#,
                flag = flag.display()
            ),
        );
        let c = Connection::new(Some(file.clone()), None);
        assert_eq!(c.detect(), Account::SignedOut);
        assert_eq!(c.validate(&file).unwrap(), file);
        assert_eq!(c.validate(&dir.path().join("autre")).unwrap_err(), wrong_file());

        c.login();
        let s = wait(&c, |s| s.needs_code && s.login_url.is_some());
        assert_eq!(s.account, Account::Connecting);
        assert_eq!(s.login_url.as_deref(), Some("https://claude.ai/oauth/authorize?code=true&state=abc"));
        assert_eq!(c.validate(&file).unwrap_err(), BUSY, "pas de changement pendant la connexion");
        assert_eq!(c.submit_code("rm -rf").unwrap_err(), BAD_CODE);
        c.submit_code("code-42").unwrap();
        let s = wait(&c, |s| s.account == Account::Ready);
        assert!(s.login_url.is_none() && s.error.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_cancelled_or_unknown_client_and_a_file_inside_the_vault_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = fake(dir.path(), "case \"$1\" in --version) echo 'autre outil 1.0';; auth) [ \"$2\" = login ] && sleep 30; echo pas-du-json;; esac\n");
        let c = Connection::new(Some(file.clone()), None);
        assert_eq!(c.detect(), Account::Error);
        assert_eq!(c.status().error, UNVERIFIED);
        assert_eq!(c.validate(&file).unwrap_err(), NOT_RECOGNIZED);
        c.login();
        wait(&c, |s| s.account == Account::Connecting);
        c.cancel();
        let s = c.status();
        assert_eq!(s.account, Account::SignedOut);
        assert!(!c.busy());

        let vault = Connection::new(Some(file.clone()), Some(dir.path().to_path_buf()));
        assert_ne!(vault.executable(), Some(std::fs::canonicalize(&file).unwrap()), "jamais un exécutable du coffre");
        assert_eq!(vault.validate(&file).unwrap_err(), NOT_FOUND);
    }

    /// Vrai client, sans réseau ni coût : `ASTERELLE_REAL_CLAUDE=/chemin/claude cargo test -- --ignored real_claude`.
    #[test]
    #[ignore]
    fn real_claude_is_recognized_and_its_status_read() {
        let file = PathBuf::from(std::env::var("ASTERELLE_REAL_CLAUDE").expect("ASTERELLE_REAL_CLAUDE"));
        let c = Connection::new(Some(file.clone()), None);
        assert_eq!(c.validate(&file).unwrap(), file);
        let account = c.detect();
        assert!(matches!(account, Account::Ready | Account::SignedOut), "{account:?} {}", c.status().error);
        println!("compte : {account:?}");
    }
}
