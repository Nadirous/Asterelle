//! Rendu Markdown en éléments GPUI : titres, paragraphes, listes, tâches, citations, code,
//! liens et liens de notes `[[…]]`. Sert aux notes et aux réponses des agents (Mode Duo).

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText, IntoElement,
    ParentElement, SharedString, StrikethroughStyle, Styled, StyledText, UnderlineStyle, Window, div, px,
};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};

use crate::assets::Icon;
use crate::components::icon;
use crate::theme::{ActiveTheme, font, radius, space};

/// Reçoit la cible d’un lien cliqué (titre de note pour `[[…]]`, adresse sinon).
pub type LinkHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(Default)]
struct Inline {
    text: String,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, String)>,
}

enum Block {
    Heading(u8, Inline),
    Paragraph(Inline, usize),
    Item { depth: usize, marker: Marker, inline: Inline },
    Code(String),
    Rule,
}

#[derive(Clone, Copy)]
enum Marker {
    Bullet,
    Number(u64),
    Task(bool),
}

/// Blocs intermédiaires, exposés pour les tests.
fn parse(source: &str) -> Vec<Block> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_WIKILINKS);
    let mut blocks = Vec::new();
    let mut inline = Inline::default();
    let mut styles: Vec<(usize, HighlightStyle)> = Vec::new();
    let mut link: Option<(usize, String)> = None;
    let mut heading: Option<u8> = None;
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut item_marker: Option<Marker> = None;
    let mut quote = 0usize;
    let mut code: Option<String> = None;

    let flush = |inline: &mut Inline, blocks: &mut Vec<Block>, heading: &mut Option<u8>, item: &mut Option<Marker>, depth: usize, quote: usize| {
        let taken = std::mem::take(inline);
        if taken.text.trim().is_empty() && item.is_none() {
            return;
        }
        if let Some(level) = heading.take() {
            blocks.push(Block::Heading(level, taken));
        } else if let Some(marker) = item.take() {
            blocks.push(Block::Item { depth, marker, inline: taken });
        } else {
            blocks.push(Block::Paragraph(taken, quote));
        }
    };

    for event in Parser::new_ext(source, opts) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    _ => 3,
                })
            }
            Event::End(TagEnd::Heading(_)) | Event::End(TagEnd::Paragraph) => {
                if item_marker.is_some() && heading.is_none() {
                    continue;
                }
                flush(&mut inline, &mut blocks, &mut heading, &mut item_marker, lists.len(), quote)
            }
            Event::Start(Tag::BlockQuote(_)) => quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => quote = quote.saturating_sub(1),
            Event::Start(Tag::List(start)) => {
                if item_marker.is_some() {
                    flush(&mut inline, &mut blocks, &mut heading, &mut item_marker, lists.len(), quote);
                }
                lists.push(start)
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                let marker = match lists.last_mut() {
                    Some(Some(n)) => {
                        let m = Marker::Number(*n);
                        *n += 1;
                        m
                    }
                    _ => Marker::Bullet,
                };
                item_marker = Some(marker);
            }
            Event::End(TagEnd::Item) => {
                if item_marker.is_some() {
                    flush(&mut inline, &mut blocks, &mut heading, &mut item_marker, lists.len(), quote);
                }
            }
            Event::TaskListMarker(done) => item_marker = Some(Marker::Task(done)),
            Event::Start(Tag::CodeBlock(kind)) => {
                let _ = matches!(kind, CodeBlockKind::Fenced(_));
                code = Some(String::new())
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(c) = code.take() {
                    blocks.push(Block::Code(c.trim_end().to_owned()))
                }
            }
            Event::Rule => blocks.push(Block::Rule),
            Event::Start(Tag::Strong) => styles.push((inline.text.len(), HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() })),
            Event::Start(Tag::Emphasis) => styles.push((inline.text.len(), HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() })),
            Event::Start(Tag::Strikethrough) => styles.push((
                inline.text.len(),
                HighlightStyle { strikethrough: Some(StrikethroughStyle { thickness: px(1.), color: None }), ..Default::default() },
            )),
            Event::End(TagEnd::Strong) | Event::End(TagEnd::Emphasis) | Event::End(TagEnd::Strikethrough) => {
                if let Some((start, style)) = styles.pop() {
                    inline.highlights.push((start..inline.text.len(), style));
                }
            }
            Event::Start(Tag::Link { link_type, dest_url, .. }) => {
                let target = match link_type {
                    LinkType::WikiLink { .. } => format!("note:{dest_url}"),
                    _ => dest_url.to_string(),
                };
                link = Some((inline.text.len(), target));
            }
            Event::End(TagEnd::Link) => {
                if let Some((start, target)) = link.take() {
                    inline.links.push((start..inline.text.len(), target));
                }
            }
            Event::Text(t) => {
                if let Some(c) = code.as_mut() {
                    c.push_str(&t);
                } else {
                    inline.text.push_str(&t);
                }
            }
            Event::Code(t) => {
                let start = inline.text.len();
                inline.text.push_str(&t);
                inline.highlights.push((start..inline.text.len(), HighlightStyle { font_weight: Some(FontWeight::MEDIUM), ..Default::default() }));
            }
            Event::SoftBreak => inline.text.push(' '),
            Event::HardBreak => inline.text.push('\n'),
            _ => {}
        }
    }
    flush(&mut inline, &mut blocks, &mut heading, &mut item_marker, lists.len(), quote);
    blocks
}

