//! Carnet de montage d’un projet vidéo (`Montage.md`, bloc `asterelle-montage`), porté de la 0.8.2 :
//! plans, repères, extraits A/B, titres, sous-titres, chapitres et sous-titres WebVTT, import
//! d’une transcription SRT/VTT et coupe depuis les paroles. La préparation du tournage et l’album
//! photo sont gardés tels quels dans le fichier.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-montage[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static CUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((?:\d{1,2}:)?[0-5]\d:[0-5]\d[.,]\d{3})\s*-->\s*((?:\d{1,2}:)?[0-5]\d:[0-5]\d[.,]\d{3})(?:\s|$)").expect("repère"));
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^<>]*>").expect("balise"));
static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(NOTE|STYLE|REGION)(?:\s|$)").expect("note"));

/// Un jour en millisecondes : borne de tous les temps.
pub const DAY: i64 = 86_400_000;
pub const BAD_SECONDS: &str = "Indique un temps en secondes entre 0 et 86 400.";
pub const BAD_TIME: &str = "Le temps du plan est invalide.";
pub const NO_TITLE: &str = "Donne un titre à cet élément.";
pub const NO_TEXT: &str = "Donne un texte à cet élément.";
pub const END_FIRST: &str = "Place la fin après le début.";
pub const UNREADABLE: &str = "Le carnet de montage est illisible. Ouvre la note Montage pour vérifier son contenu.";
pub const NO_MARKER: &str = "Ajoute un repère pour créer tes chapitres.";
pub const MARKER_ORDER: &str = "Chaque repère doit être placé à un moment distinct, avant la fin de la vidéo.";
pub const NO_SUBTITLE: &str = "Ajoute des sous-titres avant l’export.";
pub const NO_SUBTITLE_IN_CUT: &str = "Aucun sous-titre ne tombe dans cette coupe.";
pub const CUT_TOO_LONG: &str = "Un extrait dépasse la fin de la vidéo choisie.";
pub const BAD_TRANSCRIPT: &str = "Choisis une transcription horodatée avec 1 à 1 500 passages lisibles.";
pub const BIG_TRANSCRIPT: &str = "Choisis un fichier SRT ou VTT de 500 Ko maximum.";
pub const NO_WORDS: &str = "Sélectionne les paroles à retirer.";
pub const WORDS_OUTSIDE: &str = "Les paroles choisies se trouvent en dehors de cette coupe.";
pub const TOO_MANY_PIECES: &str = "Garde au moins un extrait et limite la coupe à 120 extraits.";
pub const MARKER_TAKEN: &str = "Un repère existe déjà à ce moment.";

/// `PD` : la note du carnet dans le dossier du projet.
pub fn book_path(project_folder: &str) -> String {
    format!("{project_folder}/Montage.md")
}

/// `ND` : texte coupé, borné en caractères.
fn clip(v: &Value, max: usize) -> String {
    v.as_str().map(|s| s.trim().chars().take(max).collect()).unwrap_or_default()
}

fn one_line(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in s.chars() {
        if c == '\r' || c == '\n' {
            if !gap {
                out.push(' ');
            }
            gap = true;
        } else {
            out.push(c);
            gap = false;
        }
    }
    out
}

/// `zD` : un temps entier en millisecondes, strictement positif si `positive`.
pub fn time(v: &Value, positive: bool) -> Result<i64, &'static str> {
    let n = v.as_f64().filter(|n| n.fract() == 0. && n.abs() <= 9_007_199_254_740_991.).ok_or(BAD_TIME)? as i64;
    if n < i64::from(positive) || n > DAY {
        return Err(BAD_TIME);
    }
    Ok(n)
}

/// `RD` : secondes tapées (« 12,5 » accepté) vers millisecondes.
pub fn seconds(text: &str) -> Result<i64, &'static str> {
    let t = text.trim().replace(',', ".");
    let n: f64 = if t.is_empty() { f64::NAN } else { t.parse().unwrap_or(f64::NAN) };
    if !n.is_finite() || !(0. ..=86_400.).contains(&n) {
        return Err(BAD_SECONDS);
    }
    Ok((n * 1000.).round() as i64)
}

