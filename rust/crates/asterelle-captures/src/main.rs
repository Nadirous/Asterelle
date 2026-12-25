//! Captures sans écran et mesures du Lot 1.
//!
//! `cargo run --release -p asterelle-captures -- <dossier>` écrit :
//! - les captures JPEG de chaque vue, en nuit et en papier, en 1440×900, 1920×1080 et 1024×700 ;
//! - le Bureau aux échelles 125 %, 150 % et 200 % ;
//! - `mesures.json` : temps de dessin, recherche, Atlas, scène, et vérifications de mise en page.
//!
//! Le rendu passe par le moteur réel de GPUI (wgpu, ici Vulkan logiciel sur Linux), sans fenêtre.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use asterelle_app::agenda::Mode;
use asterelle_app::duo::Stage;
use asterelle_app::forms::Track;
use asterelle_app::memoire::Tab;
use asterelle_app::palette::{Catalog, Palette};
use asterelle_app::{Clock, Options, Probe, Shell, View, catalog, init};
use asterelle_atlas::model::Projection;
use asterelle_core::{Note, Vault, demo, synthetic};
use asterelle_ui::{Assets, Matter, Theme, load_fonts};
use gpui::{AnyWindowHandle, AppContext as _, Entity, HeadlessAppContext, WindowHandle, px, size};
use serde_json::{Value, json};

struct Harness {
    cx: HeadlessAppContext,
}

fn options(vault: Vault) -> Options {
    Options { clock: Some(Clock::fixed(2026, 12, 15, 21, 4)), reduced_motion: true, ..Options::memory(vault) }
}

impl Harness {
    fn new() -> Result<Self> {
        gpui_platform::current_headless_renderer()?.context("pas de moteur de rendu sans écran sur cette plateforme")?;
        let mut cx = HeadlessAppContext::with_platform(gpui_platform::bench_text_system(), Arc::new(Assets), gpui_platform::current_headless_renderer);
        cx.update(|cx| -> Result<()> {
            load_fonts(cx)?;
            init(cx);
            cx.set_global(Theme::nuit());
            Ok(())
        })?;
        Ok(Self { cx })
    }

    fn open(&mut self, w: f32, h: f32, vault: Vault) -> Result<(WindowHandle<Shell>, Entity<Shell>)> {
        let handle = self.cx.open_window(size(px(w), px(h)), |_, cx| cx.new(|cx| Shell::new(options(vault), cx)))?;
        let shell = handle.entity(&self.cx).context("fenêtre sans vue")?;
        Ok((handle, shell))
    }

    /// Dessine la fenêtre entière ; renvoie la durée du dessin (mise en page, peinture, envoi GPU).
    fn draw(&mut self, window: AnyWindowHandle) -> Result<f32> {
        let start = Instant::now();
        self.cx.update_window(window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })?;
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        self.cx.run_until_parked();
        Ok(ms)
    }

    /// Dessine jusqu’à ce que les tâches lancées (scène, images) soient terminées.
    fn settle(&mut self, window: AnyWindowHandle) -> Result<()> {
        for _ in 0..3 {
            self.draw(window)?;
        }
        Ok(())
    }

    fn shot(&mut self, window: AnyWindowHandle, path: &Path) -> Result<()> {
        // `ASTERELLE_CAPTURES=budget-,stocks-` ne refait que ces images (contrôle rapide d’un écran).
        if let Ok(only) = std::env::var("ASTERELLE_CAPTURES") {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !only.split(',').any(|p| !p.is_empty() && name.starts_with(p)) {
                return Ok(());
            }
        }
        self.settle(window)?;
        let image = self.cx.capture_screenshot(window)?;
        let rgb = image::DynamicImage::ImageRgba8(image).into_rgb8();
        let file = std::fs::File::create(path).with_context(|| path.display().to_string())?;
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 86);
        enc.encode_image(&rgb)?;
        println!("  {}", path.display());
        Ok(())
    }

    fn with_shell<R>(
        &mut self,
        window: AnyWindowHandle,
        shell: &Entity<Shell>,
        f: impl FnOnce(&mut Shell, &mut gpui::Window, &mut gpui::Context<Shell>) -> R,
    ) -> Result<R> {
        self.cx.update_window(window, |_, window, cx| shell.update(cx, |s, cx| f(s, window, cx)))
    }

    fn probe(&mut self, shell: &Entity<Shell>) -> Probe {
        self.cx.update(|cx| *shell.read(cx).probe.borrow())
    }

    fn set_theme(&mut self, matter: Matter) {
        self.cx.update(|cx| {
            cx.set_global(Theme::for_matter(matter));
            cx.refresh_windows();
        });
    }

    fn close(&mut self, window: AnyWindowHandle) -> Result<()> {
        self.cx.update_window(window, |_, window, _| window.remove_window())?;
        self.cx.run_until_parked();
        Ok(())
    }
}

fn b(bounds: gpui::Bounds<gpui::Pixels>) -> Value {
    json!([f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)])
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// Vérifie qu’aucun élément du Bureau n’est coupé ni ne passe sous le dock.
fn bureau_fits(p: &Probe) -> (bool, Value) {
    let vh = f32::from(p.viewport.height);
    let hero_bottom = f32::from(p.hero.bottom());
    let content_bottom = f32::from(p.hero_content.bottom());
    let content_top = f32::from(p.hero_content.top());
    let cards_bottom = f32::from(p.cards.bottom());
    let dock_top = f32::from(p.dock.top());
    let ok = content_top >= 56.0 && content_bottom <= hero_bottom + 0.5 && cards_bottom <= dock_top - 4.0 && f32::from(p.dock.bottom()) <= vh;
    (ok, json!({ "hero": b(p.hero), "contenu": b(p.hero_content), "cartes": b(p.cards), "dock": b(p.dock), "ok": ok }))
}

/// Lanceur dans ses états principaux, sans réseau ni installation.
fn lanceur(h: &mut Harness, out: &Path) -> Result<()> {
    use asterelle_launcher::catalog::{Channel, Release};
    use asterelle_launcher::place::Place;
    use asterelle_launcher::system::Machine;
    use asterelle_launcher::ui::{Host, Launcher, Phase, Screen};
    use asterelle_launcher::version::Version;
    use asterelle_launcher::web::Web;
    use std::sync::atomic::AtomicU64;
    let v = |t: &str| Version::parse(t).context("version");
    let release = |channel, version: Version, size| Release { channel, file: String::new(), version, size, sha256: String::new() };
    let stable = release(Channel::Stable, v("0.8.3")?, 98_400_000);
    let preview = release(Channel::Preview, v("0.9.0-rust.2")?, 21_300_000);
    for (w, height, tag) in [(880., 640., "880x640"), (800., 560., "800x560")] {
        for state in ["premier", "telechargement", "installe", "retour", "retirer"] {
            let place = Place::new(std::env::temp_dir().join("asterelle-captures-lanceur"));
            let host = Arc::new(Host { web: Web::new(), place, profiles: None, system: Box::new(Machine), removed: false.into() });
            let screen = if state == "retirer" { Screen::Uninstall } else { Screen::Versions };
            let handle = h.cx.open_window(size(px(w), px(height)), |_, cx| cx.new(|cx| Launcher::new(host, screen, None, cx)))?;
            let view = handle.entity(&h.cx).context("fenêtre sans vue")?;
            let window: AnyWindowHandle = handle.into();
            let (one, two) = (v("0.9.0-rust.1")?, v("0.9.0-rust.2")?);
            h.cx.update(|cx| {
                view.update(cx, |l, _| {
                    l.rows[0].latest = Some(stable.clone());
                    l.rows[1].latest = Some(preview.clone());
                    if state != "premier" {
                        l.rows[0].installed = Some(stable.version.clone());
                    }
                    match state {
                        "telechargement" => l.rows[1].phase = Phase::Downloading { done: Arc::new(AtomicU64::new(8_700_000)), total: 21_300_000 },
                        "installe" => (l.rows[1].installed, l.previous) = (Some(two), Some(one)),
                        "retour" => {
                            l.rows[1].message = Some((asterelle_launcher::ui::fell_back(&two, &one), true));
                            (l.rows[1].installed, l.rows[1].latest) = (Some(one), None);
                        }
                        _ => {}
                    }
                });
            });
            h.shot(window, &out.join(format!("lanceur-{state}-{tag}.jpg")))?;
            h.close(window)?;
        }
    }
    Ok(())
}

/// Deux documents écrits pour les captures ; le dernier est celui qu’on lit.
fn demo_documents() -> Vec<(&'static str, Vec<u8>)> {
    use asterelle_studios::library::sample_pdf;
    let page = |n: u32| -> Vec<(u32, String)> {
        vec![
            (12, format!("Chapitre 3, page {n}")),
            (30, "La réfraction".into()),
            (14, " ".into()),
            (14, "Quand la lumière passe de l’air au verre, elle change de direction.".into()),
            (14, "On mesure les angles par rapport à la normale, la droite".into()),
            (14, "perpendiculaire à la surface au point d’incidence.".into()),
            (14, " ".into()),
            (20, "Loi de Snell-Descartes".into()),
            (16, "n1 × sin i1 = n2 × sin i2".into()),
            (14, " ".into()),
            (14, "n1 et n2 sont les indices des deux milieux. L’air a un indice".into()),
            (14, "proche de 1, l’eau 1,33 et le verre courant 1,5.".into()),
            (14, " ".into()),
            (20, "Exercices".into()),
            (14, "1. Un rayon arrive sur l’eau avec un angle de 30°. Calcule l’angle".into()),
            (14, "    du rayon réfracté.".into()),
            (14, "2. Le rayon sort du verre vers l’air. À partir de quel angle".into()),
            (14, "    n’y a-t-il plus de rayon réfracté ?".into()),
            (14, "3. Trace la marche du rayon à travers un prisme d’angle 60°.".into()),
        ]
    };
    let pages: Vec<Vec<(u32, String)>> = (42..46).map(page).collect();
    let lines: Vec<Vec<(u32, &str)>> = pages.iter().map(|p| p.iter().map(|(s, t)| (*s, t.as_str())).collect()).collect();
    let refs: Vec<&[(u32, &str)]> = lines.iter().map(Vec::as_slice).collect();
    vec![
        ("Annales de philosophie.pdf", sample_pdf(&[&[(24, "Sujets"), (14, "La liberté suppose-t-elle des règles ?")]])),
        ("Physique, chapitre 3.pdf", sample_pdf(&refs)),
    ]
}

