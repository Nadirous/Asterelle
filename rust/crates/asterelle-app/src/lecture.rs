//! Outils de lecture d’une note, comme la 0.8.2 : sans distractions, sections, ligne-guide
//! mobile et lecture répartie en créneaux.

use std::cell::RefCell;
use std::rc::Rc;

use asterelle_ui::langue::tr;
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, icon, icon_button, meta};
use asterelle_ui::markdown::{self, Anchor, LinkHandler, Section, Target};
use asterelle_ui::theme::{ActiveTheme, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Bounds, Context, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, canvas, div,
    point, px, relative,
};
use serde_json::json;

use crate::voix::{self, Source, Voice};
use crate::{Shell, View};

/// Rythme et durée retenus (`reading-pace`).
pub const PACE_KEY: &str = "reading-pace";

pub struct LectureState {
    /// « Lire sans distractions ».
    pub focus: bool,
    /// Section montrée quand la lecture va section par section.
    pub page: usize,
    /// Position de la ligne-guide, de 0 à 94 % de la hauteur visible.
    pub line: f32,
    pub guide: bool,
    pub overview: bool,
    pub planning: bool,
    pub rate: usize,
    pub minutes: usize,
    note: String,
    pub(crate) scroll: ScrollHandle,
    /// Bloc ou titre visé par le lien suivi, et défilement encore à faire jusqu’à lui.
    mark: Option<String>,
    reach: bool,
    /// Commandes de lecture à voix haute montrées, et phrases lues : section, rang du bloc dans
    /// la section et dans la note.
    pub listening: bool,
    lines: Vec<(usize, usize, usize)>,
    pub(crate) spoken: Option<(usize, usize, usize)>,
    follow: bool,
    places: Rc<RefCell<Vec<Bounds<Pixels>>>>,
}

impl LectureState {
    pub fn new(pace: Option<serde_json::Value>) -> Self {
        let read = |k: &str, default: u64, min: u64, max: u64| pace.as_ref().and_then(|p| p[k].as_u64()).filter(|n| (min..=max).contains(n)).unwrap_or(default) as usize;
        Self {
            focus: false,
            page: 0,
            line: 45.,
            guide: true,
            overview: false,
            planning: false,
            rate: read("rate", 190, 80, 550),
            minutes: read("minutes", 10, 1, 120),
            note: String::new(),
            scroll: ScrollHandle::new(),
            mark: None,
            reach: false,
            listening: false,
            lines: Vec::new(),
            spoken: None,
            follow: false,
            places: Rc::default(),
        }
    }
}

/// Un créneau : section où il commence, premier mot dans la section, mots et minutes.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub section: usize,
    pub word: usize,
    pub count: usize,
    pub minutes: usize,
}

/// `O5` : mots d’un texte (lettres et chiffres, apostrophes comprises).
pub fn words(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let (mut i, mut n) = (0, 0);
    while i < chars.len() {
        if !chars[i].is_alphanumeric() {
            i += 1;
            continue;
        }
        n += 1;
        while i < chars.len() && (chars[i].is_alphanumeric() || matches!(chars[i], '\'' | '’') && chars.get(i + 1).is_some_and(|c| c.is_alphabetic())) {
            i += 1;
        }
    }
    n
}

/// `k5` : répartit la lecture en créneaux de `minutes` à `rate` mots par minute.
pub fn plan(counts: &[usize], rate: usize, minutes: usize) -> Result<Vec<Slot>, &'static str> {
    if !(80..=550).contains(&rate) || !(1..=120).contains(&minutes) {
        return Err("Choisis un rythme de 80 à 550 mots par minute et un créneau de 1 à 120 minutes.");
    }
    let total: usize = counts.iter().sum();
    let step = rate * minutes;
    let (mut out, mut section, mut before, mut at) = (Vec::new(), 0, 0, 0);
    while at < total {
        while section + 1 < counts.len() && at >= before + counts[section] {
            before += counts[section];
            section += 1;
        }
        let end = (at + step).min(total);
        out.push(Slot { section, word: at - before, count: end - at, minutes: (end - at).div_ceil(rate) });
        if out.len() >= 240 {
            return Err("Augmente le créneau de lecture pour répartir le document.");
        }
        at += step;
    }
    Ok(out)
}

