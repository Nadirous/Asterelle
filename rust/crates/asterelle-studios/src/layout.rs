//! Mise en page d'un projet artistique (`Mise en page.md`), portage fidèle de 0.8.2.
//!
//! Le document vit dans un bloc ```` ```asterelle-design ```` : plans de travail, éléments,
//! identité typographique, textes chaînés, images liées et images clés d'animation.

use crate::portfolio::{cut, js_number};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

pub const FILE: &str = "Mise en page.md";
pub const UNREADABLE: &str = "La note de mise en page ne peut pas être lue.";
pub const FONTS: [(&str, &str); 3] = [("sans", "Liberation Sans"), ("serif", "Liberation Serif"), ("mono", "Liberation Mono")];
pub const LEVELS: [(&str, &str); 4] = [("display", "Grand titre"), ("title", "Titre"), ("body", "Texte courant"), ("small", "Petit texte")];
pub const INKS: [(&str, &str); 5] =
    [("primary", "Couleur principale"), ("secondary", "Couleur secondaire"), ("background", "Fond"), ("text", "Texte"), ("custom", "Couleur libre")];
pub const TYPES: [(&str, &str); 5] = [("rect", "Rectangle"), ("ellipse", "Ellipse"), ("line", "Ligne"), ("text", "Texte"), ("image", "Image liée")];
pub const MODES: [(&str, &str); 2] = [("single", "Plan de travail"), ("spread", "Page recto ou verso")];
pub const EASE: [f64; 4] = [0.25, 0.1, 0.25, 1.];

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^```asterelle-design[ \t]*\r?\n([\s\S]*?)^```[ \t]*(\r?)$").unwrap());
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").unwrap());
static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#[a-fA-F0-9]{6}$").unwrap());
static DATA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^data:image/(png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$").unwrap());
static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n|\s+").unwrap());

#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub primary: String,
    pub secondary: String,
    pub background: String,
    pub text: String,
    pub space: f64,
    pub title: String,
    pub body: String,
    pub base: f64,
    pub ratio: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub time: f64,
    pub x: f64,
    pub y: f64,
    pub opacity: f64,
    pub ease: [f64; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub ink: String,
    pub color: String,
    pub opacity: f64,
    pub level: String,
    pub text: String,
    pub asset: String,
    pub flow: String,
    pub chain: f64,
    pub keys: Vec<Key>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub id: String,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub columns: f64,
    pub gutter: f64,
    pub margin: f64,
    pub inner: f64,
    pub outer: f64,
    pub bleed: f64,
    pub mode: String,
    pub content: String,
    pub elements: Vec<Element>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub name: String,
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Story {
    pub id: String,
    pub name: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub identity: Identity,
    pub boards: Vec<Board>,
    pub duration: f64,
    pub markers: Vec<Marker>,
    pub stories: Vec<Story>,
    pub assets: Vec<Asset>,
}

// ---------------------------------------------------------------- outils JavaScript

/// `String(e ?? '')`.
fn js_string(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => js(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Array(a)) => a.iter().map(|x| js_string(Some(x))).collect::<Vec<_>>().join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// `T_` : texte coupé à `max` unités UTF-16.
fn text(v: Option<&Value>, max: usize) -> String {
    cut(js_string(v).trim(), max)
}

fn id_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| ID.is_match(s))
}

/// `Math.round` de JavaScript (demi vers +∞).
pub fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1. } else { f }
}

/// `D_` : nombre borné, ou la valeur par défaut.
fn clamp(v: Option<&Value>, lo: f64, hi: f64, def: f64) -> f64 {
    match v {
        None | Some(Value::Null) => def,
        Some(Value::String(s)) if s.is_empty() => def,
        Some(v) => {
            let n = js_number(v);
            if n.is_finite() { n.min(hi).max(lo) } else { def }
        }
    }
}

fn int(v: Option<&Value>, lo: f64, hi: f64, def: f64) -> f64 {
    round(clamp(v, lo, hi, def))
}

fn color(v: Option<&Value>, def: &str) -> String {
    v.and_then(Value::as_str).filter(|s| HEX.is_match(s)).unwrap_or(def).to_owned()
}

fn pick(v: Option<&Value>, table: &[(&str, &str)], def: &str) -> String {
    v.and_then(Value::as_str).filter(|s| table.iter().any(|(k, _)| k == s)).unwrap_or(def).to_owned()
}

fn list(v: Option<&Value>, max: usize) -> &[Value] {
    match v {
        Some(Value::Array(a)) => &a[..a.len().min(max)],
        _ => &[],
    }
}

pub fn label<'a>(table: &[(&'a str, &'a str)], key: &str) -> &'a str {
    table.iter().find(|(k, _)| *k == key).map_or("", |(_, l)| l)
}

/// Nombre écrit comme JavaScript (`String(n)`).
pub fn js(n: f64) -> String {
    if n == 0. {
        return "0".into();
    }
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0. { "Infinity" } else { "-Infinity" }.into();
    }
    let a = n.abs();
    if (1e-6..1e21).contains(&a) {
        return format!("{n}");
    }
    let e = format!("{n:e}");
    match e.split_once('e') {
        Some((m, x)) if !x.starts_with('-') => format!("{m}e+{x}"),
        _ => e,
    }
}

