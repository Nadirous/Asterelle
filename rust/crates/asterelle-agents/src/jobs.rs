//! Bureau des consultations : portage de `natif/os/native/jobs.mjs` (branche `codex/asterelle-os`).
//!
//! Aucun chemin, exécutable ni argument arbitraire ne vient de l’interface : elle envoie une
//! enveloppe (sources choisies et texte relu) ; le bureau relit les fichiers, reconstruit le dossier
//! et refuse tout écart. `consult` est bloquant : l’application l’appelle hors du fil d’affichage.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::memory::{Memory, Note, dossier};
use crate::runners::{Answer, Cancel, RunRequest, isolated, reason};

pub const DEADLINE: Duration = Duration::from_secs(180);
pub const INVALID: &str = "Demande invalide ou coffre modifié. Reviens à la sélection des sources";
pub const BUSY: &str = "Cet agent est déjà occupé. Termine le travail en cours ou arrête-le";
pub const EXPIRED: &str = "Le délai de trois minutes est dépassé. La consultation est arrêtée";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Agent {
    Claude,
    Codex,
}

impl Agent {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceRef {
    pub path: String,
    pub rev: String,
}

/// Ce que l’interface envoie : rien d’autre n’est accepté.
#[derive(Clone, Debug)]
pub struct Envelope {
    pub id: String,
    pub key: String,
    pub agent: String,
    pub goal: String,
    pub refs: Vec<SourceRef>,
    pub reviewed: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Answer(Answer),
    Error(String),
    Cancelled,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: String,
    pub agent: Agent,
    pub phase: &'static str,
}

/// Le coffre ouvert tel que le bureau le voit. Deux ouvertures sont deux `Arc` distincts.
pub struct OpenVault {
    pub root: String,
    /// Dernier état connu d’une note (chemin, révision), comme `latestSnapshot`.
    pub latest: Lookup,
    /// Relit le fichier sur le disque et vérifie sa révision.
    pub checked: Checker,
}

pub type Lookup = Box<dyn Fn(&str, &str) -> Option<Note> + Send + Sync>;
pub type Checker = Box<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>;
pub type Resolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
pub type Handler = Arc<dyn Fn(&RunRequest) -> Result<Answer, String> + Send + Sync>;

pub struct Config {
    pub vault: Arc<dyn Fn() -> Option<Arc<OpenVault>> + Send + Sync>,
    pub claude_path: Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>,
    pub claude_busy: Arc<dyn Fn() -> bool + Send + Sync>,
    pub resolve_codex: Resolver,
    pub claude: Handler,
    pub codex: Handler,
    pub emit: Arc<dyn Fn(Event) + Send + Sync>,
    pub model: Option<String>,
    pub budget: f64,
    pub deadline: Duration,
}

impl Config {
    /// Les vrais lanceurs ; le reste vient de l’application.
    pub fn real_handlers() -> (Handler, Handler) {
        (Arc::new(crate::runners::run_claude), Arc::new(crate::runners::run_codex))
    }
}

struct Job {
    agent: Agent,
    cancel: Arc<Cancel>,
}

pub struct Desk {
    config: Config,
    running: Mutex<HashMap<String, Job>>,
}

fn valid_id(id: &str) -> bool {
    (8..=70).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

const KNOWN: [&str; 12] = [
    "Budget estimé",
    "Pas de réponse exploitable",
    "Une commande a été refusée",
    "Une demande d’outil a été refusée",
    "La réponse dépasse",
    "Mets à jour le client",
    "Connecte ton compte",
    "Le fournisseur indique",
    "Connexion interrompue",
    "Le flux de réponse",
    "L’agent n’a pas pu terminer",
    "Relie Claude Code",
];

impl Desk {
    pub fn new(config: Config) -> Self {
        Self { config, running: Mutex::new(HashMap::new()) }
    }

    /// Arrête une consultation ; vrai une seule fois.
    pub fn stop(&self, id: &str) -> bool {
        if !valid_id(id) {
            return false;
        }
        match self.running.lock().unwrap().get(id) {
            Some(job) if !job.cancel.aborted() => {
                job.cancel.stop();
                true
            }
            _ => false,
        }
    }

    pub fn stop_all(&self) {
        for job in self.running.lock().unwrap().values() {
            job.cancel.stop();
        }
    }

    pub fn busy(&self, agent: Agent) -> bool {
        self.running.lock().unwrap().values().any(|j| j.agent == agent)
    }

    pub fn consult(&self, data: &Envelope) -> Outcome {
        let c = &self.config;
        let Some(opened) = (c.vault)() else { return Outcome::Error(INVALID.into()) };
        let agent = Agent::parse(&data.agent);
        let valid = data.key == opened.root
            && valid_id(&data.id)
            && agent.is_some()
            && !data.goal.trim().is_empty()
            && data.goal.encode_utf16().count() <= 1800
            && data.reviewed.encode_utf16().count() <= 10_000
            && data.refs.len() <= 6
            && data.refs.iter().all(|r| !r.path.is_empty() && r.path.encode_utf16().count() <= 800);
        let Some(agent) = agent.filter(|_| valid) else { return Outcome::Error(INVALID.into()) };
        let cancel = {
            let mut running = self.running.lock().unwrap();
            if running.contains_key(&data.id) || running.values().any(|j| j.agent == agent) || (agent == Agent::Claude && (c.claude_busy)()) {
                return Outcome::Error(BUSY.into());
            }
            let cancel = Arc::new(Cancel::new(c.deadline));
            running.insert(data.id.clone(), Job { agent, cancel: cancel.clone() });
            cancel
        };
        let outcome = self.work(data, agent, &opened, &cancel);
        self.running.lock().unwrap().remove(&data.id);
        outcome
    }

    fn work(&self, data: &Envelope, agent: Agent, opened: &Arc<OpenVault>, cancel: &Cancel) -> Outcome {
        let c = &self.config;
        let same = || (c.vault)().is_some_and(|v| Arc::ptr_eq(&v, opened));
        let notify = |phase: &str| {
            if !cancel.aborted() && same() {
                let phase = match phase {
                    "checking" => "checking",
                    "starting" => "starting",
                    _ => "thinking",
                };
                (c.emit)(Event { id: data.id.clone(), agent, phase });
            }
        };
        notify("checking");
        let file = match agent {
            Agent::Claude => (c.claude_path)(),
            Agent::Codex => (c.resolve_codex)(&data.key),
        };
        let Some(file) = file else {
            return Outcome::Error(match agent {
                Agent::Claude => "Relie Claude Code dans le Coworking".into(),
                Agent::Codex => "Codex CLI est introuvable. Installe-le puis reconnecte-toi".into(),
            });
        };
        // Relire seulement les fichiers approuvés. Ne jamais supposer que la surveillance est à jour.
        let mut checked = Vec::new();
        for r in &data.refs {
            let Some(note) = (opened.latest)(&r.path, &r.rev) else {
                return Outcome::Error("Une source a changé. Vérifie de nouveau le dossier".into());
            };
            if (opened.checked)(&r.path, &r.rev).is_err() {
                return Outcome::Error("Une source a changé sur le disque. Vérifie de nouveau le dossier".into());
            }
            checked.push(note);
        }
        let paths: Vec<String> = checked.iter().map(|n| n.path.clone()).collect();
        let memory = Memory::new(checked, &[]);
        match dossier(&memory, &paths, &data.goal, &data.key, &HashSet::new()) {
            Ok(packet) if packet.prompt == data.reviewed => {}
            _ => return Outcome::Error("Le contenu à envoyer a changé. Relis le dossier".into()),
        }
        if agent == Agent::Claude && (c.claude_busy)() {
            return Outcome::Error("Une mission Claude Code vient de démarrer".into());
        }
        let handler = match agent {
            Agent::Claude => &c.claude,
            Agent::Codex => &c.codex,
        };
        let result = isolated(|dir| {
            if cancel.aborted() || !same() {
                return Err("Consultation arrêtée".into());
            }
            notify("starting");
            handler(&RunRequest { file: &file, request: &data.reviewed, dir, cancel, notify: &notify, model: c.model.as_deref(), budget: c.budget })
        });
        if cancel.expired() {
            return Outcome::Error(EXPIRED.into());
        }
        if cancel.aborted() || !same() {
            return Outcome::Cancelled;
        }
        match result {
            Ok(answer) => Outcome::Answer(answer),
            Err(message) if KNOWN.iter().any(|k| message.starts_with(k)) => Outcome::Error(message),
            Err(message) => Outcome::Error(reason(&message).into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;

    fn note() -> Note {
        Note { path: "Cours/Optique.md".into(), rev: "00abcd".into(), modified: 1, text: "Lentille".into() }
    }

    fn latest() -> Lookup {
        Box::new(|p, r| (p == note().path && r == note().rev).then(note))
    }

    fn state() -> Arc<OpenVault> {
        Arc::new(OpenVault { root: "un".into(), latest: latest(), checked: Box::new(|_, _| Ok(())) })
    }

    fn envelope(agent: &str) -> Envelope {
        let goal = "Explique";
        let reviewed = dossier(&Memory::new(vec![note()], &[]), &[note().path], goal, "un", &HashSet::new()).unwrap().prompt;
        Envelope { agent: agent.into(), id: format!("consultation-{agent}"), key: "un".into(), goal: goal.into(), refs: vec![SourceRef { path: note().path, rev: note().rev }], reviewed }
    }

    fn echo() -> Handler {
        Arc::new(|r: &RunRequest| {
            (r.notify)("thinking");
            Ok(Answer { text: r.request.to_owned(), cost: None, tokens: None })
        })
    }

    struct Stub {
        vault: Arc<Mutex<Arc<OpenVault>>>,
        events: Arc<Mutex<Vec<Event>>>,
        config: Config,
    }

    fn stub() -> Stub {
        let vault = Arc::new(Mutex::new(state()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let (v, e) = (vault.clone(), events.clone());
        Stub {
            config: Config {
                vault: Arc::new(move || Some(v.lock().unwrap().clone())),
                claude_path: Arc::new(|| Some("/fake".into())),
                claude_busy: Arc::new(|| false),
                resolve_codex: Arc::new(|_| Some("/fake".into())),
                claude: echo(),
                codex: echo(),
                emit: Arc::new(move |ev| e.lock().unwrap().push(ev)),
                model: None,
                budget: 0.25,
                deadline: DEADLINE,
            },
            vault,
            events,
        }
    }

    fn phases(events: &[Event], agent: Agent) -> Vec<&'static str> {
        events.iter().filter(|e| e.agent == agent).map(|e| e.phase).collect()
    }

    #[test]
    fn two_agents_get_the_same_approved_content_and_independent_events() {
        let s = stub();
        let events = s.events.clone();
        let desk = Arc::new(Desk::new(s.config));
        let d = desk.clone();
        let other = std::thread::spawn(move || d.consult(&envelope("codex")));
        let a = desk.consult(&envelope("claude"));
        let b = other.join().unwrap();
        let expected = Outcome::Answer(Answer { text: envelope("claude").reviewed, cost: None, tokens: None });
        assert_eq!(a, expected);
        assert_eq!(b, expected);
        let events = events.lock().unwrap();
        for agent in [Agent::Codex, Agent::Claude] {
            assert_eq!(phases(&events, agent), ["checking", "starting", "thinking"]);
        }
    }

    #[test]
    fn the_channel_refuses_unexpected_arguments_stale_revisions_another_vault_and_replaced_text() {
        let s = stub();
        let events = s.events.clone();
        let vault = s.vault.clone();
        let desk = Desk::new(s.config);
        let changes: [fn(&mut Envelope); 6] = [
            |e| e.key = "deux".into(),
            |e| e.goal = "t".repeat(1801),
            |e| e.refs = vec![SourceRef { path: String::new(), rev: String::new() }],
            |e| e.agent = "terminal".into(),
            |e| e.reviewed = "autre".into(),
            |e| e.refs = vec![SourceRef { path: "privé".into(), rev: "x".into() }],
        ];
        for change in changes {
            let mut e = envelope("claude");
            change(&mut e);
            assert!(matches!(desk.consult(&e), Outcome::Error(_)));
        }
        *vault.lock().unwrap() = Arc::new(OpenVault { root: "un".into(), latest: latest(), checked: Box::new(|_, _| Err("SECRET".into())) });
        let Outcome::Error(error) = desk.consult(&envelope("claude")) else { panic!("erreur attendue") };
        assert!(error.contains("disque") && !error.contains("SECRET"));
        assert!(!events.lock().unwrap().iter().any(|e| e.phase == "starting"));
    }

    #[test]
    fn a_stop_cuts_the_work_blocks_a_second_mission_and_frees_the_place() {
        let mut s = stub();
        let (begin, started) = mpsc::channel();
        let begin = Mutex::new(begin);
        s.config.codex = Arc::new(move |r: &RunRequest| {
            begin.lock().unwrap().send(()).unwrap();
            while !r.cancel.aborted() {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err("arrêt".into())
        });
        let desk = Arc::new(Desk::new(s.config));
        let d = desk.clone();
        let work = std::thread::spawn(move || d.consult(&envelope("codex")));
        started.recv().unwrap();
        let Outcome::Error(busy) = desk.consult(&envelope("codex")) else { panic!("refus attendu") };
        assert!(busy.contains("occupé"));
        assert!(desk.stop("consultation-codex"));
        assert_eq!(work.join().unwrap(), Outcome::Cancelled);
        assert!(!desk.stop("consultation-codex"));
        assert!(!desk.busy(Agent::Codex));
    }

    #[test]
    fn a_late_answer_never_reaches_the_next_vault() {
        let mut s = stub();
        let vault = s.vault.clone();
        s.config.claude = Arc::new(move |_: &RunRequest| {
            *vault.lock().unwrap() = state();
            Ok(Answer { text: "privé".into(), cost: None, tokens: None })
        });
        assert_eq!(Desk::new(s.config).consult(&envelope("claude")), Outcome::Cancelled);
    }

    #[test]
    fn no_account_or_a_running_claude_mission_sends_nothing() {
        let sent = Arc::new(AtomicBool::new(false));
        let mut s = stub();
        s.config.claude_busy = Arc::new(|| true);
        let flag = sent.clone();
        s.config.claude = Arc::new(move |_: &RunRequest| {
            flag.store(true, Ordering::SeqCst);
            Err(String::new())
        });
        assert!(matches!(Desk::new(s.config).consult(&envelope("claude")), Outcome::Error(e) if e.contains("occupé")));
        let mut s = stub();
        s.config.resolve_codex = Arc::new(|_| None);
        assert!(matches!(Desk::new(s.config).consult(&envelope("codex")), Outcome::Error(e) if e.contains("introuvable")));
        assert!(!sent.load(Ordering::SeqCst));
    }

    #[test]
    fn automatic_stop_when_the_provider_does_not_answer() {
        let mut s = stub();
        s.config.deadline = Duration::from_millis(50);
        s.config.claude = Arc::new(|r: &RunRequest| {
            while !r.cancel.aborted() {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err("arrêt".into())
        });
        assert!(matches!(Desk::new(s.config).consult(&envelope("claude")), Outcome::Error(e) if e.contains("délai")));
    }

    #[test]
    fn technical_errors_become_french_messages_without_secrets() {
        let mut s = stub();
        s.config.codex = Arc::new(|_: &RunRequest| Err("401 Bearer TOKEN-SECRET".into()));
        let Outcome::Error(e) = Desk::new(s.config).consult(&envelope("codex")) else { panic!() };
        assert!(e.starts_with("Connecte") && !e.contains("TOKEN"));
    }
}
