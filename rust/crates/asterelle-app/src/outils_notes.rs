//! « Outils des notes » (`NoteOrganizer` de la 0.8.2) : anciennes versions, blocs adressables,
//! recherche dans les notes liées, bibliothèque de sections, doublons et cartes de l’Atlas.

use std::collections::HashSet;
use std::sync::Arc;

use asterelle_atlas::graph::MapFilter;
use asterelle_core::blocks::{self, BlockSection};
use asterelle_core::{NoteId, Vault};
use asterelle_studios::note_tools::{self, Group, History, Version};
use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, icon_button, list_row};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Context, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Subscription, Window, div, px,
};
use serde::{Deserialize, Serialize};

use crate::actions::Op;
use crate::{DOCK_ZONE, Notice, Shell, TOP_BAR, View};

const DRAFT: &str = "Enregistre le brouillon ou rouvre la version à jour de la note.";
pub const VERSION_GONE: &str = "Cette version n’est plus disponible.";
pub const MAP_NEEDS: &str = "Nomme la carte et choisis un filtre avec des notes.";
const MAX_MAPS: usize = 30;
const MAX_BLOCKS: usize = 150;
/// Lignes montrées de chaque côté d’une comparaison.
const MAX_LINES: usize = 1_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Versions,
    Blocks,
    Linked,
    Sections,
    Duplicates,
    Maps,
}

impl Tool {
    const ALL: [Self; 6] = [Self::Blocks, Self::Versions, Self::Linked, Self::Sections, Self::Duplicates, Self::Maps];

    fn label(self) -> &'static str {
        match self {
            Self::Versions => "Historique des versions",
            Self::Blocks => "Blocs adressables",
            Self::Linked => "Chercher dans les notes liées",
            Self::Sections => "Bibliothèque de sections",
            Self::Duplicates => "Grouper les doublons",
            Self::Maps => "Cartes filtrées de l’Atlas",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Versions => Icon::History,
            Self::Blocks => Icon::Link,
            Self::Linked => Icon::Search,
            Self::Sections => Icon::Archive,
            Self::Duplicates => Icon::Copy,
            Self::Maps => Icon::Orbit,
        }
    }

    /// Outils qui partent d’une note ouverte.
    fn needs_note(self) -> bool {
        matches!(self, Self::Versions | Self::Blocks | Self::Linked)
    }
}

/// Carte gardée de l’Atlas, écrite comme la 0.8.2 (`atlas-maps:<coffre>`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedMap {
    pub id: String,
    pub name: String,
    pub text: String,
    pub tag: String,
    pub folder: String,
}

impl SavedMap {
    fn filter(&self) -> MapFilter {
        MapFilter { text: self.text.clone(), tag: self.tag.clone(), folder: self.folder.clone() }
    }
}

pub(crate) struct ToolsState {
    vault: String,
    from: View,
    /// Note de départ, si l’écran en a une.
    pub note: Option<String>,
    pub tool: Tool,
    search: Entity<TextEditor>,
    /// Anciennes versions, avec l’état du coffre où elles ont été lues.
    pub versions: Option<Vec<Version>>,
    versions_of: Option<Arc<Vault>>,
    /// Révision comparée au texte actuel.
    pub reading: Option<String>,
    groups: Option<(Arc<Vault>, Option<Vec<Group>>)>,
    name: Entity<TextEditor>,
    text: Entity<TextEditor>,
    tag: Entity<TextEditor>,
    folder: String,
    _changed: [Subscription; 4],
}