fn num(v: f64) -> Value {
    crate::drawing::num(v)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

// ---------------------------------------------------------------- normalisation

/// `F_` : identité typographique.
pub fn identity(v: Option<&Value>) -> Identity {
    let g = |k: &str| v.and_then(|v| v.get(k));
    Identity {
        primary: color(g("primary"), "#563ca5"),
        secondary: color(g("secondary"), "#df987a"),
        background: color(g("background"), "#faf2e5"),
        text: color(g("text"), "#2b2239"),
        space: int(g("space"), 0., 180., 24.),
        title: pick(g("title"), &FONTS, "serif"),
        body: pick(g("body"), &FONTS, "sans"),
        base: int(g("base"), 10., 160., 28.),
        ratio: clamp(g("ratio"), 1.05, 2., 1.28),
    }
}

/// `I_` : un plan de travail.
pub fn board(v: &Value) -> Result<Board, String> {
    let name = text(v.get("name"), 150);
    if name.is_empty() || !id_ok(v.get("id")) {
        return Err("Choisis un nom de plan de travail.".into());
    }
    let width = int(v.get("width"), 64., 4800., 900.);
    let height = int(v.get("height"), 64., 4800., 540.);
    Ok(Board {
        id: v["id"].as_str().unwrap_or_default().to_owned(),
        name,
        width,
        height,
        columns: int(v.get("columns"), 1., 16., 6.),
        gutter: int(v.get("gutter"), 0., 80., 12.),
        margin: int(v.get("margin"), 0., (width.min(height) / 3.).floor(), 32.),
        inner: int(v.get("inner"), 0., (width / 3.).floor(), 52.),
        outer: int(v.get("outer"), 0., (width / 3.).floor(), 28.),
        bleed: int(v.get("bleed"), 0., 100., 0.),
        mode: pick(v.get("mode"), &MODES, "single"),
        content: if v.get("content").and_then(Value::as_str) == Some("contents") { "contents" } else { "design" }.into(),
        elements: list(v.get("elements"), 100).iter().filter(|e| id_ok(e.get("id"))).map(element).collect(),
    })
}

fn ease(v: Option<&Value>) -> [f64; 4] {
    match v {
        Some(Value::Array(a)) if a.len() == 4 => std::array::from_fn(|i| clamp(Some(&a[i]), 0., 1., EASE[i])),
        _ => EASE,
    }
}

/// `z_` : un élément.
pub fn element(v: &Value) -> Element {
    let kind = pick(v.get("type"), &TYPES, "rect");
    let name = text(v.get("name"), 150);
    let mut keys: Vec<Key> = list(v.get("keys"), 30)
        .iter()
        .filter(|k| match k.get("time") {
            None => false,
            Some(t) => js_number(t).is_finite(),
        })
        .map(|k| Key {
            time: round(clamp(k.get("time"), 0., 120., 0.) * 100.) / 100.,
            x: int(k.get("x"), -4800., 4800., 48.),
            y: int(k.get("y"), -4800., 4800., 48.),
            opacity: clamp(k.get("opacity"), 0., 1., 1.),
            ease: ease(k.get("ease")),
        })
        .collect();
    keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    let id_or_empty = |k: &str| if id_ok(v.get(k)) { v[k].as_str().unwrap_or_default().to_owned() } else { String::new() };
    Element {
        id: v["id"].as_str().unwrap_or_default().to_owned(),
        name: if name.is_empty() { label(&TYPES, &kind).to_owned() } else { name },
        x: int(v.get("x"), -4800., 4800., 48.),
        y: int(v.get("y"), -4800., 4800., 48.),
        w: int(v.get("w"), 4., 4800., 220.),
        h: int(v.get("h"), 4., 4800., 100.),
        ink: pick(v.get("ink"), &INKS, "primary"),
        color: color(v.get("color"), "#9076d4"),
        opacity: clamp(v.get("opacity"), 0., 1., 1.),
        level: pick(v.get("level"), &LEVELS, "body"),
        text: text(v.get("text"), 12000),
        asset: id_or_empty("asset"),
        flow: id_or_empty("flow"),
        chain: int(v.get("chain"), 1., 99., 1.),
        kind,
        keys,
    }
}

fn source_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| utf16_len(s) <= 900_000 && DATA.is_match(s))
}

/// `B_` : document complet, toujours lisible.
pub fn book(v: Option<&Value>) -> Book {
    let g = |k: &str| v.and_then(|v| v.get(k));
    let mut boards: Vec<Board> = list(g("boards"), 30).iter().filter_map(|b| board(b).ok()).collect();
    if boards.is_empty() {
        boards.push(board(&json!({ "id": "first-board", "name": "Plan principal" })).unwrap());
    }
    Book {
        identity: identity(g("identity")),
        boards,
        duration: clamp(g("duration"), 1., 120., 12.),
        markers: list(g("markers"), 60)
            .iter()
            .filter(|m| !text(m.get("name"), 150).is_empty())
            .map(|m| Marker { name: text(m.get("name"), 80), at: clamp(m.get("at"), 0., 120., 0.) })
            .collect(),
        stories: list(g("stories"), 24)
            .iter()
            .filter(|s| id_ok(s.get("id")) && !text(s.get("name"), 150).is_empty())
            .map(|s| Story { id: s["id"].as_str().unwrap_or_default().into(), name: text(s.get("name"), 150), body: text(s.get("body"), 30000) })
            .collect(),
        assets: list(g("assets"), 24)
            .iter()
            .filter(|a| id_ok(a.get("id")) && source_ok(a.get("source")) && !text(a.get("name"), 150).is_empty())
            .map(|a| Asset { id: a["id"].as_str().unwrap_or_default().into(), name: text(a.get("name"), 150), source: a["source"].as_str().unwrap_or_default().into() })
            .collect(),
    }
}