/// Une section de note : son titre (absent pour l’introduction) et sa place dans le texte.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub heading: Option<String>,
    pub range: Range<usize>,
}

/// Découpe une note à chaque titre de premier plan, comme les outils de lecture de la 0.8.2.
pub fn sections(source: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let (mut depth, mut heading) = (0usize, None::<(usize, String)>);
    for (event, range) in Parser::new_ext(source, Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_WIKILINKS).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) if depth == 0 => heading = Some((range.start, String::new())),
            Event::End(TagEnd::Heading(_)) => {
                if let Some((start, text)) = heading.take() {
                    match out.last_mut() {
                        Some(last) => last.range.end = start,
                        None if !source[..start].trim().is_empty() => out.push(Section { heading: None, range: 0..start }),
                        None => {}
                    }
                    out.push(Section { heading: Some(text), range: start..source.len() });
                }
            }
            Event::Start(Tag::BlockQuote(_) | Tag::List(_)) => depth += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_)) => depth -= 1,
            Event::Text(t) | Event::Code(t) => {
                if let Some((_, text)) = heading.as_mut() {
                    text.push_str(&t);
                }
            }
            _ => {}
        }
    }
    if out.is_empty() && !source.trim().is_empty() {
        out.push(Section { heading: None, range: 0..source.len() });
    }
    out
}

fn text_element(id: ElementId, inline: Inline, on_link: Option<&LinkHandler>, cx: &App) -> AnyElement {
    let t = cx.theme();
    let mut highlights = inline.highlights;
    for (range, _) in &inline.links {
        highlights.push((
            range.clone(),
            HighlightStyle {
                color: Some(t.accent_ink),
                underline: Some(UnderlineStyle { thickness: px(1.), color: Some(t.accent_ink.opacity(0.4)), wavy: false }),
                ..Default::default()
            },
        ));
    }
    highlights.sort_by_key(|(r, _)| (r.start, r.end));
    // GPUI exige des plages qui ne se chevauchent pas : on garde la première.
    let mut clean: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for (r, s) in highlights {
        if clean.last().is_none_or(|(p, _)| p.end <= r.start) && r.start < r.end {
            clean.push((r, s));
        }
    }
    let styled = StyledText::new(SharedString::from(inline.text)).with_highlights(clean);
    match on_link {
        Some(handler) if !inline.links.is_empty() => {
            let handler = handler.clone();
            let (ranges, targets): (Vec<_>, Vec<_>) = inline.links.into_iter().unzip();
            InteractiveText::new(id, styled)
                .on_click(ranges, move |i, window, cx| handler(&targets[i], window, cx))
                .into_any_element()
        }
        _ => styled.into_any_element(),
    }
}

/// Rend `source` en colonne. `id` doit être unique dans la vue.
pub fn render(id: impl Into<SharedString>, source: &str, on_link: Option<LinkHandler>, cx: &App) -> Div {
    render_with(id, source, on_link, (font::UI, 15., 24.), cx)
}

/// Comme `render`, avec la police, la taille et l’interligne choisis pour la lecture.
pub fn render_note(id: impl Into<SharedString>, source: &str, on_link: Option<LinkHandler>, cx: &App) -> Div {
    let r = &cx.theme().look.reading;
    render_with(id, source, on_link, (r.family, r.size, r.size * r.leading), cx)
}