fn small_id() -> String {
    let mut b = [0u8; 4];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// Dossier complet d’une note.
fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

impl Shell {
    /// Ouvre les outils, sur la note ouverte quand on vient des notes.
    pub fn open_note_tools(&mut self, tool: Option<Tool>, window: &mut Window, cx: &mut Context<Self>) {
        let note = (self.view == View::Notes).then(|| self.vault.notes().get(self.note.0)).flatten().map(|n| n.path.clone());
        let line = |hint: &'static str, cx: &mut Context<Self>| cx.new(|cx| TextEditor::new("", cx).single_line(hint));
        let (search, name, text, tag) = (line("Un ou plusieurs mots", cx), line("Mon semestre", cx), line("Un ou plusieurs mots", cx), line("physique", cx));
        let changed = [&search, &name, &text, &tag].map(|e| cx.subscribe(e, |_, _, _: &Changed, cx| cx.notify()));
        let tool = tool.filter(|t| note.is_some() || !t.needs_note()).unwrap_or(if note.is_some() { Tool::Blocks } else { Tool::Maps });
        let from = self.view;
        self.go(View::Projets, window, cx);
        self.projets.tools = Some(ToolsState {
            vault: self.vault_key.clone(),
            from,
            note,
            tool,
            search,
            versions: None,
            versions_of: None,
            reading: None,
            groups: None,
            name,
            text,
            tag,
            folder: String::new(),
            _changed: changed,
        });
    }

    pub fn close_note_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.tools.take() {
            self.go(st.from, window, cx);
        }
    }

    /// Les outils suivent le coffre et leur note : l’un disparaît, l’écran s’adapte.
    pub(crate) fn note_tools_are_current(&mut self) -> bool {
        if self.projets.tools.as_ref().is_some_and(|st| st.vault != self.vault_key) {
            self.projets.tools = None;
        }
        let gone = self.projets.tools.as_ref().and_then(|st| st.note.as_deref()).is_some_and(|p| self.note_at(p).is_none());
        let Some(st) = self.projets.tools.as_mut() else { return false };
        if gone {
            st.note = None;
            if st.tool.needs_note() {
                st.tool = Tool::Maps;
            }
        }
        true
    }

    pub fn pick_note_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        if let Some(st) = self.projets.tools.as_mut() {
            (st.tool, st.reading) = (tool, None);
            cx.notify();
        }
    }

    fn tools_note(&self) -> Option<NoteId> {
        self.note_at(self.projets.tools.as_ref()?.note.as_deref()?)
    }

    pub(crate) fn tell(&mut self, text: impl Into<SharedString>, problem: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text: text.into(), problem });
        cx.notify();
    }

    /// Un brouillon ouvert ailleurs n’est jamais recouvert.
    pub(crate) fn draft_open(&mut self, path: &str, cx: &mut Context<Self>) -> bool {
        let open = self.drafts.get(path).is_some();
        if open {
            self.tell(DRAFT, true, cx);
        }
        open
    }

    /// Suit un lien d’une note : adresse web, note, bloc `#^identifiant` ou titre `#Partie`.
    pub(crate) fn follow_link(&mut self, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (value, wiki) = match target.strip_prefix("note:") {
            Some(v) => (v, true),
            None => (target, false),
        };
        let lower = value.to_ascii_lowercase();
        if !wiki && ["http://", "https://", "mailto:"].iter().any(|p| lower.starts_with(p)) {
            cx.open_url(value);
            return;
        }
        let Some(source) = self.vault.notes().get(self.note.0).map(|n| n.path.clone()) else { return };
        let mark = match blocks::block_target(value) {
            Some(id) => Some(format!("^{id}")),
            None => value.split('|').next().and_then(|v| v.split_once('#')).map(|(_, part)| part.trim().to_owned()).filter(|p| !p.is_empty()),
        };
        let id = if value.starts_with('#') { Some(self.note) } else { self.vault.resolve(value, &source, wiki) };
        match id {
            Some(id) => {
                self.open_note(id, window, cx);
                self.reach_in_note(mark, cx);
            }
            None => self.tell("Aucune note précise ne correspond à ce lien", true, cx),
        }
    }

    /// Garde dans l’historique les textes remplacés par un nouvel état du même coffre.
    pub(crate) fn remember_replaced(&mut self, old: Arc<Vault>, revs: Vec<String>, cx: &mut Context<Self>) {
        let Some(profile) = self.profile.as_ref().map(|(dir, _)| dir.clone()) else { return };
        let (new, key) = (self.vault.clone(), self.vault_key.clone());
        let recorded = chrono::Utc::now().timestamp_millis();
        let work = cx.background_spawn(async move {
            let history = History::new(&profile, &key);
            let mut kept = 0;
            for (i, note) in note_tools::replaced(&old, &new) {
                let Some(rev) = revs.get(i) else { continue };
                let version = Version { rev: rev.clone(), text: note.text.clone(), changed: note.modified * 86_400_000, recorded };
                kept += usize::from(history.remember(&note.path, version).is_ok());
            }
            kept
        });
        cx.spawn(async move |this, cx| {
            if work.await > 0 {
                let _ = this.update(cx, |this, cx| {
                    if let Some(st) = this.projets.tools.as_mut() {
                        st.versions_of = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Lit les anciennes versions de la note, si le coffre a changé depuis la dernière lecture.
    fn load_note_versions(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self.profile.as_ref().map(|(dir, _)| dir.clone()) else { return };
        let (vault, key) = (self.vault.clone(), self.vault_key.clone());
        let Some(st) = self.projets.tools.as_mut() else { return };
        let Some(path) = st.note.clone() else { return };
        if st.versions_of.as_ref().is_some_and(|v| Arc::ptr_eq(v, &vault)) {
            return;
        }
        st.versions_of = Some(vault.clone());
        let work = cx.background_spawn({
            let path = path.clone();
            async move { History::new(&profile, &key).list(&path) }
        });
        cx.spawn(async move |this, cx| {
            let versions = work.await;
            let _ = this.update(cx, |this, cx| {
                let current = this.projets.tools.as_mut().filter(|st| st.note.as_ref() == Some(&path) && st.versions_of.as_ref().is_some_and(|v| Arc::ptr_eq(v, &vault)));
                if let Some(st) = current {
                    st.versions = Some(versions);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Deux anciennes versions de la note ouverte, montrées sans profil (captures).
    pub fn show_demo_versions(&mut self, cx: &mut Context<Self>) {
        let Some(note) = self.tools_note() else { return };
        let text = self.vault.note(note).text.clone();
        let lines: Vec<&str> = text.lines().collect();
        let cut = |n: usize| lines[..lines.len().saturating_sub(n).max(1)].join("\n");
        let recorded = self.clock.date.and_hms_opt(18, 12, 0).unwrap_or_default().and_utc().timestamp_millis();
        let version = |rev: &str, text: String, days: i64| Version { rev: rev.into(), text, changed: 0, recorded: recorded - days * 86_400_000 };
        let versions = vec![version("hier", cut(2) + "\n\nÀ relire avant le contrôle", 1), version("lundi", cut(5), 4)];
        if let Some(st) = self.projets.tools.as_mut() {
            st.versions = Some(versions);
            cx.notify();
        }
    }

    /// Compare une ancienne version au texte actuel ; `None` revient à la liste.
    pub fn read_note_version(&mut self, rev: Option<&str>, cx: &mut Context<Self>) {
        let Some(st) = self.projets.tools.as_mut() else { return };
        st.reading = rev.map(str::to_owned);
        cx.notify();
    }

    /// « Reprendre le texte enregistré » : l’ancien texte remplace l’actuel, qui rejoint l’historique.
    pub fn restore_note_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.projets.tools.as_ref().and_then(|st| st.note.clone()) else { return };
        if self.draft_open(&path, cx) {
            return;
        }
        let Some(st) = self.projets.tools.as_mut() else { return };
        let reading = st.reading.take();
        let text = st.versions.iter().flatten().find(|v| Some(&v.rev) == reading.as_ref()).map(|v| v.text.clone());
        match text {
            Some(text) => self.rewrite_note(&path, |_| Ok(text), "Version reprise", window, cx),
            None => self.tell(VERSION_GONE, true, cx),
        }
    }

    /// Lien vers un bloc : le marque s’il ne l’est pas, puis copie `[[note#^identifiant]]`.
    pub fn link_note_block(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.tools_note() else { return };
        let (path, text) = (self.vault.note(note).path.clone(), self.vault.note(note).text.clone());
        let known = blocks::note_blocks(&text).into_iter().find(|b| b.line == line).map(|b| b.id).filter(|id| !id.is_empty());
        let id = match &known {
            Some(id) => id.clone(),
            None => format!("bloc-{}", small_id()),
        };
        if known.is_none() {
            if self.draft_open(&path, cx) {
                return;
            }
            if let Err(e) = blocks::tag_block(&text, line, &id) {
                self.tell(e, true, cx);
                return;
            }
        }
        let bare = path.strip_suffix(".md").unwrap_or(&path);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("[[{bare}#^{id}]]")));
        if known.is_some() {
            self.tell("Lien du bloc copié", false, cx);
        } else {
            self.rewrite_note(&path, |t| blocks::tag_block(t, line, &id).map(|r| r.0).map_err(str::to_owned), "Bloc adressable enregistré, lien copié", window, cx);
        }
    }

    pub fn go_to_note_block(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.tools_note() else { return };
        self.projets.tools = None;
        self.open_note(note, window, cx);
        self.reach_in_note(Some(format!("^{id}")), cx);
    }

    fn open_from_tools(&mut self, id: NoteId, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.tools = None;
        self.open_note(id, window, cx);
    }

    /// Montre dans l’Atlas les notes à un et deux liens ; la Galaxie ne les distingue pas.
    fn show_two_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.tools_note() else { return };
        self.projets.tools = None;
        self.set_atlas_map(None, cx);
        if self.atlas.projection == asterelle_atlas::model::Projection::Galaxie {
            self.set_projection(asterelle_atlas::model::Projection::Reseau, cx);
        }
        self.go(View::Atlas, window, cx);
        self.galaxy.update(cx, |g, cx| g.select_note(Some(note), cx));
    }

    fn section_shelf(&self) -> Result<Vec<note_tools::Section>, String> {
        self.note_at(note_tools::SECTIONS).map_or(Ok(vec![]), |id| note_tools::sections(&self.vault.note(id).text))
    }

    /// Garde une partie de la note dans la bibliothèque.
    pub fn keep_note_section(&mut self, section: &BlockSection, window: &mut Window, cx: &mut Context<Self>) {
        let path = note_tools::SECTIONS;
        if self.draft_open(path, cx) {
            return;
        }
        const DONE: &str = "Section gardée";
        if self.note_at(path).is_some() {
            return self.rewrite_note(path, |t| note_tools::keep_section(t, &section.title, &section.body), DONE, window, cx);
        }
        match note_tools::keep_section("", &section.title, &section.body) {
            Ok(text) => self.apply_op(Op::Write { path: path.into(), text, expected: None }, None, DONE, window, cx),
            Err(e) => self.tell(e, true, cx),
        }
    }

    pub fn append_note_section(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.projets.tools.as_ref().and_then(|st| st.note.clone()) else { return };
        if self.draft_open(&path, cx) {
            return;
        }
        match self.section_shelf().map(|rows| rows.into_iter().find(|s| s.id == id)) {
            Ok(Some(section)) => self.rewrite_note(&path, |t| Ok(note_tools::append_section(t, &section)), "Section ajoutée à cette note", window, cx),
            Ok(None) => self.tell(note_tools::SECTION_GONE, true, cx),
            Err(e) => self.tell(e, true, cx),
        }
    }

    /// Cherche les doublons en arrière-plan, une fois par état du coffre.
    fn load_groups(&mut self, cx: &mut Context<Self>) {
        let vault = self.vault.clone();
        let Some(st) = self.projets.tools.as_mut() else { return };
        if st.groups.as_ref().is_some_and(|(v, _)| Arc::ptr_eq(v, &vault)) {
            return;
        }
        st.groups = Some((vault.clone(), None));
        let work = cx.background_spawn({
            let vault = vault.clone();
            async move { note_tools::duplicates(&vault) }
        });
        cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(slot) = this.projets.tools.as_mut().and_then(|st| st.groups.as_mut()).filter(|(v, _)| Arc::ptr_eq(v, &vault)) {
                    slot.1 = Some(found);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn maps_key(&self) -> String {
        format!("atlas-maps:{}", self.vault_key)
    }

    pub fn atlas_maps(&self) -> Vec<SavedMap> {
        self.kv.lock().unwrap().read(&self.maps_key()).unwrap_or_default()
    }

    fn typed_map(&self, cx: &Context<Self>) -> SavedMap {
        let Some(st) = self.projets.tools.as_ref() else { return SavedMap::default() };
        let read = |e: &Entity<TextEditor>, max: usize| e.read(cx).text().trim().chars().take(max).collect::<String>();
        SavedMap { id: String::new(), name: read(&st.name, 90), text: read(&st.text, 140), tag: read(&st.tag, 70), folder: st.folder.clone() }
    }

    /// Remplit le formulaire de carte (captures et essais).
    pub fn type_atlas_map(&mut self, map: &SavedMap, cx: &mut Context<Self>) {
        let Some(st) = self.projets.tools.as_mut() else { return };
        st.folder = map.folder.clone();
        for (e, v) in [(st.name.clone(), &map.name), (st.text.clone(), &map.text), (st.tag.clone(), &map.tag)] {
            e.update(cx, |e, cx| e.set_text(v.clone(), cx));
        }
        cx.notify();
    }

    /// « Créer la carte » : la garde puis l’ouvre.
    pub fn create_atlas_map(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut map = self.typed_map(cx);
        let mut maps = self.atlas_maps();
        if map.name.is_empty() || !self.atlas_facts().map(&map.filter()).contains(&true) {
            return self.tell(MAP_NEEDS, true, cx);
        }
        if maps.len() >= MAX_MAPS {
            return self.tell("30 cartes au plus : retire-en une d’abord.", true, cx);
        }
        map.id = format!("{}{}", small_id(), small_id());
        maps.push(map.clone());
        let key = self.maps_key();
        let kept = self.kv.lock().unwrap().write(&key, &maps);
        if let Err(e) = kept {
            return self.tell(e.to_string(), true, cx);
        }
        self.open_atlas_map(map, window, cx);
    }

    pub fn open_atlas_map(&mut self, map: SavedMap, window: &mut Window, cx: &mut Context<Self>) {
        self.projets.tools = None;
        self.atlas.filter.update(cx, |e, cx| e.set_text("", cx));
        self.set_atlas_map(Some(map), cx);
        self.go(View::Atlas, window, cx);
    }

    pub fn remove_atlas_map(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut maps = self.atlas_maps();
        maps.retain(|m| m.id != id);
        let key = self.maps_key();
        match self.kv.lock().unwrap().write(&key, &maps) {
            Ok(()) => self.notice = Some(Notice { text: "Carte retirée".into(), problem: false }),
            Err(e) => self.notice = Some(Notice { text: e.to_string().into(), problem: true }),
        }
        if self.atlas.map.as_ref().is_some_and(|m| m.id == id) {
            self.set_atlas_map(None, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_atlas_map(&mut self, map: Option<SavedMap>, cx: &mut Context<Self>) {
        self.atlas.map = map;
        self.apply_atlas_filter(cx);
    }

    /// Notes gardées par la carte ouverte.
    pub(crate) fn atlas_map_mask(&mut self) -> Option<Vec<bool>> {
        let filter = self.atlas.map.as_ref()?.filter();
        Some(self.atlas_facts().map(&filter))
    }

    pub(crate) fn render_note_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let height = f32::from(window.viewport_size().height);
        let Some((tool, note)) = self.projets.tools.as_ref().map(|st| (st.tool, st.note.clone())) else { return div().into_any_element() };
        let back = button("retour-outils", "Revenir", ButtonKind::Ghost, cx)
            .child(icon(Icon::ChevronLeft, 16., t.text_secondary))
            .flex_row_reverse()
            .ml(px(-16.))
            .on_click(cx.listener(|this, _, w, cx| this.close_note_tools(w, cx)));
        let title = note.as_deref().and_then(|p| self.note_at(p)).map(|id| self.vault.note(id).title.clone());
        let header = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::S1)
            .child(div().font_family(font::DISPLAY).text_size(px(32.)).line_height(px(38.)).text_color(t.text).child(if title.is_some() {
                "Outils de cette note"
            } else {
                "Outils des notes"
            }))
            .children(title.map(|title| div().text_size(px(14.)).line_height(px(20.)).text_color(t.text_secondary).child(title)));
        let mut tools = vec![];
        for (i, other) in Tool::ALL.into_iter().filter(|o| note.is_some() || !o.needs_note()).enumerate() {
            tools.push(
                list_row(("outil-notes", i), other.icon(), other.label(), "", other == tool, cx)
                    .aria_selected(other == tool)
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_note_tool(other, cx))),
            );
        }
        let content = match tool {
            Tool::Versions => self.versions_tool(cx),
            Tool::Blocks => self.blocks_tool(cx),
            Tool::Linked => self.linked_tool(cx),
            Tool::Sections => self.sections_tool(cx),
            Tool::Duplicates => self.duplicates_tool(cx),
            Tool::Maps => self.maps_tool(cx),
        };
        let tall = (height - TOP_BAR - DOCK_ZONE - 172.).max(240.);
        // La comparaison occupe toute la largeur ; le reste garde une ligne lisible.
        let comparing = self.projets.tools.as_ref().is_some_and(|st| st.reading.is_some());
        div()
            .id("outils-notes")
            .size_full()
            .pt(px(TOP_BAR + 16.))
            .pb(px(DOCK_ZONE))
            .px(space::S6)
            .flex()
            .flex_col()
            .gap(space::S4)
            .child(div().flex().flex_none().child(back))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .items_start()
                    .gap(space::S6)
                    .child(div().id("liste-outils-notes").role(Role::List).aria_label(tr("Outils", cx)).w(px(272.)).flex_none().flex().flex_col().gap(space::S1).children(tools))
                    .child(
                        div()
                            .id(("outil-contenu", tool as usize))
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(tall))
                            .overflow_y_scroll()
                            .child(div().when(!comparing, |d| d.max_w(px(760.))).flex().flex_col().gap(space::S4).child(content)),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn quiet(&self, text: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        div().py(space::S2).text_size(px(14.)).line_height(px(22.)).text_color(cx.theme().text_secondary).child(text.into())
    }

    fn versions_tool(&mut self, cx: &mut Context<Self>) -> Div {
        self.load_note_versions(cx);
        let t = cx.theme().clone();
        let Some(st) = self.projets.tools.as_ref() else { return div() };
        let page = div().flex().flex_col().gap(space::S3);
        let versions = st.versions.clone().unwrap_or_default();
        if let Some(rev) = &st.reading {
            let back = button("versions-retour", "Revenir à l’historique", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.read_note_version(None, cx)));
            let (Some(version), Some(note)) = (versions.iter().find(|v| v.rev == *rev), self.tools_note()) else {
                return page.child(self.quiet(VERSION_GONE, cx)).child(div().flex().child(back));
            };
            let now = self.vault.note(note).text.clone();
            let same = now == version.text;
            let side = |id: &'static str, label: String, text: &str, other: &str| {
                let known: HashSet<&str> = other.lines().map(str::trim_end).collect();
                let total = text.lines().count();
                let lines = text.lines().take(MAX_LINES).map(|l| {
                    let new = !l.trim().is_empty() && !known.contains(l.trim_end());
                    div().min_h(px(20.)).px(space::S2).rounded(px(4.)).when(new, |d| d.bg(t.raised_hover).text_color(t.text)).child(l.to_owned())
                });
                div().flex_1().min_w(px(0.)).flex().flex_col().gap(space::S2).child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(label)).child(
                    div()
                        .id(id)
                        .p(space::S3)
                        .rounded(radius::CARD)
                        .border_1()
                        .border_color(t.hairline)
                        .bg(t.card)
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(t.text_secondary)
                        .children(lines)
                        .when(total > MAX_LINES, |d| d.child(div().px(space::S2).pt(space::S2).text_color(t.text_muted).child(format!("{} lignes de plus", total - MAX_LINES)))),
                )
            };
            let old = side("version-ancienne", format!("Ancienne version, remplacée le {}", crate::partage::stamp(version.recorded)), &version.text, &now);
            let new = side("version-actuelle", "Version actuelle".into(), &now, &version.text);
            return page
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(space::S2)
                        .when(!same, |d| {
                            d.child(
                                button("version-reprendre", "Reprendre le texte enregistré", ButtonKind::Primary, cx)
                                    .on_click(cx.listener(|this, _, w, cx| this.restore_note_version(w, cx))),
                            )
                        })
                        .child(back)
                        .child(div().text_size(px(13.)).text_color(t.text_muted).child(if same {
                            "Ce texte est celui de la note"
                        } else {
                            "Le texte actuel sera conservé dans l’historique"
                        })),
                )
                .child(div().flex().items_start().gap(space::S4).child(old).child(new));
        }
        if versions.is_empty() {
            let text = if st.versions.is_none() && self.profile.is_some() { "Ouverture de l’historique…" } else { "Aucune ancienne version enregistrée pour cette note" };
            return page.child(self.quiet(text, cx));
        }
        let mut rows = vec![];
        for (i, v) in versions.iter().enumerate() {
            let words = v.text.split_whitespace().count();
            let first = v.text.lines().rev().find(|l| !l.trim().is_empty()).map(note_tools::unmark).unwrap_or_default();
            let rev = v.rev.clone();
            let title = format!("Version remplacée le {}", crate::partage::stamp(v.recorded));
            rows.push(
                self.tool_row(("version", i), title, format!("{words} mots, finit par « {} »", first.chars().take(80).collect::<String>()), vec![], cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.read_note_version(Some(&rev), cx))),
            );
        }
        page.children(rows)
    }

    /// Ligne de deux textes, avec ses actions à droite.
    pub(crate) fn tool_row(
        &self,
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        actions: Vec<Stateful<Div>>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let t = cx.theme();
        let (title, detail): (SharedString, SharedString) = (title.into(), detail.into());
        let hover = t.raised;
        let opens = actions.is_empty();
        div()
            .id(id)
            .role(Role::ListItem)
            .aria_label(title.clone())
            .px(space::S3)
            .py(space::S2)
            .flex()
            .items_center()
            .gap(space::S3)
            .rounded(radius::ROW)
            .border_1()
            .border_color(t.hairline)
            .when(opens, |d| d.tab_index(0).cursor_pointer().hover(move |s| s.bg(hover)).focus_visible(|s| s.border_color(t.accent)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(14.)).line_height(px(20.)).text_color(t.text).child(title))
                    .when(!detail.is_empty(), |d| d.child(div().truncate().text_size(px(13.)).line_height(px(20.)).text_color(t.text_muted).child(detail))),
            )
            .children(actions)
    }

    fn blocks_tool(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(note) = self.tools_note() else { return div() };
        let blocks = blocks::note_blocks(&self.vault.note(note).text);
        let total = blocks.len();
        let mut rows = vec![];
        for (i, b) in blocks.into_iter().take(MAX_BLOCKS).enumerate() {
            let line = b.line;
            let mut actions = vec![];
            if b.id.is_empty() {
                actions.push(
                    button(("bloc-creer", i), "Créer un lien vers ce bloc", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.link_note_block(line, w, cx))),
                );
            } else {
                let id = b.id.clone();
                actions.push(button(("bloc-aller", i), "Aller au bloc", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, w, cx| this.go_to_note_block(&id, w, cx))));
                actions.push(
                    button(("bloc-copier", i), "Copier le lien", ButtonKind::Secondary, cx)
                        .aria_label(tr("Copier le lien du bloc", cx))
                        .on_click(cx.listener(move |this, _, w, cx| this.link_note_block(line, w, cx))),
                );
            }
            let text: String = note_tools::unmark(&b.text).chars().take(160).collect();
            rows.push(self.tool_row(("bloc", i), text, if b.id.is_empty() { String::new() } else { format!("^{}", b.id) }, actions, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(self.quiet(if total == 0 { "Cette note n’a pas encore de texte" } else { "Colle le lien d’un bloc dans une autre note pour y revenir d’un clic" }, cx))
            .children(rows)
            .when(total > MAX_BLOCKS, |d| d.child(self.quiet(format!("Les {MAX_BLOCKS} premiers blocs sur {total}"), cx)))
    }

    fn linked_tool(&mut self, cx: &mut Context<Self>) -> Div {
        let (Some(note), Some(st)) = (self.tools_note(), self.projets.tools.as_ref()) else { return div() };
        let search = st.search.clone();
        let found = note_tools::search_linked(&self.vault, note, search.read(cx).text());
        let mut rows = vec![];
        for (i, (id, line)) in found.into_iter().enumerate() {
            let title = self.vault.note(id).title.clone();
            rows.push(self.tool_row(("note-liee", i), title, line, vec![], cx).on_click(cx.listener(move |this, _, w, cx| this.open_from_tools(id, w, cx))));
        }
        let none = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .child(field("Texte à retrouver", search, cx).pb(space::S2))
            .children(rows)
            .when(none, |d| d.child(self.quiet("Aucun résultat dans les notes liées", cx)))
            .child(
                div()
                    .flex()
                    .pt(space::S2)
                    .child(button("deux-liens", "Voir les voisins à deux liens", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, w, cx| this.show_two_links(w, cx)))),
            )
    }

    pub(crate) fn tool_heading(&self, text: &'static str, cx: &Context<Self>) -> Div {
        div().pt(space::S2).text_size(px(14.)).line_height(px(20.)).font_weight(FontWeight::MEDIUM).text_color(cx.theme().text).child(text)
    }

    fn sections_tool(&mut self, cx: &mut Context<Self>) -> Div {
        let shelf = self.section_shelf();
        let mine = self.tools_note().map(|id| blocks::block_sections(&self.vault.note(id).text)).unwrap_or_default();
        let has_note = self.tools_note().is_some();
        let excerpt = |body: &str| body.lines().map(note_tools::unmark).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect::<String>();
        let mut kept = vec![];
        for (i, s) in mine.into_iter().enumerate() {
            let (title, detail) = (s.title.clone(), excerpt(&s.body));
            let keep = button(("section-garder", i), "Garder", ButtonKind::Secondary, cx)
                .aria_label(format!("Garder {title}"))
                .on_click(cx.listener(move |this, _, w, cx| this.keep_note_section(&s, w, cx)));
            kept.push(self.tool_row(("section-note", i), title, detail, vec![keep], cx));
        }
        let problem = shelf.as_ref().err().cloned();
        let mut ready = vec![];
        for (i, s) in shelf.unwrap_or_default().into_iter().enumerate() {
            let mut actions = vec![];
            if has_note {
                let id = s.id.clone();
                actions.push(
                    button(("section-ajouter", i), "Ajouter", ButtonKind::Secondary, cx)
                        .aria_label(format!("Ajouter {} à la note", s.title))
                        .on_click(cx.listener(move |this, _, w, cx| this.append_note_section(&id, w, cx))),
                );
            }
            // Sans note ouverte, la ligne se lit mais ne s’ouvre pas.
            let row = self.tool_row(("section", i), s.title.clone(), excerpt(&s.body), actions, cx);
            ready.push(if has_note { row } else { row.cursor_default() });
        }
        let empty = ready.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(space::S2)
            .when(!kept.is_empty(), |d| d.child(self.tool_heading("Sections de cette note", cx)).children(kept).pb(space::S2))
            .child(self.tool_heading("Sections disponibles", cx))
            .children(ready)
            .when(empty, |d| {
                d.child(match problem {
                    Some(e) => self.quiet(e, cx),
                    None => self.quiet("Garde ici une partie de note que tu réécris souvent, puis ajoute-la à une autre", cx),
                })
            })
    }

    fn duplicates_tool(&mut self, cx: &mut Context<Self>) -> Div {
        self.load_groups(cx);
        let groups = self.projets.tools.as_ref().and_then(|st| st.groups.as_ref()).and_then(|(_, g)| g.clone());
        let page = div().flex().flex_col().gap(space::S4);
        let Some(groups) = groups else { return page.child(self.quiet("Recherche en cours", cx)) };
        if groups.is_empty() {
            return page.child(self.quiet("Aucun groupe de doublons trouvé", cx));
        }
        let mut cards = vec![];
        for (i, g) in groups.iter().enumerate() {
            let mut rows = vec![];
            for (j, &id) in g.notes.iter().enumerate() {
                let n = self.vault.note(id);
                let folder = folder_of(&n.path);
                let detail = if folder.is_empty() { "À la racine".to_owned() } else { folder.to_owned() };
                rows.push(
                    self.tool_row(SharedString::from(format!("doublon-{i}-{j}")), n.title.clone(), detail, vec![], cx)
                        .on_click(cx.listener(move |this, _, w, cx| this.open_from_tools(id, w, cx))),
                );
            }
            cards.push(div().flex().flex_col().gap(space::S2).child(self.tool_heading(g.kind.label(), cx)).children(rows));
        }
        page.children(cards)
    }

    fn maps_tool(&mut self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme().clone();
        let typed = self.typed_map(cx);
        let count = self.atlas_facts().map(&typed.filter()).iter().filter(|k| **k).count();
        let Some(st) = self.projets.tools.as_ref() else { return div() };
        let (name, text, tag) = (st.name.clone(), st.text.clone(), st.tag.clone());
        let mut folders: Vec<&str> = self.vault.notes().iter().map(|n| folder_of(&n.path)).filter(|f| !f.is_empty()).collect();
        folders.sort_unstable();
        folders.dedup();
        let mut choices = vec![];
        for (i, folder) in std::iter::once("").chain(folders).enumerate() {
            let chosen = typed.folder == folder;
            let value = folder.to_owned();
            choices.push(
                button(
                    ("carte-dossier", i),
                    if folder.is_empty() { "Tous les dossiers".to_owned() } else { value.clone() },
                    if chosen { ButtonKind::Secondary } else { ButtonKind::Ghost },
                    cx,
                )
                .aria_selected(chosen)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(st) = this.projets.tools.as_mut() {
                        st.folder = value.clone();
                        cx.notify();
                    }
                })),
            );
        }
        let mut saved = vec![];
        for (i, map) in self.atlas_maps().into_iter().enumerate() {
            let parts: Vec<String> = [(&map.text, ""), (&map.tag, "#"), (&map.folder, "")]
                .iter()
                .filter(|(v, _)| !v.is_empty())
                .map(|(v, mark)| format!("{mark}{}", v.trim_start_matches('#')))
                .collect();
            let (id, title, open) = (map.id.clone(), map.name.clone(), map.clone());
            let actions = vec![
                button(("carte-ouvrir", i), "Ouvrir", ButtonKind::Secondary, cx)
                    .aria_label(format!("Ouvrir {title}"))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_atlas_map(open.clone(), w, cx))),
                icon_button(("carte-retirer", i), Icon::Trash, "Retirer la carte", cx).on_click(cx.listener(move |this, _, _, cx| this.remove_atlas_map(&id, cx))),
            ];
            saved.push(self.tool_row(("carte", i), title, parts.join(", "), actions, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(space::S4)
            .when(!saved.is_empty(), |d| d.child(div().flex().flex_col().gap(space::S2).children(saved)))
            .child(field("Nom de la carte", name, cx))
            .child(div().flex().gap(space::S3).child(div().flex_1().min_w(px(0.)).child(field("Mots à chercher", text, cx))).child(div().w(px(240.)).flex_none().child(field(
                "Étiquette",
                tag,
                cx,
            ))))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Dossier", cx)))
                    .child(div().id("carte-dossiers").max_h(px(120.)).overflow_y_scroll().flex().flex_wrap().gap(space::S1).children(choices)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .child(button("carte-creer", "Créer la carte", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, w, cx| this.create_atlas_map(w, cx))))
                    .child(div().text_size(px(13.)).text_color(t.text_muted).child(match count {
                        0 => "Aucune note dans la carte".to_owned(),
                        1 => "1 note dans la carte".to_owned(),
                        n => format!("{n} notes dans la carte"),
                    })),
            )
    }
}