impl Default for Book {
    fn default() -> Self {
        book(None)
    }
}

impl Identity {
    pub fn to_value(&self) -> Value {
        json!({
            "primary": self.primary, "secondary": self.secondary, "background": self.background, "text": self.text,
            "space": num(self.space), "title": self.title, "body": self.body, "base": num(self.base), "ratio": num(self.ratio),
        })
    }

    /// `G_` sans le cas libre : couleur d'une encre de l'identité.
    pub fn ink(&self, ink: &str) -> &str {
        match ink {
            "primary" => &self.primary,
            "secondary" => &self.secondary,
            "background" => &self.background,
            _ => &self.text,
        }
    }
}

impl Element {
    pub fn to_value(&self) -> Value {
        let keys: Vec<Value> = self
            .keys
            .iter()
            .map(|k| json!({ "time": num(k.time), "x": num(k.x), "y": num(k.y), "opacity": num(k.opacity), "ease": k.ease.iter().map(|e| num(*e)).collect::<Vec<_>>() }))
            .collect();
        json!({
            "id": self.id, "name": self.name, "type": self.kind,
            "x": num(self.x), "y": num(self.y), "w": num(self.w), "h": num(self.h),
            "ink": self.ink, "color": self.color, "opacity": num(self.opacity), "level": self.level, "text": self.text,
            "asset": self.asset, "flow": self.flow, "chain": num(self.chain), "keys": keys,
        })
    }

    /// `G_` : couleur effective.
    pub fn fill<'a>(&'a self, identity: &'a Identity) -> &'a str {
        if self.ink == "custom" { &self.color } else { identity.ink(&self.ink) }
    }

    pub fn rect(&self) -> Rect {
        Rect { id: self.id.clone(), x: self.x, y: self.y, w: self.w, h: self.h }
    }
}

impl Board {
    pub fn to_value(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "width": num(self.width), "height": num(self.height),
            "columns": num(self.columns), "gutter": num(self.gutter), "margin": num(self.margin),
            "inner": num(self.inner), "outer": num(self.outer), "bleed": num(self.bleed),
            "mode": self.mode, "content": self.content,
            "elements": self.elements.iter().map(Element::to_value).collect::<Vec<_>>(),
        })
    }
}

impl Book {
    pub fn to_value(&self) -> Value {
        json!({
            "version": 1,
            "identity": self.identity.to_value(),
            "boards": self.boards.iter().map(Board::to_value).collect::<Vec<_>>(),
            "duration": num(self.duration),
            "markers": self.markers.iter().map(|m| json!({ "name": m.name, "at": num(m.at) })).collect::<Vec<_>>(),
            "stories": self.stories.iter().map(|s| json!({ "id": s.id, "name": s.name, "body": s.body })).collect::<Vec<_>>(),
            "assets": self.assets.iter().map(|a| json!({ "id": a.id, "name": a.name, "source": a.source })).collect::<Vec<_>>(),
        })
    }

    pub fn board_index(&self, id: &str) -> Option<usize> {
        self.boards.iter().position(|b| b.id == id)
    }

    pub fn asset(&self, id: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.id == id)
    }
}

// ---------------------------------------------------------------- lecture et écriture

/// `V_` : lit la note (document par défaut sans bloc).
pub fn read(note: &str) -> Result<Book, String> {
    let Some(c) = BLOCK.captures(note) else { return Ok(Book::default()) };
    serde_json::from_str::<Value>(&c[1]).map(|v| book(Some(&v))).map_err(|_| UNREADABLE.to_owned())
}

/// `H_` : remplace le bloc, ou l'ajoute en fin de note.
pub fn write(note: &str, b: &Book) -> String {
    let fresh = book(Some(&b.to_value()));
    let block = format!("```asterelle-design\n{}\n```", fresh.to_value());
    match BLOCK.captures(note) {
        Some(c) => {
            let m = c.get(0).unwrap();
            let end = m.end() - c.get(2).map_or(0, |r| r.len());
            format!("{}{}{}", &note[..m.start()], block, &note[end..])
        }
        None => format!("{}\n\n{}\n", note.trim_end(), block),
    }
}

// ---------------------------------------------------------------- géométrie

/// `U_` : marges gauche et droite selon la parité de la page.
pub fn margins(b: &Board, index: usize) -> (f64, f64) {
    if b.mode == "single" {
        (b.margin, b.margin)
    } else if index.is_multiple_of(2) {
        (b.inner, b.outer)
    } else {
        (b.outer, b.inner)
    }
}

/// `W_` : colonnes (x, largeur).
pub fn columns(b: &Board, index: usize) -> Vec<(f64, f64)> {
    let (left, right) = margins(b, index);
    let inner = b.width - left - right;
    let gap = b.gutter.min((inner / b.columns - 1.).max(0.));
    let w = ((inner - (b.columns - 1.) * gap) / b.columns).max(1.);
    (0..b.columns as usize).map(|i| (left + i as f64 * (w + gap), w)).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub font: String,
    pub size: f64,
}

/// `K_` : police et corps d'un niveau de texte.
pub fn style(id: &Identity, level: &str) -> Style {
    let n = match level {
        "display" => 3,
        "title" => 2,
        "small" => -1,
        _ => 0,
    };
    Style { font: if n > 0 { id.title.clone() } else { id.body.clone() }, size: round(id.base * id.ratio.powi(n)) }
}

