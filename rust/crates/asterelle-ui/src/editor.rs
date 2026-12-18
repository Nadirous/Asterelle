//! Éditeur de note multiligne.
//!
//! - Saisie système complète par `EntityInputHandler` : accents, touches mortes, IME
//!   (texte en composition souligné, puis validé), palette de caractères.
//! - Sélection à la souris et au clavier, par graphèmes (jamais au milieu d’un « é » décomposé).
//! - Les lignes de titre Markdown sont plus grandes pendant l’édition ; le texte reste brut.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle,
    Focusable, FontWeight, GlobalElementId, Hsla, InteractiveElement, IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, Style, Styled, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, WrappedLine,
    actions, div, fill, point, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme::{ActiveTheme, font};

actions!(
    editeur,
    [
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectAll,
        Home,
        End,
        Newline,
        Copy,
        Cut,
        Paste,
        CharacterPalette
    ]
);

const CONTEXT: &str = "Editeur";

/// Raccourcis de l’éditeur (contexte « Editeur »).
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some(CONTEXT)),
        KeyBinding::new("delete", Delete, Some(CONTEXT)),
        KeyBinding::new("left", Left, Some(CONTEXT)),
        KeyBinding::new("right", Right, Some(CONTEXT)),
        KeyBinding::new("up", Up, Some(CONTEXT)),
        KeyBinding::new("down", Down, Some(CONTEXT)),
        KeyBinding::new("shift-left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("shift-up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("ctrl-a", SelectAll, Some(CONTEXT)),
        KeyBinding::new("home", Home, Some(CONTEXT)),
        KeyBinding::new("end", End, Some(CONTEXT)),
        KeyBinding::new("enter", Newline, Some(CONTEXT)),
        KeyBinding::new("ctrl-c", Copy, Some(CONTEXT)),
        KeyBinding::new("ctrl-x", Cut, Some(CONTEXT)),
        KeyBinding::new("ctrl-v", Paste, Some(CONTEXT)),
        KeyBinding::new("ctrl-cmd-space", CharacterPalette, Some(CONTEXT)),
    ]);
}

/// Le contenu a changé (saisie, collage, suppression).
pub struct Changed;

pub struct TextEditor {
    focus_handle: FocusHandle,
    content: String,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    layout: Vec<LaidLine>,
    origin: Point<Pixels>,
    selecting: bool,
    goal_x: Option<Pixels>,
    /// Nombre de modifications depuis l’ouverture.
    pub revision: u64,
    /// Une seule ligne (champ de recherche, demande) : Entrée n’insère rien.
    single_line: bool,
    placeholder: SharedString,
    /// Champ secret (phrase de sauvegarde) : texte masqué, copie refusée.
    secret: bool,
    /// Code source : police à chasse fixe, sans titres Markdown.
    code: bool,
}

struct LaidLine {
    start: usize,
    top: Pixels,
    line_height: Pixels,
    height: Pixels,
    wrapped: WrappedLine,
}

impl EventEmitter<Changed> for TextEditor {}