fn main() -> Result<()> {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "captures/apres".into()));
    std::fs::create_dir_all(&out)?;
    let mut h = Harness::new()?;
    let mut report = serde_json::Map::new();
    let mut layout = Vec::new();
    lanceur(&mut h, &out)?;
    if std::env::var("ASTERELLE_CAPTURES").is_ok_and(|only| only.split(',').all(|p| p.starts_with("lanceur"))) {
        return Ok(());
    }
    let mut failures = Vec::new();

    // 1. Premier dessin, changement de vue, captures par thème et par taille.
    let mut first_frames = Vec::new();
    let mut switches = Vec::new();
    for (w, hgt) in [(1440., 900.), (1920., 1080.), (1024., 700.)] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let start = Instant::now();
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.draw(window)?;
            first_frames.push(start.elapsed().as_secs_f32() * 1000.0);
            let tag = format!("{}x{}", w as u32, hgt as u32);

            h.shot(window, &out.join(format!("bureau-{theme}-{tag}.jpg")))?;
            let (ok, detail) = bureau_fits(&h.probe(&shell));
            layout.push(json!({ "vue": "bureau", "theme": theme, "taille": tag, "mesure": detail }));
            if !ok {
                failures.push(format!("Bureau coupé en {tag} ({theme})"));
            }

            h.with_shell(window, &shell, |s, w, cx| s.go(View::Notes, w, cx))?;
            h.shot(window, &out.join(format!("notes-{theme}-{tag}.jpg")))?;

            // Vue d’ensemble, telle qu’à l’ouverture, puis une étoile choisie.
            h.with_shell(window, &shell, |s, w, cx| s.go(View::Atlas, w, cx))?;
            h.shot(window, &out.join(format!("atlas-{theme}-{tag}-ensemble.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| {
                let note = s.vault_note_titled("Optique");
                s.galaxy().clone().update(cx, |g, cx| g.select_note(note, cx));
            })?;
            h.shot(window, &out.join(format!("atlas-{theme}-{tag}.jpg")))?;
            // Les trois autres projections, l’étoile d’Optique toujours choisie.
            for projection in [Projection::Univers, Projection::Cerveau, Projection::Reseau] {
                h.with_shell(window, &shell, |s, _, cx| s.set_projection(projection, cx))?;
                for _ in 0..250 {
                    if h.cx.update(|cx| shell.read(cx).galaxy().read(cx).network_ready()) || projection != Projection::Reseau {
                        break;
                    }
                    h.draw(window)?;
                    std::thread::sleep(Duration::from_millis(20));
                }
                let name = asterelle_core::tags::fold(projection.label());
                h.shot(window, &out.join(format!("atlas-{name}-{theme}-{tag}.jpg")))?;
            }
            // Réseau filtré : la syntaxe de la 0.8.3.
            h.with_shell(window, &shell, |s, _, cx| {
                let filter = s.atlas_filter();
                filter.update(cx, |f, cx| f.set_text("dossier:études OU liens:>6", cx));
            })?;
            h.shot(window, &out.join(format!("atlas-reseau-filtre-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.atlas_filter().update(cx, |f, cx| f.set_text("", cx));
                s.set_projection(Projection::Galaxie, cx);
            })?;

            h.with_shell(window, &shell, |s, w, cx| {
                s.go(View::Bureau, w, cx);
                s.open_palette("lumi", w, cx);
            })?;
            h.shot(window, &out.join(format!("palette-{theme}-{tag}.jpg")))?;

            h.with_shell(window, &shell, |s, w, cx| {
                s.close_palette(w, cx);
                s.open_duo(None, cx);
                s.duo.update(cx, |d, cx| d.ask(cx));
            })?;
            h.shot(window, &out.join(format!("duo-envoi-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| s.duo.update(cx, |d, cx| d.confirm(cx)))?;
            h.cx.run_until_parked();
            h.shot(window, &out.join(format!("duo-{theme}-{tag}.jpg")))?;
            let p = h.probe(&shell);
            let footer_ok = f32::from(p.sheet_footer.bottom()) <= f32::from(p.viewport.height) && f32::from(p.sheet_footer.top()) > f32::from(p.sheet.top());
            let results = h.cx.update(|cx| {
                let d = shell.read(cx).duo.read(cx);
                matches!(d.stage, Stage::Jobs(_)) && d.jobs.len() == 2 && d.jobs.iter().all(|j| j.text.is_some())
            });
            layout.push(json!({ "vue": "duo", "theme": theme, "taille": tag, "feuille": b(p.sheet), "pied": b(p.sheet_footer), "ok": footer_ok && results }));
            if !(footer_ok && results) {
                failures.push(format!("Pied de la feuille Duo invisible ou réponses absentes en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| {
                s.duo.update(cx, |d, cx| d.clear(cx));
                s.duo_open = false;
            })?;

            // Lot 4 : Ma mémoire, Relier deux idées, Correspondances.
            for (tab, name) in [(Tab::Vue, "memoire"), (Tab::Relier, "memoire-relier"), (Tab::Correspondances, "memoire-correspondances")] {
                h.with_shell(window, &shell, |s, _, cx| {
                    s.open_memoire(tab, cx);
                    if tab == Tab::Relier
                        && let Some(m) = s.memoire.clone()
                    {
                        m.update(cx, |m, cx| {
                            let far = m
                                .memory()
                                .recent
                                .iter()
                                .rev()
                                .map(|&i| m.memory().rows[i].path().to_owned())
                                .find(|p| m.a.as_deref().is_some_and(|a| m.memory().route(a, p).len() > 3));
                            m.b = far;
                            cx.notify();
                        });
                    }
                })?;
                h.cx.run_until_parked();
                h.shot(window, &out.join(format!("{name}-{theme}-{tag}.jpg")))?;
                let p = h.probe(&shell);
                let ok = f32::from(p.sheet_footer.bottom()) <= f32::from(p.viewport.height);
                if !ok {
                    failures.push(format!("Pied de la feuille {name} invisible en {tag} ({theme})"));
                }
            }
            h.with_shell(window, &shell, |s, _, _| s.memoire = None)?;

            // Lot 4 : Assistant, réponse en flux du serveur simulé (aucun service appelé).
            h.with_shell(window, &shell, |s, _, cx| {
                s.open_assistant(cx);
                if let Some(a) = s.assistant.clone() {
                    a.update(cx, |a, cx| {
                        a.set_model("llama3.2:3b", cx);
                        a.add_current_note(cx);
                        a.include_history = true;
                        a.prompt.update(cx, |p, cx| p.set_text("Explique-moi la lentille convergente en trois phrases", cx));
                        a.send(cx);
                    });
                }
            })?;
            for _ in 0..400 {
                h.draw(window)?;
                if h.cx.update(|cx| shell.read(cx).assistant.as_ref().is_some_and(|a| a.read(cx).job.is_none())) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
                h.cx.advance_clock(Duration::from_millis(20));
            }
            h.shot(window, &out.join(format!("assistant-{theme}-{tag}.jpg")))?;
            let answered = h.cx.update(|cx| {
                shell
                    .read(cx)
                    .assistant
                    .as_ref()
                    .is_some_and(|a| a.read(cx).history.last().is_some_and(|e| !e.is_user() && e.text.starts_with("Réponse simulée")))
            });
            let p = h.probe(&shell);
            if !answered || f32::from(p.sheet_footer.bottom()) > f32::from(p.viewport.height) {
                failures.push(format!("Assistant sans réponse ou pied invisible en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| {
                if let Some(a) = s.assistant.clone() {
                    a.update(cx, |a, cx| a.set_tab(asterelle_app::assistant::Tab::Cles, cx));
                }
            })?;
            h.shot(window, &out.join(format!("assistant-cles-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| {
                if let Some(a) = s.assistant.clone() {
                    a.update(cx, |a, cx| {
                        a.set_tab(asterelle_app::assistant::Tab::Conversation, cx);
                        a.history.clear();
                    });
                }
                s.assistant_open = false;
            })?;

            // Lot 4 : Coworking, mission simulée arrêtée sur une demande d’écriture.
            let projet = std::env::temp_dir().join("asterelle-captures-projet-optique");
            std::fs::create_dir_all(&projet)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.open_coworking(cx);
                if let Some(c) = s.coworking.clone() {
                    c.update(cx, |c, cx| {
                        c.close_session(cx);
                        c.choose(projet.clone(), cx);
                        if c.inbox.items.is_empty() {
                            c.prompt.update(cx, |p, cx| p.set_text("Relis les fiches d’optique et liste les notions à revoir", cx));
                            c.agent.update(cx, |p, cx| p.set_text("Codex", cx));
                            c.keep_demand(cx);
                        }
                        c.options.budget = 1.0;
                        c.prompt.update(cx, |p, cx| p.set_text("Prépare un plan de révision pour le partiel d’optique", cx));
                        c.send(cx);
                    });
                }
            })?;
            for _ in 0..400 {
                h.draw(window)?;
                if h.cx.update(|cx| shell.read(cx).coworking.as_ref().is_some_and(|c| !c.read(cx).snapshot.requests.is_empty())) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
                h.cx.advance_clock(Duration::from_millis(60));
            }
            h.draw(window)?;
            h.shot(window, &out.join(format!("coworking-{theme}-{tag}.jpg")))?;
            let asked = h.cx.update(|cx| shell.read(cx).coworking.as_ref().is_some_and(|c| !c.read(cx).snapshot.requests.is_empty()));
            let p = h.probe(&shell);
            if !asked || f32::from(p.sheet_footer.bottom()) > f32::from(p.viewport.height) {
                failures.push(format!("Coworking sans demande d’autorisation ou pied invisible en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| {
                if let Some(c) = s.coworking.clone() {
                    c.update(cx, |c, cx| c.close_session(cx));
                }
                s.coworking_open = false;
            })?;

            // Vues du lot 3 : agenda (trois rendez-vous), journal, espaces, réglages, formulaires.
            h.with_shell(window, &shell, |s, w, cx| {
                s.duo_open = false;
                let events: Vec<asterelle_core::agenda::Event> = serde_json::from_value(json!([
                    { "id": "a", "title": "Partiel d’optique", "day": "2026-12-15", "time": "09:00", "duration": 120, "category": "Études" },
                    { "id": "b", "title": "Rendu du TP ondes", "day": "2026-12-15", "time": "17:30", "duration": 30, "category": "Études" },
                    { "id": "c", "title": "Course à pied", "day": "2026-12-01", "time": "07:00", "duration": 45, "repeat": { "frequency": "weekly", "interval": 1 } }
                ]))
                .unwrap();
                let _ = s.kv_write_events(events);
                s.show_agenda_day(2026, 12, 15);
                s.go(View::Agenda, w, cx);
            })?;
            h.shot(window, &out.join(format!("agenda-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| s.open_form(asterelle_app::forms::Kind::Event { existing: None, day: "2026-12-15".into() }, w, cx))?;
            h.shot(window, &out.join(format!("agenda-formulaire-{theme}-{tag}.jpg")))?;
            for (mode, label) in [(Mode::Week, "semaine"), (Mode::Day, "journee")] {
                h.with_shell(window, &shell, |s, w, cx| {
                    s.close_form_public(w, cx);
                    s.set_agenda_mode(mode, cx);
                })?;
                h.shot(window, &out.join(format!("agenda-vue-{label}-{theme}-{tag}.jpg")))?;
            }
            // Tâches de tout le coffre, puis créneau réservé pour l’une d’elles.
            h.with_shell(window, &shell, |s, _, cx| {
                s.set_agenda_mode(Mode::Month, cx);
                s.open_task_list(cx);
                s.edit_task_list(|l| (l.expanded, l.filters.status) = (true, "active".into()), cx);
            })?;
            h.shot(window, &out.join(format!("agenda-taches-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                let open = s.vault_tasks().iter().find(|c| !c.task.done).map(|c| (c.task.path.clone(), c.task.line));
                if let Some((path, line)) = open {
                    s.open_task_slot(&path, line, w, cx);
                }
                s.find_slots(cx);
            })?;
            h.shot(window, &out.join(format!("agenda-creneau-{theme}-{tag}.jpg")))?;
            // Cartes d’un cours, réponse montrée.
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_form_public(w, cx);
                s.close_agenda_tool(cx);
                s.open_course("Études/Cartes mémoire.md", None, w, cx);
                s.show_course_answer(cx);
            })?;
            h.shot(window, &out.join(format!("agenda-cours-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| s.close_course(w, cx))?;
            // Outils de l’agenda 0.8.2 : emploi du temps, import ICS vérifié, minuteur, Google Agenda.
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_form_public(w, cx);
                s.open_timetable(cx);
            })?;
            h.shot(window, &out.join(format!("agenda-semaine-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.open_calendar_import(cx);
                if let Some(asterelle_app::agenda_outils::Tool::Import(st)) = s.agenda_tool_ref() {
                    let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:td-1\r\nSUMMARY:TD d’optique\r\nDTSTART:20261217T140000\r\nDTEND:20261217T160000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:club-1\r\nSUMMARY:Club d’astronomie\r\nDTSTART:20261218T190000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
                    st.editor.update(cx, |e, cx| e.set_text(ics, cx));
                }
                s.submit_calendar_import(cx);
            })?;
            h.shot(window, &out.join(format!("agenda-import-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.set_focus_clock(0, cx);
                s.open_focus_clock(w, cx);
                s.start_focus(cx);
                s.set_focus_clock(7 * 60_000 + 18_000, cx);
            })?;
            h.shot(window, &out.join(format!("agenda-minuteur-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.stop_focus(cx);
                s.open_calendar_link(cx);
            })?;
            h.shot(window, &out.join(format!("agenda-google-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_agenda_tool(cx);
                s.go(View::Journal, w, cx);
            })?;
            h.shot(window, &out.join(format!("journal-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.journal_phase(asterelle_app::journal::Phase::Evening, cx);
                s.toggle_journal_focus(cx);
            })?;
            h.shot(window, &out.join(format!("journal-concentration-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.toggle_journal_focus(cx);
                s.journal_phase(asterelle_app::journal::Phase::Morning, cx);
                s.go(View::Espaces, w, cx);
            })?;
            h.shot(window, &out.join(format!("espaces-{theme}-{tag}.jpg")))?;
            // Lot 5 : Mon atelier, trois projets créés avec les modèles de la 0.8.2.
            h.with_shell(window, &shell, |s, w, cx| {
                use asterelle_studios::projects::{Template, split_directions};
                s.create_project("Lucioles", Template::Game, w, cx);
                s.create_project("Clip de fin d’année", Template::Video, w, cx);
                s.create_project("Partiel d’optique", Template::Study, w, cx);
                let fiche = "Projets/Révisions/Partiel d’optique/Partiel d’optique.md";
                s.add_project_task(fiche, "Rendre le TP de spectrométrie", Some("2026-12-18"), w, cx);
                let steps = split_directions("Relire le chapitre sur les lentilles. Refaire les exercices 4 et 5").unwrap();
                s.add_project_steps(fiche, &steps, w, cx);
                let done = s
                    .project_cards()
                    .iter()
                    .find(|c| c.project.path == fiche)
                    .and_then(|c| c.overview.open.iter().find(|t| t.label == "Relire le cours").cloned());
                if let Some(task) = done {
                    s.toggle_project_task(&task, w, cx);
                }
                let lucioles = "Projets/Jeux/Lucioles/Lucioles.md";
                if let Some(task) = s.project_cards().iter().find(|c| c.project.path == lucioles).and_then(|c| c.overview.open.first().cloned()) {
                    s.toggle_project_task(&task, w, cx);
                }
                s.open_form(asterelle_app::forms::Kind::NewNote, w, cx);
                if let Some(form) = s.form.clone() {
                    form.update(cx, |f, cx| {
                        f.set_field(0, "Fiche lentilles", cx);
                        f.set_field(1, "Projets/Révisions/Partiel d’optique", cx);
                        f.submit(cx);
                    });
                }
            })?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_project(cx);
                s.notice = None;
                s.go(View::Projets, w, cx);
            })?;
            h.shot(window, &out.join(format!("atelier-{theme}-{tag}.jpg")))?;
            // La suite de l’accueil : les premiers blocs masqués par « Disposition », puis rétablis.
            h.with_shell(window, &shell, |s, _, cx| {
                for id in ["welcome", "today", "start", "metrics"] {
                    s.arrange_home(id, "hide", cx);
                }
            })?;
            h.shot(window, &out.join(format!("atelier-suite-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.toggle_arranging(cx);
                s.arrange_home("", "reset", cx);
            })?;
            h.shot(window, &out.join(format!("atelier-disposition-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| s.toggle_arranging(cx))?;
            let cards = h.cx.update(|cx| shell.read(cx).project_cards().len());
            if cards != 3 {
                failures.push(format!("Mon atelier : {cards} projets au lieu de 3 en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, w, cx| s.open_project("Projets/Révisions/Partiel d’optique/Partiel d’optique.md", w, cx))?;
            h.shot(window, &out.join(format!("projet-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                if let Some(p) = asterelle_studios::projects::Project::from_path("Projets/Révisions/Partiel d’optique/Partiel d’optique.md") {
                    s.open_project_files(&p, w, cx);
                }
            })?;
            h.shot(window, &out.join(format!("fichiers-projet-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                let source = "Lire le chapitre 3 en entier. Refaire les exercices 4 et 5 sans la correction. Préparer deux questions pour la séance de jeudi";
                let steps = asterelle_studios::projects::split_directions(source).unwrap_or_default();
                let path = "Projets/Révisions/Partiel d’optique/Partiel d’optique.md".into();
                s.open_form(asterelle_app::forms::Kind::StepsReview { path, rev: None, source: source.into(), steps }, w, cx);
            })?;
            h.shot(window, &out.join(format!("projet-etapes-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                let options = ["Boîte de réception", "Partiel d’optique", "Carnet de croquis"].map(|o| (o.to_owned(), o.to_owned())).to_vec();
                let place = asterelle_app::forms::Choice { title: "Destination".into(), options, selected: 1 };
                let reply = "1. Revoir la réfraction avec un schéma\n2. Refaire les exercices 4 et 5\n3. Se tester sur dix cartes avant de dormir".into();
                s.open_form(asterelle_app::forms::Kind::ClaudeResult { title: "Plan de révision du partiel".into(), reply, place }, w, cx);
            })?;
            h.shot(window, &out.join(format!("projet-reponse-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| s.open_form(asterelle_app::forms::Kind::NewProject { template: None }, w, cx))?;
            h.shot(window, &out.join(format!("nouveau-projet-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| s.close_form_public(w, cx))?;
            // Atelier 2D : le parcours des cristaux de la 0.8.2, en essai puis à dessiner.
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_levels("Projets/Jeux/Lucioles/Lucioles.md", w, cx);
                s.try_starter_level(w, cx);
                for key in ["right", "d", "d", "d", "d", "d", "d"] {
                    s.level_key(key, cx);
                }
                s.notice = None;
            })?;
            h.shot(window, &out.join(format!("atelier-2d-essai-{theme}-{tag}.jpg")))?;
            let playing = h.cx.update(|cx| shell.read(cx).level_playing());
            if !playing {
                failures.push(format!("Atelier 2D : l’essai ne s’est pas lancé en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| {
                s.level_key("escape", cx);
            })?;
            h.shot(window, &out.join(format!("atelier-2d-{theme}-{tag}.jpg")))?;
            // Le même parcours avec ses mécaniques : règles, patrouille, plateforme, réglages.
            h.with_shell(window, &shell, |s, _, cx| {
                use asterelle_studios::levels::Level;
                let Some(base) = s.level_draft().cloned() else { return };
                let mut raw = base.to_json();
                let extra = serde_json::json!({
                    "logic": {
                        "variables": [{"id": "cles", "name": "Clés trouvées", "scope": "level", "initial": 0}],
                        "zones": [{"id": "clairiere", "name": "Clairière", "min": [2, 2], "max": [6, 5], "prompt": "Écouter les lucioles"}],
                        "rules": [
                            {"id": "r1", "trigger": "enter", "zone": "clairiere", "action": "message", "message": "La lumière vient du nord"},
                            {"id": "r2", "trigger": "collect", "action": "add", "variable": "cles", "value": 1}
                        ],
                        "switches": [], "items": [], "collectibles": [], "slots": 6
                    },
                    "people": {
                        "variants": [{"id": "nuit", "name": "Tenue de nuit", "color": "#8fb7ff", "speed": 80}],
                        "player": "",
                        "actors": [{"id": "lina", "name": "Lina", "start": 40, "end": 45, "travel": 1400, "radius": 1, "message": "Suis les cristaux", "variant": "nuit"}]
                    },
                    "jump": {"height": 18, "rise": 220, "fall": 180, "buffer": 120}
                });
                for (k, v) in extra.as_object().unwrap() {
                    raw[k] = v.clone();
                }
                if let Some(level) = Level::parse(&format!("```asterelle-level\n{raw}\n```\n")) {
                    s.replace_level(level, cx);
                }
            })?;
            for (name, tab) in [("regles", asterelle_app::atelier2d::Tab::Logic), ("personnages", asterelle_app::atelier2d::Tab::People), ("jeu", asterelle_app::atelier2d::Tab::Game)] {
                h.with_shell(window, &shell, |s, _, cx| s.set_level_tab(tab, cx))?;
                h.shot(window, &out.join(format!("atelier-2d-{name}-{theme}-{tag}.jpg")))?;
            }
            h.with_shell(window, &shell, |s, w, cx| s.open_level_form("rule", "", w, cx))?;
            h.shot(window, &out.join(format!("atelier-2d-fiche-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_form_public(w, cx);
                s.undo_level(false, cx);
                s.set_level_tab(asterelle_app::atelier2d::Tab::Check, cx);
            })?;
            h.with_shell(window, &shell, |s, w, cx| s.open_form(asterelle_app::forms::Kind::NewLevel, w, cx))?;
            h.shot(window, &out.join(format!("nouveau-niveau-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_form_public(w, cx);
                s.close_levels(w, cx);
            })?;
            // « Unity et Unreal » : le projet de moteur prêt à créer, Unreal choisi.
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_engine("Projets/Jeux/Lucioles/Lucioles.md", w, cx);
                s.set_engine(asterelle_studios::engine::Engine::Unreal, cx);
                s.notice = None;
            })?;
            h.shot(window, &out.join(format!("moteur-{theme}-{tag}.jpg")))?;
            let found = h.cx.update(|cx| shell.read(cx).engine_levels().len());
            if found == 0 {
                failures.push(format!("Unity et Unreal : aucun niveau trouvé en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| s.close_engine(cx))?;
            // « Travail d’équipe » : un fil commenté, puis l’ordre du jour avec ses votes.
            h.with_shell(window, &shell, |s, w, cx| {
                use asterelle_studios::team;
                s.open_team("Projets/Jeux/Lucioles/Lucioles.md", w, cx);
                let Some(Ok(base)) = s.team_book() else { return };
                let card = |kind: &str, id: &str, v: serde_json::Value| team::card(kind, v.as_object().unwrap(), id).unwrap();
                let mut book = base.clone();
                let thread = team::thread(
                    &serde_json::json!({"path": "Projets/Jeux/Lucioles/Lucioles.md", "block": "intro", "author": "Lina", "body": "Le premier niveau est trop sombre au début, on perd les lucioles de vue", "at": 1,
                        "replies": [{"author": "Marc", "body": "J’éclaircis le sol et j’ajoute un halo autour du joueur", "at": 2}]}),
                    "fil-1",
                    0.,
                )
                .unwrap();
                book = team::put(&book, "threads", thread).unwrap();
                book = team::put(&book, "agenda", card("agenda", "sujet-1", serde_json::json!({"title": "Choisir la musique du niveau 2", "author": "Lina", "day": "2026-12-18", "duration": "20", "owner": "Marc", "body": "Piano seul ou orchestre léger", "votes": ["Lina", "Zoé"]}))).unwrap();
                book = team::put(&book, "agenda", card("agenda", "sujet-2", serde_json::json!({"title": "Date de la démo", "author": "Marc", "day": "2026-12-18", "duration": "15", "owner": "Nadir", "body": "Avant ou après les vacances"}))).unwrap();
                book = team::put(&book, "agenda", card("agenda", "sujet-3", serde_json::json!({"title": "Retours des testeurs", "author": "Zoé", "day": "2027-01-08", "duration": "30", "owner": "Zoé", "body": "Lire les notes des essais"}))).unwrap();
                s.run_submit(asterelle_app::forms::Submit::Team { base: Box::new(base), book: Box::new(book), active: Some("fil-1".into()), check: None }, w, cx);
                s.notice = None;
            })?;
            h.shot(window, &out.join(format!("equipe-{theme}-{tag}.jpg")))?;
            let threads = h.cx.update(|cx| shell.read(cx).team_book().and_then(Result::ok).map_or(0, |b| b["threads"].as_array().map_or(0, Vec::len)));
            if threads != 1 {
                failures.push(format!("Travail d’équipe : {threads} fils au lieu de 1 en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| {
                s.set_team_tab("agenda", cx);
                s.toggle_team_row("sujet-1", cx);
            })?;
            h.shot(window, &out.join(format!("equipe-ordre-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, _, cx| s.close_team(cx))?;
            // Cartes de révision du partiel d’optique, puis une séance.
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_study("Projets/Révisions/Partiel d’optique/Partiel d’optique.md", w, cx);
                s.set_study_today("2026-12-17");
            })?;
            let cards = [
                ("Lentilles", "Où convergent les rayons parallèles après une lentille convergente ?", "Au foyer image", "Pense au soleil et à la loupe"),
                ("Lentilles", "Que vaut la vergence d’une lentille de focale 50 cm ?", "2 dioptries", ""),
                ("Lumière", "Vitesse de la lumière dans le vide", "Environ 300 000 km/s", ""),
            ];
            for (chapter, prompt, answer, hints) in cards {
                h.with_shell(window, &shell, |s, w, cx| {
                    s.new_study_card(w, cx);
                    if let Some(form) = s.form.clone() {
                        form.update(cx, |f, cx| {
                            f.set_field(0, chapter, cx);
                            f.set_field(1, prompt, cx);
                            f.set_field(2, answer, cx);
                            f.set_field(3, hints, cx);
                            f.submit(cx);
                        });
                    }
                })?;
            }
            h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
            h.shot(window, &out.join(format!("revisions-{theme}-{tag}.jpg")))?;
            let count = h.cx.update(|cx| shell.read(cx).study_cards().len());
            if count != 3 {
                failures.push(format!("Révisions : {count} cartes au lieu de 3 en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, w, cx| {
                s.start_study(false, w, cx);
                s.reveal_study(cx);
            })?;
            h.shot(window, &out.join(format!("revisions-seance-{theme}-{tag}.jpg")))?;
            study_tools(&mut h, window, &shell, &out, &format!("{theme}-{tag}"))?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.end_study(cx);
                s.close_study(cx);
            })?;
            // Atelier de dessin : une toile de la 0.8.2, quelques traits sur deux calques.
            h.with_shell(window, &shell, |s, w, cx| {
                s.create_project("Carnet de croquis", asterelle_studios::projects::Template::Art, w, cx);
                s.open_drawing("Projets/Dessin/Carnet de croquis/Carnet de croquis.md", w, cx);
                s.open_form(asterelle_app::forms::Kind::NewDrawing, w, cx);
            })?;
            h.shot(window, &out.join(format!("nouvelle-toile-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_form_public(w, cx);
                s.create_drawing("Nuit sur la colline", 900, 600, 96, w, cx);
            })?;
            for (color, size, kind, opacity, points) in sketch() {
                h.with_shell(window, &shell, |s, w, cx| {
                    s.set_drawing_brush(color, size, cx);
                    s.tune_drawing_brush(|b| (b.kind, b.opacity) = (kind, opacity), cx);
                    s.draw_stroke(&points, w, cx);
                })?;
            }
            h.with_shell(window, &shell, |s, w, cx| s.add_drawing_layer(w, cx))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.set_drawing_brush(asterelle_studios::drawing::PALETTE[1], 14., cx);
                s.tune_drawing_brush(|b| (b.kind, b.opacity) = ("round", 1.), cx);
                // Halo de lune, un cercle fermé.
                let moon: Vec<(f64, f64)> = (0..=48).map(|i| f64::from(i) * std::f64::consts::PI / 24.).map(|a| (690. + 74. * a.cos(), 150. + 74. * a.sin())).collect();
                s.draw_stroke(&moon, w, cx);
                s.notice = None;
            })?;
            h.shot(window, &out.join(format!("dessin-{theme}-{tag}.jpg")))?;
            let gestures = h.cx.update(|cx| shell.read(cx).current_drawing().and_then(|d| d.2).map_or(0, |d| d.edits.len()));
            if gestures != sketch().len() + 2 {
                failures.push(format!("Dessin : {gestures} gestes au lieu de {} en {tag} ({theme})", sketch().len() + 2));
            }
            drawing_studio(&mut h, window, &shell, &out, &format!("{theme}-{tag}"))?;
            h.with_shell(window, &shell, |s, _, cx| s.close_drawing(cx))?;
            // Montage du clip : repères, plans, extraits et sous-titres saisis par les formulaires.
            h.with_shell(window, &shell, |s, w, cx| s.open_montage("Projets/Montage vidéo/Clip de fin d’année/Clip de fin d’année.md", w, cx))?;
            let items: [(Track, &[&str]); 11] = [
                (Track::Markers, &["Ouverture sur la ville", "0"]),
                (Track::Markers, &["Interview de Lina", "42"]),
                (Track::Markers, &["Remise des diplômes", "95,5"]),
                (Track::Shots, &["Plan large du toit au lever du jour", "8", "Toit du lycée", "aube, drone"]),
                (Track::Shots, &["Mains sur le piano", "4", "Salle de musique", "gros plan"]),
                (Track::Shots, &["Rires dans le couloir", "6", "", "caméra à l’épaule"]),
                (Track::Cuts, &["Ouverture", "0", "12"]),
                (Track::Cuts, &["Interview", "42", "71"]),
                (Track::Cuts, &["Final", "95,5", "118"]),
                (Track::Subtitles, &["On a tout donné cette année", "44", "47,5"]),
                (Track::Subtitles, &["Merci à tous les profs", "60", "62"]),
            ];
            for (track, fields) in items {
                h.with_shell(window, &shell, |s, w, cx| {
                    s.edit_montage_item(track, None, w, cx);
                    if let Some(form) = s.form.clone() {
                        form.update(cx, |f, cx| {
                            for (i, v) in fields.iter().enumerate() {
                                f.set_field(i, v, cx);
                            }
                            f.submit(cx);
                        });
                    }
                })?;
            }
            h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
            h.shot(window, &out.join(format!("montage-{theme}-{tag}.jpg")))?;
            let counted = h.cx.update(|cx| {
                shell.read(cx).montage_book().and_then(|b| b.2.ok()).map_or(0, |b| {
                    b.markers.len()
                        + b.shots.len()
                        + b.list(asterelle_studios::montage::Kind::Cuts).len()
                        + b.list(asterelle_studios::montage::Kind::Subtitles).len()
                })
            });
            if counted != 11 {
                failures.push(format!("Montage : {counted} éléments au lieu de 11 en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, w, cx| s.edit_montage_item(Track::Cuts, None, w, cx))?;
            h.shot(window, &out.join(format!("montage-extrait-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_form_public(w, cx);
                s.close_montage(cx);
            })?;
            // Cahier de tests d’un projet Business : deux hypothèses, des éléments, un essai mesuré et une décision.
            {
                use asterelle_studios::business::Operation as B;
                let fiche = "Projets/Business/Atelier vélo solidaire/Atelier vélo solidaire.md";
                h.with_shell(window, &shell, |s, w, cx| {
                    s.create_project("Atelier vélo solidaire", asterelle_studios::projects::Template::Business, w, cx);
                    s.open_business(fiche, w, cx);
                    s.set_business_today("2026-03-12");
                })?;
                let trial = |shell: &Entity<Shell>, cx: &mut HeadlessAppContext| {
                    cx.update(|cx| {
                        shell
                            .read(cx)
                            .business_book()
                            .and_then(|b| b.2)
                            .and_then(|b| b["trials"].as_array().and_then(|a| a.first()).and_then(|t| t["id"].as_str().map(str::to_owned)))
                    })
                };
                let steps: [(B, bool, &[&str]); 8] = [
                    (B::Hypothesis, false, &["Les commerces du quartier prêteraient un local", "Un accord écrit pour un samedi par mois"]),
                    (B::Hypothesis, false, &["Les étudiants paieraient une réparation rapide", "Cinq réparations payées sur un même stand"]),
                    (B::Proof, false, &["Douze étudiants disent qu’ils viendraient", "Sondage à la sortie du restaurant universitaire", "2026-03-02", ""]),
                    (B::Proof, false, &["Trois vélos réparés contre un café", "Premier stand improvisé", "2026-03-05", ""]),
                    (B::Trial, false, &["Stand du jeudi midi", "Réparations payées", "vélos", "2", "6"]),
                    (B::Measure, true, &["3", "2026-03-06", "Pluie à partir de 13 h"]),
                    (B::Measure, true, &["5", "2026-03-12", "Affiche posée la veille"]),
                    (
                        B::Decision,
                        false,
                        &[
                            "Garder le jeudi midi",
                            "Les deux mesures montent et la file d’attente reste courte",
                            "Tester une affiche au bâtiment B",
                            "2026-03-12",
                        ],
                    ),
                ];
                for (op, on_trial, fields) in steps {
                    let id = if on_trial { trial(&shell, &mut h.cx) } else { None };
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_business(Some(op), id.as_deref(), w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                for (i, v) in fields.iter().enumerate() {
                                    f.set_field(i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("cahier-{theme}-{tag}.jpg")))?;
                let counted = h.cx.update(|cx| {
                    shell.read(cx).business_book().and_then(|b| b.2).map_or(0, |b| {
                        let n = |k: &str| b[k].as_array().map_or(0, Vec::len);
                        n("hypotheses") + n("proofs") + n("trials") + n("decisions") + b["trials"][0]["observations"].as_array().map_or(0, Vec::len)
                    })
                });
                if counted != 8 {
                    failures.push(format!("Cahier de tests : {counted} éléments au lieu de 8 en {tag} ({theme})"));
                }
                h.with_shell(window, &shell, |s, w, cx| s.edit_business(Some(B::Trial), None, w, cx))?;
                h.shot(window, &out.join(format!("cahier-essai-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| s.close_form_public(w, cx))?;
                // Développer mon activité : prospects, pipeline d’opportunités, catalogue et devis.
                let venture = serde_json::json!({
                    "contacts": [
                        {"id": "c1", "title": "Résidence universitaire Lumière", "origin": "Stand du jeudi", "context": "Cent vingt vélos dans le local, aucun atelier sur place", "contact": "accueil@residence-lumiere.fr", "note": ""},
                        {"id": "c2", "title": "Mairie du 7e", "origin": "Forum des associations", "context": "Cherche un atelier pour la semaine de la mobilité", "contact": "", "note": ""}
                    ],
                    "deals": [
                        {"id": "d1", "title": "Révision des vélos de la résidence", "contact": "c1", "stage": "decouverte", "amount": 480, "currency": "EUR", "day": "2026-03-20", "next": "Envoyer la grille des tarifs"},
                        {"id": "d2", "title": "Atelier mobilité de la mairie", "contact": "c2", "stage": "proposition", "amount": 1200, "currency": "EUR", "day": "2026-03-25", "next": "Relancer après la commission"},
                        {"id": "d3", "title": "Forfait entretien du club de triathlon", "contact": "", "stage": "accord", "amount": 650, "currency": "EUR", "day": "2026-03-18", "next": ""},
                        {"id": "d4", "title": "Stand au forum de rentrée", "contact": "", "stage": "decouverte", "amount": 150, "currency": "EUR", "day": "2026-04-02", "next": "Réserver l’emplacement"}
                    ],
                    "products": [
                        {"id": "p1", "title": "Révision", "variant": "Révision complète", "options": "Freins, dérailleur, pneus", "amount": 35, "currency": "EUR", "note": ""}
                    ],
                    "quotes": [
                        {"id": "q1", "title": "Atelier mobilité de printemps", "client": "Mairie du 7e", "currency": "EUR", "day": "2026-03-12", "valid": "2026-04-12", "terms": "Paiement à trente jours après l’atelier", "tax": 20, "lines": [
                            {"id": "l1", "label": "Atelier réparation, demi-journée", "quantity": 2, "unit": 280},
                            {"id": "l2", "label": "Kit de pièces détachées", "quantity": 15, "unit": 12.5},
                            {"id": "l3", "label": "Déplacement du matériel", "quantity": 1, "unit": 45}
                        ]}
                    ]
                });
                let base = h.cx.update(|cx| shell.read(cx).business_book().and_then(|b| b.2)).ok_or_else(|| anyhow::anyhow!("cahier de démonstration illisible"))?;
                h.with_shell(window, &shell, |s, w, cx| {
                    s.run_submit(asterelle_app::forms::Submit::Venture { base: Box::new(base.clone()), data: Box::new(venture.clone()), active: None, done: "" }, w, cx);
                })?;
                h.settle(window)?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.open_venture(cx);
                    s.set_venture_group("sales", cx);
                    s.set_venture_tool("deals", cx);
                    s.notice = None;
                })?;
                h.settle(window)?;
                h.shot(window, &out.join(format!("activite-{theme}-{tag}.jpg")))?;
                let deals = h.cx.update(|cx| shell.read(cx).venture_data().map(|(_, d)| d["deals"].as_array().map_or(0, Vec::len)));
                if deals != Some(4) {
                    failures.push(format!("Développer mon activité : {deals:?} opportunités au lieu de 4 en {tag} ({theme})"));
                }
                if tag == "1440x900" {
                    h.with_shell(window, &shell, |s, _, cx| {
                        s.set_venture_tool("quotes", cx);
                        s.toggle_venture_row("q1", cx);
                    })?;
                    h.settle(window)?;
                    h.shot(window, &out.join(format!("activite-devis-{theme}-{tag}.jpg")))?;
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.close_venture(cx);
                    s.close_business(cx);
                })?;
            }
            // Portefeuille d’un projet Organisation : cinq projets suivis, une capacité, un lien et un modèle de rôles.
            {
                use asterelle_app::forms::{Kind as FormKind, PortfolioOp as Po};
                let fiche = "Projets/Organisation/Année de terminale/Année de terminale.md";
                h.with_shell(window, &shell, |s, w, cx| {
                    s.create_project("Année de terminale", asterelle_studios::projects::Template::Planning, w, cx);
                    s.open_portfolio(fiche, w, cx);
                    s.set_portfolio_week("2026-03-04", cx);
                })?;
                let (lucioles, clip, optique, croquis, velo) = (
                    "Projets/Jeux/Lucioles/Lucioles.md",
                    "Projets/Montage vidéo/Clip de fin d’année/Clip de fin d’année.md",
                    "Projets/Révisions/Partiel d’optique/Partiel d’optique.md",
                    "Projets/Dessin/Carnet de croquis/Carnet de croquis.md",
                    "Projets/Business/Atelier vélo solidaire/Atelier vélo solidaire.md",
                );
                let steps: [(Po, Vec<&str>, Vec<&str>); 8] = [
                    (Po::Item, vec![lucioles, "active"], vec!["Rendre un prototype jouable", "2026-03-02", "2026-04-12", "6"]),
                    (Po::Item, vec![croquis, "planned"], vec!["Rendre un prototype jouable", "2026-03-09", "2026-05-31", "3"]),
                    (Po::Item, vec![optique, "active"], vec!["Réussir le bac", "2026-03-02", "2026-03-29", "5,5"]),
                    (Po::Item, vec![clip, "planned"], vec!["Réussir le bac", "2026-03-16", "2026-06-20", "4"]),
                    (Po::Item, vec![velo, "done"], vec!["Gagner un peu d’argent", "2026-02-02", "2026-03-01", "2"]),
                    (Po::Capacity, vec![], vec!["15"]),
                    (Po::Edge, vec![optique, clip], vec!["Tourner après le partiel"]),
                    (Po::Template, vec![], vec!["Tournage du clip", "Réalisation | Lina | Découpage et plans\nSon | Hugo | Perche et micros\nMontage | Inès"]),
                ];
                for (op, picks, fields) in steps {
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_portfolio(op, None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::Portfolio { choices, .. } = &mut f.kind {
                                    for (c, key) in choices.iter_mut().zip(&picks) {
                                        c.selected = c.options.iter().position(|o| o.0 == *key).unwrap_or(0);
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in fields.iter().enumerate() {
                                    f.set_field(i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("portefeuille-{theme}-{tag}.jpg")))?;
                let counted = h.cx.update(|cx| {
                    shell
                        .read(cx)
                        .portfolio_book()
                        .and_then(|b| b.2.ok())
                        .map_or(0, |b| b.items.len() + b.edges.len() + b.roles.len() + usize::from(b.capacity == 15.))
                });
                if counted != 8 {
                    failures.push(format!("Portefeuille : {counted} éléments au lieu de 8 en {tag} ({theme})"));
                }
                h.with_shell(window, &shell, |s, _, cx| s.set_portfolio_tab(1, cx))?;
                h.shot(window, &out.join(format!("portefeuille-charge-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| s.set_portfolio_tab(2, cx))?;
                h.shot(window, &out.join(format!("portefeuille-liens-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| s.edit_portfolio(Po::Item, Some(lucioles), w, cx))?;
                h.shot(window, &out.join(format!("portefeuille-projet-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| {
                    s.close_form_public(w, cx);
                    s.close_portfolio(cx);
                })?;
            }
            // Atelier Roblox Studio : deux places, une version appliquée, un contrôle et un scénario rendus par un faux plugin.
            {
                use asterelle_app::studio::{StudioField as Sf, StudioSave};
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                let source = "local Lucioles = {}\n\nlocal Players = game:GetService(\"Players\")\n\n-- Une luciole allumée par balise atteinte.\nfunction Lucioles.allumer(player: Player, balise: BasePart)\n\tlocal score = player:FindFirstChild(\"leaderstats\")\n\tif score then\n\t\tscore.Balises.Value += 1\n\tend\n\tbalise.Color = Color3.fromRGB(252, 198, 113)\nend\n\nfunction Lucioles.message(): string\n\treturn \"Les lucioles t’attendent\"\nend\n\nreturn Lucioles\n";
                h.with_shell(window, &shell, |s, w, cx| {
                    s.create_project("Obby des lucioles", asterelle_studios::projects::Template::Roblox, w, cx);
                    s.open_studio(fiche, w, cx);
                    s.set_studio_field(Sf::Module, "Lucioles", cx);
                    s.set_studio_field(Sf::Source, source, cx);
                    s.set_studio_field(Sf::Label, "Obby des lucioles", cx);
                    s.save_studio(StudioSave::Draft, w, cx);
                })?;
                h.with_shell(window, &shell, |s, w, cx| s.add_roblox_place("Monde des cristaux", "4242", w, cx))?;
                h.with_shell(window, &shell, |s, w, cx| {
                    s.select_studio_place("", cx);
                    s.add_starter_scenario(w, cx);
                    s.save_studio(StudioSave::Start, w, cx);
                })?;
                let code = h.cx.update(|cx| shell.update(cx, |s, cx| s.studio_snapshot(cx)))["code"].as_str().unwrap_or("").to_owned();
                let plugin = |route: &str, extra: serde_json::Value| -> serde_json::Value {
                    use std::io::{Read, Write};
                    let Some((port, secret)) = code.split_once('.') else { return serde_json::Value::Null };
                    let mut body = serde_json::json!({"client": "0f8fad5b-d9cb-469f-a165-70867728950e", "place": "0", "universe": "0", "name": "Obby des lucioles", "audit": true, "scenario": true, "replay": true});
                    for (k, v) in extra.as_object().into_iter().flatten() {
                        body[k] = v.clone();
                    }
                    let text = body.to_string();
                    let Ok(mut stream) = std::net::TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap_or(0))) else { return serde_json::Value::Null };
                    let _ = write!(stream, "POST /asterelle/v1/{route} HTTP/1.1\r\nX-Asterelle-Link: {secret}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
                    let mut out = String::new();
                    let _ = stream.read_to_string(&mut out);
                    out.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()).unwrap_or_default()
                };
                let pending = |h: &mut Harness, shell: &Entity<Shell>| {
                    h.cx.update(|cx| shell.update(cx, |s, cx| s.studio_snapshot(cx)))["pending"]["id"].as_str().unwrap_or("").to_owned()
                };
                plugin("ping", serde_json::json!({}));
                h.with_shell(window, &shell, |s, w, cx| {
                    s.set_studio_field(Sf::Title, "Premier parcours", cx);
                    s.save_studio(StudioSave::Prepare, w, cx);
                })?;
                let id = pending(&mut h, &shell);
                plugin("take", serde_json::json!({"id": id}));
                plugin("result", serde_json::json!({"id": id, "ok": true}));
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_studio_field(Sf::Audit, "Zone de départ", cx);
                    s.studio_link("audit", cx);
                })?;
                let id = pending(&mut h, &shell);
                plugin("take", serde_json::json!({"id": id}));
                plugin(
                    "result",
                    serde_json::json!({"id": id, "ok": true, "report": {"placeVersion": 18, "partial": false, "viewport": [12.5, 8, -40],
                    "stats": {"objects": 412, "spawns": 1, "unanchored": 3, "triangles": 18240, "calls": 96, "frameMs": 7.4},
                    "findings": [
                        {"kind": "objects", "object": "Workspace.Parcours_Asterelle.Sentier_2", "message": "Pièce non ancrée : elle tombera au lancement du jeu.", "position": [23, 0, 0]},
                        {"kind": "legibility", "object": "Workspace.Parcours_Asterelle.Balise_2", "message": "Couleur proche du sol : la balise se voit mal de loin.", "position": [30, 0, 0]},
                    ]}}),
                );
                h.with_shell(window, &shell, |s, _, cx| s.studio_link("scenario", cx))?;
                let id = pending(&mut h, &shell);
                plugin("take", serde_json::json!({"id": id}));
                plugin(
                    "result",
                    serde_json::json!({"id": id, "ok": true, "report": {"placeVersion": 18, "mode": "play", "consoleReady": true,
                    "checks": [{"found": true}, {"found": true}, {"found": true}, {"found": false}],
                    "console": [{"level": "warning", "text": "Arrivee introuvable dans Parcours_Asterelle"}]}}),
                );
                plugin("ping", serde_json::json!({}));
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("roblox-{theme}-{tag}.jpg")))?;
                let snap = h.cx.update(|cx| shell.update(cx, |s, cx| s.studio_snapshot(cx)));
                let places = h.cx.update(|cx| shell.read(cx).studio_places().len());
                if snap["state"] != "paired"
                    || snap["last"]["title"] != "Premier parcours"
                    || snap["audit"]["findings"].as_array().map_or(0, Vec::len) != 2
                    || snap["scenario"]["steps"].as_array().map_or(0, Vec::len) != 4
                    || places != 2
                {
                    failures.push(format!("Atelier Roblox : état inattendu en {tag} ({theme}) : {snap}"));
                }
                h.with_shell(window, &shell, |s, _, cx| s.scroll_studio_to_bottom(cx))?;
                h.shot(window, &out.join(format!("roblox-resultats-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.shutdown_studio_bridge();
                    s.close_studio(cx);
                })?;
            }
            // Essais du jeu du même projet : groupes, retours, glossaire, mesures et durées saisis par les fiches.
            {
                use asterelle_app::forms::Kind as FormKind;
                use asterelle_studios::game_tests::Sheet;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| s.open_essais(fiche, w, cx))?;
                type Entry<'a> = (Sheet, Vec<(&'a str, &'a str)>, Vec<(usize, &'a str)>);
                let entries: Vec<Entry> = vec![
                    (Sheet::Group, vec![], vec![(0, "Classe de 4e B"), (1, "Prototype 2"), (2, "LUCIOLE4"), (3, "LUCIOLE4")]),
                    (
                        Sheet::Group,
                        vec![],
                        vec![(0, "Club jeu vidéo"), (1, "Prototype 3"), (2, "CRISTAL7"), (3, "LUCIOLE4"), (4, "Testé le mercredi après les cours")],
                    ),
                    (
                        Sheet::Report,
                        vec![("type", "feedback"), ("group", "Classe de 4e B")],
                        vec![
                            (1, "Tutoriel"),
                            (2, "Premier saut"),
                            (3, "Lina"),
                            (4, "4 min"),
                            (5, "Je ne savais pas qu’il fallait sauter sur la balise"),
                            (8, "saut, checkpoint"),
                        ],
                    ),
                    (
                        Sheet::Report,
                        vec![("type", "feedback"), ("group", "Classe de 4e B")],
                        vec![
                            (1, "Tutoriel"),
                            (2, "Caméra"),
                            (3, "Hugo"),
                            (4, "6 min"),
                            (5, "La caméra tourne trop vite dans le virage"),
                            (8, "caméra, balise"),
                        ],
                    ),
                    (
                        Sheet::Report,
                        vec![("type", "bug")],
                        vec![
                            (0, "Prototype 2"),
                            (1, "Parcours"),
                            (2, "Arrivée"),
                            (4, "12 min"),
                            (5, "L’arrivée ne compte pas la dernière balise"),
                            (6, "Passer les deux balises\nToucher l’arrivée"),
                            (7, "Le score passe à 2"),
                            (8, "balise"),
                        ],
                    ),
                    (Sheet::Term, vec![], vec![(0, "Balise"), (1, "checkpoint, drapeau"), (2, "Point de passage qui allume une luciole")]),
                    (Sheet::Activity, vec![], vec![(0, "Tutoriel"), (1, "Prototype 2"), (2, "2026-12-12"), (3, "120"), (4, "96"), (5, "Roblox Analytics")]),
                    (Sheet::Activity, vec![], vec![(0, "Parcours"), (1, "Prototype 2"), (2, "2026-12-12"), (3, "96"), (4, "58"), (5, "Roblox Analytics")]),
                    (Sheet::Plan, vec![], vec![(0, "Tutoriel"), (1, "3"), (2, "5"), (3, "2")]),
                    (Sheet::Plan, vec![], vec![(0, "Parcours"), (1, "4"), (2, "8"), (3, "3"), (4, "Prévoir un temps libre à la fin")]),
                ];
                for (sheet, picks, fields) in entries {
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_game_test(Some(sheet), None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::GameTest { choices, .. } = &mut f.kind {
                                    for (key, value) in &picks {
                                        if let Some((_, c)) = choices.iter_mut().find(|(k, _)| k == key) {
                                            c.selected = c.options.iter().position(|o| o.0 == *value || o.1 == *value).unwrap_or(0);
                                        }
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in &fields {
                                    f.set_field(*i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, w, cx| {
                    s.edit_game_test(None, None, w, cx);
                    if let Some(form) = s.form.clone() {
                        form.update(cx, |f, cx| f.submit(cx));
                    }
                })?;
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("essais-{theme}-{tag}.jpg")))?;
                let counts = h.cx.update(|cx| {
                    shell
                        .read(cx)
                        .essais_book()
                        .and_then(|b| b.2.ok())
                        .map(|b| ["groups", "reports", "terms", "activity", "plans", "scenarios"].map(|k| b[k].as_array().map_or(0, Vec::len)))
                });
                if counts != Some([2, 3, 1, 2, 2, 1]) {
                    failures.push(format!("Essais du jeu : fiches {counts:?} au lieu de [2, 3, 1, 2, 2, 1] en {tag} ({theme})"));
                }
                for (tab, name) in [(1, "scenarios"), (2, "suivi"), (3, "groupes"), (4, "durees")] {
                    h.with_shell(window, &shell, |s, _, cx| s.set_essais_tab(tab, cx))?;
                    h.shot(window, &out.join(format!("essais-{name}-{theme}-{tag}.jpg")))?;
                }
                h.with_shell(window, &shell, |s, _, cx| s.close_essais(cx))?;
            }
            // Conception du jeu du même projet : concepts classés, boucle, références, limites, saisis par les fiches.
            {
                use asterelle_app::carnets::Carnet;
                use asterelle_app::forms::Kind as FormKind;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| s.open_carnet(fiche, Carnet::Design, w, cx))?;
                type Entry<'a> = (&'static str, Vec<(&'a str, &'a str)>, Vec<(usize, &'a str)>);
                let entries: Vec<Entry> = vec![
                    (
                        "concepts",
                        vec![],
                        vec![
                            (0, "Obby des lucioles"),
                            (1, "Grimper la nuit en rallumant les lucioles"),
                            (2, "Joueurs de 9 à 13 ans"),
                            (3, "Sauts chronométrés entre balises"),
                            (4, "Trois niveaux jouables sur mobile"),
                            (5, "21"),
                            (6, "Luau, level design"),
                            (7, "PC, téléphone de test"),
                        ],
                    ),
                    (
                        "concepts",
                        vec![],
                        vec![
                            (0, "Phare des brumes"),
                            (1, "Guider des bateaux avec la lumière"),
                            (2, "Tous publics"),
                            (3, "Orienter un faisceau"),
                            (4, "Éclairage dynamique coûteux"),
                            (5, "40"),
                            (6, "Luau, éclairage, son"),
                            (7, "PC"),
                        ],
                    ),
                    ("constraints", vec![], vec![(0, "30"), (1, "Luau, level design"), (2, "PC, téléphone de test")]),
                    ("loop", vec![], vec![(0, "Sauter de balise en balise"), (1, "Le parcours avance")]),
                    ("loop", vec![], vec![(0, "Rallumer une luciole"), (1, "Un point de reprise")]),
                    ("loop", vec![], vec![(0, "Battre son temps"), (1, "Une étoile de plus")]),
                    ("motivations", vec![("motivation", "mastery")], vec![(0, "Chrono par niveau"), (1, "Fierté de gagner une seconde")]),
                    ("motivations", vec![("motivation", "social")], vec![(0, "Classement de la place"), (1, "Comparer ses temps entre amis")]),
                    (
                        "references",
                        vec![],
                        vec![(0, "Celeste"), (1, "Maddy Makes Games"), (2, "https://www.celestegame.com/"), (3, "Des points de reprise rapprochés qui rendent l’échec léger")],
                    ),
                    (
                        "hypotheses",
                        vec![("status", "running")],
                        vec![(0, "Le saut se comprend sans texte"), (1, "Huit testeurs sur dix passent la première balise"), (2, "Observer les essais du groupe de 4e B")],
                    ),
                    ("quotas", vec![], vec![(0, "Niveaux"), (1, "3"), (2, "4")]),
                    ("quotas", vec![], vec![(0, "Musiques"), (1, "2"), (2, "2")]),
                    ("tutorial", vec![], vec![(0, "Avancer"), (1, "Déplacement"), (2, "Rejoins la première luciole")]),
                    ("tutorial", vec![], vec![(0, "Sauter"), (1, "Saut"), (2, "Appuie sur Espace devant le vide")]),
                    ("decisions", vec![], vec![(0, "Trois niveaux au lieu de cinq"), (1, "2026-12-10"), (2, "Tenir la date de test du club"), (3, "Cinq niveaux")]),
                    ("promises", vec![], vec![(0, "Parents"), (1, "Des parties de dix minutes, sans achat dans le jeu")]),
                ];
                for (collection, picks, fields) in entries {
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_carnet(collection, None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::Carnet { choices, .. } = &mut f.kind {
                                    for (key, value) in &picks {
                                        if let Some((_, c)) = choices.iter_mut().find(|(k, _)| k == key) {
                                            c.selected = c.options.iter().position(|o| o.0 == *value).unwrap_or(0);
                                        }
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in &fields {
                                    f.set_field(*i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("conception-{theme}-{tag}.jpg")))?;
                let counts = h.cx.update(|cx| {
                    shell.read(cx).carnet_book().and_then(|b| b.3.ok()).map(|b| {
                        ["concepts", "loop", "motivations", "references", "hypotheses", "quotas", "tutorial", "decisions", "promises"]
                            .map(|k| b[k].as_array().map_or(0, Vec::len))
                    })
                });
                if counts != Some([2, 3, 2, 1, 1, 2, 2, 1, 1]) {
                    failures.push(format!("Conception du jeu : fiches {counts:?} au lieu de [2, 3, 2, 1, 1, 2, 2, 1, 1] en {tag} ({theme})"));
                }
                for (tab, name) in [(1, "boucle"), (2, "references"), (3, "limites")] {
                    h.with_shell(window, &shell, |s, _, cx| s.set_carnet_tab(tab, cx))?;
                    h.shot(window, &out.join(format!("conception-{name}-{theme}-{tag}.jpg")))?;
                }
                h.with_shell(window, &shell, |s, _, cx| s.close_carnet(cx))?;
            }
            // Progression du jeu du même projet : paliers, ressources simulées, défis, parcours et variantes.
            {
                use asterelle_app::carnets::Carnet;
                use asterelle_app::forms::Kind as FormKind;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| s.open_carnet(fiche, Carnet::Progression, w, cx))?;
                type Entry<'a> = (&'static str, Vec<(usize, usize)>, Vec<(usize, &'a str)>);
                let entries: Vec<Entry> = vec![
                    ("levels", vec![], vec![(0, "Niveau 1"), (1, "0"), (2, "Lampe de poche")]),
                    ("levels", vec![], vec![(0, "Niveau 2"), (1, "150"), (2, "Double saut")]),
                    ("levels", vec![], vec![(0, "Niveau 3"), (1, "400"), (2, "Double saut")]),
                    ("levels", vec![], vec![(0, "Niveau 4"), (1, "900"), (2, "Cape des lucioles")]),
                    ("resources", vec![], vec![(0, "Forêt"), (1, "Luciole"), (2, "35"), (3, "2")]),
                    ("resources", vec![], vec![(0, "Grotte"), (1, "Cristal"), (2, "8"), (3, "1")]),
                    ("objectives", vec![], vec![(0, "Rallumer cent lucioles"), (1, "Collecte"), (2, "luciole"), (3, "Badge Veilleur")]),
                    ("challenges", vec![(0, 2), (1, 0)], vec![(0, "Bourse pleine"), (1, "50")]),
                    ("challenges", vec![(0, 3), (1, 1)], vec![(0, "Course contre la nuit"), (1, "90")]),
                    ("obstacles", vec![(0, 3)], vec![(0, "Tour"), (1, "2"), (2, "Pont suspendu"), (3, "Un point de reprise juste avant")]),
                    ("obstacles", vec![(0, 1)], vec![(0, "Tour"), (1, "3"), (2, "Plateforme du gardien"), (3, "Une minute sans ennemi")]),
                    ("upgrades", vec![], vec![(0, "Lampe plus large"), (1, "1500"), (2, "3.5"), (3, "Niveau 2")]),
                    ("upgrades", vec![], vec![(0, "Bottes légères"), (1, "120"), (2, "8")]),
                    ("unlocks", vec![(0, 0), (1, 0)], vec![(0, "Tenue de nuit"), (1, "Lucioles bleues"), (2, "3")]),
                    ("modes", vec![], vec![(0, "Contre la montre"), (1, "Tour"), (2, "120"), (3, "1"), (4, "150")]),
                    ("modes", vec![], vec![(0, "Balade"), (1, "Forêt"), (2, "600"), (3, "5"), (4, "50"), (5, "Aucun ennemi")]),
                ];
                for (collection, picks, fields) in entries {
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_carnet(collection, None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::Carnet { choices, .. } = &mut f.kind {
                                    for (i, n) in &picks {
                                        if let Some((_, c)) = choices.get_mut(*i) {
                                            c.selected = *n;
                                        }
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in &fields {
                                    f.set_field(*i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.notice = None;
                    s.set_progression_sample(&[(0, "3"), (1, "420"), (2, "61"), (3, "84")], cx);
                })?;
                h.shot(window, &out.join(format!("progression-{theme}-{tag}.jpg")))?;
                let counts = h.cx.update(|cx| {
                    shell.read(cx).carnet_book().and_then(|b| b.3.ok()).map(|b| {
                        ["levels", "resources", "objectives", "challenges", "obstacles", "upgrades", "unlocks", "modes"].map(|k| b[k].as_array().map_or(0, Vec::len))
                    })
                });
                if counts != Some([4, 2, 1, 2, 2, 2, 1, 2]) {
                    failures.push(format!("Progression du jeu : fiches {counts:?} au lieu de [4, 2, 1, 2, 2, 2, 1, 2] en {tag} ({theme})"));
                }
                h.with_shell(window, &shell, |s, _, cx| s.set_progression_pick(None, Some("luciole"), cx))?;
                for (tab, name) in [(1, "ressources"), (2, "defis"), (3, "parcours"), (4, "variantes")] {
                    h.with_shell(window, &shell, |s, _, cx| s.set_carnet_tab(tab, cx))?;
                    h.shot(window, &out.join(format!("progression-{name}-{theme}-{tag}.jpg")))?;
                }
                h.with_shell(window, &shell, |s, _, cx| s.close_carnet(cx))?;
            }
            // Récit du jeu du même projet : scènes reliées, essai, personnages, indices, chronologie.
            {
                use asterelle_app::carnets::Carnet;
                use asterelle_app::forms::Kind as FormKind;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| s.open_carnet(fiche, Carnet::Story, w, cx))?;
                type Entry<'a> = (&'static str, Option<usize>, Vec<(usize, usize)>, Vec<(usize, &'a str)>);
                let entries: Vec<Entry> = vec![
                    ("characters", None, vec![], vec![(0, "Mira"), (1, "Gardienne des lucioles"), (2, "Passe de la peur à la confiance"), (3, "Voix douce, un peu essoufflée")]),
                    ("characters", None, vec![], vec![(0, "Le gardien"), (1, "Veille sur le sommet de la tour")]),
                    (
                        "scenes",
                        None,
                        vec![(0, 1)],
                        vec![(0, "Entrée de la forêt"), (2, "Les lucioles se sont éteintes. Tu m’aides à rallumer la tour ?"), (3, "Ton inquiet, presque un murmure")],
                    ),
                    ("scenes", None, vec![], vec![(0, "Pont suspendu"), (2, "Le pont grince sous tes pas. Une luciole tremble au bout de la corde."), (4, "2")]),
                    ("scenes", None, vec![(0, 1), (1, 1)], vec![(0, "Sommet de la tour"), (1, "2"), (2, "La tour brille à nouveau. Toute la forêt te voit.")]),
                    ("scenes", None, vec![], vec![(0, "Grotte"), (1, "2"), (2, "Il fait trop noir pour avancer sans lumière.")]),
                    ("choices", Some(0), vec![(0, 1)], vec![(0, "Traverser le pont"), (2, "Lanterne")]),
                    ("choices", Some(0), vec![(0, 3)], vec![(0, "Descendre dans la grotte")]),
                    ("choices", Some(1), vec![(0, 2)], vec![(0, "Grimper au sommet"), (1, "Lanterne"), (3, "Rallumer la tour")]),
                    ("terms", None, vec![], vec![(0, "Luciole"), (1, "Petite lumière vivante qui guide le joueur"), (2, "lucioles, luciole bleue")]),
                    ("clues", None, vec![(0, 0), (1, 1), (2, 2)], vec![(0, "Corde usée"), (1, "Le pont tient grâce à la lumière des lucioles.")]),
                    ("events", None, vec![(0, 0)], vec![(0, "Extinction des lucioles"), (1, "1"), (2, "20")]),
                    ("events", None, vec![(0, 1), (1, 1)], vec![(0, "Traversée du pont"), (1, "1"), (2, "21")]),
                    ("events", None, vec![(0, 2), (1, 2)], vec![(0, "Retour de la lumière"), (1, "1"), (2, "19")]),
                ];
                for (kind, scene, picks, fields) in entries {
                    h.with_shell(window, &shell, |s, w, cx| {
                        let scene = scene.and_then(|i| s.carnet_book().and_then(|b| b.3.ok()).and_then(|b| b["scenes"][i]["id"].as_str().map(str::to_owned)));
                        s.edit_story(kind, scene.as_deref(), None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::Carnet { choices, .. } = &mut f.kind {
                                    for (i, n) in &picks {
                                        if let Some((_, c)) = choices.get_mut(*i) {
                                            c.selected = *n;
                                        }
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in &fields {
                                    f.set_field(*i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("recit-{theme}-{tag}.jpg")))?;
                let counts = h.cx.update(|cx| {
                    shell.read(cx).carnet_book().and_then(|b| b.3.ok()).map(|b| {
                        let choices: usize = b["scenes"].as_array().map_or(0, |a| a.iter().map(|x| x["choices"].as_array().map_or(0, Vec::len)).sum());
                        let [sc, ch, te, cl, ev] = ["scenes", "characters", "terms", "clues", "events"].map(|k| b[k].as_array().map_or(0, Vec::len));
                        [sc, choices, ch, te, cl, ev]
                    })
                });
                if counts != Some([4, 3, 2, 1, 1, 3]) {
                    failures.push(format!("Récit du jeu : fiches {counts:?} au lieu de [4, 3, 2, 1, 1, 3] en {tag} ({theme})"));
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_carnet_tab(1, cx);
                    let first = s.carnet_book().and_then(|b| b.3.ok()).and_then(|b| b["scenes"][0]["choices"][0]["id"].as_str().map(str::to_owned));
                    if let Some(id) = first {
                        s.story_pick(&id, cx);
                    }
                })?;
                for (tab, name) in [(1, "essai"), (2, "personnages"), (3, "indices"), (4, "chronologie")] {
                    h.with_shell(window, &shell, |s, _, cx| s.set_carnet_tab(tab, cx))?;
                    h.shot(window, &out.join(format!("recit-{name}-{theme}-{tag}.jpg")))?;
                }
                h.with_shell(window, &shell, |s, _, cx| s.close_carnet(cx))?;
            }
            // Ressources du jeu du même projet : bibliothèque par scène, droits et convention de noms.
            {
                use asterelle_app::carnets::Carnet;
                use asterelle_app::forms::Kind as FormKind;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| s.open_carnet(fiche, Carnet::Assets, w, cx))?;
                type Entry<'a> = (&'static str, Vec<(usize, usize)>, Vec<(usize, &'a str)>);
                let entries: Vec<Entry> = vec![
                    (
                        "items",
                        vec![(0, 1), (1, 3)],
                        vec![(0, "lanterne-des-lucioles"), (1, "Tour"), (2, "Mira Lenoir"), (3, "https://example.com/lanterne"), (4, "CC BY 4.0")],
                    ),
                    ("items", vec![(0, 2), (1, 0)], vec![(0, "Cri du hibou"), (1, "Forêt"), (6, "À l’ouverture de la porte")]),
                    ("items", vec![(0, 0), (1, 1)], vec![(0, "ecran-titre"), (2, "Studio Écho"), (4, "Créé pour le projet")]),
                    ("items", vec![(0, 3), (1, 2)], vec![(0, "voix-de-mira"), (1, "Forêt"), (2, "Mira Lenoir"), (4, "Enregistrée avec accord écrit")]),
                    ("items", vec![(0, 4), (1, 4)], vec![(0, "saut-du-gardien"), (1, "Tour"), (4, "Créé pour le projet")]),
                    ("convention", vec![(0, 2)], vec![]),
                ];
                for (collection, picks, fields) in entries {
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_carnet(collection, None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::Carnet { choices, .. } = &mut f.kind {
                                    for (i, n) in &picks {
                                        if let Some((_, c)) = choices.get_mut(*i) {
                                            c.selected = *n;
                                        }
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in &fields {
                                    f.set_field(*i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("ressources-{theme}-{tag}.jpg")))?;
                let counts = h.cx.update(|cx| {
                    shell.read(cx).carnet_book().and_then(|b| b.3.ok()).map(|b| (b["items"].as_array().map_or(0, Vec::len), b["scheme"].as_str().unwrap_or("").to_owned()))
                });
                if counts != Some((5, "kebab".to_owned())) {
                    failures.push(format!("Ressources du jeu : {counts:?} au lieu de 5 fiches en kebab en {tag} ({theme})"));
                }
                h.with_shell(window, &shell, |s, _, cx| s.set_asset_kind("sound", cx))?;
                h.shot(window, &out.join(format!("ressources-sons-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| s.close_carnet(cx))?;
            }
            // Interfaces du jeu du même projet : aperçu téléphone avec zones tactiles et
            // pseudo-traduction, puis essai sur ordinateur en anglais.
            {
                use asterelle_app::carnets::Carnet;
                use asterelle_app::forms::Kind as FormKind;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| s.open_carnet(fiche, Carnet::Screens, w, cx))?;
                type Entry<'a> = (&'static str, Vec<(usize, usize)>, Vec<(usize, &'a str)>);
                let entries: Vec<Entry> = vec![
                    ("controls", vec![(1, 2), (2, 2)], vec![(0, "Boutique"), (3, "36"), (4, "36"), (5, "14")]),
                    ("controls", vec![(0, 1), (1, 7)], vec![(0, "Sauvegarde automatique activée"), (3, "120"), (4, "30"), (5, "15")]),
                    ("matrix", vec![(0, 1)], vec![(0, "Firefly Obby"), (4, "Play"), (8, "Options"), (12, "Shop"), (16, "Autosave on")]),
                ];
                for (collection, picks, fields) in entries {
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_screens(collection, None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::Carnet { choices, .. } = &mut f.kind {
                                    for (i, n) in &picks {
                                        if let Some((_, c)) = choices.get_mut(*i) {
                                            c.selected = *n;
                                        }
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in &fields {
                                    f.set_field(*i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.notice = None;
                    s.set_screen_view(Some(1), Some("pseudo"), cx);
                    s.toggle_screen_play(true, cx);
                })?;
                h.shot(window, &out.join(format!("interfaces-{theme}-{tag}.jpg")))?;
                let counts = h.cx.update(|cx| {
                    shell.read(cx).carnet_book().and_then(|b| b.3.ok()).map(|b| {
                        (b["screens"][0]["controls"].as_array().map_or(0, Vec::len), b["translations"].clone(), b["screens"][0]["controls"][0]["translation"]["en"].clone())
                    })
                });
                if counts != Some((5, serde_json::json!(["en"]), serde_json::json!("Firefly Obby"))) {
                    failures.push(format!("Interfaces du jeu : {counts:?} au lieu de 5 contrôles traduits en anglais en {tag} ({theme})"));
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.toggle_screen_play(true, cx);
                    s.set_screen_view(Some(0), Some("en"), cx);
                    s.toggle_screen_play(false, cx);
                })?;
                h.shot(window, &out.join(format!("interfaces-essai-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| s.close_carnet(cx))?;
            }
            // Guide du jeu du même projet : brouillon composé depuis les rubriques et une note.
            {
                use asterelle_app::carnets::Carnet;
                use asterelle_app::forms::Kind as FormKind;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| {
                    s.open_carnet(fiche, Carnet::Guide, w, cx);
                    s.edit_carnet("compose", None, w, cx);
                    if let Some(form) = s.form.clone() {
                        form.update(cx, |f, cx| {
                            if let FormKind::Carnet { choices, .. } = &mut f.kind
                                && let Some((_, c)) = choices.get_mut(0)
                            {
                                c.selected = 1;
                            }
                            f.reset_picks();
                            for (i, v) in [
                                (0, "Un parcours d’obstacles de nuit où les lucioles éclairent le chemin."),
                                (1, "Rallume les trois lanternes avant que la tour ne s’éteigne."),
                                (3, "Espace pour sauter, Maj pour courir. Sur mobile, le bouton en bas à droite saute."),
                                (5, "Les lucioles restent près des plateformes sûres : suis-les."),
                            ] {
                                f.set_field(i, v, cx);
                            }
                            f.submit(cx);
                        });
                    }
                })?;
                h.with_shell(window, &shell, |s, w, cx| s.save_guide(w, cx))?;
                h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
                h.shot(window, &out.join(format!("guide-du-jeu-{theme}-{tag}.jpg")))?;
                let draft = h.cx.update(|cx| shell.read(cx).guide_draft(cx));
                if !draft.starts_with("# Guide de Obby des lucioles\n\nUn parcours") || !draft.contains("## Conseils") {
                    failures.push(format!("Guide du jeu : brouillon inattendu en {tag} ({theme}) : {draft:?}"));
                }
            // Sortie du jeu du même projet : présentation, plateformes, mises à jour, accessibilité.
            {
                use asterelle_app::carnets::Carnet;
                use asterelle_app::forms::Kind as FormKind;
                let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
                h.with_shell(window, &shell, |s, w, cx| s.open_carnet(fiche, Carnet::Release, w, cx))?;
                type Entry<'a> = (&'static str, Vec<(usize, usize)>, Vec<(usize, &'a str)>);
                let entries: Vec<Entry> = vec![
                    (
                        "kit",
                        vec![],
                        vec![
                            (1, "Un parcours d’obstacles de nuit où les lucioles éclairent le chemin."),
                            (2, "1.0 · Première lueur"),
                            (3, "https://www.roblox.com/games/1234567890"),
                            (4, "Suis les lucioles jusqu’à la tour et rallume les trois lanternes."),
                            (5, "Espace pour sauter, Maj pour courir"),
                            (6, "Première version publique avec trois niveaux."),
                        ],
                    ),
                    ("platforms", vec![(0, 1)], vec![(0, "PC"), (1, "Clavier et souris"), (2, "1920 × 1080"), (3, "Roblox")]),
                    ("platforms", vec![], vec![(0, "Téléphone"), (1, "Tactile"), (2, "390 × 844"), (3, "Roblox")]),
                    ("updates", vec![], vec![(0, "1.1"), (1, "2027-01-15"), (2, "Correctifs de saut sur mobile et nouveau checkpoint.")]),
                    ("updates", vec![], vec![(0, "1.2"), (1, "2027-02-20"), (2, "Niveau de la forêt."), (3, "La forêt des lucioles ouvre ce soir.")]),
                    ("access", vec![(0, 3), (1, 1)], vec![(0, "Boutons assez grands pour le pouce"), (1, "Jouer un niveau sur un téléphone de 320 px")]),
                ];
                for (collection, picks, fields) in entries {
                    h.with_shell(window, &shell, |s, w, cx| {
                        s.edit_carnet(collection, None, w, cx);
                        if let Some(form) = s.form.clone() {
                            form.update(cx, |f, cx| {
                                if let FormKind::Carnet { choices, .. } = &mut f.kind {
                                    for (i, n) in &picks {
                                        if let Some((_, c)) = choices.get_mut(*i) {
                                            c.selected = *n;
                                        }
                                    }
                                }
                                f.reset_picks();
                                for (i, v) in &fields {
                                    f.set_field(*i, v, cx);
                                }
                                f.submit(cx);
                            });
                        }
                    })?;
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.notice = None;
                    s.set_release_report("audit", cx);
                })?;
                h.shot(window, &out.join(format!("sortie-{theme}-{tag}.jpg")))?;
                let counts = h.cx.update(|cx| {
                    shell.read(cx).carnet_book().and_then(|b| b.3.ok()).map(|b| {
                        ["platforms", "updates", "access"].map(|k| b[k].as_array().map_or(0, Vec::len))
                    })
                });
                if counts != Some([2, 2, 1]) {
                    failures.push(format!("Sortie du jeu : {counts:?} au lieu de 2 plateformes, 2 mises à jour, 1 contrôle en {tag} ({theme})"));
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_carnet_tab(1, cx);
                    s.toggle_steam_step("app", cx);
                    s.toggle_steam_step("store", cx);
                })?;
                h.shot(window, &out.join(format!("sortie-steam-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| s.set_carnet_tab(2, cx))?;
                h.shot(window, &out.join(format!("sortie-plateformes-{theme}-{tag}.jpg")))?;
                let first = h.cx.update(|cx| {
                    shell.read(cx).carnet_book().and_then(|b| b.3.ok()).and_then(|b| b["updates"][0]["id"].as_str().map(str::to_owned)).unwrap_or_default()
                });
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_carnet_tab(3, cx);
                    s.set_release_report(&format!("announce:{first}"), cx);
                })?;
                h.shot(window, &out.join(format!("sortie-annonce-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| s.close_carnet(cx))?;
            }
                h.with_shell(window, &shell, |s, _, cx| s.close_carnet(cx))?;
            }
            h.with_shell(window, &shell, |s, w, cx| s.go(View::Reglages, w, cx))?;
            h.shot(window, &out.join(format!("reglages-{theme}-{tag}.jpg")))?;
            // « Personnaliser Asterelle » : chaque onglet de la 0.8.2.
            for tab in ["style", "spaces", "read", "comfort"] {
                h.with_shell(window, &shell, |s, _, cx| {
                    s.prefs.space = "notes";
                    s.show_preferences_tab(tab, cx);
                })?;
                h.shot(window, &out.join(format!("personnaliser-{tab}-{theme}-{tag}.jpg")))?;
            }
            h.with_shell(window, &shell, |s, _, cx| {
                s.show_preferences_tab("style", cx);
                s.prefs.scroll.set_offset(gpui::Point::default());
            })?;
            // Préférences appliquées : palettes, dock, contraste et outils de lecture.
            if tag.contains("1440") {
                let before = h.cx.update(|cx| shell.read(cx).prefs.values.clone());
                for (name, view, set) in [
                    ("foret-bureau", View::Bureau, json!({ "palette": "Forest", "railNarrow": true })),
                    ("or-notes", View::Notes, json!({ "palette": "Gold", "surface": "dots", "order": ["journal", "notes", "atlas"], "pins": ["journal", "notes", "atlas"] })),
                    ("spectre-agenda", View::Agenda, json!({ "palette": "Spectrum", "surface": "grid", "density": "compact" })),
                    ("contraste-notes", View::Notes, json!({ "contrast": true, "targets": true, "librarySide": "right" })),
                    ("gris-atlas", View::Atlas, json!({ "vision": "mono", "inspectorSide": "left" })),
                    ("lecture-notes", View::Notes, json!({ "font": "serif", "leading": 1.9, "width": 60, "sections": true, "guide": true, "pages": "section" })),
                ] {
                    h.with_shell(window, &shell, |s, w, cx| {
                        if let Some(note) = s.vault_note_titled("Optique") {
                            s.open_note(note, w, cx);
                            s.finish_editing(cx);
                        }
                        s.prefs.values = before.clone();
                        for (k, v) in set.as_object().unwrap() {
                            s.set_preference(k, v.clone(), cx);
                        }
                        s.go(view, w, cx);
                    })?;
                    h.shot(window, &out.join(format!("pref-{name}-{theme}-{tag}.jpg")))?;
                }
                h.with_shell(window, &shell, |s, _, cx| s.set_reading_alone(true, cx))?;
                h.shot(window, &out.join(format!("pref-lecture-seule-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_reading_alone(false, cx);
                    s.prefs.values = before.clone();
                    let mute = asterelle_app::voix::Mute(std::cell::Cell::new(2));
                    asterelle_app::voix::shared(cx).update(cx, |v, _| v.use_speaker(std::rc::Rc::new(mute)));
                    s.listen(true, cx);
                    s.read_aloud(cx);
                })?;
                h.settle(window)?;
                h.shot(window, &out.join(format!("pref-ecoute-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| s.listen(false, cx))?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_reading_alone(false, cx);
                    s.prefs.values = before.clone();
                    let palette = before["palette"].clone();
                    s.set_preference("palette", palette, cx);
                })?;
            }
            // Langue : interface en anglais, libellés restants.
            if tag.contains("1440") {
                h.with_shell(window, &shell, |s, w, cx| {
                    s.show_language("en", cx);
                    s.go(View::Bureau, w, cx);
                })?;
                h.shot(window, &out.join(format!("pref-langue-bureau-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| {
                    s.go(View::Reglages, w, cx);
                    s.prefs.scroll.scroll_to_top_of_item(4);
                })?;
                h.settle(window)?;
                h.shot(window, &out.join(format!("pref-langue-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.show_language("fr", cx);
                    s.prefs.scroll.set_offset(gpui::Point::default());
                })?;
            }
            // Musique : deux favoris ajoutés comme dans la 0.8.3, puis un lien refusé.
            h.with_shell(window, &shell, |s, w, cx| {
                s.go(View::Bureau, w, cx);
                s.toggle_music(w, cx);
                let (url, title) = s.music_fields();
                for (u, t) in [
                    ("https://www.deezer.com/fr/playlist/3135558", "Soirée de révision"),
                    ("https://open.spotify.com/intl-fr/album/4m2880jivSbbyEGAKfITCa?si=x", ""),
                ] {
                    url.update(cx, |e, cx| e.set_text(u, cx));
                    title.update(cx, |e, cx| e.set_text(t, cx));
                    s.add_favorite(cx);
                }
                s.mark_playing(1, cx);
            })?;
            h.shot(window, &out.join(format!("musique-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| s.toggle_music(w, cx))?;
            // Guide de premier démarrage : première étape sur le Bureau, troisième sur une vue pleine.
            h.with_shell(window, &shell, |s, _, cx| s.open_guide(cx))?;
            h.shot(window, &out.join(format!("guide-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_guide(w, cx);
                s.go(View::Notes, w, cx);
                s.open_guide(cx);
                s.guide_next(w, cx);
                s.guide_next(w, cx);
            })?;
            h.shot(window, &out.join(format!("guide-atlas-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| s.close_guide(w, cx))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.go(View::Notes, w, cx);
                s.open_form(asterelle_app::forms::Kind::NewNote, w, cx);
            })?;
            h.shot(window, &out.join(format!("nouvelle-note-{theme}-{tag}.jpg")))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.close_form_public(w, cx);
                s.go(View::Bureau, w, cx);
            })?;

            // Changement de vue : médiane de 12 allers-retours Bureau → Notes → Atlas.
            if matter == Matter::Nuit {
                h.with_shell(window, &shell, |s, _, cx| {
                    s.duo_open = false;
                    cx.notify();
                })?;
                for i in 0..12 {
                    let view = [View::Notes, View::Atlas, View::Bureau, View::Agenda, View::Journal, View::Espaces][i % 6];
                    h.with_shell(window, &shell, |s, w, cx| s.go(view, w, cx))?;
                    switches.push(h.draw(window)?);
                }
            }
            h.close(window)?;
        }
    }
    report.insert("premier_dessin_ms".into(), json!({ "mediane": median(first_frames.clone()), "valeurs": first_frames }));
    report.insert("changement_de_vue_ms".into(), json!({ "mediane": median(switches.clone()), "max": switches.iter().cloned().fold(0., f32::max) }));

    // Versions du projet : coffre sur le disque, deux points de retour et des fichiers changés.
    for (w, hgt, tag) in [(1440., 900., "1440x900"), (1920., 1080., "1920x1080"), (1024., 700., "1024x700")] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let base = std::env::temp_dir().join(format!("asterelle-captures-versions-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let root = base.join("Coffre");
            std::fs::create_dir_all(&root)?;
            std::fs::write(root.join("Accueil.md"), "# Accueil\n")?;
            let (store, loaded) = asterelle_core::store::Store::open(&root, &base.join("Récupération"))?;
            let options = Options { store: Some((store, loaded.revs)), ..options(loaded.vault) };
            let handle = h.cx.open_window(size(px(w), px(hgt)), |_, cx| cx.new(|cx| Shell::new(options, cx)))?;
            let shell = handle.entity(&h.cx).context("fenêtre sans vue")?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Obby des lucioles".into(), template: asterelle_studios::projects::Template::Roblox },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let folder = std::fs::canonicalize(&root)?.join("Projets/Jeux Roblox/Obby des lucioles");
            std::fs::create_dir_all(folder.join("Scripts"))?;
            std::fs::write(folder.join("Scripts/Saut.luau"), "local hauteur = 7\nlocal vitesse = 16\n\nreturn { hauteur = hauteur, vitesse = vitesse }\n")?;
            std::fs::write(folder.join("Scripts/Lanternes.luau"), "local lanternes = 3\nreturn lanternes\n")?;
            std::fs::write(folder.join("Miniature.png"), [137u8, 80, 78, 71, 13, 10, 26, 10])?;
            let fiche = "Projets/Jeux Roblox/Obby des lucioles/Obby des lucioles.md";
            h.with_shell(window, &shell, |s, w, cx| s.open_versions(fiche, w, cx))?;
            h.settle(window)?;
            for (name, kind) in [("Démo du jeudi", "test"), ("Première lueur 1.0", "published")] {
                h.with_shell(window, &shell, |s, _, cx| s.create_version(name, kind, cx))?;
                h.settle(window)?;
                if name == "Démo du jeudi" {
                    std::fs::write(folder.join("Scripts/Lucioles.luau"), "return { nombre = 24 }\n")?;
                }
            }
            std::fs::write(folder.join("Scripts/Saut.luau"), "local hauteur = 9\nlocal vitesse = 18\n\nreturn { hauteur = hauteur, vitesse = vitesse }\n")?;
            std::fs::remove_file(folder.join("Miniature.png"))?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                s.load_versions(cx);
            })?;
            h.settle(window)?;
            let saut = "Projets/Jeux Roblox/Obby des lucioles/Scripts/Saut.luau";
            h.with_shell(window, &shell, |s, _, cx| {
                s.toggle_restore_file(saut, cx);
                s.show_version_diff(saut, cx);
            })?;
            h.shot(window, &out.join(format!("versions-{theme}-{tag}.jpg")))?;
            let rows = h.cx.update(|cx| shell.read(cx).versions_summary());
            if rows != Some((2, 2)) {
                failures.push(format!("Versions du projet : {rows:?} au lieu de 2 versions et 2 fichiers différents en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, w, cx| {
                s.toggle_restore_file("Projets/Jeux Roblox/Obby des lucioles/Miniature.png", cx);
                s.ask_restore(w, cx);
            })?;
            h.shot(window, &out.join(format!("versions-restaurer-{theme}-{tag}.jpg")))?;
            h.close(window)?;
            let _ = std::fs::remove_dir_all(&base);
            let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("asterelle-versions-{}", std::process::id())));
        }
    }

    // « Inviter dans ce projet » : deux invitations, puis le partage ouvert par la personne invitée.
    for (w, hgt, tag) in [(1440., 900., "1440x900"), (1920., 1080., "1920x1080"), (1024., 700., "1024x700")] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let base = std::env::temp_dir().join(format!("asterelle-captures-partage-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let root = base.join("Coffre");
            std::fs::create_dir_all(&root)?;
            std::fs::write(root.join("Accueil.md"), "# Accueil\n")?;
            let (store, loaded) = asterelle_core::store::Store::open(&root, &base.join("Récupération"))?;
            let options = Options { store: Some((store, loaded.revs)), ..options(loaded.vault) };
            let handle = h.cx.open_window(size(px(w), px(hgt)), |_, cx| cx.new(|cx| Shell::new(options, cx)))?;
            let shell = handle.entity(&h.cx).context("fenêtre sans vue")?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(asterelle_app::forms::Submit::NewProject { title: "Lucioles".into(), template: asterelle_studios::projects::Template::Game }, w, cx)
            })?;
            h.settle(window)?;
            let folder = std::fs::canonicalize(&root)?.join("Projets/Jeux/Lucioles");
            std::fs::write(
                folder.join("Plan de la démo.md"),
                "# Plan de la démo\n\n- Niveau 1 : la forêt au crépuscule\n- Niveau 2 : la rivière des lucioles\n- Montrer le halo autour du joueur\n\nDurée visée : 6 minutes\n",
            )?;
            let fiche = "Projets/Jeux/Lucioles/Lucioles.md";
            h.with_shell(window, &shell, |s, w, cx| s.open_share(fiche, w, cx))?;
            let ends = [asterelle_app::partage::tomorrow(), (chrono::Local::now() + chrono::Duration::days(7)).format("%Y-%m-%dT18:00").to_string()];
            for (title, role, end) in [("Relecture de Zoé", "reader", &ends[0]), ("Atelier du mercredi", "editor", &ends[1])] {
                h.with_shell(window, &shell, |s, w, cx| {
                    s.run_submit(
                        asterelle_app::forms::Submit::Share { title: title.into(), role: role.into(), expires: end.clone(), host: "127.0.0.1".into() },
                        w,
                        cx,
                    )
                })?;
            }
            let file = base.join("Invitation Asterelle.json");
            h.with_shell(window, &shell, |s, _, cx| {
                s.export_invitation_to(file.clone(), cx);
                s.notice = None;
            })?;
            h.settle(window)?;
            h.shot(window, &out.join(format!("partage-{theme}-{tag}.jpg")))?;
            let listed = h.cx.update(|cx| shell.read(cx).share_count());
            if listed != 2 {
                failures.push(format!("Inviter dans ce projet : {listed} invitations au lieu de 2 en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, w, cx| s.join_invitation_file(file.clone(), w, cx))?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, w, cx| s.read_shared("Plan de la démo.md", w, cx))?;
            h.settle(window)?;
            h.shot(window, &out.join(format!("partage-invite-{theme}-{tag}.jpg")))?;
            let opened = h.cx.update(|cx| shell.read(cx).shared_note());
            if opened.as_deref() != Some("Plan de la démo.md") {
                failures.push(format!("Ouvrir une invitation : note {opened:?} en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, _| s.stop_sharing())?;
            h.close(window)?;
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    // Tableau des tâches : projet d’organisation, colonnes, chrono en pause et routines.
    for (w, hgt, tag) in [(1440., 900., "1440x900"), (1920., 1080., "1920x1080"), (1024., 700., "1024x700")] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let base = std::env::temp_dir().join(format!("asterelle-captures-tableau-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let root = base.join("Coffre");
            std::fs::create_dir_all(&root)?;
            std::fs::write(root.join("Accueil.md"), "# Accueil\n")?;
            let (store, loaded) = asterelle_core::store::Store::open(&root, &base.join("Récupération"))?;
            let options = Options { store: Some((store, loaded.revs)), ..options(loaded.vault) };
            let handle = h.cx.open_window(size(px(w), px(hgt)), |_, cx| cx.new(|cx| Shell::new(options, cx)))?;
            let shell = handle.entity(&h.cx).context("fenêtre sans vue")?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Déménagement".into(), template: asterelle_studios::projects::Template::Planning },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let fiche = "Projets/Organisation/Déménagement/Déménagement.md";
            let enc = |json: &str| {
                json.bytes()
                    .map(|b| if b.is_ascii_alphanumeric() || b"_.!~*'()".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
                    .collect::<String>()
            };
            let text = format!(
                "# Déménagement\n\n- [ ] Réserver le camion @2026-12-22 <!-- asterelle-task {} -->\n- [ ] Trier les livres <!-- asterelle-task {} -->\n- [ ] Résilier la box internet @2027-01-05\n- [ ] Demander les cartons au voisin\n- [ ] Faire suivre le courrier <!-- asterelle-task {} -->\n- [x] Prévenir le propriétaire\n- [x] Choisir la date\n",
                enc(r#"{"column":"doing","worked":1520}"#),
                enc(r#"{"column":"doing"}"#),
                enc(r#"{"column":"review","worked":340}"#)
            );
            std::fs::write(std::fs::canonicalize(&root)?.join(fiche), text)?;
            h.with_shell(window, &shell, |s, _, cx| s.reload_vault(cx))?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.notice = None;
                s.open_task_board(fiche, w, cx);
                s.set_board_limit(1, 3, cx);
                s.toggle_routine(0, "Lire les rendez-vous de la journée", cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.start_board_timer(fiche, 2, w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.pause_board_timer(cx);
                s.notice = None;
            })?;
            h.shot(window, &out.join(format!("tableau-{theme}-{tag}.jpg")))?;
            let counts = h.cx.update(|cx| shell.read(cx).board_counts());
            if counts != [2, 2, 1, 2] {
                failures.push(format!("Tableau des tâches : {counts:?} au lieu de [2, 2, 1, 2] en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| s.drop_board_session(cx))?;
            h.close(window)?;
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    // Prévisions du projet : scénarios, puis jalons avec un retard simulé.
    for (w, hgt, tag) in [(1440., 900., "1440x900"), (1920., 1080., "1920x1080"), (1024., 700., "1024x700")] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Stand du marché de Noël".into(), template: asterelle_studios::projects::Template::Business },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let fiche = "Projets/Business/Stand du marché de Noël/Stand du marché de Noël.md";
            let book = asterelle_studios::forecast::validate(&json!({
                "version": 1,
                "assumptions": [
                    {"id": "q", "name": "Bougies vendues", "date": "2026-12-01", "source": "Ventes de l’an dernier", "confidence": "high", "values": {"optimistic": 420, "base": 320, "cautious": 210}},
                    {"id": "p", "name": "Prix de vente", "date": "2026-11-20", "source": "Stands voisins", "confidence": "medium", "values": {"optimistic": 14, "base": 12, "cautious": 11}},
                    {"id": "c", "name": "Cire et mèches", "date": "2026-11-20", "source": "Devis du fournisseur", "confidence": "high", "values": {"optimistic": 3.2, "base": 3.6, "cautious": 4.1}},
                    {"id": "f", "name": "Emplacement", "date": "2026-11-02", "source": "Contrat de la mairie", "confidence": "high", "values": {"optimistic": 650, "base": 650, "cautious": 650}},
                    {"id": "d", "name": "Préparation", "date": "2026-11-02", "source": "Rythme d’une soirée par lot", "confidence": "low", "values": {"optimistic": 12, "base": 16, "cautious": 22}}
                ],
                "risks": [{"id": "r1", "name": "Pluie le samedi", "probability": 3, "impact": 4, "consequence": "Moins de passage", "response": "Bâche et vente en ligne"}],
                "tasks": [
                    {"id": "a", "name": "Commander la cire", "best": 2, "usual": 3, "worst": 6, "done": true, "deps": []},
                    {"id": "b", "name": "Couler les bougies", "best": 6, "usual": 8, "worst": 12, "deps": ["a"]},
                    {"id": "e", "name": "Imprimer les étiquettes", "best": 1, "usual": 2, "worst": 4, "deps": []},
                    {"id": "g", "name": "Monter le stand", "best": 1, "usual": 1, "worst": 2, "deps": ["b", "e"]}
                ],
                "criteria": [], "options": [],
                "projection": {"quantity": "q", "price": "p", "unitCost": "c", "fixed": "f", "days": "d"}
            }))
            .map_err(anyhow::Error::msg)?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_forecast(fiche, w, cx);
                s.save_forecast_public(book.clone(), w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                s.set_forecast_tab("projection", cx);
            })?;
            h.shot(window, &out.join(format!("previsions-{theme}-{tag}.jpg")))?;
            let ok = h.cx.update(|cx| shell.read(cx).forecast_book().and_then(Result::ok).map(|b| asterelle_studios::forecast::scenarios(&b).len()));
            if ok != Some(3) {
                failures.push(format!("Prévisions du projet : {ok:?} au lieu de 3 scénarios en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, _, cx| {
                s.set_forecast_tab("tasks", cx);
                s.set_forecast_delay(Some("e".into()), 9, cx);
            })?;
            h.shot(window, &out.join(format!("previsions-jalons-{theme}-{tag}.jpg")))?;
            h.close(window)?;
        }
    }

    // Budget du projet : trésorerie du mois, enveloppes, récurrences et simulation d’achat.
    for (w, hgt, tag) in [(1440., 900., "1440x900"), (1920., 1080., "1920x1080"), (1024., 700., "1024x700")] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Stand du marché de Noël".into(), template: asterelle_studios::projects::Template::Business },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let fiche = "Projets/Business/Stand du marché de Noël/Stand du marché de Noël.md";
            let book = asterelle_studios::budget::validate(&json!({
                "version": 1, "currency": "EUR",
                "opening": {"on": "2026-11-28", "balance": 185000, "reserve": 40000},
                "envelopes": [
                    {"month": "2026-12", "category": "Matières", "initial": 45000, "revisions": [{"on": "2026-12-02", "amount": 52000, "reason": "Cire plus chère"}]},
                    {"month": "2026-12", "category": "Stand", "initial": 70000, "revisions": []},
                    {"month": "2026-12", "category": "Communication", "initial": 8000, "revisions": []}
                ],
                "entries": [
                    {"id": "e1", "title": "Cire de soja", "on": "2026-12-01", "kind": "expense", "category": "Matières", "amount": 31840, "state": "settled", "series": "", "due": ""},
                    {"id": "e2", "title": "Flyers", "on": "2026-12-03", "kind": "expense", "category": "Communication", "amount": 4500, "state": "settled", "series": "", "due": ""},
                    {"id": "e3", "title": "Ventes du premier samedi", "on": "2026-12-06", "kind": "income", "category": "", "amount": 96000, "state": "settled", "series": "", "due": ""},
                    {"id": "e4", "title": "Mèches et pots", "on": "2026-12-12", "kind": "expense", "category": "Matières", "amount": 12600, "state": "planned", "series": "", "due": ""},
                    {"id": "e5", "title": "Ventes prévues", "on": "2026-12-20", "kind": "income", "category": "", "amount": 120000, "state": "planned", "series": "", "due": ""},
                    {"id": "e6", "title": "Emplacement", "on": "2026-12-05", "kind": "expense", "category": "Stand", "amount": 65000, "state": "settled", "series": "r1", "due": "2026-12-05"}
                ],
                "recurring": [
                    {"id": "r1", "title": "Emplacement", "category": "Stand", "amount": 65000, "start": "2026-11-05", "end": "2027-01-31", "frequency": 1},
                    {"id": "r2", "title": "Assurance du stand", "category": "Stand", "amount": 4200, "start": "2026-10-15", "end": "", "frequency": 3}
                ],
                "finance": {
                    "reserve": [{"id": "re1", "title": "Assurance annuelle du stand", "amount": 50400, "saved": 12000, "start": "2027-01", "end": "2027-06"}],
                    "fx": [{"id": "fx1", "title": "Moules en silicone", "currency": "USD", "amount": 8999, "day": "2026-11-24", "rate": 0.94}],
                    "bank": [
                        {"id": "b1", "title": "CB Cire Atelier", "day": "2026-12-01", "amount": -31840, "links": ["e1"], "parts": [{"category": "Matières", "project": "Bougies", "amount": 31840}]},
                        {"id": "b2", "title": "Remise chèques samedi", "day": "2026-12-07", "amount": 96000, "links": [], "parts": []},
                        {"id": "b3", "title": "Imprimerie du centre", "day": "2026-12-03", "amount": -4500, "links": ["e2"], "parts": []}
                    ],
                    "deadlines": [{"id": "d1", "title": "Déclaration de TVA trimestrielle", "day": "2027-01-15", "owner": "Nadia", "status": "going", "source": "https://www.impots.gouv.fr"}],
                    "cases": [{"id": "c1", "title": "Inscription au marché de printemps", "day": "2027-02-01", "owner": "Léo", "pieces": "Attestation d’assurance\nExtrait Kbis\nPhoto du stand", "source": "Dossier marché.md", "done": ["Extrait Kbis"]}],
                    "clauses": [], "contracts": [], "profiles": []
                }
            }))
            .ok_or_else(|| anyhow::anyhow!("budget de démonstration invalide"))?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_budget(fiche, w, cx);
                s.set_budget_month("2026-12", cx);
                s.save_budget_public(book.clone(), w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                cx.notify();
            })?;
            h.shot(window, &out.join(format!("budget-{theme}-{tag}.jpg")))?;
            let rows = h.cx.update(|cx| shell.read(cx).budget_view().map(|v| (v.rows.len(), v.movements.len())));
            if rows != Some((3, 6)) {
                failures.push(format!("Budget : {rows:?} au lieu de 3 enveloppes et 6 mouvements en {tag} ({theme})"));
            }
            // Banque et administration : relevés rapprochés, puis un dossier et ses pièces.
            h.with_shell(window, &shell, |s, _, cx| {
                s.open_finance(cx);
                s.set_finance_tab("bank", cx);
                s.toggle_finance_row("b1", cx);
                s.toggle_finance_row("b2", cx);
            })?;
            h.settle(window)?;
            h.shot(window, &out.join(format!("banque-{theme}-{tag}.jpg")))?;
            let bank = h.cx.update(|cx| shell.read(cx).finance_data().map(|(_, d)| d["bank"].as_array().map_or(0, Vec::len)));
            if bank != Some(3) {
                failures.push(format!("Banque : {bank:?} transactions au lieu de 3 en {tag} ({theme})"));
            }
            if tag == "1440x900" {
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_finance_tab("cases", cx);
                    s.toggle_finance_row("c1", cx);
                })?;
                h.settle(window)?;
                h.shot(window, &out.join(format!("banque-dossiers-{theme}-{tag}.jpg")))?;
            }
            h.close(window)?;
        }
    }

    // Stocks d’un projet d’entreprise : articles, stock bas, filtre par emplacement et journal.
    for (w, hgt, tag) in [(1440., 900., "1440x900"), (1920., 1080., "1920x1080"), (1024., 700., "1024x700")] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Stand du marché de Noël".into(), template: asterelle_studios::projects::Template::Business },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let fiche = "Projets/Business/Stand du marché de Noël/Stand du marché de Noël.md";
            let book = asterelle_studios::inventory::validate(&json!({
                "version": 1,
                "items": [
                    {"id": "cire", "name": "Cire de soja", "reference": "CS-500", "minimum": 20, "unit": "kg"},
                    {"id": "meche", "name": "Mèches coton", "reference": "MC-15", "minimum": 150, "unit": "pièces"},
                    {"id": "pot", "name": "Pots en verre ambré", "reference": "PV-12", "minimum": 40, "unit": "pièces"},
                    {"id": "etiq", "name": "Étiquettes imprimées", "reference": "", "minimum": 50, "unit": "pièces"}
                ],
                "places": [{"id": "main", "name": "Réserve"}, {"id": "stand", "name": "Stand du marché"}],
                "moves": [
                    {"id": "m1", "item": "cire", "date": "2026-12-01", "from": "", "to": "main", "quantity": 40, "reason": "Livraison du fournisseur"},
                    {"id": "m2", "item": "meche", "date": "2026-12-01", "from": "", "to": "main", "quantity": 120, "reason": "Livraison du fournisseur"},
                    {"id": "m3", "item": "pot", "date": "2026-12-02", "from": "", "to": "main", "quantity": 96, "reason": "Achat en gros"},
                    {"id": "m4", "item": "cire", "date": "2026-12-04", "from": "main", "to": "stand", "quantity": 25, "reason": "Préparation du samedi"},
                    {"id": "m5", "item": "pot", "date": "2026-12-04", "from": "main", "to": "stand", "quantity": 60, "reason": "Préparation du samedi"},
                    {"id": "m6", "item": "cire", "date": "2026-12-06", "from": "stand", "to": "", "quantity": 7, "reason": "Coulée des bougies"},
                    {"id": "m7", "item": "etiq", "date": "2026-12-06", "from": "", "to": "stand", "quantity": 200, "reason": "Impression"}
                ]
            }))
            .map_err(anyhow::Error::msg)?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_stocks(fiche, w, cx);
                s.save_stock_public(book.clone(), w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                cx.notify();
            })?;
            h.shot(window, &out.join(format!("stocks-{theme}-{tag}.jpg")))?;
            let shown = h.cx.update(|cx| shell.read(cx).stock_items(cx).len());
            if shown != 4 {
                failures.push(format!("Stocks : {shown} articles au lieu de 4 en {tag} ({theme})"));
            }
            h.close(window)?;
        }
    }

    // Devoirs d’un projet d’études : liste, charge par semaine, fiche, étapes datées, grille et remises.
    for (w, hgt, tag) in [(1440., 900., "1440x900"), (1920., 1080., "1920x1080"), (1024., 700., "1024x700")] {
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Terminale".into(), template: asterelle_studios::projects::Template::Study },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let fiche = "Projets/Révisions/Terminale/Terminale.md";
            let book = json!({"version": 1, "works": [
                {"id": "philo", "title": "Dissertation de philosophie", "subject": "Philosophie", "topic": "La liberté", "format": "Copie double", "channel": "class", "due": "2026-12-18", "minutes": 300,
                 "statement": "La liberté est-elle une illusion ?\n\nConsignes :\n- Rédigez une dissertation de quatre pages.\n- Citez au moins deux auteurs du programme.", "method": "essay",
                 "steps": [
                    {"id": "s1", "title": "Lire le sujet et rechercher les arguments", "days": 7, "done": true},
                    {"id": "s2", "title": "Construire le plan", "days": 5, "done": true},
                    {"id": "s3", "title": "Rédiger les parties", "days": 3, "done": false},
                    {"id": "s4", "title": "Relire et vérifier les citations", "days": 1, "done": false}],
                 "parts": [{"id": "p1", "title": "Copie rédigée", "done": false}],
                 "instructions": [
                    {"title": "Rédigez une dissertation de quatre pages.", "id": "i1", "done": true},
                    {"title": "Citez au moins deux auteurs du programme.", "id": "i2", "done": false}],
                 "criteria": [
                    {"title": "Problématique claire", "points": 4, "source": "Grille du professeur", "id": "c1", "done": false},
                    {"title": "Arguments illustrés", "points": 6.5, "source": "Grille du professeur", "id": "c2", "done": false}],
                 "questions": [{"id": "q1", "title": "Peut-on citer Spinoza en introduction ?", "done": false}],
                 "receipts": [], "feedback": [], "correction": "",
                 "practice": {
                    "hints": [{"id": "h1", "title": "Le sens du mot", "body": "Distingue être libre et se croire libre."}, {"id": "h2", "title": "Un exemple", "body": "Pense à la pierre de Spinoza."}],
                    "reasons": [{"id": "r1", "title": "Du doute à la liberté", "rule": "Cogito", "body": "Douter montre déjà un choix."}],
                    "examples": [{"id": "e1", "title": "Le joueur d’échecs", "body": "Il choisit, mais dans des règles.", "type": "example"}],
                    "arguments": [
                        {"id": "a1", "title": "La liberté semble une illusion", "evidence": "Lettre à Schuller", "source": "", "draft": "Nous croyons choisir parce que nous ignorons les causes qui nous poussent."},
                        {"id": "a2", "title": "La liberté se construit", "evidence": "", "source": "", "draft": "Comprendre une cause permet déjà de lui répondre."}],
                    "rephrase": {"points": ["La liberté suppose un choix", "Le déterminisme explique nos actes"], "answer": "La liberté suppose de pouvoir faire un choix."},
                    "lab": {"question": "", "hypothesis": "", "equipment": "", "observations": "", "conclusion": ""},
                    "drafts": {"original": "La liberté est un sentiment. La liberté est un choix. La liberté se prouve.", "alternative": ""}}},
                {"id": "histoire", "title": "Exposé sur la Révolution", "subject": "Histoire", "topic": "1789", "format": "Diaporama", "channel": "platform", "due": "2026-12-16", "minutes": 90,
                 "statement": "Préparer un exposé de dix minutes.", "method": "oral",
                 "steps": [{"id": "o1", "title": "Rechercher les exemples", "days": 7, "done": true}], "parts": [{"id": "o2", "title": "Support de présentation", "done": true}],
                 "instructions": [], "criteria": [], "questions": [], "receipts": [{"id": "r1", "on": "2026-12-15", "edition": "ENT du lycée", "proof": "Accusé de dépôt n° 42"}], "feedback": [], "correction": ""},
                {"id": "maths", "title": "Suites numériques", "subject": "Maths", "topic": "Suites", "format": "Feuille", "channel": "email", "due": "2026-12-21", "minutes": 45,
                 "statement": "Exercices 3 à 7 page 112.", "method": "calculation",
                 "steps": [{"id": "m1", "title": "Relever les données et les unités", "days": 3, "done": false}], "parts": [], "instructions": [], "criteria": [], "questions": [], "receipts": [], "feedback": [], "correction": ""}
            ], "school": {
                "timeline": [
                    {"id": "t1", "title": "Révolution française", "from": 1789, "to": 1799, "description": "Des états généraux au coup d’État de Brumaire"},
                    {"id": "t2", "title": "Premier Empire", "from": 1804, "to": 1814, "description": ""},
                    {"id": "t3", "title": "Révolution de Juillet", "from": 1830, "to": "", "description": "Les Trois Glorieuses"}],
                "scores": [
                    {"id": "n1", "subject": "Maths", "skill": "Suites", "title": "Interrogation", "day": "2026-10-02", "earned": 9.5, "total": 20},
                    {"id": "n2", "subject": "Maths", "skill": "Suites", "title": "Devoir sur table", "day": "2026-11-06", "earned": 13, "total": 20},
                    {"id": "n3", "subject": "Maths", "skill": "Suites", "title": "Bac blanc", "day": "2026-12-11", "earned": 15.5, "total": 20}]
            }});
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_homework(fiche, w, cx);
                s.save_homework_public(book.clone(), w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                s.select_homework("philo", cx);
                s.toggle_homework_panel("workload", cx);
            })?;
            h.shot(window, &out.join(format!("devoirs-{theme}-{tag}.jpg")))?;
            let shown = h.cx.update(|cx| shell.read(cx).homework_works().len());
            if shown != 3 {
                failures.push(format!("Devoirs : {shown} devoirs au lieu de 3 en {tag} ({theme})"));
            }
            if tag == "1440x900" {
                h.with_shell(window, &shell, |s, _, cx| {
                    for p in ["statement", "preparation", "rubric", "receipt"] {
                        s.toggle_homework_panel(p, cx);
                    }
                    s.select_homework("histoire", cx);
                })?;
                h.shot(window, &out.join(format!("devoirs-remise-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.toggle_homework_panel("receipt", cx);
                    s.toggle_homework_panel("rubric", cx);
                    s.select_homework("philo", cx);
                    s.toggle_homework_panel("practice", cx);
                    s.reveal_homework_hint("philo", true, cx);
                })?;
                h.shot(window, &out.join(format!("devoirs-entrainement-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.toggle_homework_panel("practice", cx);
                    s.toggle_homework_panel("writing", cx);
                })?;
                h.settle(window)?;
                h.with_shell(window, &shell, |s, _, _| s.scroll_homework_to_end())?;
                h.shot(window, &out.join(format!("devoirs-texte-{theme}-{tag}.jpg")))?;
                for section in ["timeline", "scores"] {
                    h.with_shell(window, &shell, |s, _, cx| {
                        s.open_school_journal(cx);
                        s.set_school_section(section, cx);
                    })?;
                    h.shot(window, &out.join(format!("devoirs-suivi-{section}-{theme}-{tag}.jpg")))?;
                }
            }
            h.close(window)?;
        }
        // Outils des notes : blocs, versions, liens, sections, doublons et cartes.
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            use asterelle_app::outils_notes::{SavedMap, Tool};
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.go(View::Notes, w, cx);
                s.open_note_tools(None, w, cx);
                s.link_note_block(0, w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, _| s.notice = None)?;
            h.shot(window, &out.join(format!("outils-notes-blocs-{theme}-{tag}.jpg")))?;
            if tag != "1920x1080" {
                h.with_shell(window, &shell, |s, _, cx| {
                    s.pick_note_tool(Tool::Versions, cx);
                    s.show_demo_versions(cx);
                })?;
                h.shot(window, &out.join(format!("outils-notes-versions-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| s.read_note_version(Some("hier"), cx))?;
                h.shot(window, &out.join(format!("outils-notes-comparaison-{theme}-{tag}.jpg")))?;
                for (tool, name) in [(Tool::Linked, "liees"), (Tool::Sections, "sections"), (Tool::Duplicates, "doublons")] {
                    h.with_shell(window, &shell, |s, _, cx| s.pick_note_tool(tool, cx))?;
                    h.settle(window)?;
                    h.shot(window, &out.join(format!("outils-notes-{name}-{theme}-{tag}.jpg")))?;
                }
                h.with_shell(window, &shell, |s, _, cx| {
                    s.pick_note_tool(Tool::Maps, cx);
                    s.type_atlas_map(&SavedMap { name: "Autour de la lumière".into(), text: "lumière".into(), ..Default::default() }, cx);
                })?;
                h.shot(window, &out.join(format!("outils-notes-cartes-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| s.create_atlas_map(w, cx))?;
                h.settle(window)?;
                h.shot(window, &out.join(format!("outils-notes-atlas-{theme}-{tag}.jpg")))?;
            }
            h.close(window)?;
        }
        // Atelier du manuscrit et tri des captures.
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            use asterelle_app::manuscrit::Tab;
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| s.show_demo_manuscript(w, cx))?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_path("Création/Le phare.md", w, cx);
                s.open_manuscript(w, cx);
                s.fill_demo_manuscript(cx);
            })?;
            let tabs = [(Tab::Plan, "plan"), (Tab::Variants, "variantes"), (Tab::Checks, "verifications"), (Tab::Exports, "exports")];
            for (tab, name) in tabs.into_iter().take(if tag == "1920x1080" { 2 } else { 4 }) {
                h.with_shell(window, &shell, |s, _, cx| s.pick_manuscript_tab(tab, cx))?;
                h.settle(window)?;
                h.shot(window, &out.join(format!("manuscrit-{name}-{theme}-{tag}.jpg")))?;
            }
            if tag != "1920x1080" {
                h.with_shell(window, &shell, |s, w, cx| {
                    s.open_sorting(w, cx);
                    s.add_sorting_rule("maths, contrôle", "Études", cx);
                    s.add_sorting_rule("rush", "Montage", cx);
                    s.type_sorting_sample("Contrôle de maths jeudi, chapitre 3", cx);
                })?;
                h.shot(window, &out.join(format!("tri-captures-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| s.open_capture(w, cx))?;
                h.shot(window, &out.join(format!("tri-capture-rapide-{theme}-{tag}.jpg")))?;
            }
            h.close(window)?;
        }
        // Tables de données : cahier de lecture, champ et ligne ; article gardé.
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| s.open_tables(w, cx))?;
            if tag == "1440x900" {
                h.shot(window, &out.join(format!("tables-vide-{theme}-{tag}.jpg")))?;
            }
            let (books, first) = h.with_shell(window, &shell, |s, w, cx| s.show_demo_tables(w, cx))?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                s.show_table(&books, cx);
            })?;
            h.shot(window, &out.join(format!("tables-{theme}-{tag}.jpg")))?;
            if tag != "1920x1080" {
                h.with_shell(window, &shell, |s, w, cx| s.ask_table_row(Some(&first), w, cx))?;
                h.shot(window, &out.join(format!("tables-ligne-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| {
                    s.close_form_public(w, cx);
                    s.ask_table_field(w, cx);
                })?;
                h.shot(window, &out.join(format!("tables-champ-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| {
                    s.close_form_public(w, cx);
                    s.ask_article(w, cx);
                })?;
                h.shot(window, &out.join(format!("tables-article-{theme}-{tag}.jpg")))?;
            }
            h.close(window)?;
        }
        // Documents de référence : manuel en PDF, annoté, avec sa recherche.
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| s.open_library(w, cx))?;
            if tag == "1440x900" {
                h.shot(window, &out.join(format!("documents-vide-{theme}-{tag}.jpg")))?;
            }
            for (name, pdf) in demo_documents() {
                h.with_shell(window, &shell, |s, _, cx| s.import_library_document(name.into(), pdf, cx))?;
                for _ in 0..200 {
                    h.settle(window)?;
                    if h.cx.update(|cx| shell.read(cx).library_ready()) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
            if !h.cx.update(|cx| shell.read(cx).library_ready()) {
                failures.push(format!("Documents : page non affichée en {tag} ({theme})"));
            }
            h.with_shell(window, &shell, |s, w, cx| {
                s.tag_library_document("Physique, première", cx);
                s.mark_library_page((84, 30), "À savoir réciter", w, cx);
                s.mark_library_page((84, 56), "Refaire avec un prisme", w, cx);
            })?;
            h.shot(window, &out.join(format!("documents-{theme}-{tag}.jpg")))?;
            h.close(window)?;
        }
        // Scène 3D d’un projet Jeu : phare, maison, rochers, notes et vues.
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Île du phare".into(), template: asterelle_studios::projects::Template::Game },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let form = |id: &str, shape: &str, color: &str, d: [f64; 3], sides: u32| json!({ "id": id, "shape": shape, "color": color, "dimensions": d, "sides": sides });
            let put = |id: &str, form: &str, name: &str, p: [f64; 3], angle: f64, scale: f64| json!({ "id": id, "form": form, "name": name, "point": p, "angle": angle, "scale": scale, "requirement": "", "assumption": "" });
            let mut objects = vec![
                put("ile", "sable", "Île", [0., 0.15, 0.], 0., 1.),
                put("tour", "tour", "Tour du phare", [-1.6, 2.8, -0.8], 0., 1.),
                put("galerie", "galerie", "Galerie", [-1.6, 5.4, -0.8], 0., 1.),
                put("lampe", "lampe", "Lampe", [-1.6, 5.95, -0.8], 0., 1.),
                put("maison", "mur", "Maison du gardien", [1.6, 0.9, 0.4], 20., 1.),
                put("toit-a", "toit", "Toit", [1.6, 2.02, 0.4], 20., 1.),
                put("ponton", "bois", "Ponton", [3.9, 0.2, 2.6], -35., 1.),
                put("roche-1", "roche", "Rocher", [-3.4, 0.3, 1.9], 0., 1.),
                put("roche-2", "roche", "Rocher · instance", [-2.5, 0.25, 2.6], 40., 0.7),
            ];
            objects[1]["requirement"] = json!("Visible depuis le port de départ");
            let book = json!({ "version": 1,
                "forms": [form("sable", "column", "#c9a877", [10., 0.3, 8.], 40), form("tour", "column", "#e9e3da", [1.5, 5., 1.5], 24), form("galerie", "column", "#8c3f3a", [2., 0.25, 2.], 24),
                    form("lampe", "sphere", "#ffd98a", [0.9, 0.9, 0.9], 16), form("mur", "box", "#d8c3b0", [2., 1.2, 1.6], 16), form("toit", "ramp", "#8c3f3a", [2.2, 1.05, 1.8], 16),
                    form("bois", "box", "#7a5a43", [2.8, 0.15, 0.9], 16), form("roche", "sphere", "#6d6a78", [1.2, 0.8, 1.], 16)],
                "objects": objects,
                "notes": [{ "id": "n1", "body": "Départ du joueur", "point": [3.9, 0.6, 2.6] }, { "id": "n2", "body": "La lampe s’allume à la fin du niveau 2", "point": [-1.6, 6.5, -0.8] }],
                "lights": [asterelle_studios::scene3d::day_light(), { "id": "soir", "name": "Fin de journée", "sky": "#3b3148", "color": "#ffaf72", "power": 2.6, "fill": 1.1, "azimuth": 70, "height": 18 }],
                "light": "day", "budget": 10000, "player": { "point": [6.5, 1.65, 6.], "angle": 48 } });
            h.with_shell(window, &shell, |s, w, cx| {
                let fiche = s.project_cards().iter().find(|c| c.project.title == "Île du phare").map(|c| c.project.path.clone()).unwrap_or_default();
                s.open_scene(&fiche, w, cx);
                s.save_scene_public(book.clone(), w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                s.select_scene_object("tour", cx);
                if let Some(st) = s.projets_scene() {
                    st.orbit.zoom(-500.);
                }
            })?;
            h.shot(window, &out.join(format!("scene-3d-{theme}-{tag}.jpg")))?;
            let read = h.cx.update(|cx| shell.read(cx).scene_model().and_then(Result::ok).map(|b| (b.1.objects.len(), b.1.error)));
            if read != Some((9, None)) {
                failures.push(format!("Scène 3D : {read:?} en {tag} ({theme})"));
            }
            if tag == "1440x900" {
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_scene_view("dual", cx);
                    s.toggle_scene_section("cut", cx);
                    s.toggle_scene_section("sun", cx);
                    s.toggle_scene_section("gallery", cx);
                    s.set_scene_sun(48., 172., 18.5, cx);
                })?;
                h.shot(window, &out.join(format!("scene-3d-deux-cameras-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, w, cx| s.ask_scene("edit", "tour", w, cx))?;
                h.shot(window, &out.join(format!("scene-3d-volume-{theme}-{tag}.jpg")))?;
                // « Unity et Unreal » avec la scène comme contenu.
                h.with_shell(window, &shell, |s, w, cx| {
                    s.close_form_public(w, cx);
                    let fiche = s.project_cards().iter().find(|c| c.project.title == "Île du phare").map(|c| c.project.path.clone()).unwrap_or_default();
                    s.close_scene(cx);
                    s.open_engine(&fiche, w, cx);
                    s.set_engine_scene(true, cx);
                })?;
                h.shot(window, &out.join(format!("scene-3d-moteur-{theme}-{tag}.jpg")))?;
            }
            h.close(window)?;
        }
        // Mise en page d’un projet Dessin : affiche, textes chaînés, animation, publication.
        for matter in [Matter::Nuit, Matter::Papier] {
            h.set_theme(matter);
            let theme = if matter == Matter::Nuit { "nuit" } else { "papier" };
            let (handle, shell) = h.open(w, hgt, demo::vault())?;
            let window: AnyWindowHandle = handle.into();
            h.with_shell(window, &shell, |s, w, cx| {
                s.run_submit(
                    asterelle_app::forms::Submit::NewProject { title: "Nuit des étoiles".into(), template: asterelle_studios::projects::Template::Art },
                    w,
                    cx,
                )
            })?;
            h.settle(window)?;
            let fiche = "Projets/Dessin/Nuit des étoiles/Nuit des étoiles.md";
            let book = asterelle_studios::layout::book(Some(&json!({
                "identity": {"primary": "#2f2a5c", "secondary": "#e7a27f", "background": "#f6eee0", "text": "#2b2239", "space": 28, "title": "serif", "body": "sans", "base": 20, "ratio": 1.4},
                "boards": [
                    {"id": "affiche", "name": "Affiche", "width": 600, "height": 840, "columns": 6, "gutter": 16, "margin": 40, "elements": [
                        {"id": "ciel", "name": "Ciel", "type": "rect", "x": 0, "y": 0, "w": 600, "h": 380, "ink": "primary"},
                        {"id": "lune", "name": "Lune", "type": "ellipse", "x": 380, "y": 70, "w": 150, "h": 150, "ink": "secondary", "opacity": 0.95,
                         "keys": [{"time": 0, "x": 380, "y": 210, "opacity": 0.2}, {"time": 3, "x": 380, "y": 70, "opacity": 0.95, "ease": [0, 0, 0.58, 1]}]},
                        {"id": "etoile", "name": "Étoile", "type": "ellipse", "x": 120, "y": 120, "w": 10, "h": 10, "ink": "background"},
                        {"id": "titre", "name": "Titre", "type": "text", "x": 40, "y": 412, "w": 520, "h": 130, "level": "display", "ink": "primary", "text": "Nuit des étoiles"},
                        {"id": "texte-1", "name": "Présentation, colonne 1", "type": "text", "x": 40, "y": 560, "w": 250, "h": 130, "flow": "presentation", "chain": 1},
                        {"id": "texte-2", "name": "Présentation, colonne 2", "type": "text", "x": 310, "y": 560, "w": 250, "h": 130, "flow": "presentation", "chain": 2},
                        {"id": "filet", "name": "Filet", "type": "line", "x": 40, "y": 714, "w": 520, "h": 0, "ink": "secondary"},
                        {"id": "infos", "name": "Infos pratiques", "type": "text", "x": 40, "y": 734, "w": 520, "h": 60, "level": "small", "text": "Samedi 18 juillet, 21 h · Observatoire de Montereau · Entrée libre"}
                    ]},
                    {"id": "programme", "name": "Programme", "width": 600, "height": 840, "mode": "spread", "elements": [
                        {"id": "prog-titre", "name": "Titre du programme", "type": "text", "x": 52, "y": 60, "w": 500, "h": 80, "level": "title", "text": "Programme de la soirée"}
                    ]}
                ],
                "duration": 6,
                "markers": [{"name": "Lever de lune", "at": 3}],
                "stories": [{"id": "presentation", "name": "Présentation", "body": "Le club d’astronomie ouvre ses télescopes au public pour une soirée d’observation. Lune, Saturne et amas d’étoiles seront visibles si le ciel reste dégagé. Apporte une veste chaude et une lampe rouge pour garder les yeux habitués à la nuit."}]
            })));
            h.with_shell(window, &shell, |s, w, cx| {
                s.open_layout(fiche, w, cx);
                s.save_layout_public(book.clone(), w, cx);
            })?;
            h.settle(window)?;
            h.with_shell(window, &shell, |s, _, cx| {
                s.notice = None;
                s.select_layout_object("lune", cx);
            })?;
            h.shot(window, &out.join(format!("mise-en-page-{theme}-{tag}.jpg")))?;
            let boards = h.cx.update(|cx| shell.read(cx).layout_book().and_then(Result::ok).map_or(0, |b| b.boards.len()));
            if boards != 2 {
                failures.push(format!("Mise en page : {boards} plans au lieu de 2 en {tag} ({theme})"));
            }
            if tag == "1440x900" {
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_layout_tab("motion", cx);
                    s.seek_layout(1.5, cx);
                })?;
                h.shot(window, &out.join(format!("mise-en-page-animation-{theme}-{tag}.jpg")))?;
                h.with_shell(window, &shell, |s, _, cx| {
                    s.set_layout_tab("print", cx);
                    s.toggle_layout_checks(cx);
                })?;
                h.shot(window, &out.join(format!("mise-en-page-publication-{theme}-{tag}.jpg")))?;
            }
            h.close(window)?;
        }
    }

    // 2. Échelles Windows 125 à 200 % : le Bureau tient toujours.
    h.set_theme(Matter::Nuit);
    let mut scales = Vec::new();
    for scale in [1.25f32, 1.5, 2.0] {
        let (handle, shell) = h.open(1440., 900., demo::vault())?;
        let window: AnyWindowHandle = handle.into();
        h.cx.simulate_window_scale_factor_change(window, scale);
        h.shot(window, &out.join(format!("bureau-nuit-1440x900-{}.jpg", (scale * 100.) as u32)))?;
        let (ok, detail) = bureau_fits(&h.probe(&shell));
        scales.push(json!({ "echelle": scale, "mesure": detail }));
        if !ok {
            failures.push(format!("Bureau coupé à {} %", scale * 100.));
        }
        let millis = h.cx.update(|cx| shell.read(cx).scene().read(cx).current.as_ref().map(|s| (s.millis, s.size)));
        if let Some((ms, size)) = millis {
            report.insert(format!("scene_{}x{}_ms", size.0, size.1), json!(ms));
        }
        h.close(window)?;
    }
    report.insert("echelles".into(), json!(scales));

    // 3. Atlas à 10 000 notes (et 4 000 grains de poussière).
    let (handle, shell) = h.open(1920., 1080., demo::vault())?;
    let window: AnyWindowHandle = handle.into();
    h.with_shell(window, &shell, |s, w, cx| {
        s.set_large_atlas(true, cx);
        s.go(View::Atlas, w, cx);
    })?;
    h.settle(window)?;
    let mut frame = Vec::new();
    let mut paint = Vec::new();
    for _ in 0..30 {
        frame.push(h.draw(window)?);
        paint.push(h.cx.update(|cx| shell.read(cx).galaxy().read(cx).last_paint_ms));
    }
    h.shot(window, &out.join("atlas-nuit-1920x1080-10000.jpg"))?;
    // De près : les étoiles visibles redeviennent des quads.
    h.with_shell(window, &shell, |s, _, cx| {
        s.galaxy().clone().update(cx, |g, cx| {
            g.select_note(Some(asterelle_core::NoteId(0)), cx);
            g.zoom_by(4.0, cx);
        })
    })?;
    h.settle(window)?;
    let mut near_frame = Vec::new();
    let mut near_paint = Vec::new();
    for _ in 0..30 {
        near_frame.push(h.draw(window)?);
        near_paint.push(h.cx.update(|cx| shell.read(cx).galaxy().read(cx).last_paint_ms));
    }
    h.shot(window, &out.join("atlas-nuit-1920x1080-10000-proche.jpg"))?;
    // Réseau à 10 000 notes : disposition en arrière-plan, puis dessin sans texture cuite.
    let started = Instant::now();
    h.with_shell(window, &shell, |s, _, cx| {
        s.galaxy().clone().update(cx, |g, cx| {
            g.select_note(None, cx);
            g.reset_camera(cx);
        });
        s.set_projection(Projection::Reseau, cx);
    })?;
    let mut layout_ms = None;
    for _ in 0..1000 {
        if h.cx.update(|cx| shell.read(cx).galaxy().read(cx).network_ready()) {
            layout_ms = Some(started.elapsed().as_secs_f32() * 1000.0);
            break;
        }
        h.draw(window)?;
        std::thread::sleep(Duration::from_millis(10));
    }
    h.settle(window)?;
    let mut net_frame = Vec::new();
    let mut net_paint = Vec::new();
    for _ in 0..30 {
        net_frame.push(h.draw(window)?);
        net_paint.push(h.cx.update(|cx| shell.read(cx).galaxy().read(cx).last_paint_ms));
    }
    h.shot(window, &out.join("atlas-reseau-nuit-1920x1080-10000.jpg"))?;
    if layout_ms.is_none() {
        failures.push("Réseau à 10 000 notes : disposition non terminée en 10 s".into());
    }
    report.insert(
        "atlas_10000".into(),
        json!({
            "vue_d_ensemble": { "image_entiere_ms": median(frame.clone()), "peinture_galaxie_ms": median(paint) },
            "de_pres": { "image_entiere_ms": median(near_frame.clone()), "peinture_galaxie_ms": median(near_paint) },
            "reseau": { "disposition_ms": layout_ms, "image_entiere_ms": median(net_frame.clone()), "peinture_ms": median(net_paint) },
        }),
    );
    h.close(window)?;

    // 4. Ctrl+K à 10 000 notes.
    let big = synthetic::vault(10_000, 7);
    let big_catalog: Catalog = catalog(&big);
    let mut query_ms = Vec::new();
    let handle = h.cx.open_window(size(px(800.), px(600.)), |_, cx| cx.new(|cx| Palette::new(big_catalog.clone(), "", false, cx)))?;
    let palette = handle.entity(&h.cx)?;
    for q in ["l", "li", "lie", "lien", "liens", "lumière", "ciel nuit", "zz"] {
        h.cx.update(|cx| palette.update(cx, |p, cx| p.set_query(q, cx)));
        query_ms.push(h.cx.update(|cx| palette.read(cx).last_query_ms));
    }
    report.insert("palette_10000_ms".into(), json!({ "mediane": median(query_ms.clone()), "max": query_ms.iter().cloned().fold(0., f32::max) }));
    h.close(handle.into())?;

    // 5. Ouverture d’une note de 4 Mo.
    let mut notes = demo::notes();
    let paragraph = "La lumière traverse le prisme et se sépare en couleurs ; on note chaque angle avec soin. ";
    let mut huge = String::from("# Très longue note\n\n");
    while huge.len() < 4 * 1024 * 1024 {
        huge.push_str(&paragraph.repeat(6));
        huge.push_str("\n\n");
    }
    notes.push(Note::new("Études/Très longue note.md", huge, 20_000));
    let (handle, shell) = h.open(1440., 900., Vault::new(notes))?;
    let window: AnyWindowHandle = handle.into();
    h.settle(window)?;
    let id = h.cx.update(|cx| shell.read(cx).vault_note_titled("Très longue note")).context("note longue")?;
    h.with_shell(window, &shell, |s, w, cx| s.open_note(id, w, cx))?;
    let open_ms = h.draw(window)?;
    report.insert("note_4mo_ms".into(), json!(open_ms));
    h.close(window)?;

    report.insert("mise_en_page".into(), json!(layout));
    report.insert("echecs".into(), json!(failures));
    let text = serde_json::to_string_pretty(&Value::Object(report))?;
    if std::env::var("ASTERELLE_CAPTURES").is_err() {
        std::fs::write(out.join("mesures.json"), &text)?;
    }
    println!("{text}");
    if !failures.is_empty() {
        bail!("{} vérification(s) de mise en page en échec", failures.len());
    }
    Ok(())
}

/// Couleur, taille, brosse, opacité et points d’un trait du croquis.
type Stroke = (u32, f64, &'static str, f64, Vec<(f64, f64)>);

/// Croquis de démonstration : nuit, collines, lune, étoiles et un sentier, en pixels de la toile.
fn sketch() -> Vec<Stroke> {
    let wave = |base: f64, amp: f64, phase: f64| {
        (0..=45)
            .map(move |i| {
                let x = f64::from(i) * 20.;
                (x, base + amp * (x / 140. + phase).sin())
            })
            .collect::<Vec<_>>()
    };
    let line = |y: f64| vec![(0., y), (900., y)];
    let mut out: Vec<Stroke> = vec![
        (0x25243a, 180., "round", 1., line(80.)),
        (0x2f2c49, 180., "round", 1., line(230.)),
        (0x4a4266, 160., "round", 1., line(350.)),
        (0xb490c5, 90., "grain", 0.5, wave(400., 8., 0.)),
        (0xf0b495, 60., "grain", 0.55, wave(430., 6., 1.)),
        (0x6b7baa, 120., "round", 1., wave(500., 26., 0.4)),
        (0x4d5f86, 110., "round", 1., wave(560., 20., 2.1)),
        (0x83a99b, 40., "grain", 0.6, wave(545., 18., 2.3)),
        (0x25243a, 90., "round", 1., wave(610., 14., 4.0)),
        (0xf5e6ca, 104., "round", 1., vec![(690., 150.)]),
        (0xf0b495, 34., "grain", 0.45, vec![(668., 132.), (700., 176.)]),
        (0xf5e6ca, 5., "round", 0.9, (0..=30).map(|i| f64::from(i) / 30.).map(|t| (300. + 260. * t, 590. - 150. * t + 30. * (t * 9.).sin())).collect()),
    ];
    for (x, y, r) in [(120., 90., 6.), (240., 160., 4.), (380., 70., 7.), (470., 200., 4.), (820., 290., 5.), (560., 110., 4.)] {
        out.push((0xf5e6ca, 2.5, "round", 0.9, vec![(x - r, y), (x + r, y)]));
        out.push((0xf5e6ca, 2.5, "round", 0.9, vec![(x, y - r), (x, y + r)]));
    }
    out
}

/// Sélection et repères, comparaison, couleurs, références, cadrages, tailles et tranches.
fn drawing_studio(h: &mut Harness, window: AnyWindowHandle, shell: &Entity<Shell>, out: &Path, tag: &str) -> Result<()> {
    let send = |h: &mut Harness, texts: &'static [&'static str]| -> Result<()> {
        h.with_shell(window, shell, |s, _, cx| {
            if let Some(form) = s.form.clone() {
                form.update(cx, |f, cx| {
                    for (i, text) in texts.iter().enumerate() {
                        f.set_field(i, text, cx);
                    }
                    f.submit(cx);
                });
            }
        })?;
        h.with_shell(window, shell, |s, _, _| s.notice = None)
    };
    h.with_shell(window, shell, |s, w, cx| {
        s.open_drawing_form("new-layer", None, w, cx);
    })?;
    h.shot(window, &out.join(format!("dessin-calque-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, w, cx| {
        s.close_form_public(w, cx);
        s.select_drawing_area(vec![[590., 60.], [700., 44.], [796., 92.], [800., 208.], [706., 258.], [594., 226.]], w, cx);
        s.toggle_drawing_section("selection-toile", cx);
        s.set_drawing_dial("maille-x", 62., w, cx);
        s.set_drawing_dial("colonnes", 6., w, cx);
        s.set_drawing_dial("lignes", 4., w, cx);
        s.notice = None;
    })?;
    h.shot(window, &out.join(format!("dessin-selection-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, w, cx| {
        s.clear_drawing_selection(w, cx);
        s.toggle_drawing_section("selection-toile", cx);
        s.set_drawing_dial("colonnes", 0., w, cx);
        s.set_drawing_dial("lignes", 0., w, cx);
        s.compare_drawing(Some(5), cx);
        s.notice = None;
    })?;
    h.shot(window, &out.join(format!("dessin-historique-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, _, cx| {
        s.toggle_drawing_section("historique-toile", cx);
        s.open_color_board(cx);
    })?;
    h.shot(window, &out.join(format!("dessin-couleurs-{tag}.jpg")))?;
    let photo = std::env::temp_dir().join("asterelle-captures-lune.png");
    moon(&photo)?;
    for (name, angle) in [("Lune de face", "0"), ("Lune de profil", "90")] {
        h.with_shell(window, shell, |s, w, cx| {
            s.open_references(cx);
            s.load_drawing_reference(&photo, w, cx);
            if let Some(form) = s.form.clone() {
                form.update(cx, |f, cx| {
                    f.set_field(0, name, cx);
                    f.set_field(1, angle, cx);
                    f.submit(cx);
                });
            }
        })?;
    }
    h.with_shell(window, shell, |s, _, _| s.notice = None)?;
    h.shot(window, &out.join(format!("dessin-references-{tag}.jpg")))?;
    let crops: [&'static [&'static str]; 3] =
        [&["Affiche carrée", "300", "0", "600", "600"], &["Bandeau", "0", "60", "900", "300"], &["Vignette", "560", "30", "260", "260"]];
    for crop in crops {
        h.with_shell(window, shell, |s, w, cx| s.open_drawing_form("crop", None, w, cx))?;
        send(h, crop)?;
    }
    h.with_shell(window, shell, |s, _, cx| s.show_references(1, cx))?;
    h.shot(window, &out.join(format!("dessin-cadrages-{tag}.jpg")))?;
    for size in [&["Couverture du recueil", "900", "600"] as &'static [&'static str], &["Bannière du site", "1600", "400"]] {
        h.with_shell(window, shell, |s, w, cx| s.open_drawing_form("size", None, w, cx))?;
        send(h, size)?;
    }
    h.with_shell(window, shell, |s, _, cx| s.show_references(2, cx))?;
    h.shot(window, &out.join(format!("dessin-tailles-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, w, cx| {
        s.show_references(3, cx);
        s.set_drawing_dial("tranches-colonnes", 3., w, cx);
    })?;
    h.shot(window, &out.join(format!("dessin-tranches-{tag}.jpg")))?;
    let first = h.cx.update(|cx| shell.read(cx).current_drawing().and_then(|d| d.2?.references?.refs.first().map(|r| r.id.clone())));
    h.with_shell(window, shell, |s, w, cx| s.float_reference(&first.unwrap_or_default(), w, cx))?;
    h.shot(window, &out.join(format!("dessin-flottante-{tag}.jpg")))?;
    std::fs::remove_file(photo).ok();
    Ok(())
}

/// Lune photographiée pour l’exemple : disque éclairé de côté, quelques mers et cratères.
fn moon(path: &Path) -> Result<()> {
    let spots = [(210., 190., 52.), (290., 150., 34.), (250., 280., 44.), (330., 260., 22.), (180., 290., 18.)];
    let picture = image::RgbaImage::from_fn(480, 480, |x, y| {
        let (x, y) = (f64::from(x), f64::from(y));
        let (dx, dy) = ((x - 240.) / 170., (y - 240.) / 170.);
        let r = dx.hypot(dy);
        if r > 1. {
            return image::Rgba([24, 23, 36, 255]);
        }
        let light = ((1. - r * r).sqrt() * 0.75 - dx * 0.45 - dy * 0.2).clamp(0.08, 1.);
        let dark = spots.iter().map(|(a, b, s): &(f64, f64, f64)| (1. - ((x - a).hypot(y - b) / s).min(1.)) * 0.35).fold(0., f64::max);
        let v = light * (1. - dark);
        image::Rgba([(236. * v) as u8, (226. * v) as u8, (206. * v) as u8, 255])
    });
    picture.save(path)?;
    Ok(())
}

/// Coupe d’un œil dessinée pour l’exemple : globe, cornée, iris, cristallin et rétine.
fn eye(path: &Path) -> Result<()> {
    let (w, h) = (960u32, 640u32);
    let ring = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2);
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let globe = ring(x, y, 500., 320., 270., 250.);
        let c = if ring(x, y, 330., 320., 34., 92.) < 1. {
            [186, 208, 214]
        } else if (x - 296.).abs() < 9. && (40. ..150.).contains(&(y - 320.).abs()) {
            [92, 120, 104]
        } else if globe < 0.80 {
            [244, 236, 224]
        } else if globe < 0.88 && x > 420. {
            [196, 96, 84]
        } else if globe < 1. {
            [222, 204, 188]
        } else if ring(x, y, 262., 320., 74., 130.) < 1. && x < 270. {
            [204, 222, 226]
        } else if x > 740. && (y - 372.).abs() < 34. - (x - 740.) * 0.05 {
            [214, 172, 120]
        } else {
            [252, 249, 243]
        };
        image::Rgb(c)
    });
    img.save(path)?;
    Ok(())
}

/// Écrans des révisions autour des cartes : QCM, progrès, planning, paires, épreuve, chronomètre, schéma.
fn study_tools(h: &mut Harness, window: AnyWindowHandle, shell: &Entity<Shell>, out: &Path, tag: &str) -> Result<()> {
    use asterelle_studios::study::Rating;
    let send = |h: &mut Harness, op: &'static str, texts: &'static [&'static str]| -> Result<()> {
        h.with_shell(window, shell, |s, w, cx| {
            s.end_study(cx);
            s.open_study_form(op, None, None, w, cx);
            if let Some(form) = s.form.clone() {
                form.update(cx, |f, cx| {
                    for (i, text) in texts.iter().enumerate() {
                        f.set_field(i, text, cx);
                    }
                    f.submit(cx);
                });
            }
        })?;
        h.with_shell(window, shell, |s, _, _| s.notice = None)
    };
    // Une séance finie donne un bilan et un premier point de progrès.
    h.with_shell(window, shell, |s, w, cx| {
        s.end_study(cx);
        s.start_study(false, w, cx);
        s.set_study_response("Au foyer", "medium", cx);
    })?;
    h.shot(window, &out.join(format!("revisions-reponse-{tag}.jpg")))?;
    for rating in [Rating::Known, Rating::Again, Rating::Easy] {
        h.with_shell(window, shell, |s, w, cx| {
            s.reveal_study(cx);
            s.rate_study(rating, w, cx);
        })?;
    }
    h.shot(window, &out.join(format!("revisions-bilan-{tag}.jpg")))?;
    send(
        h,
        "import",
        &["Question\tRéponse\tChapitre\nQue fait un miroir plan ?\tIl donne une image symétrique\tMiroirs\nUnité de la vergence\tDioptrie\tLentilles\nDéfaut corrigé par une lentille divergente\tMyopie\tŒil\nRôle du cristallin\tMettre au point\tŒil"],
    )?;
    h.with_shell(window, shell, |s, w, cx| {
        let card = asterelle_studios::study::CardForm {
            prompt: "Où se forme l’image nette dans l’œil ?".into(),
            answer: "Sur la rétine".into(),
            chapter: "Œil".into(),
            choices: "Sur la cornée | Elle dévie la lumière mais ne la capte pas\nDans le cristallin | Il règle la mise au point\nSur l’iris | Il règle la quantité de lumière".into(),
            ..Default::default()
        };
        s.run_submit(asterelle_app::forms::Submit::StudyCard { id: None, card: Box::new(card) }, w, cx);
    })?;
    h.with_shell(window, shell, |s, w, cx| {
        s.notice = None;
        s.start_quiz(w, cx);
    })?;
    h.shot(window, &out.join(format!("revisions-qcm-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, _, cx| s.answer_quiz(1, cx))?;
    h.shot(window, &out.join(format!("revisions-qcm-corrige-{tag}.jpg")))?;
    send(h, "exam", &["2026-12-21", "3"])?;
    h.shot(window, &out.join(format!("revisions-planning-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, _, cx| s.open_study_panel("progress", cx))?;
    h.shot(window, &out.join(format!("revisions-progres-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, _, cx| {
        s.open_pairs(cx);
        s.pick_pair(0, cx);
        s.pick_pair(2, cx);
        s.check_pairs(cx);
    })?;
    h.shot(window, &out.join(format!("revisions-paires-{tag}.jpg")))?;
    send(h, "parts", &["Accroche et problématique", "60", "Poser la question avant de donner le plan"])?;
    send(h, "parts", &["Expérience du banc d’optique", "240", ""])?;
    send(h, "questions", &["Pourquoi une lentille convergente ?", "Elle forme une image réelle sur l’écran"])?;
    send(h, "exercises", &["Construction de rayons", "25", "À faire en premier"])?;
    send(h, "exercises", &["Problème sur la loupe", "45", ""])?;
    send(h, "limit", &["90"])?;
    h.with_shell(window, shell, |s, _, cx| s.open_study_panel("parts", cx))?;
    h.shot(window, &out.join(format!("revisions-epreuve-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, _, cx| s.open_study_panel("exercises", cx))?;
    h.shot(window, &out.join(format!("revisions-exercices-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, _, cx| s.open_rehearsal(0, cx))?;
    h.shot(window, &out.join(format!("revisions-chrono-{tag}.jpg")))?;
    let picture = std::env::temp_dir().join("asterelle-captures-oeil.png");
    eye(&picture)?;
    h.with_shell(window, shell, |s, w, cx| {
        s.load_study_file("mask", &picture, w, cx);
        s.set_mask_zone([30., 34., 9., 32.], "Cristallin", cx);
        s.keep_mask_zone(cx);
        s.set_mask_zone([70., 36., 12., 24.], "Rétine", cx);
    })?;
    h.shot(window, &out.join(format!("revisions-schema-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, w, cx| {
        s.close_study(cx);
        s.open_study("Projets/Révisions/Partiel d’optique/Partiel d’optique.md", w, cx);
        s.set_study_today("2026-12-17");
        s.new_study_card(w, cx);
    })?;
    h.shot(window, &out.join(format!("revisions-carte-{tag}.jpg")))?;
    h.with_shell(window, shell, |s, w, cx| s.close_form_public(w, cx))?;
    Ok(())
}