pub fn font_name(key: &str) -> &'static str {
    FONTS.iter().find(|(k, _)| *k == key).map_or("Liberation Sans", |(_, n)| n)
}

fn bezier(t: f64, a: f64, b: f64) -> f64 {
    let r = 1. - t;
    3. * r * r * t * a + 3. * r * t * t * b + t * t * t
}

/// `J_` : courbe de Bézier cubique, 18 bissections.
pub fn ease_at(t: f64, e: &[f64; 4]) -> f64 {
    if t <= 0. || t >= 1. {
        return t.clamp(0., 1.);
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..18 {
        let m = (lo + hi) / 2.;
        if bezier(m, e[0], e[2]) < t { lo = m } else { hi = m }
    }
    bezier((lo + hi) / 2., e[1], e[3])
}

/// `Y_` : position animée à l'instant `t` (aucun instant : position de repos).
pub fn animate(el: &Element, t: Option<f64>) -> Element {
    let Some(t) = t else { return el.clone() };
    if el.keys.is_empty() {
        return el.clone();
    }
    let rest = Key { time: 0., x: el.x, y: el.y, opacity: el.opacity, ease: EASE };
    let from = el.keys.iter().rev().find(|k| k.time <= t).unwrap_or(if el.keys[0].time > 0. { &rest } else { &el.keys[0] });
    let mut out = el.clone();
    match el.keys.iter().find(|k| k.time > t) {
        None => (out.x, out.y, out.opacity) = (from.x, from.y, from.opacity),
        Some(to) => {
            let i = ease_at((t - from.time) / (to.time - from.time), &to.ease);
            out.x = from.x + (to.x - from.x) * i;
            out.y = from.y + (to.y - from.y) * i;
            out.opacity = from.opacity + (to.opacity - from.opacity) * i;
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rect {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    pub x: f64,
    pub y: f64,
    pub guide_x: Option<f64>,
    pub guide_y: Option<f64>,
}

/// `X_` : aimante une position sur les bords et centres des autres éléments.
pub fn snap(all: &[Rect], moving: &Rect, x: f64, y: f64, threshold: f64) -> Snap {
    let (mut dx, mut dy) = (threshold + 1., threshold + 1.);
    let (mut gx, mut gy) = (None, None);
    for o in all.iter().filter(|o| o.id != moving.id) {
        for e in [o.x, o.x + o.w / 2., o.x + o.w] {
            for r in [x, x + moving.w / 2., x + moving.w] {
                if (e - r).abs() < dx.abs() {
                    dx = e - r;
                    gx = Some(e);
                }
            }
        }
        for e in [o.y, o.y + o.h / 2., o.y + o.h] {
            for r in [y, y + moving.h / 2., y + moving.h] {
                if (e - r).abs() < dy.abs() {
                    dy = e - r;
                    gy = Some(e);
                }
            }
        }
    }
    let sx = dx.abs() <= threshold;
    let sy = dy.abs() <= threshold;
    Snap { x: x + if sx { dx } else { 0. }, y: y + if sy { dy } else { 0. }, guide_x: gx.filter(|_| sx), guide_y: gy.filter(|_| sy) }
}

/// `Z_` : répartit les espacements sur un axe (`'x'` ou `'y'`), dans l'ordre de l'axe.
pub fn distribute(items: &[Rect], axis: char, gap: Option<f64>) -> Result<Vec<Rect>, String> {
    if items.len() < 3 {
        return Err("Sélectionne au moins trois éléments pour distribuer les espacements.".into());
    }
    let pos = |r: &Rect| if axis == 'x' { r.x } else { r.y };
    let size = |r: &Rect| if axis == 'x' { r.w } else { r.h };
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| pos(a).total_cmp(&pos(b)));
    let start = pos(&sorted[0]);
    let last = sorted.last().unwrap();
    let span = pos(last) + size(last) - start;
    let gap = gap.unwrap_or_else(|| (span - sorted.iter().map(size).sum::<f64>()) / (sorted.len() - 1) as f64);
    if gap < 0. {
        return Err("Agrandis la zone ou donne un espacement fixe.".into());
    }
    let mut at = start;
    Ok(sorted
        .into_iter()
        .map(|mut r| {
            let v = round(at * 100.) / 100.;
            at += size(&r) + gap;
            if axis == 'x' { r.x = v } else { r.y = v }
            r
        })
        .collect())
}

// ---------------------------------------------------------------- texte

/// `$_` : coupe la première ligne qui tient dans `width`.
pub fn wrap(s: &str, width: f64, measure: &dyn Fn(&str) -> f64) -> (String, String) {
    if s.is_empty() {
        return (String::new(), String::new());
    }
    let mut parts = vec![];
    let mut last = 0;
    for m in SPACE.find_iter(s) {
        parts.push(&s[last..m.start()]);
        parts.push(m.as_str());
        last = m.end();
    }
    parts.push(&s[last..]);
    let mut line = String::new();
    let mut at = 0;
    for p in parts {
        if p.contains('\n') {
            return (line.trim_end().to_owned(), s[at + p.len()..].trim_start().to_owned());
        }
        let c = format!("{line}{p}");
        if !c.is_empty() && measure(&c) > width {
            if at > 0 {
                return (line.trim().to_owned(), s[at..].trim_start().to_owned());
            }
            let mut r = 0;
            for ch in p.chars() {
                if r > 0 && measure(&format!("{}{ch}", &p[..r])) > width {
                    break;
                }
                r += ch.len_utf8();
            }
            if r == 0 {
                r = p.chars().next().map_or(0, char::len_utf8);
            }
            return (p[..r].to_owned(), s[r..].trim_start().to_owned());
        }
        line = c;
        at += p.len();
    }
    (line.trim_end().to_owned(), String::new())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub lines: Vec<String>,
    pub line_height: f64,
    pub font: String,
    pub size: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub by_frame: Vec<(String, Frame)>,
    /// Longueur (UTF-16) du texte d'un article qui ne tient dans aucun cadre.
    pub unplaced: Vec<(String, usize)>,
}

impl Flow {
    pub fn frame(&self, id: &str) -> Option<&Frame> {
        self.by_frame.iter().find(|(k, _)| k == id).map(|(_, f)| f)
    }

    pub fn left(&self, story: &str) -> Option<usize> {
        self.unplaced.iter().find(|(k, _)| k == story).map(|(_, n)| *n)
    }
}

/// `e1` : place les textes et les articles chaînés dans les cadres.
pub fn flow(b: &Book, measure: &dyn Fn(&str, &Style) -> f64) -> Flow {
    let mut out = Flow::default();
    let frames: Vec<(&Element, usize)> =
        b.boards.iter().enumerate().flat_map(|(i, bd)| bd.elements.iter().filter(|e| e.kind == "text").map(move |e| (e, i))).collect();
    let place = |out: &mut Flow, el: &Element, body: String| -> String {
        let st = style(&b.identity, &el.level);
        let lh = (st.size * 1.22).ceil();
        let rows = (el.h / lh).floor() as i64;
        let mut rest = body;
        let mut lines = vec![];
        let mut n = 0;
        while n < rows && !rest.is_empty() {
            let (l, r) = wrap(&rest, el.w, &|t| measure(t, &st));
            lines.push(l);
            rest = r;
            n += 1;
        }
        let f = Frame { lines, line_height: lh, font: st.font, size: st.size };
        match out.by_frame.iter_mut().find(|(k, _)| *k == el.id) {
            Some(slot) => slot.1 = f,
            None => out.by_frame.push((el.id.clone(), f)),
        }
        rest
    };
    for (el, _) in frames.iter().filter(|(e, _)| e.flow.is_empty() || !b.stories.iter().any(|s| s.id == e.flow)) {
        place(&mut out, el, el.text.clone());
    }
    for s in &b.stories {
        let mut chain: Vec<&(&Element, usize)> = frames.iter().filter(|(e, _)| e.flow == s.id).collect();
        chain.sort_by(|a, b| a.0.chain.total_cmp(&b.0.chain).then(a.1.cmp(&b.1)));
        let mut rest = s.body.clone();
        for (el, _) in chain {
            rest = place(&mut out, el, rest);
        }
        if !rest.is_empty() {
            match out.unplaced.iter_mut().find(|(k, _)| *k == s.id) {
                Some(slot) => slot.1 = utf16_len(&rest),
                None => out.unplaced.push((s.id.clone(), utf16_len(&rest))),
            }
        }
    }
    out
}

/// `t1` : sommaire (titre, page) des plans qui ne sont pas eux-mêmes un sommaire.
pub fn contents(boards: &[Board]) -> Vec<(String, usize)> {
    boards.iter().enumerate().filter(|(_, b)| b.content != "contents").map(|(i, b)| (b.name.clone(), i + 1)).collect()
}

// ---------------------------------------------------------------- export

/// `n1` : extension d'une image liée.
pub fn extension(source: &str) -> &'static str {
    if source.starts_with("data:image/jpeg") {
        "jpg"
    } else if source.starts_with("data:image/webp") {
        "webp"
    } else {
        "png"
    }
}

/// `r1` : nom de fichier sûr (55 caractères au plus).
pub fn file_name(name: &str, ext: &str) -> String {
    let mut out = String::new();
    for c in name.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)) {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
        } else {
            out.extend(std::iter::repeat_n('-', c.len_utf16()));
        }
    }
    out.truncate(55);
    format!("{out}.{ext}")
}

