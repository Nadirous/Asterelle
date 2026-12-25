//! Réglages : coffre, apparence, sauvegardes chiffrées, capture rapide et profil.
//! Les sauvegardes suivent la 0.8.3 (`backups:configure`, `backups:now`,
//! `backups:stop`, `backups:restore`) et gardent le même réglage `backup`.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use asterelle_core::backup;
use asterelle_core::store::Store;
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, card_title, keycap, meta, segmented};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use asterelle_ui::Matter;
use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, SharedString, StatefulInteractiveElement, Styled, Window,
    div, px,
};

use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR, catalog};

/// Protection des secrets : le système (DPAPI) dans l’application, une fausse
/// protection dans les tests.
#[derive(Clone, Copy)]
pub struct Secrets {
    pub available: fn() -> bool,
    pub protect: fn(&[u8]) -> Result<String>,
    pub unprotect: fn(&str) -> Result<Vec<u8>>,
}

impl Secrets {
    pub fn system() -> Self {
        use asterelle_core::profile::secret;
        Self { available: secret::available, protect: secret::protect, unprotect: secret::unprotect }
    }
}

/// Clé de l’apparence choisie dans l’aperçu.
pub(crate) const MATTER_KEY: &str = "rust:matiere";

fn ms_label(ms: f64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ms as i64)
        .single()
        .map(|d| d.format("%d/%m/%Y à %H:%M").to_string())
        .unwrap_or_default()
}

impl Shell {
    pub(crate) fn settings(&self) -> Option<Arc<std::sync::Mutex<asterelle_core::profile::Settings>>> {
        self.profile.as_ref().map(|(_, s)| s.clone())
    }

    fn recovery_dir(&self) -> Option<PathBuf> {
        self.profile.as_ref().map(|(dir, _)| dir.join("Recupérations"))
    }

    /// Ouvre un autre dossier comme coffre et le retient pour le prochain lancement.
    pub(crate) fn use_vault(&mut self, root: PathBuf, demo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((profile, settings)) = self.profile.clone() else {
            self.notice = Some(Notice { text: "Changer de coffre demande un profil : lance Asterelle normalement".into(), problem: true });
            cx.notify();
            return;
        };
        self.leave_editor(cx);
        let recovery = profile.join("Recupérations");
        let trash = self.store.as_ref().and_then(|s| s.trash_folder());
        let task = cx.background_spawn(async move {
            let opened = if demo { Store::open_demo(&root, &recovery) } else { Store::open(&root, &recovery) }?;
            let catalog = catalog(&opened.1.vault);
            let mut s = settings.lock().unwrap();
            s.set_root(if demo { None } else { Some(opened.0.root()) });
            s.persist()?;
            anyhow::Ok((opened, catalog))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(((store, loaded), catalog)) => {
                        if let Some(dir) = trash {
                            store.set_trash_folder(dir);
                        }
                        this.vault_key = store.root().to_string_lossy().into_owned();
                        this.vault_name = if store.is_demo() {
                            "Démonstration".into()
                        } else {
                            store.root().file_name().map(|n| SharedString::from(n.to_string_lossy().into_owned())).unwrap_or_else(|| "Coffre".into())
                        };
                        this.store = Some(store.clone());
                        *this.projets.live.lock().unwrap() = Some(store.clone());
                        this.editor = None;
                        this.atlas.map = None;
                        this.journal.reset();
                        Self::watch(store, cx);
                        this.apply(loaded, catalog, cx);
                        this.load_drafts(cx);
                        this.notice = Some(Notice { text: format!("Coffre ouvert : {}", this.vault_name).into(), problem: false });
                        this.go(crate::View::Bureau, window, cx);
                    }
                    Err(e) => this.notice = Some(Notice { text: format!("Ce dossier ne s’ouvre pas comme coffre : {e}").into(), problem: true }),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn choose_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Ouvrir ce coffre".into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = paths.await
                && let Some(root) = paths.pop()
            {
                let _ = this.update_in(cx, |this, w, cx| this.use_vault(root, false, w, cx));
            }
        })
        .detach();
    }

    pub(crate) fn set_matter(&mut self, matter: Matter, cx: &mut Context<Self>) {
        self.set_preference("appearance", serde_json::json!(if matter == Matter::Papier { "day" } else { "night" }), cx);
    }

