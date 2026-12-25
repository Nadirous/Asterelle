//! Feuille « Coworking » : missions Claude Code dans le dossier d’un projet.
//!
//! Portage du panneau Claude Code de la 0.8.2 (`claude:*`). Chaque outil demandé par
//! Claude Code attend ta décision ici ; rien ne s’exécute sans « Autoriser ».

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use asterelle_core::kv::Kv;

use asterelle_agents::connection::{self, Account, Connection, Status};
use asterelle_agents::missions::{self, Desk, Inbox, Launch, Options, Profile, Role, Snapshot, Stage, State};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, meta, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::markdown;
use asterelle_ui::star::working_star;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};

/// Budgets proposés pour une session (USD), dans les bornes de la 0.8.2.
pub const BUDGETS: [f64; 4] = [0.25, 1.0, 3.0, 10.0];

#[derive(Clone, Debug, PartialEq)]
pub enum CoworkingEvent {
    Close,
    /// Choisir le dossier du projet : il faut la fenêtre.
    PickFolder,
    /// Choisir le fichier Claude Code à la main.
    PickExecutable,
    /// « Garder la dernière réponse dans une note ».
    SaveResult(String),
}

pub struct Coworking {
    pub desk: Desk,
    pub options: Options,
    pub snapshot: Snapshot,
    /// Dossier du coffre, proposé par défaut.
    pub vault_root: Option<PathBuf>,
    pub reduced_motion: bool,
    pub error: Option<String>,
    pub prompt: Entity<TextEditor>,
    /// Connexion au vrai Claude Code ; absente avec le client simulé.
    pub connection: Option<Connection>,
    pub status: Option<Status>,
    pub code: Entity<TextEditor>,
    /// « Demandes par agent » : consignes gardées avant l’envoi.
    pub inbox: Inbox,
    pub agent: Entity<TextEditor>,
    kv: Arc<Mutex<Kv>>,
    /// Confirmation brève (« Demande gardée en préparation. »).
    pub notice: Option<String>,
    poll: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<CoworkingEvent> for Coworking {}

/// Client réel : `claude` installé par l’utilisateur, jamais un exécutable du coffre.
pub fn installed(connection: Connection) -> Launch {
    Arc::new(move |folder, args| {
        let exe = connection.executable().ok_or_else(|| missions::NOT_INSTALLED.to_owned())?;
        missions::process(exe)(folder, args)
    })
}

/// Modifier Claude Code pendant une mission est refusé, comme dans la 0.8.2.
pub const MISSION_RUNNING: &str = "Interromps la mission avant de modifier Claude Code.";

/// `Intl.NumberFormat('fr', {style: 'currency', currency: 'USD', maximumFractionDigits: 4})`.
pub fn usd(v: f64) -> String {
    let mut s = format!("{:.4}", v.abs());
    while s.ends_with('0') && s.len() - s.find('.').unwrap_or(0) > 3 {
        s.pop();
    }
    let (int, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('\u{202f}');
        }
        grouped.push(c);
    }
    format!("{}{grouped},{frac}\u{a0}$US", if v < 0.0 { "-" } else { "" })
}

/// Textes d’état de la 0.8.2 (`Ih`).
fn state_label(state: State) -> &'static str {
    match state {
        State::Ready => "Prêt",
        State::Starting => "Ouverture de la session…",
        State::Working => "Claude travaille",
        State::Stopping => "Interruption…",
        State::Error => "À vérifier",
    }
}

impl Coworking {
    pub fn new(launch: Launch, connection: Option<Connection>, kv: Arc<Mutex<Kv>>, vault_root: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let desk = Desk::new(launch);
        let prompt = cx.new(|cx| TextEditor::new("", cx).placeholder("Ex. Relis le projet et propose la prochaine étape."));
        let code = cx.new(|cx| TextEditor::new("", cx).single_line("Code affiché par Claude"));
        let agent = cx.new(|cx| TextEditor::new(missions::DEFAULT_AGENT, cx).single_line("Agent concerné"));
        let subs = vec![
            cx.subscribe(&prompt, |_, _, _: &Changed, cx| cx.notify()),
            cx.subscribe(&code, |_, _, _: &Changed, cx| cx.notify()),
            cx.subscribe(&agent, |_, _, _: &Changed, cx| cx.notify()),
        ];
        let snapshot = desk.snapshot();
        let status = connection.as_ref().map(Connection::status);
        let (options, inbox) = {
            let kv = kv.lock().expect("stockage local");
            let options = kv.read::<Options>(missions::OPTIONS_KEY).filter(Options::valid).unwrap_or_default();
            (options, Inbox::load(kv.raw(missions::INBOX_KEY).cloned()))
        };
        Self {
            desk,
            options,
            snapshot,
            vault_root,
            reduced_motion: false,
            error: None,
            prompt,
            connection,
            status,
            code,
            inbox,
            agent,
            kv,
            notice: None,
            poll: None,
            _subs: subs,
        }
    }