/// `qD` : `HH:MM:SS.mmm` (les heures ne bouclent pas).
pub fn clock(ms: i64) -> String {
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// Temps court pour l’écran : `m:ss` ou `h:mm:ss`.
pub fn short(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub id: String,
    pub title: String,
    pub length: i64,
    pub place: String,
    pub keywords: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub id: String,
    pub title: String,
    pub at: i64,
}

/// Extrait, titre à incruster ou sous-titre (`VD`).
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub id: String,
    pub title: String,
    pub start: i64,
    pub end: i64,
    /// Extrait : « A » ou « B ».
    pub variant: String,
    /// Titre à incruster : `secondary`, `date`, `anchor`, `style`, `image` gardés tels que lus.
    pub extra: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cuts,
    Titles,
    Subtitles,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Cuts => "cuts",
            Kind::Titles => "titles",
            Kind::Subtitles => "subtitles",
        }
    }
}

/// `BD` pour un plan.
pub fn shot(v: &Value) -> Result<Shot, &'static str> {
    let (id, title) = (clip(&v["id"], 64), one_line(&clip(&v["title"], 100)));
    if id.is_empty() || title.is_empty() {
        return Err(NO_TITLE);
    }
    Ok(Shot { id, title, length: time(&v["length"], true)?, place: clip(&v["place"], 90), keywords: clip(&v["keywords"], 180) })
}

/// `BD` pour un repère.
pub fn marker(v: &Value) -> Result<Marker, &'static str> {
    let (id, title) = (clip(&v["id"], 64), one_line(&clip(&v["title"], 100)));
    if id.is_empty() || title.is_empty() {
        return Err(NO_TITLE);
    }
    Ok(Marker { id, title, at: time(&v["at"], false)? })
}

const ANCHORS: [&str; 3] = ["center", "lower", "upper"];
const STYLES: [&str; 3] = ["dark", "light", "color"];

/// `VD` : extrait, titre ou sous-titre.
pub fn span(v: &Value, kind: Kind) -> Result<Span, &'static str> {
    let id = clip(&v["id"], 64);
    let title = clip(&v["title"], if kind == Kind::Subtitles { 260 } else { 100 });
    if id.is_empty() || title.is_empty() {
        return Err(NO_TEXT);
    }
    let (start, end) = (time(&v["start"], false)?, time(&v["end"], true)?);
    if end <= start {
        return Err(END_FIRST);
    }
    let mut out = Span { id, title, start, end, variant: String::new(), extra: Map::new() };
    match kind {
        Kind::Cuts => out.variant = if v["variant"] == "B" { "B" } else { "A" }.into(),
        Kind::Subtitles => {}
        Kind::Titles => {
            let image = v.get("image").and_then(Value::as_str).unwrap_or("");
            let ok = image.is_empty()
                || (image.len() <= 540_000 && Regex::new(r"^data:image/(?:png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$").expect("image").is_match(image));
            if !ok || v.get("image").is_some_and(|i| !i.is_string() && !i.is_null() && i != false) {
                return Err("Choisis un visuel PNG, JPEG ou WebP de 400 Ko maximum.");
            }
            let pick = |key: &str, list: [&str; 3], or: &str| {
                let s = v[key].as_str().unwrap_or("");
                Value::from(if list.contains(&s) { s } else { or })
            };
            out.extra.insert("secondary".into(), clip(&v["secondary"], 100).into());
            out.extra.insert("date".into(), clip(&v["date"], 40).into());
            out.extra.insert("anchor".into(), pick("anchor", ANCHORS, "center"));
            out.extra.insert("style".into(), pick("style", STYLES, "dark"));
            if !image.is_empty() {
                out.extra.insert("image".into(), image.into());
            }
        }
    }
    Ok(out)
}

impl Span {
    fn to_json(&self, kind: Kind) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), self.id.clone().into());
        m.insert("title".into(), self.title.clone().into());
        m.insert("start".into(), self.start.into());
        m.insert("end".into(), self.end.into());
        match kind {
            Kind::Cuts => {
                m.insert("variant".into(), self.variant.clone().into());
            }
            Kind::Titles => m.extend(self.extra.clone()),
            Kind::Subtitles => {}
        }
        Value::Object(m)
    }
}

/// Carnet de montage lu (`GD`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub shots: Vec<Shot>,
    pub markers: Vec<Marker>,
    pub cuts: Option<Vec<Span>>,
    pub titles: Option<Vec<Span>>,
    pub subtitles: Option<Vec<Span>>,
    /// `production` et `photos`, gardés tels quels.
    pub production: Option<Value>,
    pub photos: Option<Value>,
}

