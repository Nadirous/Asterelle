//! Feuille « Assistant » : portage de la vue Assistant de la 0.8.2.
//!
//! Quatre fournisseurs (OpenAI, Anthropic, Google Gemini, Ollama local), réponse en flux,
//! arrêt, comparaison de deux fournisseurs, contexte choisi à la main (notes, faits,
//! pièces jointes, derniers messages), origine de chaque réponse, export Markdown,
//! cas de vérification. Historique et réglages gardent les clés de la 0.8.2.
//! Les clés sont protégées par le système et ne s’affichent jamais.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use asterelle_agents::conversation::{
    self, Attachment, Case, Context as Sent, Entry, FACTS_KEY, Fact, HISTORY_KEY, Length, PARAMS_KEY, Params, audit, compose,
};
use asterelle_agents::providers::{Chat, DEADLINE, Done, Endpoints, Provider, stream_chat, test_provider};
use asterelle_agents::runners::Cancel;
use asterelle_core::kv::Kv;
use asterelle_core::profile::Settings;
use asterelle_core::Vault;
use asterelle_studios::projects::Project;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, chip, icon, icon_button, meta, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::markdown;
use asterelle_ui::star::working_star;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};

use crate::reglages::Secrets;
use crate::voix::{self, Source};

/// Réponse vérifiée (rang dans l’historique) et contrôles par cas.
pub type Audit = (usize, Vec<(String, Vec<conversation::Check>)>);

pub const CHECKS_KEY: &str = "conversation:checks";
pub const GENERAL: &str = "Conversation générale";

/// Brouillon d’une conversation quittée (`sessionDrafts` de la 0.8.2) : message, contexte choisi.
#[derive(Default)]
struct Draft {
    prompt: String,
    notes: Vec<String>,
    facts: BTreeSet<String>,
    attachments: Vec<Attachment>,
    history: bool,
}

/// Clé de l’historique : `conversation`, ou `project-conversation:["<coffre>","<fiche>"]`.
pub fn conversation_key(vault_key: &str, project: &str) -> String {
    if project.is_empty() {
        HISTORY_KEY.to_owned()
    } else {
        format!("project-conversation:{}", serde_json::json!([vault_key, project]))
    }
}
pub const NO_VAULT_KEYS: &str = "Le coffre de clés du système est indisponible.";
const MAX_ATTACHMENT: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Conversation,
    Verifier,
    Cles,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AssistantEvent {
    Close,
    /// Export Markdown à enregistrer dans le coffre.
    Export(String),
    /// Ouvrir une pièce jointe : l’ouverture du sélecteur demande la fenêtre.
    Attach,
}

/// Clés des fournisseurs : protégées par le système dans `settings.json` (`tokens`),
/// ou gardées pour la session quand il n’y a pas de profil (démonstration, tests).
#[derive(Clone)]
pub struct Keys {
    secrets: Secrets,
    settings: Option<Arc<Mutex<Settings>>>,
    session: Arc<Mutex<HashMap<String, String>>>,
}

impl Keys {
    pub fn new(secrets: Secrets, settings: Option<Arc<Mutex<Settings>>>) -> Self {
        Self { secrets, settings, session: Arc::default() }
    }

    pub fn has(&self, p: Provider) -> bool {
        match &self.settings {
            Some(s) => s.lock().is_ok_and(|s| s.token(p.id()).is_some()),
            None => self.session.lock().is_ok_and(|s| s.contains_key(p.id())),
        }
    }

    fn get(&self, p: Provider) -> Result<String, String> {
        if p.local() {
            return Ok(String::new());
        }
        match &self.settings {
            Some(s) => {
                let Some(protected) = s.lock().ok().and_then(|s| s.token(p.id()).map(str::to_owned)) else { return Ok(String::new()) };
                if !(self.secrets.available)() {
                    return Err(NO_VAULT_KEYS.into());
                }
                let plain = (self.secrets.unprotect)(&protected).map_err(|_| "La clé enregistrée est illisible. Saisis-la à nouveau".to_owned())?;
                String::from_utf8(plain).map_err(|_| "La clé enregistrée est illisible. Saisis-la à nouveau".to_owned())
            }
            None => Ok(self.session.lock().ok().and_then(|s| s.get(p.id()).cloned()).unwrap_or_default()),
        }
    }

    /// `settings:secret` : une clé vide retire la clé.
    pub fn set(&self, p: Provider, key: &str) -> Result<(), String> {
        let key = key.trim();
        if p.local() || key.chars().count() > 4000 {
            return Err("Service ou clé invalide.".into());
        }
        match &self.settings {
            Some(s) => {
                let protected = if key.is_empty() {
                    None
                } else {
                    if !(self.secrets.available)() {
                        return Err(NO_VAULT_KEYS.into());
                    }
                    Some((self.secrets.protect)(key.as_bytes()).map_err(|_| NO_VAULT_KEYS.to_owned())?)
                };
                let mut s = s.lock().map_err(|_| "Réglages indisponibles".to_owned())?;
                s.set_token(p.id(), protected);
                s.persist().map_err(|e| e.to_string())
            }
            None => {
                let mut session = self.session.lock().map_err(|_| "Réglages indisponibles".to_owned())?;
                if key.is_empty() {
                    session.remove(p.id());
                } else {
                    session.insert(p.id().into(), key.into());
                }
                Ok(())
            }
        }
    }
}

enum Flow {
    Text(String),
    End(Result<Done, String>),
}

/// Réponse en cours.
pub struct Job {
    pub provider: Provider,
    pub latest: String,
    cancel: Arc<Cancel>,
}

pub struct Assistant {
    kv: Arc<Mutex<Kv>>,
    keys: Keys,
    ends: Endpoints,
    vault: Arc<Vault>,
    /// Note affichée dans le Shell, proposée comme contexte.
    pub current: Option<String>,
    /// Clé du coffre, pour séparer les conversations de projet d’un coffre à l’autre.
    pub vault_key: String,
    /// Fiche du projet de la conversation, vide pour la conversation générale.
    pub project: String,
    conversation: String,
    drafts: HashMap<String, Draft>,
    pub reduced_motion: bool,
    pub tab: Tab,
    pub params: Params,
    pub history: Vec<Entry>,
    pub facts: Vec<Fact>,
    pub cases: Vec<Case>,
    pub include_history: bool,
    pub notes: Vec<String>,
    pub chosen_facts: BTreeSet<String>,
    pub attachments: Vec<Attachment>,
    pub compare: Option<Provider>,
    pub found: Vec<String>,
    pub job: Option<Job>,
    cancel_requested: bool,
    pub error: Option<String>,
    pub status: Option<String>,
    /// Résultat de la dernière vérification : (réponse, cas, contrôles).
    pub audit: Option<Audit>,
    pub prompt: Entity<TextEditor>,
    model: Entity<TextEditor>,
    fact: Entity<TextEditor>,
    key: Entity<TextEditor>,
    key_for: Provider,
    case_name: Entity<TextEditor>,
    case_must: Entity<TextEditor>,
    case_avoid: Entity<TextEditor>,
    work: Option<Task<()>>,
    testing: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<AssistantEvent> for Assistant {}

fn now_ms() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64
}

fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!("{:x}-{:x}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0), N.fetch_add(1, Ordering::Relaxed))
}

impl Assistant {
    pub fn new(kv: Arc<Mutex<Kv>>, keys: Keys, ends: Endpoints, vault: Arc<Vault>, cx: &mut Context<Self>) -> Self {
        let (params, history, facts, cases) = {
            let kv = kv.lock().expect("stockage local");
            (
                kv.read::<Params>(PARAMS_KEY).unwrap_or_default(),
                kv.read::<Vec<Entry>>(HISTORY_KEY).unwrap_or_default(),
                kv.read::<Vec<Fact>>(FACTS_KEY).unwrap_or_default(),
                kv.read::<Vec<Case>>(CHECKS_KEY).unwrap_or_default(),
            )
        };
        let provider = params.provider();
        let prompt = cx.new(|cx| TextEditor::new("", cx).placeholder("Écris ton message"));
        let model = cx.new(|cx| TextEditor::new(params.model(provider), cx).single_line("Identifiant du modèle"));
        let fact = cx.new(|cx| TextEditor::new("", cx).single_line("Un fait à réutiliser, par exemple « Je révise le bac »"));
        let key = cx.new(|cx| TextEditor::new("", cx).single_line("Colle la clé ici").secret());
        let case_name = cx.new(|cx| TextEditor::new("", cx).single_line("Nom du cas"));
        let case_must = cx.new(|cx| TextEditor::new("", cx).placeholder("Phrases à trouver, une par ligne"));
        let case_avoid = cx.new(|cx| TextEditor::new("", cx).placeholder("Phrases à éviter, une par ligne"));
        let mut subs = Vec::new();
        let voice = voix::shared(cx);
        subs.push(cx.observe(&voice, |_, _, cx| cx.notify()));
        for e in [&prompt, &fact, &key, &case_name, &case_must, &case_avoid] {
            subs.push(cx.subscribe(e, |_, _, _: &Changed, cx| cx.notify()));
        }
        subs.push(cx.subscribe(&model, |this: &mut Self, m, _: &Changed, cx| {
            let text = m.read(cx).text().to_owned();
            let p = this.params.provider();
            this.params.models.insert(p.id().into(), text);
            this.save_params();
            cx.notify();
        }));
        Self {
            kv,
            keys,
            ends,
            vault,
            current: None,
            vault_key: String::new(),
            project: String::new(),
            conversation: HISTORY_KEY.to_owned(),
            drafts: HashMap::new(),
            reduced_motion: false,
            tab: Tab::Conversation,
            params,
            history,
            facts,
            cases,
            include_history: false,
            notes: Vec::new(),
            chosen_facts: BTreeSet::new(),
            attachments: Vec::new(),
            compare: None,
            found: Vec::new(),
            job: None,
            cancel_requested: false,
            error: None,
            status: None,
            audit: None,
            prompt,
            model,
            fact,
            key,
            key_for: Provider::OpenAi,
            case_name,
            case_must,
            case_avoid,
            work: None,
            testing: None,
            _subs: subs,
        }
    }

    pub fn set_vault(&mut self, vault: Arc<Vault>, vault_key: &str, current: Option<String>, cx: &mut Context<Self>) {
        self.notes.retain(|p| vault.notes().iter().any(|n| &n.path == p));
        self.vault = vault;
        self.current = current;
        if self.vault_key != vault_key && self.job.is_none() {
            // Autre coffre : on revient à la conversation générale, commune à tous les coffres.
            self.switch_conversation("", cx);
            self.drafts.retain(|k, _| k == HISTORY_KEY);
            self.vault_key = vault_key.to_owned();
        } else if !self.project.is_empty() && Project::from_path(&self.project).is_none_or(|p| !self.vault.notes().iter().any(|n| n.path == p.path)) {
            self.switch_conversation("", cx);
        }
        cx.notify();
    }

    fn write<T: serde::Serialize>(&self, key: &str, value: &T) {
        if let Ok(mut kv) = self.kv.lock() {
            let _ = kv.write(key, value);
        }
    }

    fn save_params(&self) {
        self.write(PARAMS_KEY, &self.params);
    }

    fn save_history(&mut self) {
        conversation::trim(&mut self.history);
        let key = self.conversation.clone();
        self.write(&key, &self.history);
    }

    fn checks_key(&self) -> String {
        format!("{}:checks", self.conversation)
    }

    /// Projets du coffre, dans l’ordre des notes (`projects` de la 0.8.2).
    pub fn projects(&self) -> Vec<Project> {
        self.vault.notes().iter().filter_map(|n| Project::from_path(&n.path)).collect()
    }

    /// Note retenue pour cette conversation : celles du projet, ou tout le coffre.
    fn in_context(&self, path: &str) -> bool {
        Project::from_path(&self.project).is_none_or(|p| p.contains(path))
    }

    /// `switchConversation` : garde le brouillon de la conversation quittée, relit l’autre.
    pub fn switch_conversation(&mut self, project: &str, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let project = self.projects().into_iter().find(|p| p.path == project).map(|p| p.path).unwrap_or_default();
        let key = conversation_key(&self.vault_key, &project);
        self.project = project;
        if key == self.conversation {
            return cx.notify();
        }
        let leaving = Draft {
            prompt: self.prompt.read(cx).text().to_owned(),
            notes: std::mem::take(&mut self.notes),
            facts: std::mem::take(&mut self.chosen_facts),
            attachments: std::mem::take(&mut self.attachments),
            history: self.include_history,
        };
        self.drafts.insert(std::mem::replace(&mut self.conversation, key.clone()), leaving);
        let draft = self.drafts.remove(&key).unwrap_or_default();
        self.prompt.update(cx, |p, cx| p.set_text(&draft.prompt, cx));
        (self.notes, self.chosen_facts, self.attachments, self.include_history) = (draft.notes, draft.facts, draft.attachments, draft.history);
        (self.history, self.cases) = {
            let kv = self.kv.lock().expect("stockage local");
            (kv.read::<Vec<Entry>>(&key).unwrap_or_default(), kv.read::<Vec<Case>>(&format!("{key}:checks")).unwrap_or_default())
        };
        self.audit = None;
        self.error = None;
        cx.notify();
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.error = None;
        cx.notify();
    }

    pub fn set_provider(&mut self, p: Provider, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        self.params.provider = p.id().into();
        if self.compare == Some(p) {
            self.compare = None;
        }
        self.found.clear();
        self.save_params();
        let model = self.params.model(p).to_owned();
        self.model.update(cx, |m, cx| m.set_text(model, cx));
        cx.notify();
    }