    /// Réglage `backup` du coffre ouvert, s’il le concerne.
    pub(crate) fn backup_config(&self) -> Option<backup::Config> {
        let config = self.settings()?.lock().unwrap().backup()?;
        let root = self.store.as_ref()?.root().to_path_buf();
        (config.root == root).then_some(config)
    }

    /// Étape après le formulaire : choisir le dossier des copies.
    pub(crate) fn configure_backup(&mut self, passphrase: String, hours: u32, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choisir le dossier des sauvegardes chiffrées".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = paths.await
                && let Some(folder) = paths.pop()
            {
                let _ = this.update_in(cx, |this, _, cx| this.enable_backups(folder, passphrase, hours, cx));
            }
        })
        .detach();
    }

    /// Active les sauvegardes vers `folder`, puis fait une première copie.
    pub(crate) fn enable_backups(&mut self, folder: PathBuf, passphrase: String, hours: u32, cx: &mut Context<Self>) {
        let (Some(store), Some(settings)) = (self.store.clone(), self.settings()) else {
            self.notice = Some(Notice { text: "Les sauvegardes demandent un coffre sur le disque".into(), problem: true });
            cx.notify();
            return;
        };
        let secrets = self.secrets;
        if !(secrets.available)() {
            self.notice = Some(Notice { text: "Le stockage de clés du système est indisponible : la sauvegarde chiffrée demande Windows".into(), problem: true });
            cx.notify();
            return;
        }
        self.notice = Some(Notice { text: "Préparation de la clé de sauvegarde…".into(), problem: false });
        cx.notify();
        let task = cx.background_spawn(async move {
            let folder = std::fs::canonicalize(&folder).unwrap_or(folder);
            let config = backup::configure(store.root(), &folder, &passphrase, hours, secrets.protect)?;
            {
                let mut s = settings.lock().unwrap();
                s.set_backup(&config);
                s.persist()?;
            }
            Self::backup_now(store, settings, secrets, true)
        });
        self.finish_backup(task, cx);
    }

    /// Copie chiffrée hors du fil de l’interface. `force` : même si elle n’est pas due.
    fn backup_now(
        store: Arc<Store>,
        settings: Arc<std::sync::Mutex<asterelle_core::profile::Settings>>,
        secrets: Secrets,
        force: bool,
    ) -> Result<Option<backup::Written>> {
        let Some(mut config) = settings.lock().unwrap().backup() else {
            anyhow::bail!("Active d’abord la sauvegarde automatique pour ce coffre.");
        };
        let snapshot = store.snapshot()?;
        let result = backup::run(&mut config, &snapshot, force, secrets.unprotect, asterelle_core::disk::system_trash);
        let mut s = settings.lock().unwrap();
        s.set_backup(&config);
        s.persist()?;
        result
    }

    fn finish_backup(&mut self, task: gpui::Task<Result<Option<backup::Written>>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.notice = match result {
                    Ok(Some(w)) => Some(Notice {
                        text: format!("Sauvegarde chiffrée faite : {} notes{}", w.notes, if w.skipped > 0 { format!(", {} trop lourdes ignorées", w.skipped) } else { String::new() }).into(),
                        problem: false,
                    }),
                    Ok(None) => None,
                    Err(e) => Some(Notice { text: format!("Sauvegarde non faite : {}", backup::backup_problem(&e)).into(), problem: true }),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn run_backup(&mut self, force: bool, cx: &mut Context<Self>) {
        let (Some(store), Some(settings)) = (self.store.clone(), self.settings()) else { return };
        let secrets = self.secrets;
        if force {
            self.notice = Some(Notice { text: "Sauvegarde en cours…".into(), problem: false });
            cx.notify();
        }
        let task = cx.background_spawn(async move { Self::backup_now(store, settings, secrets, force) });
        self.finish_backup(task, cx);
    }

    /// Vérifie toutes les dix minutes si une copie automatique est due.
    pub(crate) fn schedule_backups(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(600)).await;
                if this.update(cx, |this, cx| this.run_backup(false, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn stop_backups(&mut self, cx: &mut Context<Self>) {
        let Some(settings) = self.settings() else { return };
        let mut s = settings.lock().unwrap();
        if let Some(mut config) = s.backup().filter(|c| Some(c.root.as_path()) == self.store.as_ref().map(|s| s.root())) {
            config.enabled = false;
            s.set_backup(&config);
            let _ = s.persist();
        }
        drop(s);
        self.notice = Some(Notice { text: "Sauvegardes automatiques arrêtées".into(), problem: false });
        cx.notify();
    }

    /// Étape après le formulaire : choisir la sauvegarde, puis où créer le coffre restauré.
    pub(crate) fn restore_backup(&mut self, passphrase: String, window: &mut Window, cx: &mut Context<Self>) {
        let file = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choisir une sauvegarde chiffrée".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut files))) = file.await else { return };
            let Some(file) = files.pop() else { return };
            let Ok(target) = this.update(cx, |_, cx| {
                cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Créer le coffre restauré ici".into()) })
            }) else {
                return;
            };
            let Ok(Ok(Some(mut parents))) = target.await else { return };
            let Some(parent) = parents.pop() else { return };
            let _ = this.update(cx, |this, cx| this.restore_into(file, parent, passphrase, cx));
        })
        .detach();
    }

    pub(crate) fn restore_into(&mut self, file: PathBuf, parent: PathBuf, passphrase: String, cx: &mut Context<Self>) {
        let task = cx.background_spawn(async move {
            let size = std::fs::metadata(&file)?.len();
            if size > 150_000_000 {
                anyhow::bail!("La sauvegarde est illisible ou trop volumineuse.");
            }
            backup::restore_folder(&parent, &std::fs::read(&file)?, &passphrase)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(match result {
                    Ok((folder, notes, _)) => Notice { text: format!("{notes} notes restaurées dans {}", folder.display()).into(), problem: false },
                    Err(e) => Notice { text: format!("Restauration impossible : {}", backup::backup_problem(&e)).into(), problem: true },
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_reglages(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let section = |id: &'static str, ic: Icon, title: &'static str| {
            div()
                .id(id)
                .w_full()
                .p(space::S6)
                .rounded(radius::CARD)
                .bg(t.card)
                .border_1()
                .border_color(t.hairline)
                .flex()
                .flex_col()
                .gap(space::S4)
                .child(card_title(ic, title, cx))
        };
        let line = |label: &'static str, value: String, cx: &gpui::App| {
            div()
                .flex()
                .gap(space::S4)
                .child(div().w(px(180.)).flex_none().text_size(px(14.)).text_color(t.text_secondary).child(tr(label, cx)))
                .child(div().flex_1().min_w(px(0.)).text_size(px(14.)).text_color(t.text).child(value))
        };

        let root = self.store.as_ref().map(|s| s.root().display().to_string()).unwrap_or_else(|| "Coffre en mémoire".into());
        let demo = self.store.as_ref().is_some_and(|s| s.is_demo());
        let has_profile = self.profile.is_some();
        let coffre = section("reglage-coffre", Icon::FolderOpen, "Coffre")
            .child(line("Ouvert", self.vault_name.to_string(), cx))
            .child(line("Dossier", root, cx))
            .child(line("Notes", self.vault.len().to_string(), cx))
            .when(has_profile, |d| {
                d.child(
                    div()
                        .flex()
                        .gap(space::S2)
                        .child(button("changer-coffre", "Ouvrir un autre dossier", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.choose_vault(w, cx))))
                        .when(!demo, |d| {
                            d.child(button("ouvrir-demo", "Ouvrir la démonstration", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| {
                                if let Some((profile, _)) = this.profile.clone() {
                                    this.use_vault(profile.join("Démonstration"), true, w, cx);
                                }
                            })))
                        }),
                )
            });

        let paper = t.matter == Matter::Papier;
        let apparence = section("reglage-apparence", Icon::Palette, "Apparence").child(div().flex().child(segmented(
            "matiere",
            [
                (SharedString::from("Nuit"), div().id("matiere-nuit").on_click(cx.listener(|this, _, _, cx| this.set_matter(Matter::Nuit, cx)))),
                (SharedString::from("Papier"), div().id("matiere-papier").on_click(cx.listener(|this, _, _, cx| this.set_matter(Matter::Papier, cx)))),
            ],
            usize::from(paper),
            cx,
        )));

        let config = self.backup_config();
        let available = (self.secrets.available)();
        let mut sauvegardes = section("reglage-sauvegardes", Icon::ShieldCheck, "Sauvegardes chiffrées");
        match config.as_ref().filter(|c| c.enabled) {
            Some(c) => {
                sauvegardes = sauvegardes
                    .child(line("Dossier", c.folder.display().to_string(), cx))
                    .child(line("Fréquence", match c.hours as u32 {
                        1 => "Toutes les heures".into(),
                        24 => "Chaque jour".into(),
                        h => format!("Toutes les {h} heures"),
                    }, cx))
                    .child(line("Dernière copie", if c.last > 0.0 { ms_label(c.last) } else { "Aucune pour l’instant".into() }, cx))
                    .when_some(c.failure.as_ref(), |d, f| {
                        d.child(div().text_size(px(13.)).text_color(t.negative).child(format!("Dernier échec le {} : {}", ms_label(f.at), f.message)))
                    })
                    .when(!c.skipped.is_empty(), |d| d.child(meta(format!("Ignorées car trop lourdes : {}", c.skipped.join(", ")), cx)))
                    .child(
                        div()
                            .flex()
                            .gap(space::S2)
                            .child(button("sauver", "Sauvegarder maintenant", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.run_backup(true, cx))))
                            .child(button("arreter-sauvegardes", "Arrêter", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.stop_backups(cx)))),
                    );
            }
            None => {
                sauvegardes = sauvegardes.child(div().text_size(px(14.)).text_color(t.text_secondary).child(if available {
                    "Une copie chiffrée de tout le coffre, hors du coffre, à intervalle régulier. Les 30 plus récentes sont gardées."
                } else {
                    "Le stockage de clés du système est indisponible sur cet ordinateur : les copies chiffrées demandent Windows."
                }));
                if available && has_profile && !demo {
                    sauvegardes = sauvegardes.child(div().flex().child(
                        button("activer-sauvegardes", "Activer", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.open_form(crate::forms::Kind::Backup, w, cx))),
                    ));
                }
            }
        }
        sauvegardes = sauvegardes.child(div().flex().child(
            button("restaurer", "Restaurer une sauvegarde", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, w, cx| this.open_form(crate::forms::Kind::Restore, w, cx))),
        ));

        let shortcut = self.profile.as_ref().map(|(_, s)| s.lock().unwrap().shortcut()).unwrap_or_else(|| "CommandOrControl+Alt+N".into());
        let keys: Vec<String> = shortcut.split('+').map(|k| if k == "CommandOrControl" { "Ctrl".into() } else { k.to_owned() }).collect();
        let capture = section("reglage-capture", Icon::Inbox, "Capture rapide")
            .child(div().flex().gap(px(4.)).children(keys.into_iter().map(|k| keycap(k, cx))))
            .child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Note une idée sans quitter ce que tu fais : elle part dans Boîte de réception", cx)));

        let profile = self.profile.as_ref().map(|(dir, _)| dir.display().to_string()).unwrap_or_else(|| "Aucun (démonstration en mémoire)".into());
        let apropos = section("reglage-profil", Icon::Info, "Profil")
            .child(line("Version", format!("Asterelle Rust Aperçu {}", env!("CARGO_PKG_VERSION")), cx))
            .child(line("Dossier du profil", profile, cx))
            .child(line("Récupérations", self.recovery_dir().map(|p| p.display().to_string()).unwrap_or_default(), cx))
            .child(meta("La 0.8.3 garde son propre profil : l’aperçu ne le modifie jamais", cx));

        div()
            .id("reglages")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .justify_center()
            .child(
                div()
                    .id("reglages-defilement")
                    .track_scroll(&self.prefs.scroll)
                    .w_full()
                    .max_w(px(760.))
                    .h_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(space::S4)
                    .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(tr("Réglages", cx)))
                    .child(coffre)
                    .child(apparence)
                    .child(self.render_personnaliser(cx))
                    .child(self.render_language(cx))
                    .child(sauvegardes)
                    .child(capture)
                    .child(apropos),
            )
    }
}