    fn save_inbox(&self) {
        let _ = self.kv.lock().expect("stockage local").write(missions::INBOX_KEY, &self.inbox.items);
    }

    /// « Garder la demande en préparation ».
    pub fn keep_demand(&mut self, cx: &mut Context<Self>) {
        let (text, agent) = (self.prompt.read(cx).text().to_owned(), self.agent.read(cx).text().to_owned());
        match self.inbox.keep(&text, &agent, self.snapshot.folder.as_deref()) {
            Ok(()) => {
                self.error = None;
                self.notice = Some(missions::DEMAND_SAVED.into());
                self.save_inbox();
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }

    /// « Relire cette demande ».
    pub fn review_demand(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.inbox.review(id, self.snapshot.folder.as_deref()) {
            Ok(text) => {
                self.error = None;
                self.prompt.update(cx, |p, cx| p.set_text(text, cx));
                self.save_inbox();
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }

    pub fn remove_demand(&mut self, id: &str, cx: &mut Context<Self>) {
        self.inbox.remove(id);
        self.save_inbox();
        cx.notify();
    }

    /// Dernière réponse de Claude, à garder dans une note.
    pub fn last_answer(&self) -> Option<String> {
        self.snapshot.lines.iter().rev().find(|l| l.role == Role::Assistant && !l.text.trim().is_empty()).map(|l| l.text.clone())
    }

    /// Relit l’installation et le compte (à chaque ouverture de la feuille).
    pub fn check(&mut self, cx: &mut Context<Self>) {
        if let Some(c) = &self.connection {
            c.check();
            self.refresh(cx);
            self.watch(cx);
        }
    }

    fn connect(&mut self, action: impl FnOnce(&Connection), cx: &mut Context<Self>) {
        let Some(c) = self.connection.clone() else { return };
        if self.desk.busy() {
            self.error = Some(MISSION_RUNNING.into());
        } else {
            self.error = None;
            action(&c);
        }
        self.refresh(cx);
        self.watch(cx);
    }

    pub fn login(&mut self, cx: &mut Context<Self>) {
        self.connect(Connection::login, cx);
    }

    pub fn install(&mut self, cx: &mut Context<Self>) {
        self.connect(Connection::install, cx);
    }

    pub fn cancel_login(&mut self, cx: &mut Context<Self>) {
        self.connect(Connection::cancel, cx);
    }

    pub fn submit_code(&mut self, cx: &mut Context<Self>) {
        let code = self.code.read(cx).text().to_owned();
        if let Some(c) = &self.connection {
            match c.submit_code(&code) {
                Ok(()) => {
                    self.error = None;
                    self.code.update(cx, |p, cx| p.set_text("", cx));
                }
                Err(e) => self.error = Some(e),
            }
        }
        self.refresh(cx);
    }

    /// Fichier choisi à la main : vérifié avant d’être retenu.
    pub fn use_executable(&mut self, file: PathBuf, cx: &mut Context<Self>) -> Option<PathBuf> {
        let c = self.connection.clone()?;
        if self.desk.busy() {
            self.error = Some(MISSION_RUNNING.into());
            self.refresh(cx);
            return None;
        }
        let chosen = match c.validate(&file) {
            Ok(file) => {
                c.set_preferred(Some(file.clone()));
                self.error = None;
                c.check();
                Some(file)
            }
            Err(e) => {
                self.error = Some(e);
                None
            }
        };
        self.refresh(cx);
        self.watch(cx);
        chosen
    }

    /// Relève l’état du bureau toutes les 55 ms tant qu’une mission tourne (comme `signal()`).
    fn watch(&mut self, cx: &mut Context<Self>) {
        if self.poll.is_some() {
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(55)).await;
                let Ok(go_on) = this.update(cx, |this, cx| {
                    if this.desk.revision() != this.snapshot.revision {
                        this.snapshot = this.desk.snapshot();
                        cx.notify();
                    }
                    let status = this.connection.as_ref().map(Connection::status);
                    if status != this.status {
                        this.status = status;
                        cx.notify();
                    }
                    let busy = matches!(this.snapshot.state, State::Starting | State::Working | State::Stopping)
                        || this.connection.as_ref().is_some_and(Connection::busy);
                    if !busy {
                        this.poll = None;
                    }
                    busy
                }) else {
                    return;
                };
                if !go_on {
                    return;
                }
            }
        }));
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.snapshot = self.desk.snapshot();
        self.status = self.connection.as_ref().map(Connection::status);
        cx.notify();
    }

