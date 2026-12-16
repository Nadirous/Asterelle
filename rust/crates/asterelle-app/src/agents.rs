//! Lien entre le Shell et `asterelle-agents` : mémoire du coffre ouvert et bureau des consultations.
//!
//! Le bureau voit toujours le dernier état du coffre (révisions comprises) et relit chaque
//! source sur le disque avant l’envoi. Les clients Claude Code et Codex sont ceux installés
//! par l’utilisateur ; les tests et les captures utilisent des clients simulés.

use std::path::PathBuf;
use std::sync::{Arc, RwLock, Weak};
use std::time::Duration;

use asterelle_agents::jobs::{Config, Desk, Handler, OpenVault};
use asterelle_agents::memory::{Memory, Note as MemoryNote};
use asterelle_agents::runners::{Answer, RunRequest, find};
use asterelle_core::Vault;
use asterelle_core::store::Store;

/// Profil Éco de la 0.8.3 : Haiku, budget estimé de 0,25 USD.
pub const ECO_MODEL: &str = "haiku";
pub const ECO_BUDGET: f64 = 0.25;

/// Clients utilisés par le bureau.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clients {
    /// Claude Code et Codex installés sur l’ordinateur.
    Installed,
    /// Réponses simulées, sans aucun appel : tests, captures et aperçu.
    Simulated,
}

pub(crate) struct Live {
    vault: Arc<Vault>,
    revs: Vec<String>,
    store: Option<Arc<Store>>,
    opened: Option<Arc<OpenVault>>,
    generation: u64,
}

pub(crate) struct AgentsState {
    pub desk: Arc<Desk>,
    live: Arc<RwLock<Live>>,
    memory: Option<(u64, Arc<Memory>)>,
}

/// Notes du coffre pour la mémoire, avec leurs révisions.
pub(crate) fn memory_notes(vault: &Vault, revs: &[String]) -> Vec<MemoryNote> {
    vault
        .notes()
        .iter()
        .enumerate()
        .map(|(i, n)| MemoryNote { path: n.path.clone(), rev: revs.get(i).cloned().unwrap_or_default(), modified: n.modified, text: n.text.clone() })
        .collect()
}

pub(crate) fn build_memory(vault: &Vault, revs: &[String]) -> Memory {
    let notes = vault.notes();
    let edges: Vec<(String, String)> = vault.edges().map(|(a, b)| (notes[a.0].path.clone(), notes[b.0].path.clone())).collect();
    Memory::new(memory_notes(vault, revs), &edges)
}

fn open_vault(live: &Arc<RwLock<Live>>, root: String) -> Arc<OpenVault> {
    let weak: Weak<RwLock<Live>> = Arc::downgrade(live);
    let check = weak.clone();
    Arc::new(OpenVault {
        root,
        latest: Box::new(move |path, rev| {
            let live = weak.upgrade()?;
            let live = live.read().ok()?;
            let i = live.vault.notes().iter().position(|n| n.path == path)?;
            let note = &live.vault.notes()[i];
            let current = live.revs.get(i).cloned().unwrap_or_default();
            (current == rev).then(|| MemoryNote { path: note.path.clone(), rev: current, modified: note.modified, text: note.text.clone() })
        }),
        checked: Box::new(move |path, rev| {
            let live = check.upgrade().ok_or("coffre fermé")?;
            let store = live.read().map_err(|_| "coffre")?.store.clone();
            match store {
                Some(store) => store.checked(path, rev).map_err(|e| e.to_string()),
                None => Ok(()),
            }
        }),
    })
}