impl TextEditor {
    pub fn new(text: impl Into<String>, cx: &mut Context<Self>) -> Self {
        let content: String = text.into();
        let end = content.len();
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            content,
            selected: end..end,
            reversed: false,
            marked: None,
            layout: Vec::new(),
            origin: Point::default(),
            selecting: false,
            goal_x: None,
            revision: 0,
            single_line: false,
            placeholder: SharedString::default(),
            secret: false,
            code: false,
        }
    }

    /// Champ d’une ligne avec texte d’aide.
    pub fn single_line(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.single_line = true;
        self.placeholder = placeholder.into();
        self
    }

    /// Texte d’aide d’un champ de plusieurs lignes.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Code source (Luau, scripts) : JetBrains Mono, lignes toutes égales.
    pub fn code(mut self) -> Self {
        self.code = true;
        self
    }

    /// Masque le texte à l’écran et refuse la copie.
    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    fn mode(&self) -> Mode {
        if self.single_line {
            Mode::Single
        } else if self.code {
            Mode::Code
        } else {
            Mode::Prose
        }
    }

    /// Texte affiché : chaque caractère masqué garde sa longueur en octets,
    /// pour que positions et sélections restent valables.
    fn shown(&self) -> std::borrow::Cow<'_, str> {
        if !self.secret {
            return std::borrow::Cow::Borrowed(&self.content);
        }
        std::borrow::Cow::Owned(
            self.content
                .chars()
                .map(|c| match c.len_utf8() {
                    1 => '*',
                    2 => '·',
                    3 => '∗',
                    _ => '𐄁',
                })
                .collect(),
        )
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn selection(&self) -> Range<usize> {
        self.selected.clone()
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.content = text.into();
        let end = self.content.len();
        self.selected = end..end;
        self.marked = None;
        self.revision += 1;
        cx.emit(Changed);
        cx.notify();
    }

    fn cursor(&self) -> usize {
        if self.reversed { self.selected.start } else { self.selected.end }
    }

    fn prev_boundary(&self, offset: usize) -> usize {
        self.content.grapheme_indices(true).rev().find_map(|(i, _)| (i < offset).then_some(i)).unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content.grapheme_indices(true).find_map(|(i, _)| (i > offset).then_some(i)).unwrap_or(self.content.len())
    }

    fn move_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = offset
        } else {
            self.selected.end = offset
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn left(&mut self, _: &Left, w: &mut Window, cx: &mut Context<Self>) {
        self.goal_x = None;
        let to = if self.selected.is_empty() { self.prev_boundary(self.cursor()) } else { self.selected.start };
        self.move_to(to, w, cx);
    }
    fn right(&mut self, _: &Right, w: &mut Window, cx: &mut Context<Self>) {
        self.goal_x = None;
        let to = if self.selected.is_empty() { self.next_boundary(self.cursor()) } else { self.selected.end };
        self.move_to(to, w, cx);
    }
    fn select_left(&mut self, _: &SelectLeft, w: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.prev_boundary(self.cursor()), w, cx);
    }
    fn select_right(&mut self, _: &SelectRight, w: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor()), w, cx);
    }
    fn vertical(&mut self, delta: f32) -> Option<usize> {
        let pos = self.position_for(self.cursor())?;
        let x = *self.goal_x.get_or_insert(pos.x);
        let line = self.line_at_offset(self.cursor())?;
        let lh = self.layout[line].line_height;
        Some(self.offset_for(point(x, pos.y + lh * delta + lh / 2.)))
    }
    fn up(&mut self, _: &Up, w: &mut Window, cx: &mut Context<Self>) {
        if self.single_line {
            cx.propagate();
            return;
        }
        if let Some(o) = self.vertical(-1.) {
            self.move_to(o, w, cx)
        }
    }
    fn down(&mut self, _: &Down, w: &mut Window, cx: &mut Context<Self>) {
        if self.single_line {
            cx.propagate();
            return;
        }
        if let Some(o) = self.vertical(1.) {
            self.move_to(o, w, cx)
        }
    }
    fn select_up(&mut self, _: &SelectUp, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(o) = self.vertical(-1.) {
            self.select_to(o, w, cx)
        }
    }
    fn select_down(&mut self, _: &SelectDown, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(o) = self.vertical(1.) {
            self.select_to(o, w, cx)
        }
    }
    fn select_all(&mut self, _: &SelectAll, w: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, w, cx);
        self.select_to(self.content.len(), w, cx);
    }
    fn home(&mut self, _: &Home, w: &mut Window, cx: &mut Context<Self>) {
        let start = self.content[..self.cursor()].rfind('\n').map_or(0, |i| i + 1);
        self.move_to(start, w, cx);
    }
    fn end(&mut self, _: &End, w: &mut Window, cx: &mut Context<Self>) {
        let c = self.cursor();
        let end = self.content[c..].find('\n').map_or(self.content.len(), |i| c + i);
        self.move_to(end, w, cx);
    }
    fn backspace(&mut self, _: &Backspace, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            let prev = self.prev_boundary(self.cursor());
            self.select_to(prev, w, cx);
        }
        self.replace_text_in_range(None, "", w, cx);
    }
    fn delete(&mut self, _: &Delete, w: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            let next = self.next_boundary(self.cursor());
            self.select_to(next, w, cx);
        }
        self.replace_text_in_range(None, "", w, cx);
    }
    fn newline(&mut self, _: &Newline, w: &mut Window, cx: &mut Context<Self>) {
        if self.single_line {
            cx.propagate();
            return;
        }
        self.replace_text_in_range(None, "\n", w, cx);
    }
    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if self.secret {
            return;
        }
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_owned()));
        }
    }
    fn cut(&mut self, _: &Cut, w: &mut Window, cx: &mut Context<Self>) {
        if self.secret {
            return;
        }
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected.clone()].to_owned()));
            self.replace_text_in_range(None, "", w, cx);
        }
    }
    fn paste(&mut self, _: &Paste, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
            let text = if self.single_line { text.replace(['\r', '\n'], " ") } else { text.replace("\r\n", "\n") };
            self.replace_text_in_range(None, &text, w, cx);
        }
    }
    fn character_palette(&mut self, _: &CharacterPalette, w: &mut Window, _: &mut Context<Self>) {
        w.show_character_palette();
    }

    fn on_mouse_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.selecting = true;
        self.goal_x = None;
        let o = self.offset_for(e.position - self.origin);
        if e.modifiers.shift { self.select_to(o, w, cx) } else { self.move_to(o, w, cx) }
    }
    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }
    fn on_mouse_move(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            let o = self.offset_for(e.position - self.origin);
            self.select_to(o, w, cx);
        }
    }

    // --- Géométrie (coordonnées locales à l’éditeur) ---

    fn line_at_offset(&self, offset: usize) -> Option<usize> {
        if self.layout.is_empty() {
            return None;
        }
        Some(self.layout.iter().rposition(|l| l.start <= offset).unwrap_or(0))
    }

    /// Position locale (haut de rangée) d’un indice d’octet.
    pub fn position_for(&self, offset: usize) -> Option<Point<Pixels>> {
        let l = &self.layout[self.line_at_offset(offset)?];
        let p = l.wrapped.position_for_index(offset - l.start, l.line_height)?;
        Some(point(p.x, p.y + l.top))
    }

    /// Indice d’octet le plus proche d’une position locale.
    pub fn offset_for(&self, p: Point<Pixels>) -> usize {
        let Some(first) = self.layout.first() else { return 0 };
        if p.y < first.top {
            return 0;
        }
        let line = self.layout.iter().rposition(|l| l.top <= p.y).unwrap_or(0);
        let l = &self.layout[line];
        let local = point(p.x.max(px(0.)), (p.y - l.top).min(l.height - px(1.)));
        let i = match l.wrapped.closest_index_for_position(local, l.line_height) {
            Ok(i) | Err(i) => i,
        };
        (l.start + i).min(self.content.len())
    }

    fn utf16_to_utf8(&self, offset: usize) -> usize {
        let (mut u8o, mut u16o) = (0, 0);
        for ch in self.content.chars() {
            if u16o >= offset {
                break;
            }
            u16o += ch.len_utf16();
            u8o += ch.len_utf8();
        }
        u8o
    }
    fn utf8_to_utf16(&self, offset: usize) -> usize {
        self.content[..offset.min(self.content.len())].encode_utf16().count()
    }
    fn range_from_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.utf16_to_utf8(r.start)..self.utf16_to_utf8(r.end)
    }
    fn range_to_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.utf8_to_utf16(r.start)..self.utf8_to_utf16(r.end)
    }
}