/// Extrait d’une section : cent caractères au plus.
fn excerpt(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 100 { flat } else { format!("{}…", flat.chars().take(97).collect::<String>().trim_end()) }
}

impl Shell {
    /// La note se lit seule à l’écran : ni barre du haut, ni dock, ni liste.
    pub fn reading_alone(&self) -> bool {
        self.lecture.focus && self.view == View::Notes && self.editor.is_none()
    }

    pub fn set_reading_alone(&mut self, on: bool, cx: &mut Context<Self>) {
        self.lecture.focus = on;
        self.more_open = false;
        cx.notify();
    }

    pub fn plan_reading(&mut self, on: bool, cx: &mut Context<Self>) {
        self.lecture.planning = on;
        self.more_open = false;
        cx.notify();
    }

    /// Montre ou range les commandes de lecture à voix haute.
    pub fn listen(&mut self, on: bool, cx: &mut Context<Self>) {
        self.more_open = false;
        self.lecture.listening = on;
        if !on {
            voix::shared(cx).update(cx, |v, cx| v.stop(cx));
        }
        cx.notify();
    }

    /// Lit la note ouverte depuis son début, ou depuis la section montrée.
    pub fn read_aloud(&mut self, cx: &mut Context<Self>) {
        let Some(note) = self.vault.notes().get(self.note.0).cloned() else { return };
        let written = asterelle_core::Note::new(note.path.clone(), self.written_text(self.note), note.modified);
        let body = written.body();
        let first = if self.prefs.values["pages"] == json!("section") { self.lecture.page } else { 0 };
        let (mut lines, mut texts, mut before) = (Vec::new(), Vec::new(), 0);
        for (i, s) in markdown::sections(body).into_iter().enumerate() {
            let (blocks, total) = markdown::readable(&body[s.range]);
            for (rank, text) in blocks.into_iter().filter(|_| i >= first) {
                for line in voix::sentences(&text) {
                    lines.push((i, rank, before + rank));
                    texts.push(line);
                }
            }
            before += total;
        }
        self.lecture.lines = lines;
        self.lecture.listening = true;
        self.lecture.spoken = None;
        let voice = voix::shared(cx);
        voice.update(cx, |v, cx| v.start(Source::Note, texts, cx));
        self.voice_moved(&voice, cx);
    }

    /// Suit la voix : le paragraphe lu est marqué et reste à l’écran.
    pub(crate) fn voice_moved(&mut self, voice: &Entity<Voice>, cx: &mut Context<Self>) {
        let at = voice.read(cx).line(Source::Note).and_then(|i| self.lecture.lines.get(i).copied());
        if at != self.lecture.spoken {
            self.lecture.spoken = at;
            self.lecture.follow = at.is_some();
            if let Some((section, ..)) = at
                && section != self.lecture.page
            {
                self.lecture.page = section;
                if self.prefs.values["pages"] == json!("section") {
                    self.lecture.scroll.set_offset(point(px(0.), px(0.)));
                }
            }
        }
        cx.notify();
    }

    /// La voix se tait dès que ce qu’elle lit quitte l’écran.
    pub(crate) fn hush(&mut self, cx: &mut Context<Self>) {
        let voice = voix::shared(cx);
        let note_seen =
            self.view == View::Notes && self.editor.is_none() && self.lecture.listening && self.vault.notes().get(self.note.0).is_some_and(|n| n.path == self.lecture.note);
        let (note, answer) = voice.read_with(cx, |v, _| (v.reads(Source::Note), v.reads(Source::Answer)));
        if note && !note_seen || answer && !self.assistant_open {
            voice.update(cx, |v, cx| v.stop(cx));
        }
    }