fn simulated() -> Handler {
    Arc::new(|r: &RunRequest| {
        (r.notify)("thinking");
        for _ in 0..12 {
            if r.cancel.aborted() {
                return Err("arrêt".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let sources = r.request.lines().filter(|l| l.starts_with('[') && l.contains("] ")).count();
        Ok(Answer {
            text: format!(
                "Réponse simulée, aucun appel n’a été fait.\n\n- {}, rien d’autre\n- Le texte envoyé est exactement celui que tu as relu\n\nRelie Claude Code ou Codex pour une vraie réponse",
                match sources {
                    0 => "Aucune source reçue".to_owned(),
                    1 => "Une source reçue".to_owned(),
                    n => format!("{n} sources reçues"),
                }
            ),
            cost: None,
            tokens: None,
        })
    })
}

impl AgentsState {
    #[cfg(test)]
    pub fn new(vault: Arc<Vault>, revs: Vec<String>, store: Option<Arc<Store>>, key: String, clients: Clients) -> Self {
        Self::with_events(vault, revs, store, key, clients).0
    }

    /// Comme `new`, avec le flux des phases envoyées par le bureau.
    pub fn with_events(
        vault: Arc<Vault>,
        revs: Vec<String>,
        store: Option<Arc<Store>>,
        key: String,
        clients: Clients,
    ) -> (Self, futures::channel::mpsc::UnboundedReceiver<asterelle_agents::jobs::Event>) {
        let (tx, rx) = futures::channel::mpsc::unbounded();
        let live = Arc::new(RwLock::new(Live { vault, revs, store, opened: None, generation: 0 }));
        let opened = open_vault(&live, key);
        live.write().unwrap().opened = Some(opened);
        let reader = live.clone();
        let vault_fn = Arc::new(move || reader.read().ok().and_then(|l| l.opened.clone()));
        let blocked = live.clone();
        let root = move || blocked.read().ok().and_then(|l| l.store.as_ref().map(|s| s.root().to_path_buf()));
        let (claude, codex, claude_path, resolve): (Handler, Handler, Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>, asterelle_agents::jobs::Resolver) =
            match clients {
                Clients::Simulated => (simulated(), simulated(), Arc::new(|| Some(PathBuf::from("claude"))), Arc::new(|_| Some(PathBuf::from("codex")))),
                Clients::Installed => {
                    let (claude, codex) = Config::real_handlers();
                    let r1 = root.clone();
                    (claude, codex, Arc::new(move || find("claude", r1().as_deref())), Arc::new(move |_| find("codex", root().as_deref())))
                }
            };
        let desk = Desk::new(Config {
            vault: vault_fn,
            claude_path,
            claude_busy: Arc::new(|| false),
            resolve_codex: resolve,
            claude,
            codex,
            emit: Arc::new(move |e| {
                let _ = tx.unbounded_send(e);
            }),
            model: Some(ECO_MODEL.into()),
            budget: ECO_BUDGET,
            deadline: asterelle_agents::jobs::DEADLINE,
        });
        (Self { desk: Arc::new(desk), live, memory: None }, rx)
    }

    /// Nouvel état du coffre. Un autre dossier ouvert annule les consultations en cours.
    pub fn sync(&mut self, vault: Arc<Vault>, revs: Vec<String>, store: Option<Arc<Store>>, key: &str) {
        let changed_root = self.live.read().unwrap().opened.as_ref().is_none_or(|o| o.root != key);
        {
            let mut live = self.live.write().unwrap();
            live.vault = vault;
            live.revs = revs;
            live.store = store;
            live.generation += 1;
        }
        if changed_root {
            let opened = open_vault(&self.live, key.to_owned());
            self.live.write().unwrap().opened = Some(opened);
            self.desk.stop_all();
        }
    }

    /// Mémoire du coffre, recalculée seulement s’il a changé.
    pub fn memory(&mut self) -> Arc<Memory> {
        let live = self.live.read().unwrap();
        let key = live.generation;
        if let Some((k, m)) = &self.memory
            && *k == key
        {
            return m.clone();
        }
        let m = Arc::new(build_memory(&live.vault, &live.revs));
        drop(live);
        let warm = m.clone();
        std::thread::spawn(move || warm.warm());
        self.memory = Some((key, m.clone()));
        m
    }

    pub fn key(&self) -> String {
        self.live.read().unwrap().opened.as_ref().map(|o| o.root.clone()).unwrap_or_default()
    }
}