fn render_with(id: impl Into<SharedString>, source: &str, on_link: Option<LinkHandler>, (family, size, line): (&'static str, f32, f32), cx: &App) -> Div {
    let t = cx.theme();
    let k = size / 15.;
    let id: SharedString = id.into();
    let mut column = div().w_full().min_w(px(0.)).flex().flex_col().gap(space::S3).font_family(family).text_size(px(size)).line_height(px(line)).text_color(t.text);
    for (i, block) in parse(source).into_iter().enumerate() {
        let eid = ElementId::Name(format!("{id}-{i}").into());
        let el: AnyElement = match block {
            Block::Heading(level, inline) => div()
                .mt(if i == 0 { px(0.) } else { space::S2 })
                .text_size(px(k * match level { 1 => 22., 2 => 18., _ => 16. }))
                .line_height(px(k * match level { 1 => 30., 2 => 26., _ => 24. }))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text_element(eid, inline, on_link.as_ref(), cx))
                .into_any_element(),
            Block::Paragraph(inline, quote) => {
                let p = div().text_color(if quote > 0 { t.text_secondary } else { t.text }).child(text_element(eid, inline, on_link.as_ref(), cx));
                if quote > 0 { p.pl(space::S4).border_l_2().border_color(t.hairline_strong).into_any_element() } else { p.into_any_element() }
            }
            Block::Item { depth, marker, inline } => {
                let mark: AnyElement = match marker {
                    Marker::Bullet => div().mt(px((line - 5.) / 2.)).size(px(5.)).rounded_full().bg(t.text_muted).into_any_element(),
                    Marker::Number(n) => div().font_family(font::MONO).text_size(px(13.)).text_color(t.text_muted).child(format!("{n}.")).into_any_element(),
                    Marker::Task(done) => div()
                        .mt(px((line - 18.) / 2.))
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(if done { t.accent } else { t.hairline_strong })
                        .bg(if done { t.accent } else { t.raised })
                        .when_some_child(done.then(|| icon(Icon::Check, 12., t.on_accent)))
                        .into_any_element(),
                };
                let done = matches!(marker, Marker::Task(true));
                div()
                    .flex()
                    .gap(space::S3)
                    .pl(px(16. * depth.saturating_sub(1) as f32))
                    .child(div().w(px(18.)).flex().justify_center().flex_none().child(mark))
                    .child(div().flex_1().min_w(px(0.)).text_color(if done { t.text_muted } else { t.text }).child(text_element(eid, inline, on_link.as_ref(), cx)))
                    .into_any_element()
            }
            Block::Code(code) => div()
                .p(space::S3)
                .rounded(radius::CONTROL)
                .bg(t.raised)
                .border_1()
                .border_color(t.hairline)
                .font_family(font::MONO)
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(t.text_secondary)
                .child(code)
                .into_any_element(),
            Block::Rule => div().h(px(1.)).bg(t.hairline_strong).into_any_element(),
        };
        column = column.child(el);
    }
    column
}

trait WhenSomeChild {
    fn when_some_child<E: IntoElement>(self, child: Option<E>) -> Self;
}
impl WhenSomeChild for Div {
    fn when_some_child<E: IntoElement>(self, child: Option<E>) -> Self {
        match child {
            Some(c) => self.child(c),
            None => self,
        }
    }
}

/// Texte brut d’un Markdown (pour les extraits et le comptage).
pub fn plain_text(source: &str) -> String {
    parse(source)
        .into_iter()
        .filter_map(|b| match b {
            Block::Heading(_, i) | Block::Paragraph(i, _) | Block::Item { inline: i, .. } => Some(i.text),
            Block::Code(c) => Some(c),
            Block::Rule => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_splits_at_its_top_headings() {
        let src = "Avant.\n\n# Un *peu*\n\ntexte\n\n> ## cité\n\n## Deux\n\n- a\n";
        let s = sections(src);
        assert_eq!(s.iter().map(|s| s.heading.as_deref()).collect::<Vec<_>>(), [None, Some("Un peu"), Some("Deux")]);
        assert_eq!(s.iter().map(|s| &src[s.range.clone()]).collect::<String>(), src, "rien ne se perd entre les sections");
        assert_eq!(sections("# Seul").len(), 1);
        assert!(sections("  \n").is_empty());
    }

    #[test]
    fn parses_headings_lists_tasks_code_and_note_links() {
        let src = "# Titre\n\nUn **mot** et [[Optique]].\n\n- un\n- [x] fait\n- [ ] à faire\n\n1. premier\n2. second\n\n```\nlet x = 1;\n```\n";
        let blocks = parse(src);
        assert!(matches!(&blocks[0], Block::Heading(1, i) if i.text == "Titre"));
        match &blocks[1] {
            Block::Paragraph(i, 0) => {
                assert_eq!(i.text, "Un mot et Optique.");
                assert_eq!(i.links, vec![(10..17, "note:Optique".to_owned())]);
                assert_eq!(i.highlights[0].0, 3..6);
            }
            _ => panic!("paragraphe attendu"),
        }
        assert!(matches!(&blocks[3], Block::Item { marker: Marker::Task(true), inline, .. } if inline.text == "fait"));
        assert!(matches!(&blocks[4], Block::Item { marker: Marker::Task(false), .. }));
        assert!(matches!(&blocks[6], Block::Item { marker: Marker::Number(2), .. }));
        assert!(matches!(&blocks[7], Block::Code(c) if c == "let x = 1;"));
        assert_eq!(plain_text("## Pistes\n\n- [[Interférences]]"), "Pistes\nInterférences");
    }
}