fn unique<T>(items: &[T], key: impl Fn(&T) -> String) -> bool {
    let mut seen = std::collections::HashSet::new();
    items.iter().all(|i| seen.insert(key(i)))
}

impl Book {
    /// `GD` : un carnet absent est vide ; un carnet abîmé est refusé.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let Some(c) = BLOCK.captures(text) else { return Ok(Self::default()) };
        Self::read(c.get(1).map_or("", |m| m.as_str())).ok_or(UNREADABLE)
    }

    fn read(raw: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(raw).ok()?;
        if v["version"] != 1 {
            return None;
        }
        let list = |key: &str, max: usize| v[key].as_array().filter(|a| a.len() <= max);
        let shots: Vec<Shot> = list("shots", 250)?.iter().map(shot).collect::<Result<_, _>>().ok()?;
        let markers: Vec<Marker> = list("markers", 250)?.iter().map(marker).collect::<Result<_, _>>().ok()?;
        if !unique(&shots, |s| s.id.clone()) || !unique(&markers, |m| m.id.clone()) || !unique(&markers, |m| m.at.to_string()) {
            return None;
        }
        let mut book = Book { shots, markers, ..Default::default() };
        for kind in [Kind::Cuts, Kind::Titles, Kind::Subtitles] {
            let Some(raw) = v.get(kind.key()) else { continue };
            let items: Vec<Span> = raw.as_array().filter(|a| a.len() <= 120)?.iter().map(|e| span(e, kind)).collect::<Result<_, _>>().ok()?;
            if !unique(&items, |s| s.id.clone()) {
                return None;
            }
            *book.list_mut(kind) = Some(items);
        }
        book.production = v.get("production").cloned();
        book.photos = v.get("photos").cloned();
        Some(book)
    }

    pub fn list(&self, kind: Kind) -> &[Span] {
        match kind {
            Kind::Cuts => self.cuts.as_deref(),
            Kind::Titles => self.titles.as_deref(),
            Kind::Subtitles => self.subtitles.as_deref(),
        }
        .unwrap_or(&[])
    }

    pub fn list_mut(&mut self, kind: Kind) -> &mut Option<Vec<Span>> {
        match kind {
            Kind::Cuts => &mut self.cuts,
            Kind::Titles => &mut self.titles,
            Kind::Subtitles => &mut self.subtitles,
        }
    }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("version".into(), 1.into());
        let shots: Vec<Value> = self
            .shots
            .iter()
            .map(|s| {
                let mut o = json!({ "id": s.id, "title": s.title, "length": s.length });
                if !s.place.is_empty() {
                    o["place"] = s.place.clone().into();
                }
                if !s.keywords.is_empty() {
                    o["keywords"] = s.keywords.clone().into();
                }
                o
            })
            .collect();
        m.insert("shots".into(), shots.into());
        m.insert("markers".into(), self.markers.iter().map(|k| json!({ "id": k.id, "title": k.title, "at": k.at })).collect::<Vec<_>>().into());
        for kind in [Kind::Cuts, Kind::Titles, Kind::Subtitles] {
            let list = match kind {
                Kind::Cuts => &self.cuts,
                Kind::Titles => &self.titles,
                Kind::Subtitles => &self.subtitles,
            };
            if let Some(items) = list {
                m.insert(kind.key().into(), items.iter().map(|s| s.to_json(kind)).collect::<Vec<_>>().into());
            }
        }
        if let Some(p) = &self.production {
            m.insert("production".into(), p.clone());
        }
        if let Some(p) = &self.photos {
            m.insert("photos".into(), p.clone());
        }
        Value::Object(m)
    }

    /// `KD` : remplace le bloc (ou l’ajoute) en gardant les fins de ligne de la note.
    pub fn write_into(&self, text: &str) -> String {
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let block = format!("```asterelle-montage{nl}{}{nl}```", self.to_json());
        if let Some(m) = BLOCK.find(text) {
            return format!("{}{block}{}", &text[..m.start()], &text[m.end()..]);
        }
        let gap = if text.ends_with(nl) { nl.to_owned() } else { format!("{nl}{nl}") };
        format!("{text}{gap}{block}{nl}")
    }

    /// Ajoute un repère (`markers` de la 0.8.2), refusé s’il tombe sur un repère existant.
    pub fn add_marker(&mut self, id: &str, title: &str, at: i64) -> Result<(), &'static str> {
        let m = marker(&json!({ "id": id, "title": title, "at": at }))?;
        if self.markers.iter().any(|k| k.at == m.at) {
            return Err(MARKER_TAKEN);
        }
        if self.markers.len() >= 250 {
            return Err("Ce carnet contient déjà 250 repères.");
        }
        self.markers.push(m);
        Ok(())
    }

    pub fn add_shot(&mut self, id: &str, title: &str, length: i64, place: &str, keywords: &str) -> Result<(), &'static str> {
        let s = shot(&json!({ "id": id, "title": title, "length": length, "place": place, "keywords": keywords }))?;
        if self.shots.len() >= 250 {
            return Err("Ce carnet contient déjà 250 plans.");
        }
        self.shots.push(s);
        Ok(())
    }

    pub fn add_span(&mut self, kind: Kind, v: &Value) -> Result<(), &'static str> {
        let s = span(v, kind)?;
        let list = self.list_mut(kind).get_or_insert_with(Vec::new);
        if list.len() >= 120 {
            return Err("Cette liste contient déjà 120 éléments.");
        }
        list.push(s);
        Ok(())
    }

    /// Retire un élément de n’importe quelle liste par son identifiant.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.shots.len() + self.markers.len() + [Kind::Cuts, Kind::Titles, Kind::Subtitles].iter().map(|k| self.list(*k).len()).sum::<usize>();
        self.shots.retain(|s| s.id != id);
        self.markers.retain(|m| m.id != id);
        for kind in [Kind::Cuts, Kind::Titles, Kind::Subtitles] {
            if let Some(l) = self.list_mut(kind) {
                l.retain(|s| s.id != id);
            }
        }
        let after = self.shots.len() + self.markers.len() + [Kind::Cuts, Kind::Titles, Kind::Subtitles].iter().map(|k| self.list(*k).len()).sum::<usize>();
        after < before
    }

    /// Fin la plus tardive connue (repères, extraits, sous-titres, titres), pour les chapitres sans vidéo.
    pub fn known_end(&self) -> i64 {
        let spans = [Kind::Cuts, Kind::Titles, Kind::Subtitles].into_iter().flat_map(|k| self.list(k).iter().map(|s| s.end));
        self.markers.iter().map(|m| m.at).chain(spans).max().unwrap_or(0)
    }
}