    fn follow_spoken(&mut self, at: Bounds<Pixels>, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.lecture.follow) {
            return;
        }
        let pane = self.lecture.scroll.bounds();
        // La barre d’écoute couvre le bas du texte.
        if at.top() < pane.top() + px(16.) || at.bottom() > pane.bottom() - px(96.) {
            let y = self.lecture.scroll.offset().y - (at.top() - pane.top()) + px(96.);
            self.lecture.scroll.set_offset(point(px(0.), y.min(px(0.))));
            cx.notify();
        }
    }

    fn set_pace(&mut self, rate: usize, minutes: usize, cx: &mut Context<Self>) {
        self.lecture.rate = rate.clamp(80, 550);
        self.lecture.minutes = minutes.clamp(1, 120);
        let _ = self.kv.lock().unwrap().write(PACE_KEY, json!({ "rate": self.lecture.rate, "minutes": self.lecture.minutes }));
        cx.notify();
    }

    /// Montre une section : page choisie, ou défilement jusqu’à elle (`part` : avancée dans la section).
    pub fn show_section(&mut self, i: usize, part: f32, cx: &mut Context<Self>) {
        self.lecture.page = i;
        let places = self.lecture.places.borrow();
        if let Some(b) = places.get(i) {
            let pane = self.lecture.scroll.bounds();
            let y = self.lecture.scroll.offset().y - (b.top() + b.size.height * part - pane.top()) + px(8.);
            self.lecture.scroll.set_offset(point(px(0.), y.min(px(0.))));
        }
        drop(places);
        cx.notify();
    }

    /// Retient l’endroit de la note ouverte à montrer : `^identifiant` d’un bloc ou titre.
    pub fn reach_in_note(&mut self, target: Option<String>, cx: &mut Context<Self>) {
        self.lecture.note = self.vault.note(self.note).path.clone();
        self.lecture.page = 0;
        self.lecture.scroll.set_offset(point(px(0.), px(0.)));
        self.lecture.reach = target.is_some();
        self.lecture.mark = target;
        cx.notify();
    }

    /// Amène le bloc visé en haut de la note, une seule fois.
    fn reached(&mut self, at: Bounds<Pixels>, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.lecture.reach) {
            return;
        }
        let pane = self.lecture.scroll.bounds();
        let y = self.lecture.scroll.offset().y - (at.top() - pane.top()) + px(24.);
        self.lecture.scroll.set_offset(point(px(0.), y.min(px(0.))));
        cx.notify();
    }

    /// Corps de la note ouverte : outils de lecture demandés, puis texte.
    pub(crate) fn render_reading(&mut self, body: &str, on_link: LinkHandler, cx: &mut Context<Self>) -> AnyElement {
        let v = &self.prefs.values;
        let on = |k: &str| v[k] == json!(true);
        let (by_page, overview, guide) = (v["pages"] == json!("section"), on("sections"), on("guide"));
        let path = self.vault.note(self.note).path.clone();
        if self.lecture.note != path {
            self.lecture.note = path;
            self.lecture.page = 0;
            self.lecture.scroll.set_offset(point(px(0.), px(0.)));
            self.lecture.mark = None;
            self.lecture.reach = false;
        }
        let shell = cx.entity();
        let spoken = self.lecture.spoken.map(|at| {
            let shell = cx.entity();
            let reach = Rc::new(move |at, cx: &mut gpui::App| {
                let shell = shell.clone();
                cx.defer(move |cx| shell.update(cx, |this, cx| this.follow_spoken(at, cx)));
            });
            (at, reach)
        });
        let anchor = self.lecture.mark.clone().filter(|_| spoken.is_none()).map(|target| Anchor {
            target: Target::Named(target),
            reach: Rc::new(move |at, cx| {
                let shell = shell.clone();
                cx.defer(move |cx| shell.update(cx, |this, cx| this.reached(at, cx)));
            }),
        });
        if !by_page && !overview && !guide && !self.lecture.planning && !self.lecture.focus {
            let anchor = spoken.map(|((.., rank), reach)| Anchor { target: Target::Block(rank), reach }).or(anchor);
            return markdown::render_note("note-texte", body, Some(on_link), anchor.as_ref(), cx).into_any_element();
        }
        let sections = markdown::sections(body);
        let last = sections.len().saturating_sub(1);
        if by_page
            && self.lecture.reach
            && let Some(target) = &self.lecture.mark
        {
            let holds = |s: &Section| match target.strip_prefix('^') {
                Some(id) => asterelle_core::blocks::note_blocks(&body[s.range.clone()]).iter().any(|b| b.id == id),
                None => s.heading.as_ref().is_some_and(|h| h.trim().to_lowercase() == target.trim().to_lowercase()),
            };
            self.lecture.page = sections.iter().position(holds).unwrap_or(0);
        }
        self.lecture.page = self.lecture.page.min(last);
        let page = self.lecture.page;
        let mut tools = div().flex().flex_col().gap(space::S3);
        let mut any = false;
        if overview && last > 0 {
            any = true;
            tools = tools.child(self.section_overview(&sections, body, cx));
        }
        if by_page && last > 0 {
            any = true;
            let name = sections[page].heading.clone().unwrap_or_else(|| "Introduction".into());
            tools = tools.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(space::S3)
                    .child(button("section-avant", "Section précédente", ButtonKind::Secondary, cx).when(page == 0, |b| b.opacity(0.5)).on_click(cx.listener(|this, _, _, cx| {
                        let to = this.lecture.page.saturating_sub(1);
                        this.show_section(to, 0., cx)
                    })))
                    .child(meta(format!("{} sur {}", page + 1, last + 1), cx))
                    .child(div().text_size(px(14.)).text_color(cx.theme().text_secondary).child(name))
                    .child(button("section-apres", "Section suivante", ButtonKind::Secondary, cx).when(page == last, |b| b.opacity(0.5)).on_click(cx.listener(
                        move |this, _, _, cx| {
                            let to = (this.lecture.page + 1).min(last);
                            this.show_section(to, 0., cx)
                        },
                    ))),
            );
        }
        if guide {
            any = true;
            tools = tools.child(self.guide_tools(cx));
        }
        if self.lecture.planning {
            any = true;
            tools = tools.child(self.plan_tools(&sections, body, cx));
        }
        let places = self.lecture.places.clone();
        places.borrow_mut().resize(sections.len(), Bounds::default());
        let shown = sections.iter().enumerate().filter(|(i, _)| !by_page || *i == page).map(|(i, s)| {
            let cell = places.clone();
            let heard = spoken.as_ref().filter(|((section, ..), _)| *section == i).map(|((_, rank, _), reach)| Anchor { target: Target::Block(*rank), reach: reach.clone() });
            div()
                .relative()
                .child(
                    canvas(
                        move |b, _, _| {
                            if let Some(p) = cell.borrow_mut().get_mut(i) {
                                *p = b
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(markdown::render_note(format!("note-section-{i}"), &body[s.range.clone()], Some(on_link.clone()), heard.as_ref().or(anchor.as_ref()), cx))
        });
        let shown = shown.collect::<Vec<_>>();
        div().flex().flex_col().gap(space::S5).when(any, |d| d.child(tools.pb(space::S5).border_b_1().border_color(cx.theme().hairline))).children(shown).into_any_element()
    }

    fn section_overview(&self, sections: &[Section], body: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let open = self.lecture.overview;
        let head = button("sections-apercu", format!("Aperçu des sections ({})", sections.len()), ButtonKind::Ghost, cx)
            .child(icon(if open { Icon::ChevronUp } else { Icon::ChevronDown }, 16., t.text_secondary))
            .on_click(cx.listener(|this, _, _, cx| {
                this.lecture.overview = !this.lecture.overview;
                cx.notify();
            }));
        let mut out = div().flex().flex_col().gap(px(2.)).child(div().flex().ml(px(-16.)).child(head));
        if open {
            for (i, s) in sections.iter().enumerate() {
                let hover = t.raised;
                let text = markdown::plain_text(&body[s.range.clone()]);
                let rest = if s.heading.is_some() { text.split_once('\n').map_or("", |(_, r)| r) } else { &text };
                let title: SharedString = s.heading.clone().unwrap_or_else(|| "Introduction".into()).into();
                out = out.child(
                    div()
                        .id(("section", i))
                        .role(gpui::Role::Button)
                        .aria_label(title.clone())
                        .tab_index(0)
                        .px(space::S3)
                        .py(space::S2)
                        .rounded(radius::ROW)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .focus_visible(|s| s.border_1().border_color(t.accent))
                        .on_click(cx.listener(move |this, _, _, cx| this.show_section(i, 0., cx)))
                        .child(div().text_size(px(14.)).text_color(t.text).child(title))
                        .child(div().text_size(px(13.)).text_color(t.text_muted).child(excerpt(rest))),
                );
            }
        }
        out.into_any_element()
    }

    fn guide_tools(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let on = self.lecture.guide;
        let step = |by: f32| {
            move |this: &mut Shell, _: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut Context<Shell>| {
                this.lecture.line = (this.lecture.line + by).clamp(0., 94.);
                cx.notify();
            }
        };
        div()
            .flex()
            .items_center()
            .gap(space::S2)
            .child(button("ligne-guide", if on { "Masquer la ligne-guide" } else { "Afficher la ligne-guide" }, ButtonKind::Secondary, cx).on_click(cx.listener(
                |this, _, _, cx| {
                    this.lecture.guide = !this.lecture.guide;
                    cx.notify();
                },
            )))
            .when(on, |d| {
                d.child(icon_button("ligne-guide-haut", Icon::ChevronUp, "Monter la ligne-guide", cx).on_click(cx.listener(step(-4.))))
                    .child(icon_button("ligne-guide-bas", Icon::ChevronDown, "Descendre la ligne-guide", cx).on_click(cx.listener(step(4.))))
                    .child(div().text_size(px(13.)).text_color(t.text_muted).child(tr("Elle suit la souris", cx)))
            })
            .into_any_element()
    }

    fn plan_tools(&self, sections: &[Section], body: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let (rate, minutes) = (self.lecture.rate, self.lecture.minutes);
        let counts: Vec<usize> = sections.iter().map(|s| words(&markdown::plain_text(&body[s.range.clone()]))).collect();
        let stepper = |id: &'static str, label: &'static str, value: usize, by: usize, cx: &mut Context<Self>, set: fn(&mut Shell, isize, &mut Context<Shell>)| {
            let by = by as isize;
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(div().text_size(px(13.)).text_color(t.text_secondary).child(label))
                .child(button(SharedString::from(format!("{id}-moins")), "−", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| set(this, -by, cx))))
                .child(meta(value.to_string(), cx).min_w(px(32.)).text_center())
                .child(button(SharedString::from(format!("{id}-plus")), "+", ButtonKind::Secondary, cx).on_click(cx.listener(move |this, _, _, cx| set(this, by, cx))))
        };
        let controls = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::S5)
            .child(stepper("rythme", "Mots par minute", rate, 10, cx, |s, by, cx| s.set_pace(s.lecture.rate.saturating_add_signed(by), s.lecture.minutes, cx)))
            .child(stepper("creneau", "Minutes par créneau", minutes, if minutes >= 20 { 5 } else { 1 }, cx, |s, by, cx| {
                s.set_pace(s.lecture.rate, s.lecture.minutes.saturating_add_signed(by).max(1), cx)
            }))
            .child(button("plan-fermer", "Fermer le plan", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.plan_reading(false, cx))));
        let mut out = div().flex().flex_col().gap(space::S3).child(controls);
        match plan(&counts, rate, minutes) {
            Err(e) => out = out.child(div().text_size(px(14.)).text_color(t.negative).child(e)),
            Ok(slots) if slots.is_empty() => out = out.child(div().text_size(px(14.)).text_color(t.text_secondary).child(tr("Aucun texte à répartir", cx))),
            Ok(slots) => {
                let mut list = div().flex().flex_col().gap(px(2.));
                for (i, s) in slots.into_iter().enumerate() {
                    let hover = t.raised;
                    let name = sections[s.section].heading.clone().unwrap_or_else(|| "Introduction".into());
                    let part = s.word as f32 / counts[s.section].max(1) as f32;
                    let section = s.section;
                    list = list.child(
                        div()
                            .id(("creneau", i))
                            .role(gpui::Role::Button)
                            .aria_label(SharedString::from(format!("Créneau {} : {name}", i + 1)))
                            .tab_index(0)
                            .h(t.look.row)
                            .px(space::S3)
                            .flex()
                            .items_center()
                            .gap(space::S3)
                            .rounded(radius::ROW)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .focus_visible(|s| s.border_1().border_color(t.accent))
                            .on_click(cx.listener(move |this, _, _, cx| this.show_section(section, part, cx)))
                            .child(meta(format!("{}", i + 1), cx).w(px(24.)))
                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(14.)).text_color(t.text).child(name))
                            .child(meta(format!("{} min, {} mots", s.minutes, s.count), cx)),
                    );
                }
                out = out.child(list);
            }
        }
        out.into_any_element()
    }

    /// Barre d’écoute posée en bas du texte : toujours à portée pendant que la note défile.
    pub(crate) fn listening_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.lecture.listening || self.editor.is_some() {
            return None;
        }
        let t = cx.theme().clone();
        let voice = voix::shared(cx);
        let (reads, paused, rate, status) = voice.read_with(cx, |v, _| (v.reads(Source::Note), v.paused(), v.rate(), v.status(Source::Note)));
        let main = if !reads {
            icon_button("ecoute-lire", Icon::Play, "Lire la note", cx).on_click(cx.listener(|this, _, _, cx| this.read_aloud(cx)))
        } else {
            let (glyph, label) = if paused { (Icon::Play, "Reprendre la lecture") } else { (Icon::Pause, "Mettre la lecture en pause") };
            icon_button("ecoute-pause", glyph, label, cx).on_click(|_, _, cx| voix::shared(cx).update(cx, |v, cx| v.toggle_pause(cx)))
        };
        let step = |by: f32| move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| voix::shared(cx).update(cx, |v, cx| v.set_rate(v.rate() + by, cx));
        let speed = div()
            .flex()
            .items_center()
            .gap(space::S1)
            .child(icon_button("ecoute-lent", Icon::Minus, "Lire moins vite", cx).when(rate <= voix::RATES.0, |b| b.opacity(0.5)).on_click(step(-0.1)))
            .child(meta(format!("× {}", format!("{rate:.1}").replace('.', ",")), cx).w(px(40.)).text_center())
            .child(icon_button("ecoute-vite", Icon::Plus, "Lire plus vite", cx).when(rate >= voix::RATES.1, |b| b.opacity(0.5)).on_click(step(0.1)));
        let bar = div()
            .id("ecoute")
            .role(gpui::Role::Toolbar)
            .aria_label(tr("Écouter la note", cx))
            .occlude()
            .flex()
            .items_center()
            .gap(space::S2)
            .p(space::S2)
            .rounded(radius::CARD)
            .bg(t.raised)
            .border_1()
            .border_color(t.hairline_strong)
            .shadow_lg()
            .child(main)
            .when(reads, |d| d.child(icon_button("ecoute-arreter", Icon::Stop, "Arrêter la lecture", cx).on_click(|_, _, cx| voix::shared(cx).update(cx, |v, cx| v.stop(cx)))))
            .child(div().px(space::S2).text_size(px(14.)).text_color(t.text_secondary).child(if status.is_empty() { "Écouter la note" } else { status }))
            .child(div().w(px(1.)).h(px(20.)).bg(t.hairline_strong))
            .child(speed)
            .child(icon_button("ecoute-fermer", Icon::X, "Fermer l’écoute", cx).on_click(cx.listener(|this, _, _, cx| this.listen(false, cx))));
        Some(div().absolute().left_0().right_0().bottom(space::S4).flex().justify_center().child(bar).into_any_element())
    }

    /// Bande translucide posée sur le texte, à la hauteur de la souris.
    pub(crate) fn guide_band(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let t = cx.theme();
        (self.lecture.guide && self.editor.is_none() && self.prefs.values["guide"] == json!(true)).then(|| {
            div()
                .absolute()
                .left(space::S4)
                .right(space::S4)
                .top(relative(self.lecture.line / 100.))
                .h(px(t.look.reading.size * 1.55))
                .rounded(px(2.))
                .border_b_2()
                .border_color(t.accent)
                .bg(t.accent.opacity(0.13))
                .into_any_element()
        })
    }

    pub(crate) fn follow_pointer(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let pane = self.lecture.scroll.bounds();
        if pane.size.height > px(0.) && self.lecture.guide && self.prefs.values["guide"] == json!(true) {
            let line = (f32::from(y - pane.top()) - cx.theme().look.reading.size) / f32::from(pane.size.height) * 100.;
            self.lecture.line = line.clamp(0., 94.);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_count_like_0_8_2() {
        assert_eq!(words("L’optique, c'est 2 mots… et 7 d’autres."), 7);
        assert_eq!(words("  —  "), 0);
    }

    #[test]
    fn reading_is_split_into_slots() {
        // 250 mots à 100 par minute, créneaux d’une minute.
        let slots = plan(&[120, 130], 100, 1).unwrap();
        assert_eq!(
            slots,
            vec![
                Slot { section: 0, word: 0, count: 100, minutes: 1 },
                Slot { section: 0, word: 100, count: 100, minutes: 1 },
                Slot { section: 1, word: 80, count: 50, minutes: 1 },
            ]
        );
        assert!(plan(&[10], 79, 1).is_err() && plan(&[10], 100, 121).is_err());
        assert!(plan(&[100_000], 80, 1).unwrap_err().starts_with("Augmente"));
        assert!(plan(&[], 190, 10).unwrap().is_empty());
    }
}