    pub fn set_length(&mut self, length: Length, cx: &mut Context<Self>) {
        self.params.length = Some(length.id().into());
        self.save_params();
        cx.notify();
    }

    pub fn set_model(&mut self, model: &str, cx: &mut Context<Self>) {
        let model = model.to_owned();
        let p = self.params.provider();
        self.params.models.insert(p.id().into(), model.clone());
        self.save_params();
        self.model.update(cx, |m, cx| m.set_text(model, cx));
    }

    pub fn add_current_note(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.current.clone().filter(|p| !self.notes.contains(p) && self.in_context(p)) {
            self.notes.push(path);
            cx.notify();
        }
    }

    pub fn attach(&mut self, name: String, bytes: &[u8], cx: &mut Context<Self>) {
        match std::str::from_utf8(bytes) {
            Ok(text) if text.chars().count() <= MAX_ATTACHMENT => {
                self.attachments.push(Attachment { name, text: text.to_owned() });
                self.error = None;
            }
            Ok(_) => self.error = Some("Pièce jointe trop longue : 200 000 caractères au plus".into()),
            Err(_) => self.error = Some("Seuls les fichiers texte peuvent être joints".into()),
        }
        cx.notify();
    }

    pub fn add_fact(&mut self, cx: &mut Context<Self>) {
        let text = self.fact.read(cx).text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let id = new_id();
        self.facts.push(Fact { id: id.clone(), text });
        self.chosen_facts.insert(id);
        self.write(FACTS_KEY, &self.facts);
        self.fact.update(cx, |f, cx| f.set_text("", cx));
        cx.notify();
    }

    pub fn delete_fact(&mut self, id: &str, cx: &mut Context<Self>) {
        self.facts.retain(|f| f.id != id);
        self.chosen_facts.remove(id);
        self.write(FACTS_KEY, &self.facts);
        cx.notify();
    }

    fn fail(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        cx.notify();
    }