    pub fn choose(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.error = self.desk.choose(&folder).err();
        self.refresh(cx);
    }

    pub fn send(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        if let Some(account) = self.status.as_ref().map(|s| s.account).filter(|a| a.blocks_sending()) {
            self.error = Some(account.label().into());
            cx.notify();
            return;
        }
        let text = self.prompt.read(cx).text().to_owned();
        let folder = self.snapshot.folder.clone();
        let message = match self.inbox.message(&text, folder.as_deref()) {
            Ok(m) => m,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        let options = self.snapshot.options.unwrap_or(self.options);
        match self.desk.send(&message, options) {
            Ok(()) => {
                self.error = None;
                let _ = self.kv.lock().expect("stockage local").write(missions::OPTIONS_KEY, options);
                self.inbox.sent(&text, folder.as_deref());
                self.save_inbox();
                self.prompt.update(cx, |p, cx| p.set_text("", cx));
                self.refresh(cx);
                self.watch(cx);
            }
            Err(e) => {
                self.error = Some(e);
                self.refresh(cx);
            }
        }
    }

    pub fn decide(&mut self, id: &str, allow: bool, cx: &mut Context<Self>) {
        self.error = self.desk.decide(id, allow).err();
        self.refresh(cx);
        self.watch(cx);
    }

    pub fn interrupt(&mut self, cx: &mut Context<Self>) {
        self.desk.interrupt();
        self.refresh(cx);
        self.watch(cx);
    }

    pub fn close_session(&mut self, cx: &mut Context<Self>) {
        self.desk.close();
        self.error = None;
        self.refresh(cx);
    }

    pub fn is_busy(&self) -> bool {
        self.busy()
    }

    fn busy(&self) -> bool {
        matches!(self.snapshot.state, State::Starting | State::Working | State::Stopping)
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let project = self.snapshot.folder.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
        div()
            .flex_none()
            .h(px(64.))
            .px(space::S6)
            .flex()
            .items_center()
            .gap(space::S3)
            .border_b_1()
            .border_color(t.hairline)
            .child(icon(Icon::Terminal, 18., t.text_secondary))
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(t.text).child(tr("Coworking", cx)))
            .child(meta(project.map_or("Aucun dossier choisi".to_owned(), |p| format!("Claude Code · {p}")), cx))
            .child(div().flex_1())
            .child(icon_button("coworking-fermer", Icon::X, "Fermer", cx).on_click(cx.listener(|_, _, _, cx| cx.emit(CoworkingEvent::Close))))
    }