impl EntityInputHandler for TextEditor {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let r = self.range_from_utf16(&r);
        actual.replace(self.range_to_utf16(&r));
        Some(self.shown()[r].to_owned())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range_to_utf16(&self.selected), reversed: self.reversed })
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        self.selected = self.range_from_utf16(&r);
        self.reversed = false;
        w.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.range_to_utf16(r))
    }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        w.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, text: &str, w: &mut Window, cx: &mut Context<Self>) {
        let r = r.as_ref().map(|r| self.range_from_utf16(r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        let text = if self.single_line { text.replace('\n', " ") } else { text.to_owned() };
        self.content.replace_range(r.clone(), &text);
        let end = r.start + text.len();
        self.selected = end..end;
        self.reversed = false;
        self.marked = None;
        self.goal_x = None;
        self.revision += 1;
        w.notify_text_input_changed(&self.focus_handle);
        cx.emit(Changed);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, text: &str, new_sel: Option<Range<usize>>, w: &mut Window, cx: &mut Context<Self>) {
        let r = r.as_ref().map(|r| self.range_from_utf16(r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        self.content.replace_range(r.clone(), text);
        self.marked = (!text.is_empty()).then(|| r.start..r.start + text.len());
        let start16 = self.utf8_to_utf16(r.start);
        let len16 = text.encode_utf16().count();
        self.selected = new_sel
            .map(|s| self.range_from_utf16(&(start16 + s.start.min(len16)..start16 + s.end.min(len16))))
            .unwrap_or(r.start + text.len()..r.start + text.len());
        self.reversed = false;
        w.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }
    fn bounds_for_range(&mut self, r: Range<usize>, _bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let r = self.range_from_utf16(&r);
        let a = self.position_for(r.start)?;
        let b = self.position_for(r.end)?;
        let lh = self.layout[self.line_at_offset(r.start)?].line_height;
        Some(Bounds::from_corners(self.origin + a, self.origin + point(b.x.max(a.x + px(1.)), a.y + lh)))
    }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.utf8_to_utf16(self.offset_for(p - self.origin)))
    }
}

impl Focusable for TextEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::character_palette))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .child(EditorElement { editor: cx.entity() })
    }
}