fn escape(s: &str) -> String {
    one_line(s).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `JD` : chapitres WebVTT ; chaque repère dure jusqu’au suivant ou jusqu’à `duration`.
pub fn chapters(markers: &[Marker], duration: i64) -> Result<String, &'static str> {
    time(&duration.into(), true)?;
    if markers.is_empty() {
        return Err(NO_MARKER);
    }
    let mut sorted = markers.to_vec();
    sorted.sort_by_key(|m| m.at);
    let mut cues = Vec::new();
    for (i, m) in sorted.iter().enumerate() {
        let end = sorted.get(i + 1).map_or(duration, |n| n.at);
        if m.at >= end || end > duration {
            return Err(MARKER_ORDER);
        }
        cues.push(format!("{} --> {}\n{}", clock(m.at), clock(end), escape(&m.title)));
    }
    Ok(format!("WEBVTT\n\n{}\n", cues.join("\n\n")))
}

/// Morceau de la vidéo source gardé dans une coupe.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub start: i64,
    pub end: i64,
    pub title: String,
}

/// `HD` : extraits de la version choisie, ou toute la vidéo s’il n’y en a aucun.
pub fn segments(book: &Book, variant: &str, duration: i64) -> Result<Vec<Segment>, String> {
    time(&duration.into(), true).map_err(str::to_owned)?;
    if book.list(Kind::Cuts).is_empty() {
        return Ok(vec![Segment { start: 0, end: duration, title: "Vidéo source".into() }]);
    }
    let out: Vec<Segment> =
        book.list(Kind::Cuts).iter().filter(|c| c.variant == variant).map(|c| Segment { start: c.start, end: c.end, title: c.title.clone() }).collect();
    if out.is_empty() {
        return Err(format!("Ajoute un extrait à la version {variant}."));
    }
    if out.iter().any(|s| s.end > duration) {
        return Err(CUT_TOO_LONG.into());
    }
    Ok(out)
}