    fn log(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut log = div().flex().flex_col().gap(space::S3);
        if self.snapshot.folder.is_none() {
            let mut start = div()
                .p(space::S6)
                .rounded(radius::CARD)
                .border_1()
                .border_color(t.hairline)
                .bg(t.card)
                .flex()
                .flex_col()
                .gap(space::S3)
                .child(div().font_family(font::DISPLAY).text_size(px(22.)).text_color(t.text).child(tr("Choisis le dossier du projet", cx)))
                .child(div().text_size(px(14.)).text_color(t.text_secondary).child(
                    "Claude Code travaille dans ce dossier. Chaque lecture, écriture ou commande qu’il demande attend ton accord ici",
                ));
            let mut actions = div().flex().gap(space::S2);
            if let Some(root) = self.vault_root.clone() {
                actions = actions.child(
                    button("coworking-coffre", "Utiliser le coffre Markdown", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| this.choose(root.clone(), cx))),
                );
            }
            actions = actions.child(
                button("coworking-dossier", "Choisir un dossier", ButtonKind::Primary, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(CoworkingEvent::PickFolder))),
            );
            start = start.child(actions);
            return log.child(start).into_any_element();
        }
        if self.snapshot.lines.is_empty() {
            log = log.child(meta("Écris une première consigne. La session reste ouverte d’un message à l’autre jusqu’à « Fermer la session »", cx));
        }
        for line in &self.snapshot.lines {
            let el = match line.role {
                Role::User => div()
                    .ml(px(96.))
                    .p(space::S4)
                    .rounded(radius::CARD)
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().text_size(px(12.)).font_family(font::MONO).text_color(t.text_muted).child(tr("Toi", cx)))
                    .child(div().text_size(px(15.)).text_color(t.text).child(line.text.clone()))
                    .into_any_element(),
                Role::Assistant => div()
                    .mr(px(48.))
                    .p(space::S4)
                    .rounded(radius::CARD)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().text_size(px(12.)).font_family(font::MONO).text_color(t.text_muted).child(tr("Claude", cx)))
                    .child(markdown::render(SharedString::from(format!("coworking-texte-{}", line.id)), &line.text, None, cx))
                    .into_any_element(),
                Role::Tool => div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .px(space::S2)
                    .text_size(px(13.))
                    .font_family(font::MONO)
                    .text_color(t.text_muted)
                    .child(icon(Icon::Terminal, 16., t.text_muted))
                    .child(line.text.clone())
                    .into_any_element(),
            };
            log = log.child(el);
        }
        if !self.busy() && let Some(answer) = self.last_answer() {
            log = log.child(
                div().flex().child(
                    button("coworking-garder", "Garder la dernière réponse dans une note", ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(CoworkingEvent::SaveResult(answer.clone())))),
                ),
            );
        }
        if self.busy() && self.snapshot.requests.is_empty() {
            let label = state_label(self.snapshot.state);
            log = log.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(working_star("coworking-etoile", 16., t.accent, self.reduced_motion))
                    .child(meta(label, cx)),
            );
        }
        log.into_any_element()
    }

    /// Demandes en attente : au pied de la feuille, toujours visibles, à la place du champ.
    fn requests(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut list = div().flex().flex_col().gap(space::S3);
        for r in &self.snapshot.requests {
            let (allow, deny) = (r.id.clone(), r.id.clone());
            let details: String = r.details.chars().take(1_200).collect();
            list = list.child(
                div()
                    .id(SharedString::from(format!("coworking-demande-{}", r.id)))
                    .p(space::S4)
                    .rounded(radius::CARD)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.accent.opacity(0.6))
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::S2)
                            .child(icon(Icon::ShieldCheck, 16., t.accent))
                            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(r.tool.clone()))
                            .when(!r.description.is_empty(), |d| d.child(div().text_size(px(14.)).text_color(t.text_secondary).child(r.description.clone()))),
                    )
                    .child(meta("Détails de l’action", cx))
                    .child(
                        div()
                            .max_h(px(96.))
                            .overflow_hidden()
                            .p(space::S3)
                            .rounded(radius::CONTROL)
                            .bg(t.raised)
                            .font_family(font::MONO)
                            .text_size(px(12.))
                            .text_color(t.text_secondary)
                            .child(details),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(space::S2)
                            .child(
                                button(SharedString::from(format!("coworking-refuser-{}", r.id)), "Refuser", ButtonKind::Secondary, cx)
                                    .on_click(cx.listener(move |this, _, _, cx| this.decide(&deny, false, cx))),
                            )
                            .child(
                                button(SharedString::from(format!("coworking-autoriser-{}", r.id)), "Autoriser une fois", ButtonKind::Primary, cx)
                                    .on_click(cx.listener(move |this, _, _, cx| this.decide(&allow, true, cx))),
                            ),
                    ),
            );
        }
        list.into_any_element()
    }

    /// Installation et compte Claude Code (`claude-connection.mjs`).
    fn account(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let mut panel = div().flex().flex_col().gap(space::S2).child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text_secondary).child(tr("Claude Code", cx)));
        let Some(status) = self.status.clone() else {
            return panel.child(meta("Client simulé : aucun service n’est appelé", cx)).into_any_element();
        };
        let (state, dot) = match status.account {
            Account::Ready => (asterelle_ui::theme::State::Done, t.positive),
            Account::Missing | Account::Error | Account::SignedOut => (asterelle_ui::theme::State::Wait, t.accent),
            _ => (asterelle_ui::theme::State::Work, t.text_muted),
        };
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(asterelle_ui::components::state_mark(state, dot, cx))
                .child(div().text_size(px(14.)).text_color(t.text).child(status.account.label())),
        );
        if !status.error.is_empty() {
            panel = panel.child(meta(status.error.clone(), cx));
        }
        let mut actions = div().flex().flex_wrap().gap(space::S2);
        match status.account {
            Account::Missing if status.can_install => {
                actions = actions.child(button("coworking-installer", "Installer Claude Code", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.install(cx))));
            }
            Account::SignedOut => {
                actions = actions.child(button("coworking-connexion", "Connecter mon compte", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.login(cx))));
            }
            Account::Connecting => {
                if let Some(url) = status.login_url.clone() {
                    actions = actions.child(button("coworking-ouvrir-connexion", "Ouvrir la connexion", ButtonKind::Primary, cx).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))));
                }
                actions = actions.child(button("coworking-annuler-connexion", "Annuler la connexion", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.cancel_login(cx))));
                if status.needs_code {
                    panel = panel.child(meta("Code affiché par Claude", cx)).child(
                        div()
                            .px(space::S3)
                            .py(space::S2)
                            .rounded(radius::CONTROL)
                            .border_1()
                            .border_color(t.hairline_strong)
                            .bg(t.raised)
                            .font_family(font::MONO)
                            .child(self.code.clone()),
                    );
                    actions = actions.child(button("coworking-valider-code", "Valider le code", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.submit_code(cx))));
                }
            }
            _ => {}
        }
        panel = panel.child(actions);
        // « Une autre installation ou besoin d’aide ? »
        if !matches!(status.account, Account::Checking | Account::Connecting | Account::Installing) {
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(button("coworking-choisir-claude", "Choisir le fichier Claude Code", ButtonKind::Ghost, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(CoworkingEvent::PickExecutable))))
                    .child(button("coworking-verifier", "Vérifier l’installation", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.check(cx))))
                    .child(button("coworking-aide", "Voir l’aide officielle", ButtonKind::Ghost, cx).on_click(cx.listener(|_, _, _, cx| cx.open_url(connection::HELP_URL)))),
            );
        }
        panel.into_any_element()
    }

    /// « Demandes par agent » : garder une consigne, la relire, la retirer.
    fn inbox_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let busy = self.busy();
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Demandes par agent", cx)))
            .child(meta("Agent concerné", cx))
            .child(
                div().px(space::S3).py(space::S2).rounded(radius::CONTROL).border_1().border_color(t.hairline_strong).bg(t.raised).child(self.agent.clone()),
            )
            .child(div().flex().child(
                button("coworking-garder-demande", "Garder la demande en préparation", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.keep_demand(cx))),
            ));
        if self.inbox.items.is_empty() {
            return panel.child(meta("Écris une consigne puis garde-la ici avant de l’envoyer.", cx)).into_any_element();
        }
        for stage in [Stage::Draft, Stage::Confirm, Stage::Sent] {
            let items: Vec<_> = self.inbox.items.iter().filter(|d| d.stage == stage).collect();
            if items.is_empty() {
                continue;
            }
            panel = panel.child(div().pt(space::S2).text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text_secondary).child(stage.label()));
            for d in items {
                let (review, remove) = (d.id.clone(), d.id.clone());
                let preview: String = d.text.chars().take(100).collect();
                let mut actions = div().flex().gap(space::S2);
                if stage != Stage::Sent && !busy {
                    actions = actions.child(
                        button(SharedString::from(format!("coworking-relire-{}", d.id)), "Relire cette demande", ButtonKind::Ghost, cx)
                            .on_click(cx.listener(move |this, _, _, cx| this.review_demand(&review, cx))),
                    );
                }
                actions = actions.child(
                    button(SharedString::from(format!("coworking-retirer-{}", d.id)), "Retirer", ButtonKind::Ghost, cx)
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_demand(&remove, cx))),
                );
                panel = panel.child(
                    div()
                        .p(space::S3)
                        .rounded(radius::CONTROL)
                        .border_1()
                        .border_color(t.hairline)
                        .flex()
                        .flex_col()
                        .gap(space::S1)
                        .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(if d.agent.is_empty() { missions::DEFAULT_AGENT.to_owned() } else { d.agent.clone() }))
                        .child(div().text_size(px(13.)).text_color(t.text_secondary).child(preview))
                        .child(actions),
                );
            }
        }
        panel.into_any_element()
    }

    fn side(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let locked = self.snapshot.options.is_some();
        let profiles = [Profile::Eco, Profile::Balanced];
        let selected = profiles.iter().position(|p| *p == self.options.profile).unwrap_or(0);
        let budget = BUDGETS.iter().position(|b| (*b - self.options.budget).abs() < 1e-9).unwrap_or(0);
        let title = |s: &'static str| div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.text_secondary).child(s);
        let mut side = div().w(px(280.)).flex_none().flex().flex_col().gap(space::S5).child(self.account(cx)).child(
            div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(tr("Limites de la session", cx)),
        );
        side = side.child(
            div().flex().flex_col().gap(space::S2).child(title("Mode")).child(segmented(
                "coworking-profils",
                profiles.iter().map(|p| {
                    let p = *p;
                    (
                        SharedString::from(p.label()),
                        div().id(SharedString::from(format!("coworking-profil-{}", p.model()))).when(!locked, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.options.profile = p;
                                cx.notify();
                            }))
                        }),
                    )
                }),
                selected,
                cx,
            )),
        );
        side = side.child(
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(title("Budget estimé (USD)"))
                .child(segmented(
                    "coworking-budgets",
                    BUDGETS.iter().map(|b| {
                        let b = *b;
                        (
                            SharedString::from(format!("{b}").replace('.', ",")),
                            div().id(SharedString::from(format!("coworking-budget-{b}"))).when(!locked, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    this.options.budget = b;
                                    cx.notify();
                                }))
                            }),
                        )
                    }),
                    budget,
                    cx,
                ))
                .child(meta("Estimation fournie par Claude Code ; la session s’arrête au plafond", cx)),
        );
        side = side.child(
            div()
                .id("coworking-equipe")
                .flex()
                .items_center()
                .gap(space::S2)
                .text_size(px(14.))
                .text_color(t.text)
                .when(!locked, |d| {
                    d.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                        this.options.team = !this.options.team;
                        cx.notify();
                    }))
                })
                .child(icon(Icon::Users, 16., t.text_secondary))
                .child(div().flex_1().child(tr("Autoriser les sous-agents", cx)))
                .child(meta(if self.options.team { "Oui" } else { "Non" }, cx)),
        );
        if locked {
            side = side.child(meta("Réglages fixés pour cette session. Ferme-la pour les changer", cx));
        }
        if let Some(c) = self.snapshot.cost {
            side = side.child(meta(format!("Coût estimé de la session : {}", usd(c)), cx));
        }
        side = side.child(self.inbox_panel(cx));
        if self.snapshot.folder.is_some() {
            side = side.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(button("coworking-changer", "Changer de dossier", ButtonKind::Ghost, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(CoworkingEvent::PickFolder))))
                    .child(button("coworking-fermer-session", "Fermer la session", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.close_session(cx)))),
            );
        }
        side.into_any_element()
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let message = self.error.clone().or_else(|| (!self.snapshot.error.is_empty()).then(|| self.snapshot.error.clone()));
        let mut left = div().flex_1().min_w(px(0.)).flex().items_center();
        if let Some(e) = message {
            left = left.child(div().flex().items_center().gap(space::S2).text_size(px(13.)).text_color(t.text).child(icon(Icon::Alert, 16., t.accent)).child(e));
        } else {
            // Ligne d’état de la 0.8.2 (`#claude-status`).
            let status = if !self.snapshot.requests.is_empty() {
                "Une décision de ta part est attendue.".to_owned()
            } else if let Some(n) = &self.notice {
                n.clone()
            } else if self.snapshot.folder.is_some() || self.busy() {
                state_label(self.snapshot.state).to_owned()
            } else {
                "Choisis le dossier où Claude Code travaillera.".to_owned()
            };
            left = left.child(meta(status, cx));
        }
        let action = if self.busy() {
            button("coworking-interrompre", "Interrompre", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.interrupt(cx))).into_any_element()
        } else {
            button("coworking-envoyer", "Envoyer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.send(cx))).into_any_element()
        };
        div()
            .flex_none()
            .px(space::S6)
            .py(space::S3)
            .flex()
            .flex_col()
            .gap(space::S3)
            .border_t_1()
            .border_color(t.hairline)
            .when(!self.snapshot.requests.is_empty(), |d| d.child(self.requests(cx)))
            .when(self.snapshot.requests.is_empty(), |d| d.child(
                div()
                    .min_h(px(64.))
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(radius::CONTROL)
                    .border_1()
                    .border_color(t.hairline_strong)
                    .bg(t.raised)
                    .child(self.prompt.clone()),
            ))
            .child(div().h(px(40.)).flex().items_center().gap(space::S2).child(left).child(action))
    }
}