/// Style typographique d’une ligne selon son préfixe Markdown.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Prose,
    Single,
    Code,
}

fn line_style(line: &str, mode: Mode) -> (Pixels, Pixels, FontWeight) {
    match mode {
        Mode::Single => return (px(15.), px(22.), FontWeight::NORMAL),
        Mode::Code => return (px(14.), px(22.), FontWeight::NORMAL),
        Mode::Prose => {}
    }
    if line.starts_with("# ") {
        (px(24.), px(34.), FontWeight::SEMIBOLD)
    } else if line.starts_with("## ") {
        (px(19.), px(28.), FontWeight::SEMIBOLD)
    } else if line.starts_with("### ") {
        (px(16.), px(26.), FontWeight::SEMIBOLD)
    } else {
        (px(15.), px(24.), FontWeight::NORMAL)
    }
}

struct Colors {
    text: Hsla,
    muted: Hsla,
}

fn lay_out(
    content: &str,
    marked: Option<&Range<usize>>,
    placeholder: &str,
    mode: Mode,
    width: Pixels,
    colors: &Colors,
    window: &mut Window,
) -> (Vec<LaidLine>, Pixels) {
    let mut lines = Vec::new();
    let mut top = px(0.);
    let mut start = 0;
    let show_placeholder = content.is_empty() && !placeholder.is_empty();
    let source = if show_placeholder { placeholder } else { content };
    for line in source.split('\n') {
        let (size, lh, weight) = line_style(line, mode);
        let mut font = window.text_style().font();
        font.family = if mode == Mode::Code { font::MONO } else { font::UI }.into();
        font.weight = weight;
        let color = if show_placeholder { colors.muted } else { colors.text };
        let run = |len: usize, underline: bool| TextRun {
            len,
            font: font.clone(),
            color,
            background_color: None,
            underline: underline.then_some(UnderlineStyle { color: Some(color), thickness: px(1.), wavy: false }),
            strikethrough: None,
        };
        let end = start + line.len();
        let mut runs = Vec::new();
        match marked.filter(|m| !show_placeholder && m.start < end.max(start + 1) && m.end > start) {
            Some(m) => {
                let (a, b) = (m.start.clamp(start, end) - start, m.end.clamp(start, end) - start);
                for (len, u) in [(a, false), (b - a, true), (line.len() - b, false)] {
                    if len > 0 {
                        runs.push(run(len, u));
                    }
                }
            }
            None => runs.push(run(line.len(), false)),
        }
        let shaped = window
            .text_system()
            .shape_text(SharedString::from(line.to_owned()), size, &runs, Some(width), None)
            .ok()
            .and_then(|mut v| (!v.is_empty()).then(|| v.remove(0)));
        if let Some(wrapped) = shaped {
            let height = wrapped.size(lh).height.max(lh);
            lines.push(LaidLine { start, top, line_height: lh, height, wrapped });
            top += height;
        }
        start = end + 1;
    }
    (lines, top)
}