    /// Liste des modèles du fournisseur (`Tester`).
    pub fn test(&mut self, cx: &mut Context<Self>) {
        let p = self.params.provider();
        let key = match self.keys.get(p) {
            Ok(k) => k,
            Err(e) => return self.fail(e, cx),
        };
        if !p.local() && key.is_empty() {
            return self.fail(format!("Ajoute la clé de {} dans l’onglet Clés", p.label()), cx);
        }
        let ends = self.ends.clone();
        self.status = Some("Test de la connexion…".into());
        self.error = None;
        let task = cx.background_spawn(async move { test_provider(p, &key, &ends) });
        self.testing = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(models) => {
                        this.status = Some(format!("Connexion établie · {} modèle{} trouvé{}", models.len(), plural(models.len()), plural(models.len())));
                        this.found = models;
                    }
                    Err(e) => {
                        this.status = None;
                        this.error = Some(e);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Envoi : mêmes vérifications et même texte que la 0.8.2, puis un fournisseur après l’autre.
    pub fn send(&mut self, cx: &mut Context<Self>) {
        let prompt = self.prompt.read(cx).text().trim().to_owned();
        if prompt.is_empty() || self.job.is_some() {
            return;
        }
        let first = self.params.provider();
        let providers: Vec<Provider> = std::iter::once(first).chain(self.compare.filter(|c| *c != first)).collect();
        let mut plan = Vec::new();
        for p in &providers {
            let key = match self.keys.get(*p) {
                Ok(k) => k,
                Err(e) => return self.fail(e, cx),
            };
            if !p.local() && key.is_empty() {
                return self.fail(format!("Ajoute la clé de {} dans l’onglet Clés", p.label()), cx);
            }
            let model = self.params.model(*p).to_owned();
            if model.is_empty() {
                return self.fail(format!("Indique le modèle à utiliser pour {}", p.label()), cx);
            }
            plan.push((*p, model, key));
        }
        let notes: Vec<(String, String)> =
            self.vault.notes().iter().filter(|n| self.notes.contains(&n.path) && self.in_context(&n.path)).map(|n| (n.path.clone(), n.text.clone())).collect();
        let facts: Vec<&Fact> = self.facts.iter().filter(|f| self.chosen_facts.contains(&f.id)).collect();
        let length = self.params.length();
        let sent = Sent { history: self.include_history.then_some(self.history.as_slice()), notes, facts, attachments: &self.attachments, project: Project::from_path(&self.project).map(|p| p.title).unwrap_or_default() };
        let (messages, provenance) = match compose(&prompt, &sent, length) {
            Ok(r) => r,
            Err(e) => return self.fail(e, cx),
        };
        self.error = None;
        self.status = None;
        self.cancel_requested = false;
        self.attachments.clear();
        self.prompt.update(cx, |p, cx| p.set_text("", cx));
        self.history.push(Entry::user(prompt, now_ms()));
        self.save_history();
        let ends = self.ends.clone();
        self.work = Some(cx.spawn(async move |this, cx| {
            let mut errors = Vec::new();
            for (provider, model, key) in plan {
                let cancel = Arc::new(Cancel::new(DEADLINE));
                let (tx, rx) = std::sync::mpsc::channel::<Flow>();
                let started = this.update(cx, |this, cx| {
                    if this.cancel_requested {
                        return false;
                    }
                    this.job = Some(Job { provider, latest: String::new(), cancel: cancel.clone() });
                    cx.notify();
                    true
                });
                if !matches!(started, Ok(true)) {
                    break;
                }
                let messages = messages.clone();
                let ends = ends.clone();
                std::thread::spawn(move || {
                    let chat = Chat { provider, model: &model, messages: &messages, key: &key, max_tokens: length.tokens() };
                    let sink = tx.clone();
                    let result = stream_chat(&chat, &ends, &cancel, &mut |t| {
                        let _ = sink.send(Flow::Text(t.to_owned()));
                    });
                    let _ = tx.send(Flow::End(result));
                });
                // Le fil réseau ne réveille jamais l’interface : elle relève le texte reçu
                // toutes les 16 ms, ce qui regroupe aussi les petits morceaux.
                let end = loop {
                    let mut batch = String::new();
                    let mut end = None;
                    loop {
                        match rx.try_recv() {
                            Ok(Flow::Text(t)) => batch.push_str(&t),
                            Ok(Flow::End(r)) => {
                                end = Some(r);
                                break;
                            }
                            Err(std::sync::mpsc::TryRecvError::Empty) => break,
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                end = Some(Err("Réponse interrompue".to_owned()));
                                break;
                            }
                        }
                    }
                    if !batch.is_empty() {
                        let _ = this.update(cx, |this, cx| {
                            if let Some(job) = this.job.as_mut() {
                                job.latest.push_str(&batch);
                            }
                            cx.notify();
                        });
                    }
                    if let Some(end) = end {
                        break end;
                    }
                    cx.background_executor().timer(std::time::Duration::from_millis(16)).await;
                };
                let model_name = provenance.clone();
                let _ = this.update(cx, |this, cx| {
                    let job = this.job.take();
                    let interrupted = match &end {
                        Ok(done) => done.cancelled,
                        Err(e) => {
                            errors.push(format!("{} · {e}", provider.label()));
                            true
                        }
                    };
                    if interrupted {
                        this.cancel_requested |= end.as_ref().is_ok_and(|d| d.cancelled);
                    }
                    if let Some(job) = job.filter(|j| !j.latest.is_empty()) {
                        let mut origin = model_name;
                        origin.model = this.params.model(provider).to_owned();
                        this.history.push(Entry {
                            role: "assistant".into(),
                            text: job.latest,
                            provider: Some(format!("{}{}", provider.label(), if interrupted { " · réponse interrompue" } else { "" })),
                            date: now_ms(),
                            provenance: Some(origin),
                        });
                        this.save_history();
                    }
                    cx.notify();
                });
                if matches!(this.update(cx, |this, _| this.cancel_requested), Ok(true)) {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                if this.cancel_requested {
                    this.status = Some("Réponse interrompue".into());
                }
                if !errors.is_empty() {
                    this.error = Some(errors.join(" / "));
                }
                this.job = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.cancel_requested = true;
        if let Some(job) = &self.job {
            job.cancel.stop();
        }
        cx.notify();
    }

    /// Lit la dernière réponse à voix haute, ou l’arrête.
    pub fn read_aloud(&mut self, cx: &mut Context<Self>) {
        let voice = voix::shared(cx);
        if voice.read(cx).reads(Source::Answer) {
            return voice.update(cx, |v, cx| v.stop(cx));
        }
        let Some(last) = self.history.iter().rfind(|e| !e.is_user()) else { return };
        let lines = markdown::readable(&last.text).0.iter().flat_map(|(_, text)| voix::sentences(text)).collect();
        voice.update(cx, |v, cx| v.start(Source::Answer, lines, cx));
    }

    pub fn export(&mut self, cx: &mut Context<Self>) {
        if self.history.is_empty() {
            return self.fail("La conversation est vide", cx);
        }
        cx.emit(AssistantEvent::Export(conversation::markdown(&self.history)));
    }

    pub fn save_key(&mut self, cx: &mut Context<Self>) {
        let key = self.key.read(cx).text().to_owned();
        let p = self.key_for;
        match self.keys.set(p, &key) {
            Ok(()) => {
                self.status = Some(if key.trim().is_empty() { format!("Clé de {} retirée", p.label()) } else { format!("Clé de {} enregistrée", p.label()) });
                self.error = None;
                self.key.update(cx, |k, cx| k.set_text("", cx));
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }

    pub fn remove_key(&mut self, p: Provider, cx: &mut Context<Self>) {
        self.key_for = p;
        self.key.update(cx, |k, cx| k.set_text("", cx));
        self.save_key(cx);
    }

    pub fn add_case(&mut self, cx: &mut Context<Self>) {
        if self.cases.len() >= 20 {
            return self.fail("Cette conversation contient déjà vingt cas de vérification", cx);
        }
        let (name, must, avoid) = (self.case_name.read(cx).text().to_owned(), self.case_must.read(cx).text().to_owned(), self.case_avoid.read(cx).text().to_owned());
        match Case::new(new_id(), &name, &must, &avoid) {
            Ok(case) => {
                self.cases.push(case);
                self.write(&self.checks_key(), &self.cases);
                self.audit = None;
                self.error = None;
                for e in [&self.case_name, &self.case_must, &self.case_avoid] {
                    e.update(cx, |e, cx| e.set_text("", cx));
                }
            }
            Err(e) => self.error = Some(e.into()),
        }
        cx.notify();
    }

    pub fn remove_case(&mut self, id: &str, cx: &mut Context<Self>) {
        self.cases.retain(|c| c.id != id);
        self.write(&self.checks_key(), &self.cases);
        self.audit = None;
        cx.notify();
    }

    /// Vérifie la dernière réponse avec tous les cas.
    pub fn check_last(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.history.iter().rposition(|e| !e.is_user()) else {
            return self.fail("Choisis une réponse et enregistre au moins un cas", cx);
        };
        if self.cases.is_empty() {
            return self.fail("Choisis une réponse et enregistre au moins un cas", cx);
        }
        self.audit = Some((index, audit(&self.history[index].text, &self.cases)));
        self.error = None;
        cx.notify();
    }
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

fn field(editor: &Entity<TextEditor>, min_h: f32, cx: &App) -> impl IntoElement {
    let t = cx.theme();
    div()
        .min_h(px(min_h))
        .px(space::S3)
        .py(space::S2)
        .flex()
        .items_center()
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(t.hairline_strong)
        .bg(t.raised)
        .child(div().flex_1().child(editor.clone()))
}

fn side_title(text: &'static str, cx: &App) -> impl IntoElement {
    let t = cx.theme();
    div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text_secondary).child(text)
}

impl Assistant {
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let tabs = [(Tab::Conversation, "Conversation"), (Tab::Verifier, "Vérifier"), (Tab::Cles, "Clés")];
        let selected = tabs.iter().position(|(k, _)| *k == self.tab).unwrap_or(0);
        div()
            .flex_none()
            .h(px(64.))
            .px(space::S6)
            .flex()
            .items_center()
            .gap(space::S3)
            .border_b_1()
            .border_color(t.hairline)
            .child(icon(Icon::Messages, 18., t.text_secondary))
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(tr("Assistant", cx)))
            .child(meta(Project::from_path(&self.project).map_or_else(|| GENERAL.to_owned(), |p| p.title), cx))
            .child(div().flex_1())
            .child(segmented(
                "assistant-onglets",
                tabs.iter().map(|(tab, label)| {
                    let tab = *tab;
                    (
                        SharedString::from(*label),
                        div().id(SharedString::from(format!("assistant-onglet-{label}"))).on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx))),
                    )
                }),
                selected,
                cx,
            ))
            .child(icon_button("assistant-fermer", Icon::X, "Fermer", cx).on_click(cx.listener(|_, _, _, cx| cx.emit(AssistantEvent::Close))))
    }

    fn messages(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut log = div().flex().flex_col().gap(space::S4);
        if self.history.is_empty() && self.job.is_none() {
            log = log.child(
                div()
                    .p(space::S6)
                    .rounded(radius::CARD)
                    .border_1()
                    .border_color(t.hairline)
                    .bg(t.card)
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().font_family(font::DISPLAY).text_size(px(22.)).text_color(t.text).child(tr("Commencer une conversation", cx)))
                    .child(div().text_size(px(14.)).text_color(t.text_secondary).child(
                        "Écris ta question ci-dessous. Rien ne part avant Envoyer, et seul le contexte que tu choisis à droite accompagne ton message",
                    )),
            );
        }
        let start = self.history.len().saturating_sub(60);
        let last = self.history.iter().rposition(|e| !e.is_user());
        let voice = voix::shared(cx);
        let (reads, said) = voice.read_with(cx, |v, _| (v.reads(Source::Answer), v.status(Source::Answer)));
        for (i, e) in self.history.iter().enumerate().skip(start) {
            let mut bubble = div()
                .id(SharedString::from(format!("assistant-message-{i}")))
                .flex()
                .flex_col()
                .gap(space::S2)
                .p(space::S4)
                .rounded(radius::CARD)
                .border_1()
                .border_color(t.hairline)
                .when(e.is_user(), |d| d.bg(t.raised).ml(px(96.)))
                .when(!e.is_user(), |d| d.bg(t.card).mr(px(48.)))
                .child(div().text_size(px(12.)).font_family(font::MONO).text_color(t.text_muted).child(e.author().to_owned()));
            bubble = if e.is_user() {
                bubble.child(div().text_size(px(15.)).text_color(t.text).child(e.text.clone()))
            } else {
                bubble.child(markdown::render(SharedString::from(format!("assistant-texte-{i}")), &e.text, None, cx))
            };
            if let Some(p) = &e.provenance {
                bubble = bubble.child(meta(format!("Origine · {}", p.label()), cx));
            }
            if Some(i) == last && self.job.is_none() {
                let (glyph, label) = if reads { (Icon::Stop, "Arrêter la lecture") } else { (Icon::Play, "Écouter la réponse") };
                bubble = bubble.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::S2)
                        .ml(px(-8.))
                        .child(icon_button("assistant-ecouter", glyph, label, cx).on_click(cx.listener(|this, _, _, cx| this.read_aloud(cx))))
                        .child(div().text_size(px(13.)).text_color(t.text_secondary).child(if said.is_empty() { label } else { said })),
                );
            }
            log = log.child(bubble);
        }
        if let Some(job) = &self.job {
            let text = if job.latest.is_empty() { "En attente…".to_owned() } else { job.latest.clone() };
            log = log.child(
                div()
                    .id("assistant-flux")
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .p(space::S4)
                    .mr(px(48.))
                    .rounded(radius::CARD)
                    .border_1()
                    .border_color(t.hairline_strong)
                    .bg(t.card)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .child(working_star("assistant-etoile", 14., t.accent, self.reduced_motion))
                            .child(div().text_size(px(12.)).font_family(font::MONO).text_color(t.text_muted).child(job.provider.label())),
                    )
                    .child(div().text_size(px(15.)).text_color(t.text).child(text)),
            );
        }
        log.into_any_element()
    }

    fn side(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let current = self.params.provider();
        let busy = self.job.is_some();
        let providers = Provider::ALL.iter().map(|p| {
            let p = *p;
            let selected = p == current;
            let ready = p.local() || self.keys.has(p);
            div()
                .id(SharedString::from(format!("assistant-fournisseur-{}", p.id())))
                .h(px(34.))
                .px(space::S3)
                .flex()
                .items_center()
                .gap(space::S2)
                .rounded(radius::CONTROL)
                .text_size(px(14.))
                .text_color(if selected { t.text } else { t.text_secondary })
                .when(selected, |d| d.bg(t.raised).border_1().border_color(t.hairline_strong))
                .when(!busy, |d| d.cursor_pointer().hover(|s| s.bg(t.raised)))
                .child(div().flex_1().child(p.label()))
                .child(meta(if p.local() { "sans clé" } else if ready { "clé prête" } else { "clé à ajouter" }, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.set_provider(p, cx)))
        });
        let notice = if current.local() {
            "Ollama sur 127.0.0.1:11434".to_owned()
        } else {
            format!("Envoyer transmet ton message et le contexte choisi à {}. L’API peut être facturée séparément", current.label())
        };
        let found = self.found.iter().take(8).enumerate().map(|(i, m)| {
            let m = m.clone();
            div()
                .id(SharedString::from(format!("assistant-modele-{i}")))
                .px(space::S2)
                .py(px(2.))
                .rounded(radius::KEYCAP)
                .font_family(font::MONO)
                .text_size(px(12.))
                .text_color(t.text_secondary)
                .cursor_pointer()
                .hover(|s| s.bg(t.raised))
                .child(m.clone())
                .on_click(cx.listener(move |this, _, _, cx| this.set_model(&m, cx)))
        });
        let compare_items = std::iter::once(None).chain(Provider::ALL.into_iter().filter(|p| *p != current).map(Some));
        let compare = compare_items.map(|c| {
            let label = c.map_or("Non", |p| p.label());
            let selected = self.compare == c;
            div()
                .id(SharedString::from(format!("assistant-comparer-{label}")))
                .px(space::S2)
                .h(px(28.))
                .flex()
                .items_center()
                .rounded(radius::KEYCAP)
                .text_size(px(13.))
                .text_color(if selected { t.text } else { t.text_muted })
                .when(selected, |d| d.bg(t.raised))
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.compare = c;
                    cx.notify();
                }))
        });
        let mut context = div().flex().flex_col().gap(space::S2);
        context = context.child(
            div()
                .id("assistant-historique")
                .flex()
                .items_center()
                .gap(space::S2)
                .cursor_pointer()
                .text_size(px(14.))
                .text_color(t.text)
                .child(icon(if self.include_history { Icon::CircleCheck } else { Icon::History }, 16., t.text_secondary))
                .child(tr("Inclure les 20 derniers messages", cx))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.include_history = !this.include_history;
                    cx.notify();
                })),
        );
        if self.current.as_ref().is_some_and(|c| !self.notes.contains(c) && self.in_context(c)) {
            context = context.child(
                button("assistant-note", "Ajouter la note ouverte", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.add_current_note(cx))),
            );
        }
        for (i, path) in self.notes.iter().enumerate() {
            let p = path.clone();
            context = context.child(
                chip(SharedString::from(format!("assistant-retirer-note-{i}")), Icon::File, path.trim_end_matches(".md").to_owned(), cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.notes.retain(|n| n != &p);
                        cx.notify();
                    },
                )),
            );
        }
        for (i, a) in self.attachments.iter().enumerate() {
            context = context.child(chip(SharedString::from(format!("assistant-retirer-fichier-{i}")), Icon::File, a.name.clone(), cx).on_click(cx.listener(
                move |this, _, _, cx| {
                    if i < this.attachments.len() {
                        this.attachments.remove(i);
                    }
                    cx.notify();
                },
            )));
        }
        for f in &self.facts {
            let id = f.id.clone();
            let on = self.chosen_facts.contains(&f.id);
            let del = f.id.clone();
            context = context.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(
                        div()
                            .id(SharedString::from(format!("assistant-fait-{}", f.id)))
                            .flex_1()
                            .flex()
                            .gap(space::S2)
                            .cursor_pointer()
                            .text_size(px(14.))
                            .text_color(if on { t.text } else { t.text_secondary })
                            .child(icon(if on { Icon::CircleCheck } else { Icon::Lightbulb }, 16., t.text_secondary))
                            .child(f.text.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.chosen_facts.remove(&id) {
                                    this.chosen_facts.insert(id.clone());
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        icon_button(SharedString::from(format!("assistant-oublier-{}", f.id)), Icon::Trash, "Oublier ce fait", cx)
                            .on_click(cx.listener(move |this, _, _, cx| this.delete_fact(&del, cx))),
                    ),
            );
        }
        context = context.child(field(&self.fact, 36., cx)).child(
            button("assistant-ajouter-fait", "Retenir ce fait", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.add_fact(cx))),
        );
        let conversations = std::iter::once((String::new(), GENERAL.to_owned())).chain(self.projects().into_iter().map(|p| (p.path, p.title))).enumerate().map(|(i, (path, title))| {
            let selected = path == self.project;
            div()
                .id(("assistant-conversation", i))
                .h(px(32.))
                .px(space::S3)
                .flex()
                .items_center()
                .rounded(radius::CONTROL)
                .text_size(px(14.))
                .text_color(if selected { t.text } else { t.text_secondary })
                .when(selected, |d| d.bg(t.raised).border_1().border_color(t.hairline_strong))
                .when(!busy, |d| d.cursor_pointer().hover(|s| s.bg(t.raised)))
                .aria_selected(selected)
                .child(div().truncate().child(title))
                .on_click(cx.listener(move |this, _, _, cx| this.switch_conversation(&path, cx)))
        });
        div()
            .w(px(300.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::S5)
            .child(div().flex().flex_col().gap(space::S2).child(side_title("Conversation", cx)).child(div().flex().flex_col().gap(px(2.)).children(conversations)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(side_title("Modèle et connexion", cx))
                    .child(div().flex().flex_col().gap(space::S1).children(providers))
                    .child(field(&self.model, 36., cx))
                    .child(div().flex().flex_wrap().gap(space::S1).children(found))
                    .child(button("assistant-tester", "Tester la connexion", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.test(cx))))
                    .child(meta(notice, cx)),
            )
            .child(div().flex().flex_col().gap(space::S2).child(side_title("Comparer avec", cx)).child(div().flex().flex_wrap().gap(space::S1).children(compare)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(side_title("Contexte à envoyer", cx))
                    .child(meta(format!("{} élément{} choisi{}", self.chosen_count(), plural(self.chosen_count()), plural(self.chosen_count())), cx))
                    .child(context),
            )
            .into_any_element()
    }

    pub fn chosen_count(&self) -> usize {
        self.notes.len() + self.chosen_facts.len() + self.attachments.len() + usize::from(self.include_history)
    }

    fn conversation_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .gap(space::S6)
            .child(div().flex_1().min_w(px(0.)).child(self.messages(cx)))
            .child(self.side(cx))
            .into_any_element()
    }

    fn checks_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut list = div().flex().flex_col().gap(space::S2);
        if self.cases.is_empty() {
            list = list.child(meta("Aucun cas pour l’instant. Un cas liste des phrases que la réponse doit contenir ou éviter", cx));
        }
        for case in &self.cases {
            let id = case.id.clone();
            let detail = format!("{} à trouver · {} à éviter", case.must.len(), case.avoid.len());
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .px(space::S3)
                    .h(px(40.))
                    .rounded(radius::CONTROL)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.hairline)
                    .child(icon(Icon::ListChecks, 16., t.text_secondary))
                    .child(div().flex_1().text_size(px(14.)).text_color(t.text).child(case.name.clone()))
                    .child(meta(detail, cx))
                    .child(
                        icon_button(SharedString::from(format!("assistant-cas-retirer-{}", case.id)), Icon::Trash, "Retirer ce cas", cx)
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_case(&id, cx))),
                    ),
            );
        }
        let mut result = div().flex().flex_col().gap(space::S2);
        if let Some((index, cases)) = &self.audit {
            let checks: Vec<&conversation::Check> = cases.iter().flat_map(|(_, c)| c).collect();
            let passed = checks.iter().filter(|c| c.passed).count();
            result = result.child(
                div()
                    .font_family(font::DISPLAY)
                    .text_size(px(22.))
                    .text_color(t.text)
                    .child(format!("{passed} sur {} contrôles réussis", checks.len())),
            );
            result = result.child(meta(format!("Réponse n° {} · {}", index + 1, self.history[*index].author()), cx));
            for (name, checks) in cases {
                for c in checks {
                    result = result.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .text_size(px(14.))
                            .text_color(if c.passed { t.text } else { t.text_secondary })
                            .child(icon(if c.passed { Icon::CircleCheck } else { Icon::Alert }, 16., if c.passed { t.text_secondary } else { t.accent }))
                            .child(format!("{name} · {} « {} »", c.expected, c.value)),
                    );
                }
            }
        }
        div()
            .flex()
            .gap(space::S6)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(space::S4)
                    .child(side_title("Cas de vérification", cx))
                    .child(list)
                    .child(result),
            )
            .child(
                div()
                    .w(px(300.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(side_title("Nouveau cas", cx))
                    .child(field(&self.case_name, 36., cx))
                    .child(field(&self.case_must, 72., cx))
                    .child(field(&self.case_avoid, 72., cx))
                    .child(button("assistant-cas-ajouter", "Enregistrer le cas", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.add_case(cx)))),
            )
            .into_any_element()
    }

    fn keys_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let rows = Provider::ALL.into_iter().filter(|p| !p.local()).map(|p| {
            let has = self.keys.has(p);
            let selected = self.key_for == p;
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .p(space::S4)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(if selected { t.hairline_strong } else { t.hairline })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::S3)
                        .child(icon(Icon::KeyRound, 16., t.text_secondary))
                        .child(div().flex_1().text_size(px(15.)).text_color(t.text).child(p.label()))
                        .child(meta(if has { "Clé enregistrée" } else { "Aucune clé" }, cx))
                        .when(has, |d| {
                            d.child(
                                button(SharedString::from(format!("assistant-cle-retirer-{}", p.id())), "Retirer", ButtonKind::Ghost, cx)
                                    .on_click(cx.listener(move |this, _, _, cx| this.remove_key(p, cx))),
                            )
                        })
                        .when(!selected, |d| {
                            d.child(
                                button(SharedString::from(format!("assistant-cle-choisir-{}", p.id())), if has { "Remplacer" } else { "Ajouter" }, ButtonKind::Secondary, cx)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.key_for = p;
                                        this.key.update(cx, |k, cx| k.set_text("", cx));
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .when(selected, |d| {
                    d.child(field(&self.key, 36., cx)).child(
                        div().flex().justify_end().child(
                            button("assistant-cle-enregistrer", "Enregistrer la clé", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.save_key(cx))),
                        ),
                    )
                })
        });
        div()
            .flex()
            .flex_col()
            .gap(space::S3)
            .max_w(px(640.))
            .child(meta("Les clés sont protégées par Windows et ne s’affichent plus une fois enregistrées. Ollama tourne sur ton ordinateur et n’en demande pas", cx))
            .children(rows)
            .into_any_element()
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let mut left = div().flex_1().min_w(px(0.)).flex().items_center();
        if let Some(e) = &self.error {
            left = left.child(div().flex().items_center().gap(space::S2).text_size(px(13.)).text_color(t.text).child(icon(Icon::Alert, 16., t.accent)).child(e.clone()));
        } else if let Some(s) = &self.status {
            left = left.child(meta(s.clone(), cx));
        }
        let mut bar = div().flex_none().px(space::S6).py(space::S3).flex().flex_col().gap(space::S3).border_t_1().border_color(t.hairline);
        if self.tab == Tab::Conversation {
            let length = self.params.length();
            let lengths = Length::ALL.iter().map(|l| {
                let l = *l;
                (SharedString::from(l.label()), div().id(SharedString::from(format!("assistant-longueur-{}", l.id()))).on_click(cx.listener(move |this, _, _, cx| this.set_length(l, cx))))
            });
            let selected = Length::ALL.iter().position(|l| *l == length).unwrap_or(0);
            let action = if self.job.is_some() {
                button("assistant-arreter", "Arrêter", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.stop(cx))).into_any_element()
            } else {
                button("assistant-envoyer", "Envoyer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.send(cx))).into_any_element()
            };
            bar = bar.child(field(&self.prompt, 64., cx)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(segmented("assistant-longueurs", lengths, selected, cx))
                    .child(left)
                    .child(button("assistant-joindre", "Joindre", ButtonKind::Ghost, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(AssistantEvent::Attach))))
                    .child(button("assistant-exporter", "Markdown", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export(cx))))
                    .child(action),
            );
        } else if self.tab == Tab::Verifier {
            bar = bar.child(
                div().h(px(48.)).flex().items_center().gap(space::S2).child(left).child(
                    button("assistant-verifier", "Vérifier la dernière réponse", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.check_last(cx))),
                ),
            );
        } else {
            bar = bar.child(div().h(px(48.)).flex().items_center().child(left));
        }
        bar
    }
}