/// `UD` : durée totale d’une coupe.
pub fn total(segments: &[Segment]) -> i64 {
    segments.iter().map(|s| s.end - s.start).sum()
}

/// `WD` : sous-titres WebVTT recalés sur la coupe.
pub fn subtitles_vtt(subtitles: &[Span], segments: &[Segment]) -> Result<String, &'static str> {
    if subtitles.is_empty() {
        return Err(NO_SUBTITLE);
    }
    let mut offset = 0;
    let mut out: Vec<(i64, i64, &str)> = Vec::new();
    for seg in segments {
        for s in subtitles {
            let (a, b) = (s.start.max(seg.start), s.end.min(seg.end));
            if b > a {
                out.push((offset + a - seg.start, offset + b - seg.start, &s.title));
            }
        }
        offset += seg.end - seg.start;
    }
    if out.is_empty() {
        return Err(NO_SUBTITLE_IN_CUT);
    }
    out.sort_by_key(|c| c.0);
    let cues: Vec<String> = out.iter().map(|(a, b, t)| format!("{} --> {}\n{}", clock(*a), clock(*b), escape(t))).collect();
    Ok(format!("WEBVTT\n\n{}\n", cues.join("\n\n")))
}

fn cue_time(s: &str) -> i64 {
    let total = s.replace(',', ".").split(':').map(|p| p.parse::<f64>().unwrap_or(0.)).fold(0., |acc, p| acc * 60. + p);
    (total * 1000.).round() as i64
}

/// `ZD` : passages d’une transcription SRT ou VTT, triés.
pub fn transcript(text: &str) -> Result<Vec<Span>, &'static str> {
    if text.encode_utf16().count() > 500_000 {
        return Err(BIG_TRANSCRIPT);
    }
    let clean = text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n").replace('\r', "\n");
    let blocks = Regex::new(r"\n(?:[ \t\f\v]*\n)+").expect("blocs");
    let mut out: Vec<Span> = Vec::new();
    for block in blocks.split(&clean) {
        let lines: Vec<&str> = block.split('\n').collect();
        let Some(r) = lines.iter().position(|l| CUE.is_match(l.trim())) else { continue };
        if NOTE.is_match(lines[0]) {
            continue;
        }
        let c = CUE.captures(lines[r].trim()).expect("repère");
        let (start, end) = (cue_time(&c[1]), cue_time(&c[2]));
        let words: String = TAG.replace_all(&lines[r + 1..].join(" "), "").trim().chars().take(260).collect();
        if end > start && end <= DAY && !words.is_empty() {
            out.push(Span { id: format!("ligne-{}", out.len() + 1), title: words, start, end, variant: String::new(), extra: Map::new() });
        }
    }
    if out.is_empty() || out.len() > 1500 {
        return Err(BAD_TRANSCRIPT);
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.end.cmp(&b.end)));
    Ok(out)
}

/// `QD` : retire les paroles choisies des extraits ; renvoie les nouveaux extraits de la version.
pub fn cut_words(cuts: &[Segment], words: &[(i64, i64)], variant: &str, mut fresh: impl FnMut() -> String) -> Result<Vec<Span>, &'static str> {
    if words.is_empty() {
        return Err(NO_WORDS);
    }
    let mut sorted = words.to_vec();
    sorted.sort();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (s, e) in sorted {
        match merged.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    let mut touched = false;
    let mut out = Vec::new();
    for cut in cuts {
        let mut from = cut.start;
        let mut n = 0;
        let mut keep = |a: i64, b: i64, out: &mut Vec<Span>| -> Result<(), &'static str> {
            if b > a {
                n += 1;
                out.push(span(&json!({ "id": fresh(), "title": format!("{} · {n}", cut.title), "start": a, "end": b, "variant": variant }), Kind::Cuts)?);
            }
            Ok(())
        };
        for &(s, e) in &merged {
            if e <= from || s >= cut.end {
                continue;
            }
            touched = true;
            keep(from, s.min(cut.end), &mut out)?;
            from = cut.end.min(e);
        }
        keep(from, cut.end, &mut out)?;
    }
    if !touched {
        return Err(WORDS_OUTSIDE);
    }
    if out.is_empty() || out.len() > 120 {
        return Err(TOO_MANY_PIECES);
    }
    Ok(out)
}