struct EditorElement {
    editor: Entity<TextEditor>,
}

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let ed = self.editor.read(cx);
        let content = ed.shown().into_owned();
        let marked = ed.marked.clone();
        let placeholder = ed.placeholder.clone();
        let mode = ed.mode();
        let t = cx.theme();
        let colors = Colors { text: t.text, muted: t.text_muted };
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let id = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.unwrap_or(match available.width {
                gpui::AvailableSpace::Definite(w) => w,
                _ => px(600.),
            });
            let (_, h) = lay_out(&content, marked.as_ref(), &placeholder, mode, width, &colors, window);
            size(width, h.max(px(22.)))
        });
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let t = cx.theme();
        let colors = Colors { text: t.text, muted: t.text_muted };
        self.editor.update(cx, |ed, _| {
            let shown = ed.shown().into_owned();
            let (lines, _) = lay_out(&shown, ed.marked.as_ref(), &ed.placeholder, ed.mode(), bounds.size.width, &colors, window);
            ed.layout = lines;
            ed.origin = bounds.origin;
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.editor.read(cx).focus_handle.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.editor.clone()), cx);
        let (selection_color, caret) = {
            let t = cx.theme();
            (t.selection, t.accent)
        };
        let (layout, sel, cursor_pos, cursor_lh) = self.editor.update(cx, |ed, _| {
            let cursor = ed.cursor();
            let pos = ed.position_for(cursor);
            let lh = ed.line_at_offset(cursor).map(|i| ed.layout[i].line_height);
            (std::mem::take(&mut ed.layout), ed.selected.clone(), pos, lh)
        });
        let o = bounds.origin;
        // Sélection, rangée par rangée.
        if !sel.is_empty() {
            for l in &layout {
                let line_end = l.start + l.wrapped.len();
                if sel.end < l.start || sel.start > line_end {
                    continue;
                }
                let a = sel.start.max(l.start) - l.start;
                let b = sel.end.min(line_end) - l.start;
                let (Some(pa), Some(pb)) = (l.wrapped.position_for_index(a, l.line_height), l.wrapped.position_for_index(b, l.line_height)) else { continue };
                let full = l.wrapped.size(l.line_height).width.max(px(4.));
                let mut y = pa.y;
                while y <= pb.y {
                    let x0 = if y == pa.y { pa.x } else { px(0.) };
                    let x1 = if y == pb.y { pb.x.max(x0 + px(4.)) } else { full };
                    window.paint_quad(fill(Bounds::from_corners(o + point(x0, l.top + y), o + point(x1, l.top + y + l.line_height)), selection_color));
                    y += l.line_height;
                }
            }
        }
        for l in &layout {
            let _ = l.wrapped.paint(o + point(px(0.), l.top), l.line_height, TextAlign::Left, None, window, cx);
        }
        if focus.is_focused(window)
            && sel.is_empty()
            && let (Some(p), Some(lh)) = (cursor_pos, cursor_lh)
        {
            window.paint_quad(fill(Bounds::new(o + point(p.x, p.y + px(3.)), size(px(2.), lh - px(6.))), caret));
        }
        self.editor.update(cx, |ed, _| ed.layout = layout);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    fn themed(cx: &mut TestAppContext) -> &mut TestAppContext {
        cx.update(|cx| cx.set_global(crate::Theme::nuit()));
        cx
    }

    #[gpui::test]
    fn secret_fields_hide_the_text_and_refuse_copy(cx: &mut TestAppContext) {
        let (editor, cx) = themed(cx).add_window_view(|_, cx| TextEditor::new("", cx).single_line("Phrase").secret());
        editor.update_in(cx, |e, w, cx| {
            e.replace_text_in_range(None, "été 日本 ok", w, cx);
            assert_eq!(e.text(), "été 日本 ok", "le texte réel est gardé");
            let shown = e.shown().into_owned();
            assert_eq!(shown.len(), e.text().len(), "mêmes positions en octets");
            assert!(!shown.contains('é') && !shown.contains('o'), "{shown}");
            e.selected = 0..e.text().len();
            e.copy(&Copy, w, cx);
        });
        assert!(cx.read_from_clipboard().is_none(), "rien n’est copié");
    }

    #[gpui::test]
    fn ime_composition_is_marked_then_committed(cx: &mut TestAppContext) {
        let (editor, cx) = themed(cx).add_window_view(|_, cx| TextEditor::new("Lumi", cx));
        editor.update_in(cx, |e, w, cx| {
            // Touche morte « ` » : le texte en composition est marqué, pas encore validé.
            e.replace_and_mark_text_in_range(None, "`", None, w, cx);
            assert_eq!(e.text(), "Lumi`");
            assert_eq!(e.marked(), Some(4..5));
            // La lettre suivante remplace la composition.
            e.replace_text_in_range(None, "è", w, cx);
            e.replace_text_in_range(None, "re", w, cx);
            assert_eq!(e.text(), "Lumière");
            assert_eq!(e.marked(), None);
            assert_eq!(e.selection(), 8..8);
        });
    }

    #[gpui::test]
    fn caret_moves_by_grapheme_over_decomposed_accents(cx: &mut TestAppContext) {
        // « é » décomposé : e + accent combinant (3 octets) puis « t ».
        let (editor, cx) = themed(cx).add_window_view(|_, cx| TextEditor::new("e\u{301}t", cx));
        editor.update_in(cx, |e, w, cx| {
            e.left(&Left, w, cx);
            assert_eq!(e.selection(), 3..3);
            e.left(&Left, w, cx);
            assert_eq!(e.selection(), 0..0, "jamais entre la lettre et son accent");
            e.right(&Right, w, cx);
            e.backspace(&Backspace, w, cx);
            assert_eq!(e.text(), "t");
        });
    }

    #[gpui::test]
    fn shift_selection_then_typing_replaces_it(cx: &mut TestAppContext) {
        let (editor, cx) = themed(cx).add_window_view(|_, cx| TextEditor::new("abc", cx));
        editor.update_in(cx, |e, w, cx| {
            e.select_left(&SelectLeft, w, cx);
            e.select_left(&SelectLeft, w, cx);
            assert_eq!(e.selection(), 1..3);
            e.replace_text_in_range(None, "Z", w, cx);
            assert_eq!(e.text(), "aZ");
            e.select_all(&SelectAll, w, cx);
            assert_eq!(e.selection(), 0..2);
        });
    }

    #[gpui::test]
    fn input_ranges_are_reported_in_utf16(cx: &mut TestAppContext) {
        let (editor, cx) = themed(cx).add_window_view(|_, cx| TextEditor::new("😀é", cx));
        editor.update_in(cx, |e, w, cx| {
            assert_eq!(e.text_length_utf16(w, cx), Some(3));
            let sel = e.selected_text_range(false, w, cx).map(|s| s.range);
            assert_eq!(sel, Some(3..3));
            let mut actual = None;
            assert_eq!(e.text_for_range(2..3, &mut actual, w, cx).as_deref(), Some("é"));
        });
    }

    #[gpui::test]
    fn single_line_field_turns_pasted_newlines_into_spaces(cx: &mut TestAppContext) {
        let (editor, cx) = themed(cx).add_window_view(|_, cx| TextEditor::new("", cx).single_line("Rechercher"));
        editor.update_in(cx, |e, w, cx| {
            e.replace_text_in_range(None, "deux\nmots", w, cx);
            assert_eq!(e.text(), "deux mots");
        });
    }
}