impl Render for Assistant {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.tab {
            Tab::Conversation => self.conversation_tab(cx),
            Tab::Verifier => self.checks_tab(cx),
            Tab::Cles => self.keys_tab(cx),
        };
        div()
            .key_context("Feuille")
            .size_full()
            .flex()
            .flex_col()
            .font_family(font::UI)
            .child(self.header(cx))
            .child(div().id("assistant-contenu").flex_1().min_h(px(0.)).overflow_y_scroll().px(space::S6).py(space::S5).child(body))
            .child(self.footer(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asterelle_agents::providers::simulated;
    use gpui::TestAppContext;

    fn open(cx: &mut TestAppContext, ends: Endpoints, kv: Kv) -> (Entity<Assistant>, &mut gpui::VisualTestContext) {
        cx.update(|cx| cx.set_global(asterelle_ui::theme::Theme::nuit()));
        let vault = Arc::new(asterelle_core::demo::vault());
        let keys = Keys::new(Secrets::system(), None);
        cx.add_window_view(move |_, cx| Assistant::new(Arc::new(Mutex::new(kv)), keys, ends, vault, cx))
    }

    fn wait(cx: &mut gpui::VisualTestContext, a: &Entity<Assistant>) {
        for _ in 0..400 {
            cx.run_until_parked();
            if a.read_with(cx, |a, _| a.job.is_none() && a.work.as_ref().is_some()) {
                std::thread::sleep(std::time::Duration::from_millis(20));
                cx.executor().advance_clock(std::time::Duration::from_millis(20));
                cx.run_until_parked();
                if a.read_with(cx, |a, _| a.job.is_none()) {
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            cx.executor().advance_clock(std::time::Duration::from_millis(20));
        }
        panic!("réponse jamais terminée");
    }

    #[gpui::test]
    fn a_question_streams_through_the_simulated_server_and_keeps_its_origin(cx: &mut TestAppContext) {
        let (base, seen) = simulated::serve(simulated::assistant(0));
        let (a, cx) = open(cx, Endpoints::all(&base), Kv::memory());
        a.update(cx, |a, cx| {
            a.set_model("llama3.2:3b", cx);
            a.prompt.update(cx, |p, cx| p.set_text("Résume la note", cx));
            a.current = Some(a.vault.notes()[0].path.clone());
            a.add_current_note(cx);
            a.send(cx);
            assert!(a.prompt.read(cx).text().is_empty(), "le message part et le champ se vide");
        });
        wait(cx, &a);
        a.read_with(cx, |a, _| {
            assert_eq!(a.error, None);
            assert_eq!(a.history.len(), 2);
            assert_eq!(a.history[1].provider.as_deref(), Some("Ollama local"));
            assert!(a.history[1].text.contains("et le contexte que tu as choisi"), "{}", a.history[1].text);
            let origin = a.history[1].provenance.as_ref().unwrap();
            assert_eq!(origin.model, "llama3.2:3b");
            assert_eq!(origin.notes.len(), 1);
            let saved = a.kv.lock().unwrap().read::<Vec<Entry>>(HISTORY_KEY).unwrap();
            assert_eq!(saved.len(), 2, "historique gardé sous la clé de la 0.8.2");
        });
        assert!(seen.lock().unwrap()[0].line.starts_with("POST /api/chat"));
    }

    #[gpui::test]
    fn the_last_answer_is_read_aloud(cx: &mut TestAppContext) {
        let mut kv = Kv::memory();
        kv.write(HISTORY_KEY, serde_json::json!([
            { "role": "assistant", "text": "Ancienne.", "date": 1 },
            { "role": "assistant", "text": "**Bonjour.** Voici la suite.", "date": 2 },
            { "role": "user", "text": "Merci", "date": 3 }
        ]))
        .unwrap();
        let (a, cx) = open(cx, Endpoints::all("http://127.0.0.1:9"), kv);
        let voice = cx.update(|_, cx| voix::shared(cx));
        let fake = std::rc::Rc::new(voix::tests::Fake::default());
        voice.update(cx, |v, _| v.use_speaker(fake.clone()));
        a.update(cx, |a, cx| a.read_aloud(cx));
        fake.finish(Ok(()));
        cx.run_until_parked();
        a.update(cx, |a, cx| a.read_aloud(cx));
        assert_eq!(*fake.said.borrow(), ["1 Bonjour.", "1 Voici la suite.", "arrêt"]);
    }

    #[gpui::test]
    fn each_project_keeps_its_own_conversation_like_0_8_2(cx: &mut TestAppContext) {
        use asterelle_core::Note;
        let (base, seen) = simulated::serve(simulated::assistant(0));
        let mut kv = Kv::memory();
        kv.write(HISTORY_KEY, serde_json::json!([{"role":"user","text":"Général","date":1}])).unwrap();
        let (a, cx) = open(cx, Endpoints::all(&base), kv);
        let fiche = "Projets/Jeux/Phare/Phare.md";
        a.update(cx, |a, cx| {
            let vault = Arc::new(Vault::new(vec![
                Note::new(fiche, "# Phare\n", 1),
                Note::new("Projets/Jeux/Phare/Idées.md", "# Idées\nUn phare dans la brume", 2),
                Note::new("Journal/Lundi.md", "# Lundi\n", 3),
            ]));
            a.set_vault(vault, "coffre-a", Some("Journal/Lundi.md".into()), cx);
            assert_eq!(a.projects().iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Phare"]);
            a.prompt.update(cx, |p, cx| p.set_text("Brouillon général", cx));
            a.include_history = true;
            a.switch_conversation(fiche, cx);
            assert_eq!(a.project, fiche);
            assert!(a.history.is_empty(), "la conversation du projet part vide");
            assert!(a.prompt.read(cx).text().is_empty() && !a.include_history, "le brouillon reste dans la conversation générale");
            a.add_current_note(cx);
            assert!(a.notes.is_empty(), "une note hors du projet n’entre pas dans son contexte");
            a.current = Some("Projets/Jeux/Phare/Idées.md".into());
            a.add_current_note(cx);
            assert_eq!(a.notes, ["Projets/Jeux/Phare/Idées.md"]);
            a.set_model("llama3.2:3b", cx);
            a.prompt.update(cx, |p, cx| p.set_text("Propose un niveau", cx));
            a.send(cx);
        });
        wait(cx, &a);
        let key = conversation_key("coffre-a", fiche);
        assert_eq!(key, r#"project-conversation:["coffre-a","Projets/Jeux/Phare/Phare.md"]"#);
        a.update(cx, |a, cx| {
            assert_eq!(a.error, None);
            let origin = a.history[1].provenance.as_ref().unwrap();
            assert_eq!((origin.project.as_str(), origin.notes.len()), ("Phare", 1));
            assert_eq!(a.kv.lock().unwrap().read::<Vec<Entry>>(&key).unwrap().len(), 2);
            assert_eq!(a.kv.lock().unwrap().read::<Vec<Entry>>(HISTORY_KEY).unwrap().len(), 1, "la conversation générale ne bouge pas");
            a.switch_conversation("", cx);
            assert_eq!((a.history.len(), a.prompt.read(cx).text(), a.include_history), (1, "Brouillon général", true));
            a.switch_conversation(fiche, cx);
            assert_eq!(a.history.len(), 2);
            // Un autre coffre ramène à la conversation générale.
            let other = Arc::new(Vault::new(vec![Note::new(fiche, "# Phare\n", 1)]));
            a.set_vault(other, "coffre-b", None, cx);
            assert_eq!((a.project.as_str(), a.history.len()), ("", 1));
        });
        assert!(seen.lock().unwrap()[0].body.contains("NOTE Projets/Jeux/Phare/Idées.md"));
    }

    #[gpui::test]
    fn keys_and_models_are_checked_before_sending_and_comparison_runs_both(cx: &mut TestAppContext) {
        let (base, seen) = simulated::serve(simulated::assistant(0));
        let (a, cx) = open(cx, Endpoints::all(&base), Kv::memory());
        a.update(cx, |a, cx| {
            a.set_provider(Provider::Anthropic, cx);
            a.prompt.update(cx, |p, cx| p.set_text("Bonjour", cx));
            a.send(cx);
            assert_eq!(a.error.as_deref(), Some("Ajoute la clé de Anthropic dans l’onglet Clés"));
            a.key_for = Provider::Anthropic;
            a.key.update(cx, |k, cx| k.set_text(" sk-ant-test ", cx));
            a.save_key(cx);
            assert!(a.keys.has(Provider::Anthropic));
            assert!(a.key.read(cx).text().is_empty(), "la clé ne reste pas à l’écran");
            a.send(cx);
            assert_eq!(a.error.as_deref(), Some("Indique le modèle à utiliser pour Anthropic"));
            a.set_model("claude-simule", cx);
            a.params.models.insert("ollama".into(), "llama3.2:3b".into());
            a.compare = Some(Provider::Ollama);
            a.send(cx);
        });
        wait(cx, &a);
        a.read_with(cx, |a, _| {
            let authors: Vec<&str> = a.history.iter().map(Entry::author).collect();
            assert_eq!(authors, ["Toi", "Anthropic", "Ollama local"]);
        });
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].header("x-api-key"), Some("sk-ant-test"));
        assert!(seen[1].line.starts_with("POST /api/chat"));
    }

    #[gpui::test]
    fn stopping_keeps_the_partial_answer_marked_as_interrupted(cx: &mut TestAppContext) {
        let (base, _) = simulated::serve(simulated::assistant(60));
        let (a, cx) = open(cx, Endpoints::all(&base), Kv::memory());
        a.update(cx, |a, cx| {
            a.set_model("llama3.2:3b", cx);
            a.prompt.update(cx, |p, cx| p.set_text("Longue réponse", cx));
            a.send(cx);
        });
        for _ in 0..200 {
            cx.run_until_parked();
            if a.read_with(cx, |a, _| a.job.as_ref().is_some_and(|j| !j.latest.is_empty())) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            cx.executor().advance_clock(std::time::Duration::from_millis(20));
        }
        a.update(cx, |a, cx| a.stop(cx));
        wait(cx, &a);
        a.read_with(cx, |a, _| {
            assert_eq!(a.history.len(), 2);
            assert_eq!(a.history[1].provider.as_deref(), Some("Ollama local · réponse interrompue"));
            assert_eq!(a.status.as_deref(), Some("Réponse interrompue"));
        });
    }

    #[gpui::test]
    fn history_facts_and_checks_from_0_8_2_are_reused(cx: &mut TestAppContext) {
        let mut kv = Kv::memory();
        kv.write(HISTORY_KEY, serde_json::json!([{"role":"user","text":"Q","date":1},{"role":"assistant","text":"Ne partage pas ta clé","provider":"OpenAI","date":2}])).unwrap();
        kv.write(FACTS_KEY, serde_json::json!([{"id":"f1","text":"Je révise le bac"}])).unwrap();
        kv.write(PARAMS_KEY, serde_json::json!({"provider":"gemini","models":{"gemini":"gemini-pro"},"length":"short"})).unwrap();
        let (a, cx) = open(cx, Endpoints::all("http://127.0.0.1:9"), kv);
        a.update(cx, |a, cx| {
            assert_eq!(a.params.provider(), Provider::Gemini);
            assert_eq!(a.model.read(cx).text(), "gemini-pro");
            assert_eq!(a.facts.len(), 1);
            a.case_name.update(cx, |e, cx| e.set_text("Sécurité", cx));
            a.case_must.update(cx, |e, cx| e.set_text("ne partage pas ta cle", cx));
            a.add_case(cx);
            a.check_last(cx);
            let (index, result) = a.audit.clone().unwrap();
            assert_eq!(index, 1);
            assert!(result[0].1[0].passed);
            a.export(cx);
        });
    }
}