pub fn asset_path(a: &Asset) -> String {
    format!("Assets/{}", file_name(&format!("{}-{}", a.id, a.name), extension(&a.source)))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SvgOptions {
    pub preview: bool,
    pub at: Option<f64>,
    pub linked: bool,
}

/// `i1` : contenu SVG d'un plan.
pub fn svg_body(b: &Book, index: usize, fl: &Flow, o: SvgOptions) -> String {
    let id = &b.identity;
    let bd = &b.boards[index];
    let mut s = vec![format!(r#"<rect x="0" y="0" width="{}" height="{}" fill="{}"/>"#, js(bd.width), js(bd.height), id.background)];
    if bd.content == "contents" {
        let title = style(id, "title");
        let body = style(id, "body");
        let (left, right) = margins(bd, index);
        s.push(format!(
            r#"<text x="{}" y="{}" fill="{}" font-family="{}" font-size="{}">Sommaire</text>"#,
            js(left),
            js(id.space + title.size),
            id.text,
            escape(font_name(&title.font)),
            js(title.size)
        ));
        for (i, (name, page)) in contents(&b.boards).into_iter().enumerate() {
            let y = 2. * id.space + title.size + body.size + i as f64 * (body.size + 10.);
            let font = escape(font_name(&body.font));
            s.push(format!(
                r#"<text x="{}" y="{y}" fill="{c}" font-family="{font}" font-size="{z}">{}</text><text x="{}" y="{y}" text-anchor="end" fill="{c}" font-family="{font}" font-size="{z}">{page}</text>"#,
                js(left),
                escape(&name),
                js(bd.width - right),
                y = js(y),
                c = id.text,
                z = js(body.size),
            ));
        }
    }
    for el in &bd.elements {
        let t = animate(el, o.at);
        let (l, u, d, f, p) = (t.x, t.y, t.w, t.h, t.opacity);
        let fill = t.fill(id);
        let g = format!(r#"fill="{fill}" opacity="{}""#, js(p));
        let mut out = match t.kind.as_str() {
            "rect" => format!(r#"<rect x="{}" y="{}" width="{}" height="{}" {g}/>"#, js(l), js(u), js(d), js(f)),
            "ellipse" => format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {g}/>"#, js(l + d / 2.), js(u + f / 2.), js(d / 2.), js(f / 2.)),
            "line" => format!(
                r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{fill}" stroke-width="3" opacity="{}"/>"#,
                js(l),
                js(u),
                js(l + d),
                js(u + f),
                js(p)
            ),
            "image" => match b.asset(&t.asset) {
                Some(a) => {
                    let href = if o.linked { asset_path(a) } else { a.source.clone() };
                    format!(
                        r#"<image x="{}" y="{}" width="{}" height="{}" opacity="{}" preserveAspectRatio="none" href="{}"/>"#,
                        js(l),
                        js(u),
                        js(d),
                        js(f),
                        js(p),
                        escape(&href)
                    )
                }
                None => String::new(),
            },
            "text" => match fl.frame(&t.id) {
                Some(fr) => {
                    let spans: String = fr
                        .lines
                        .iter()
                        .enumerate()
                        .map(|(n, line)| format!(r#"<tspan x="{}" y="{}">{}</tspan>"#, js(l), js(u + fr.size + n as f64 * fr.line_height), escape(line)))
                        .collect();
                    format!(r#"<text font-size="{}" font-family="{}" {g}>{spans}</text>"#, js(fr.size), escape(font_name(&fr.font)))
                }
                None => String::new(),
            },
            _ => String::new(),
        };
        if o.preview {
            out.push_str(&format!(r#"<rect class="layout-hit" x="{}" y="{}" width="{}" height="{}" fill="transparent"/>"#, js(l), js(u), js(d), js(f)));
            s.push(format!(r#"<g data-layout-object="{}">{out}</g>"#, t.id));
        } else {
            s.push(out);
        }
    }
    s.concat()
}

/// `v` : fichier SVG autonome d'un plan.
pub fn svg_file(b: &Book, index: usize, fl: &Flow, linked: bool) -> String {
    let bd = &b.boards[index];
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">{}</svg>",
        svg_body(b, index, fl, SvgOptions { linked, ..Default::default() }),
        w = js(bd.width),
        h = js(bd.height)
    )
}

/// Octets d'une image liée (`data:…;base64,`).
pub fn asset_bytes(source: &str) -> Vec<u8> {
    let data = source.split_once(',').map_or("", |(_, d)| d);
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(data).unwrap_or_default()
}

/// `y` : dossier de mise en page (SVG liés, images, JSON du document).
pub fn archive(b: &Book, fl: &Flow) -> anyhow::Result<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    for (i, bd) in b.boards.iter().enumerate() {
        files.push((format!("{}-{}", i + 1, file_name(&bd.name, "svg")), svg_file(b, i, fl, true).into_bytes()));
    }
    for a in &b.assets {
        files.push((asset_path(a), asset_bytes(&a.source)));
    }
    files.push(("Mise en page.json".into(), pretty(&b.to_value()).into_bytes()));
    asterelle_core::zip::stored(&files)
}

/// `JSON.stringify(v, null, 2)`.
pub fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub bleed: f64,
    pub outside: usize,
    pub missing: usize,
    pub unplaced: bool,
    pub fonts: [&'static str; 2],
}

/// `C` : contrôles avant impression (millimètres).
pub fn checks(b: &Book, fl: &Flow) -> Vec<Check> {
    let mm = |px: f64| round(px * 25.4 / 96. * 100. + 1e-8) / 100.;
    b.boards
        .iter()
        .map(|bd| Check {
            name: bd.name.clone(),
            width: mm(bd.width),
            height: mm(bd.height),
            bleed: mm(bd.bleed),
            outside: bd.elements.iter().filter(|e| e.x < 0. || e.y < 0. || e.x + e.w > bd.width || e.y + e.h > bd.height).count(),
            missing: bd.elements.iter().filter(|e| e.kind == "image" && b.asset(&e.asset).is_none()).count(),
            unplaced: bd.elements.iter().any(|e| !e.flow.is_empty() && fl.left(&e.flow).is_some()),
            fonts: [font_name(&b.identity.title), font_name(&b.identity.body)],
        })
        .collect()
}

// ---------------------------------------------------------------- commandes des formulaires

pub const PRESETS: [(&str, &str, [f64; 4]); 4] = [
    ("smooth", "Démarrage et arrêt doux", [0.25, 0.1, 0.25, 1.]),
    ("linear", "Linéaire", [0., 0., 1., 1.]),
    ("easeIn", "Accélérer", [0.42, 0., 1., 1.]),
    ("easeOut", "Ralentir", [0., 0., 0.58, 1.]),
];

/// Une commande d'un formulaire de l'atelier (`FormData` de 0.8.2).
pub struct Command<'a> {
    /// board, object, identity, story, distribute, key, marker, duration.
    pub op: &'a str,
    /// Plan, élément, texte ou index d'image clé modifié (vide : ajout).
    pub target: &'a str,
    /// Plan affiché et élément choisi.
    pub board: &'a str,
    pub object: &'a str,
    /// Éléments cochés (distribution).
    pub checked: &'a [String],
    pub fields: &'a [(String, String)],
    /// « Retirer ».
    pub remove: bool,
}

/// Document modifié, plan et élément à afficher ensuite.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub book: Book,
    pub board: Option<String>,
    pub object: Option<String>,
}

impl Command<'_> {
    fn get(&self, k: &str) -> &str {
        self.fields.iter().rev().find(|(key, _)| key == k).map_or("", |(_, v)| v.as_str())
    }

    fn number(&self, k: &str) -> f64 {
        js_number(&Value::String(self.get(k).to_owned()))
    }

    /// `{ ...base, ...FormData }`.
    fn overlay(&self, mut base: Value) -> Value {
        if let Value::Object(o) = &mut base {
            for (k, v) in self.fields {
                o.insert(k.clone(), Value::String(v.clone()));
            }
        }
        base
    }
}

impl Book {
    /// Plan affiché : celui choisi, sinon le premier.
    pub fn current(&self, id: &str) -> &Board {
        self.boards.iter().find(|b| b.id == id).unwrap_or(&self.boards[0])
    }

    /// `B_` appliqué au document (comme `persist`).
    pub fn normalized(&self) -> Book {
        book(Some(&self.to_value()))
    }

    fn with_board(&self, bd: Board) -> Book {
        let mut out = self.clone();
        for b in &mut out.boards {
            if b.id == bd.id {
                *b = bd.clone();
            }
        }
        out.normalized()
    }
}

/// Applique un formulaire de l'atelier, avec les messages de 0.8.2.
pub fn apply(b: &Book, c: &Command, make_id: &mut dyn FnMut() -> String) -> Result<Outcome, String> {
    let done = |book: Book, board: Option<String>, object: Option<String>| Ok(Outcome { book: book.normalized(), board, object });
    match c.op {
        "board" => {
            let existing = b.boards.iter().find(|x| !c.target.is_empty() && x.id == c.target);
            if c.remove && b.boards.len() < 2 {
                return Err("Un document doit garder au moins un plan de travail.".into());
            }
            if existing.is_none() && b.boards.len() >= 30 {
                return Err("Le document contient déjà 30 plans.".into());
            }
            let fresh = if c.remove {
                None
            } else {
                let mut v = c.overlay(existing.map_or_else(|| json!({}), Board::to_value));
                v["id"] = json!(existing.map_or_else(&mut *make_id, |e| e.id.clone()));
                Some(board(&v)?)
            };
            let mut out = b.clone();
            match existing {
                Some(e) => out.boards = b.boards.iter().filter_map(|x| if x.id == e.id { fresh.clone() } else { Some(x.clone()) }).collect(),
                None => out.boards.extend(fresh.clone()),
            }
            done(out, fresh.map(|f| f.id), None)
        }
        "object" => {
            let cb = b.current(c.board);
            let existing = cb.elements.iter().find(|e| !c.target.is_empty() && e.id == c.target);
            if existing.is_none() && cb.elements.len() >= 100 {
                return Err("Ce plan contient déjà 100 éléments.".into());
            }
            if !c.remove && c.get("name").trim().is_empty() {
                return Err("Renseigne le nom de l’élément.".into());
            }
            let fresh = if c.remove {
                None
            } else {
                let base = existing.cloned().unwrap_or_else(|| element(&json!({ "id": make_id() })));
                let mut v = c.overlay(base.to_value());
                v["opacity"] = if c.get("opacity").trim().is_empty() { json!(base.opacity) } else { json!(c.number("opacity") / 100.) };
                Some(element(&v))
            };
            let mut bd = cb.clone();
            match existing {
                Some(e) => bd.elements = cb.elements.iter().filter_map(|x| if x.id == e.id { fresh.clone() } else { Some(x.clone()) }).collect(),
                None => bd.elements.extend(fresh.clone()),
            }
            let object = fresh.map(|f| f.id);
            Ok(Outcome { book: b.with_board(bd), board: None, object })
        }
        "identity" => {
            let mut out = b.clone();
            out.identity = identity(Some(&c.overlay(json!({}))));
            done(out, None, None)
        }
        "story" => {
            let existing = b.stories.iter().find(|s| !c.target.is_empty() && s.id == c.target);
            let name = c.get("name").trim().to_owned();
            if !c.remove && name.is_empty() {
                return Err("Donne un nom au texte.".into());
            }
            if existing.is_none() && b.stories.len() >= 24 {
                return Err("Ce document contient déjà 24 textes chaînés.".into());
            }
            let story = Story { id: existing.map_or_else(&mut *make_id, |e| e.id.clone()), name, body: c.get("body").to_owned() };
            let mut out = b.clone();
            match existing {
                Some(e) => {
                    out.stories = b.stories.iter().filter_map(|s| if s.id == e.id { (!c.remove).then(|| story.clone()) } else { Some(s.clone()) }).collect();
                    if c.remove {
                        for el in out.boards.iter_mut().flat_map(|bd| bd.elements.iter_mut()).filter(|el| el.flow == e.id) {
                            el.flow.clear();
                        }
                    }
                }
                None => out.stories.push(story),
            }
            done(out, None, None)
        }
        "distribute" => {
            let cb = b.current(c.board);
            let picked: Vec<Rect> = cb.elements.iter().filter(|e| c.checked.contains(&e.id)).map(Element::rect).collect();
            let gap = if c.get("gap").is_empty() { None } else { Some(c.number("gap")) };
            let axis = if c.get("axis") == "y" { 'y' } else { 'x' };
            let moved = distribute(&picked, axis, gap)?;
            let mut bd = cb.clone();
            for el in &mut bd.elements {
                if let Some(r) = moved.iter().find(|r| r.id == el.id) {
                    (el.x, el.y) = (r.x, r.y);
                }
            }
            Ok(Outcome { book: b.with_board(bd), board: None, object: None })
        }
        "key" => {
            let cb = b.current(c.board);
            let Some(el) = cb.elements.iter().find(|e| !c.object.is_empty() && e.id == c.object) else {
                return Err("Choisis un élément dans le plan.".into());
            };
            let index: Option<usize> = c.target.parse().ok();
            let mut keys: Vec<Key> = el.keys.iter().enumerate().filter(|(i, _)| Some(*i) != index).map(|(_, k)| k.clone()).collect();
            if !c.remove {
                let time = c.number("time");
                if keys.iter().any(|k| k.time == time) {
                    return Err("Il y a déjà une image clé à cet instant.".into());
                }
                if keys.len() >= 30 {
                    return Err("Un élément peut contenir jusqu’à 30 images clés.".into());
                }
                let ease = PRESETS.iter().find(|p| p.0 == c.get("curve")).map_or_else(|| std::array::from_fn(|i| c.number(&format!("c{i}"))), |p| p.2);
                keys.push(Key { time, x: c.number("x"), y: c.number("y"), opacity: c.number("opacity") / 100., ease });
            }
            let mut bd = cb.clone();
            for e in &mut bd.elements {
                if e.id == el.id {
                    e.keys = keys.clone();
                }
            }
            Ok(Outcome { book: b.with_board(bd), board: None, object: None })
        }
        "marker" => {
            let name = c.get("name");
            if name.trim().is_empty() || b.markers.len() >= 60 {
                return Err("Indique un nom. La séquence accepte 60 marqueurs.".into());
            }
            let mut out = b.clone();
            out.markers.push(Marker { name: name.to_owned(), at: c.number("at") });
            done(out, None, None)
        }
        "duration" => {
            let t = c.number("duration");
            let keys = b.current(c.board).elements.iter().flat_map(|e| e.keys.iter().map(|k| k.time));
            let floor = b.markers.iter().map(|m| m.at).chain(keys).fold(0., f64::max);
            if t < floor || t.is_nan() {
                return Err("La durée doit garder les marqueurs et les images clés.".into());
            }
            let mut out = b.clone();
            out.duration = t;
            done(out, None, None)
        }
        _ => Err("Commande inconnue.".into()),
    }
}

/// « Générer le sommaire » : le plan existant (`Err` : id à afficher), ou un nouveau plan en tête.
pub fn add_contents(b: &Book, current: &str, make_id: &mut dyn FnMut() -> String) -> Result<Result<Outcome, String>, String> {
    if let Some(c) = b.boards.iter().find(|x| x.content == "contents") {
        return Ok(Err(c.id.clone()));
    }
    if b.boards.len() >= 30 {
        return Err("Le document contient déjà 30 plans.".into());
    }
    let mut v = b.current(current).to_value();
    v["id"] = json!(make_id());
    v["name"] = json!("Sommaire");
    v["content"] = json!("contents");
    v["elements"] = json!([]);
    let fresh = board(&v)?;
    let mut out = b.clone();
    out.boards.insert(0, fresh.clone());
    Ok(Ok(Outcome { book: out.normalized(), board: Some(fresh.id), object: None }))
}

/// Fin d'un glisser : nouvelle position d'un élément.
pub fn move_to(b: &Book, board_id: &str, el: &str, x: f64, y: f64) -> Book {
    let mut bd = b.current(board_id).clone();
    for e in &mut bd.elements {
        if e.id == el {
            (e.x, e.y) = (x, y);
        }
    }
    b.with_board(bd)
}

/// Lien `data:` d'une image chargée (PNG, JPEG ou WebP seulement).
pub fn data_url(bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    let mime = match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpeg",
        image::ImageFormat::WebP => "webp",
        _ => return None,
    };
    Some(format!("data:image/{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// « Charger une image » : nouvelle image liée posée dans le plan comme élément.
pub fn link_image(b: &Book, board_id: &str, file_name: &str, source: &str, make_id: &mut dyn FnMut() -> String) -> Result<Outcome, String> {
    let cb = b.current(board_id);
    if cb.elements.len() >= 100 {
        return Err("Ce plan contient déjà 100 éléments.".into());
    }
    if b.assets.len() >= 24 {
        return Err("Ce document contient déjà 24 images liées.".into());
    }
    if source.len() > 900_000 {
        return Err("Choisis une image plus légère.".into());
    }
    let stem = file_name.rsplit_once('.').map_or(file_name, |(s, _)| s);
    let name = if stem.trim().is_empty() { "Image".to_owned() } else { cut(stem.trim(), 150) };
    let asset = Asset { id: make_id(), name: name.clone(), source: source.to_owned() };
    let el = element(&json!({ "id": make_id(), "type": "image", "name": name, "asset": asset.id }));
    let mut out = b.clone();
    out.assets.push(asset);
    let mut bd = cb.clone();
    bd.elements.push(el.clone());
    out = out.with_board(bd);
    Ok(Outcome { book: out, board: None, object: Some(el.id) })
}