impl Render for Coworking {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("Feuille")
            .size_full()
            .flex()
            .flex_col()
            .font_family(font::UI)
            .child(self.header(cx))
            .child(
                div()
                    .id("coworking-contenu")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(space::S6)
                    .py(space::S5)
                    .child(div().flex().gap(space::S6).child(div().flex_1().min_w(px(0.)).child(self.log(cx))).child(self.side(cx))),
            )
            .child(self.footer(cx))
    }
}

/// Utilisé par les tests et l’aperçu.
pub fn simulated() -> Launch {
    missions::simulated()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    fn settle(cx: &mut gpui::VisualTestContext, c: &Entity<Coworking>, until: impl Fn(&Snapshot) -> bool) {
        for _ in 0..500 {
            cx.executor().advance_clock(std::time::Duration::from_millis(60));
            cx.run_until_parked();
            if c.read_with(cx, |c, _| until(&c.snapshot)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("état jamais atteint : {:?}", c.read_with(cx, |c, _| c.snapshot.clone()));
    }

    #[gpui::test]
    fn a_mission_asks_before_each_tool_and_the_settings_lock_for_the_session(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(asterelle_ui::theme::Theme::nuit()));
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let (c, cx) = cx.add_window_view(move |_, cx| Coworking::new(simulated(), None, Arc::new(Mutex::new(Kv::memory())), Some(root), cx));
        c.update(cx, |c, cx| {
            c.prompt.update(cx, |p, cx| p.set_text("Prépare le plan", cx));
            c.send(cx);
            assert_eq!(c.error.as_deref(), Some(missions::NO_FOLDER));
            let root = c.vault_root.clone().unwrap();
            c.choose(root, cx);
            c.options.budget = 1.0;
            c.send(cx);
            assert!(c.prompt.read(cx).text().is_empty());
        });
        settle(cx, &c, |s| !s.requests.is_empty());
        c.update(cx, |c, cx| {
            assert_eq!(c.snapshot.options.map(|o| o.budget), Some(1.0), "réglages fixés pour la session");
            let id = c.snapshot.requests[0].id.clone();
            c.decide(&id, true, cx);
        });
        settle(cx, &c, |s| s.state == State::Ready);
        c.read_with(cx, |c, _| {
            let last = c.snapshot.lines.last().unwrap();
            assert!(last.text.contains("budget prévu 1 USD"), "{}", last.text);
        });
        c.update(cx, |c, cx| {
            assert!(c.last_answer().is_some_and(|a| a.starts_with("Réponse simulée")));
            assert_eq!(c.kv.lock().unwrap().read::<Options>(missions::OPTIONS_KEY).map(|o| o.budget), Some(1.0), "options gardées comme dans la 0.8.2");
            c.close_session(cx);
        });
        c.read_with(cx, |c, _| assert!(c.snapshot.lines.is_empty() && c.snapshot.options.is_none()));

        // Demandes par agent : garder, relire, envoyer avec l’agent demandé.
        c.update(cx, |c, cx| {
            c.prompt.update(cx, |p, cx| p.set_text("Vérifie les liens du projet", cx));
            c.agent.update(cx, |p, cx| p.set_text("Codex", cx));
            c.keep_demand(cx);
            assert_eq!(c.notice.as_deref(), Some(missions::DEMAND_SAVED));
            let id = c.inbox.items[0].id.clone();
            c.prompt.update(cx, |p, cx| p.set_text("", cx));
            c.review_demand(&id, cx);
            assert_eq!(c.prompt.read(cx).text(), "Vérifie les liens du projet");
            c.send(cx);
            assert!(c.error.is_none(), "{:?}", c.error);
            assert_eq!(c.snapshot.lines[0].text, "Agent demandé · Codex\n\nVérifie les liens du projet");
            assert_eq!(c.inbox.items[0].stage, Stage::Sent);
            let stored = c.kv.lock().unwrap().raw(missions::INBOX_KEY).cloned().unwrap();
            assert_eq!(stored[0]["stage"], "sent");
        });
        settle(cx, &c, |s| !s.requests.is_empty());
        c.update(cx, |c, cx| c.interrupt(cx));
        settle(cx, &c, |s| s.state != State::Working && s.state != State::Stopping);
    }

    #[test]
    fn costs_read_like_intl_number_format_fr() {
        assert_eq!(usd(0.25), "0,25\u{a0}$US");
        assert_eq!(usd(0.01234), "0,0123\u{a0}$US");
        assert_eq!(usd(1.0), "1,00\u{a0}$US");
        assert_eq!(usd(1234.5), "1\u{202f}234,50\u{a0}$US");
    }

    #[cfg(unix)]
    #[gpui::test]
    fn the_account_panel_follows_the_official_login_and_is_locked_during_a_mission(cx: &mut TestAppContext) {
        use std::os::unix::fs::PermissionsExt;
        cx.update(|cx| cx.set_global(asterelle_ui::theme::Theme::nuit()));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("claude");
        std::fs::write(
            &file,
            format!(
                "#!/bin/sh\ncase \"$1 $2\" in\n  \"auth status\") if [ -f \"{flag}\" ]; then echo '{{\"loggedIn\":true}}'; else echo '{{\"loggedIn\":false}}'; fi;;\n  \"auth login\") echo 'https://claude.ai/oauth/authorize?code=true'; echo 'Paste code here'; sleep 30;;\nesac\n",
                flag = dir.path().join("connecte").display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let root = dir.path().join("projet");
        std::fs::create_dir(&root).unwrap();
        let connection = Connection::new(Some(file), None);
        let (c, cx) = cx.add_window_view(move |_, cx| Coworking::new(simulated(), Some(connection), Arc::new(Mutex::new(Kv::memory())), Some(root), cx));
        let account = |cx: &mut gpui::VisualTestContext, c: &Entity<Coworking>, want: Account| {
            for _ in 0..200 {
                cx.executor().advance_clock(std::time::Duration::from_millis(60));
                cx.run_until_parked();
                if c.read_with(cx, |c, _| c.status.as_ref().is_some_and(|s| s.account == want)) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("compte jamais {want:?} : {:?}", c.read_with(cx, |c, _| c.status.clone()));
        };
        // Compte connecté : la mission part, et la connexion ne bouge pas pendant ce temps.
        std::fs::write(dir.path().join("connecte"), "").unwrap();
        c.update(cx, |c, cx| c.check(cx));
        account(cx, &c, Account::Ready);
        c.update(cx, |c, cx| {
            let root = c.vault_root.clone().unwrap();
            c.choose(root, cx);
            c.prompt.update(cx, |p, cx| p.set_text("Lis le projet", cx));
            c.send(cx);
            assert!(c.error.is_none(), "{:?}", c.error);
            c.login(cx);
            assert_eq!(c.error.as_deref(), Some(MISSION_RUNNING));
        });
        settle(cx, &c, |s| !s.requests.is_empty());

        // Compte déconnecté : l’envoi attend la connexion, comme le bouton désactivé de la 0.8.2.
        std::fs::remove_file(dir.path().join("connecte")).unwrap();
        c.update(cx, |c, cx| {
            c.close_session(cx);
            c.check(cx);
        });
        account(cx, &c, Account::SignedOut);
        c.update(cx, |c, cx| {
            c.prompt.update(cx, |p, cx| p.set_text("Lis le projet", cx));
            c.send(cx);
            assert_eq!(c.error.as_deref(), Some(Account::SignedOut.label()));
            assert!(c.snapshot.lines.is_empty());
            c.login(cx);
            assert!(c.error.is_none());
        });
        for _ in 0..200 {
            cx.executor().advance_clock(std::time::Duration::from_millis(60));
            cx.run_until_parked();
            if c.read_with(cx, |c, _| c.status.as_ref().is_some_and(|s| s.needs_code && s.login_url.is_some())) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        c.update(cx, |c, cx| {
            let s = c.status.clone().unwrap();
            assert_eq!(s.account, Account::Connecting);
            assert_eq!(s.login_url.as_deref(), Some("https://claude.ai/oauth/authorize?code=true"));
            c.code.update(cx, |p, cx| p.set_text("pas un code !", cx));
            c.submit_code(cx);
            assert_eq!(c.error.as_deref(), Some(connection::BAD_CODE));
            c.cancel_login(cx);
            assert_eq!(c.status.as_ref().map(|s| s.account), Some(Account::SignedOut));
        });
    }
}
