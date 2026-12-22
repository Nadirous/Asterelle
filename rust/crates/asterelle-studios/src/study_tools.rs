//! Outils des révisions de la 0.8.2 : tableau de cartes, progrès, planning d’examen, bilan,
//! préparation d’une épreuve et fichiers joints aux cartes (schéma masqué, prononciation).

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use base64::Engine as _;
use regex::Regex;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::study::{Card, CardForm, Deck, Rating, add_days, make_card};

static ASSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").expect("id"));
static DATA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^data:(image/(?:png|webp|jpeg)|audio/(?:wav|mpeg|ogg|mp4|webm|aac));base64,[A-Za-z0-9+/]+={0,2}$").expect("données"));
/// Longueur la plus grande d’un fichier joint, une fois écrit en base64.
const MAX_DATA: usize = 1_000_000;
const MAX_IMAGE: usize = 12_000_000;
const MAX_AUDIO: usize = 720_000;
const MAX_TABLE: usize = 4_000_000;
/// Zones gardées pour un même schéma.
pub const MAX_ZONES: usize = 12;

/// Confiance dite avant de voir la réponse.
pub const CONFIDENCE: [(&str, &str); 3] = [("low", "Incertain"), ("medium", "Assez sûr"), ("high", "Très sûr")];
pub const MISTAKES: [(&str, &str); 2] = [("forgot", "Oubli"), ("confused", "Confusion")];

// Fichiers joints.

/// Nombre écrit comme en JavaScript : sans « .0 ».
fn number(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

/// `Qn` : fichiers lisibles du paquet.
pub fn read_media(v: Option<&Value>) -> Map<String, Value> {
    let Some(m) = v.and_then(Value::as_object) else { return Map::new() };
    m.iter()
        .take(200)
        .filter(|(k, v)| ASSET.is_match(k) && v.as_str().is_some_and(|s| s.len() <= MAX_DATA && DATA.is_match(s)))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// `$n` : zone en pourcentages, deux décimales.
pub fn region(v: [f64; 4]) -> Option<[f64; 4]> {
    let [x, y, w, h] = v;
    let ok = v.iter().all(|n| n.is_finite()) && x >= 0. && y >= 0. && w >= 2. && h >= 2. && x + w <= 100. && y + h <= 100.;
    ok.then(|| v.map(|n| (n * 100.).round() / 100.))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Media {
    Audio { asset: String },
    Mask { asset: String, region: [f64; 4] },
}

impl Media {
    /// `er` : fichier joint d’une carte, s’il existe dans le paquet.
    pub fn read(card: &Map<String, Value>, media: &Map<String, Value>) -> Option<Self> {
        let m = card.get("media").filter(|_| card.get("kind").and_then(Value::as_str) == Some("qa"))?;
        let asset = m.get("asset").and_then(Value::as_str).filter(|a| ASSET.is_match(a))?.to_owned();
        let data = media.get(&asset).and_then(Value::as_str).unwrap_or("");
        match m.get("type").and_then(Value::as_str) {
            Some("audio") if data.starts_with("data:audio/") => Some(Media::Audio { asset }),
            Some("mask") if data.starts_with("data:image/") => {
                let r = m.get("region")?.as_array().filter(|r| r.len() == 4)?;
                let r: Vec<f64> = r.iter().map(Value::as_f64).collect::<Option<_>>()?;
                Some(Media::Mask { asset, region: region([r[0], r[1], r[2], r[3]])? })
            }
            _ => None,
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Media::Audio { asset } => json!({ "type": "audio", "asset": asset }),
            Media::Mask { asset, region } => json!({ "type": "mask", "asset": asset, "region": region.map(number) }),
        }
    }
}

/// Type et octets d’un fichier joint.
pub fn data_bytes(url: &str) -> Option<(&str, Vec<u8>)> {
    let (mime, data) = url.strip_prefix("data:")?.split_once(";base64,")?;
    Some((mime, base64::engine::general_purpose::STANDARD.decode(data).ok()?))
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// `rr` : schéma réduit à 1 100 px de côté. Le JPEG remplace le WebP de la 0.8.2, qui n’a pas
/// d’encodeur ici ; un dessin transparent est posé sur du blanc.
pub fn prepare_image(bytes: &[u8]) -> Result<String, &'static str> {
    const BAD: &str = "Choisis une image PNG, WebP ou JPEG de moins de 12 Mo.";
    let format = image::guess_format(bytes).ok().filter(|f| matches!(f, image::ImageFormat::Png | image::ImageFormat::WebP | image::ImageFormat::Jpeg));
    if bytes.is_empty() || bytes.len() > MAX_IMAGE {
        return Err(BAD);
    }
    let img = image::load_from_memory_with_format(bytes, format.ok_or(BAD)?).map_err(|_| "L’image est illisible.")?;
    let img = if img.width().max(img.height()) > 1100 { img.resize(1100, 1100, image::imageops::FilterType::Lanczos3) } else { img };
    let mut page = image::RgbaImage::from_pixel(img.width(), img.height(), image::Rgba([255; 4]));
    image::imageops::overlay(&mut page, &img.to_rgba8(), 0, 0);
    let page = image::DynamicImage::ImageRgba8(page).into_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(&page).map_err(|_| "L’image est illisible.")?;
    let url = data_url("image/jpeg", &out);
    if url.len() > MAX_DATA { Err("L’image est encore trop lourde après compression.") } else { Ok(url) }
}

/// `ir` : prononciation, reconnue à son extension.
pub fn prepare_audio(name: &str, bytes: &[u8]) -> Result<String, &'static str> {
    if bytes.is_empty() || bytes.len() > MAX_AUDIO {
        return Err("Choisis une courte prononciation de moins de 720 Ko.");
    }
    let mime = match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "m4a" | "mp4" => "audio/mp4",
        "webm" | "weba" => "audio/webm",
        "aac" => "audio/aac",
        _ => return Err("Choisis un fichier audio WAV, MP3, OGG, M4A, AAC ou WebM."),
    };
    Ok(data_url(mime, bytes))
}

/// Ajoute au paquet les cartes d’un même fichier : une par zone, ou une seule pour un son.
pub fn add_media_cards(deck: &mut Deck, data: String, chapter: &str, prompt: &str, zones: &[(String, Option<[f64; 4]>)], today: &str) -> Result<usize, String> {
    if zones.is_empty() {
        return Err("Garde au moins une zone du schéma.".into());
    }
    let asset = crate::carnet::fresh_id();
    let mut cards = Vec::new();
    for (answer, region) in zones {
        if prompt.trim().is_empty() || answer.trim().is_empty() {
            return Err("Indique la question et la réponse.".into());
        }
        let input = CardForm { prompt: prompt.into(), answer: answer.clone(), chapter: chapter.into(), ..Default::default() }.validate()?;
        let mut card = make_card(&input, today, None, &crate::carnet::fresh_id());
        let media = match region {
            Some(r) => Media::Mask { asset: asset.clone(), region: *r },
            None => Media::Audio { asset: asset.clone() },
        };
        card.0.insert("media".into(), media.to_json());
        cards.push(card);
    }
    deck.media.insert(asset, data.into());
    let n = cards.len();
    deck.cards.extend(cards);
    Ok(n)
}

// Tableau de cartes.

/// `_y` : séparateur de la première ligne, hors guillemets.
fn separator(text: &str) -> char {
    let (mut quoted, mut seen) = (false, HashSet::new());
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '\r' | '\n' if !quoted => break,
            '\t' | ';' | ',' if !quoted => {
                seen.insert(c);
            }
            _ => {}
        }
    }
    ['\t', ';'].into_iter().find(|c| seen.contains(c)).unwrap_or(',')
}

/// `vy` : lignes non vides du tableau, avec leur numéro.
fn table(text: &str, sep: char) -> Result<Vec<(usize, Vec<String>)>, String> {
    let c: Vec<char> = text.chars().collect();
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let (mut quoted, mut closed, mut start, mut line) = (false, false, 1, 1);
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let newline = ch == '\n' || ch == '\r';
        let pair = ch == '\r' && c.get(i + 1) == Some(&'\n');
        if quoted && ch == '"' {
            if c.get(i + 1) == Some(&'"') {
                cell.push('"');
                i += 1;
            } else {
                (quoted, closed) = (false, true);
            }
        } else if quoted {
            if newline {
                i += usize::from(pair);
                line += 1;
            }
            cell.push(if newline { '\n' } else { ch });
        } else if ch == sep || newline {
            row.push(std::mem::take(&mut cell));
            closed = false;
            if newline {
                rows.push((start, std::mem::take(&mut row)));
                i += usize::from(pair);
                line += 1;
                start = line;
            }
        } else if closed {
            if ch != ' ' && ch != '\t' {
                return Err(format!("Données inattendues après un guillemet, ligne {line}."));
            }
        } else if ch == '"' && cell.trim().is_empty() {
            cell.clear();
            quoted = true;
        } else {
            cell.push(ch);
        }
        i += 1;
    }
    if quoted {
        return Err(format!("Un champ entre guillemets est incomplet, ligne {start}."));
    }
    if !cell.is_empty() || !row.is_empty() || closed {
        row.push(cell);
        rows.push((start, row));
    }
    rows.retain(|(_, cells)| cells.iter().any(|c| !c.trim().is_empty()));
    Ok(rows)
}

fn same_key(c: &Card) -> [String; 4] {
    let nfc = |s: &str| s.nfc().collect::<String>();
    [if c.is_cloze() { "cloze" } else { "qa" }.into(), nfc(c.prompt()), nfc(c.answer()), nfc(c.chapter())]
}

/// `yy` : cartes nouvelles du tableau et nombre de doublons laissés de côté.
pub fn import_table(text: &str, existing: &[Card], chapter: &str, today: &str, id: &mut dyn FnMut() -> String) -> Result<(Vec<Card>, usize), String> {
    if text.len() > MAX_TABLE {
        return Err("Le tableau dépasse la limite de 4 Mo du coffre.".into());
    }
    let mut text = text.strip_prefix('\u{feff}').unwrap_or(text);
    while let Some((line, rest)) = text.split_once('\n').filter(|(l, _)| l.chars().all(|c| c == ' ' || c == '\r')) {
        debug_assert!(line.trim().is_empty());
        text = rest;
    }
    let mut rows = table(text, separator(text))?;
    let heading = |s: Option<&String>, words: &[&str]| s.is_some_and(|s| words.contains(&s.trim().to_lowercase().as_str()));
    if rows.first().is_some_and(|(_, c)| heading(c.first(), &["question", "recto", "front"]) && heading(c.get(1), &["réponse", "reponse", "verso", "back", "answer"])) {
        rows.remove(0);
    }
    if rows.is_empty() {
        return Err("Ajoute au moins une ligne avec une question et une réponse.".into());
    }
    let mut seen: HashSet<[String; 4]> = existing.iter().map(same_key).collect();
    let (mut cards, mut twice) = (Vec::new(), 0);
    for (line, cells) in rows {
        if !(2..=4).contains(&cells.len()) {
            return Err(format!("Vérifie les colonnes de la ligne {line}."));
        }
        let own = cells.get(2).map(|c| c.trim()).unwrap_or_default();
        let form = CardForm {
            prompt: cells[0].clone(),
            answer: cells[1].clone(),
            chapter: if own.is_empty() { chapter } else { own }.to_owned(),
            hints: cells.get(3).cloned().unwrap_or_default(),
            ..Default::default()
        };
        let input = form.validate().map_err(|e| format!("Ligne {line} · {e}"))?;
        let card = make_card(&input, today, None, "");
        if seen.insert(same_key(&card)) {
            cards.push(make_card(&input, today, None, &id()));
        } else {
            twice += 1;
        }
    }
    Ok((cards, twice))
}

/// « 3 cartes importées · 1 doublon ignoré »
pub fn import_line(cards: usize, twice: usize) -> String {
    let mut out = format!("{cards} {}", if cards > 1 { "cartes importées" } else { "carte importée" });
    if twice > 0 {
        out += &format!(" · {twice} {}", if twice > 1 { "doublons ignorés" } else { "doublon ignoré" });
    }
    out
}

// Séances.

/// Nombre au hasard entre 0 et 1, pour mélanger.
pub fn random() -> f64 {
    let b = uuid::Uuid::new_v4().into_bytes();
    f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])) / (f64::from(u32::MAX) + 1.)
}

pub fn shuffle<T>(items: &mut [T], random: &mut dyn FnMut() -> f64) {
    for i in (1..items.len()).rev() {
        items.swap(i, (random() * (i + 1) as f64) as usize);
    }
}

/// Cinq cartes au plus, de réponses distinctes, pour associer par paires.
pub fn pairs(cards: &[Card], chapter: &str, random: &mut dyn FnMut() -> f64) -> Result<Vec<Card>, &'static str> {
    let mut all: Vec<Card> = cards.iter().filter(|c| !c.is_cloze() && (chapter.is_empty() || c.chapter() == chapter)).cloned().collect();
    shuffle(&mut all, random);
    let mut seen = HashSet::new();
    all.retain(|c| seen.insert(c.answer().to_owned()));
    all.truncate(5);
    if all.len() < 2 { Err("Choisis au moins deux cartes avec des réponses distinctes.") } else { Ok(all) }
}

/// Avancement d’un chapitre (`Or`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    pub cards: usize,
    pub recalled: usize,
    pub forgot: usize,
    pub confused: usize,
}

/// Réponses d’une journée : retenues, à revoir.
pub type Day = (String, usize, usize);

pub fn progress(deck: &Deck) -> (Vec<(String, Coverage)>, Vec<Day>) {
    let history = deck.history.as_deref().unwrap_or_default();
    let get = |e: &Value, k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let rated: HashSet<String> = history.iter().map(|e| get(e, "id")).collect();
    let mut chapters: Vec<(String, Coverage)> = Vec::new();
    for c in &deck.cards {
        let i = chapters.iter().position(|x| x.0 == c.chapter()).unwrap_or_else(|| {
            chapters.push((c.chapter().to_owned(), Coverage::default()));
            chapters.len() - 1
        });
        chapters[i].1.cards += 1;
        chapters[i].1.recalled += usize::from(c.interval() > 0 || rated.contains(c.id()));
    }
    let mut days: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for e in history {
        let missed = get(e, "rating") == "again";
        let day = days.entry(get(e, "date")).or_default();
        *if missed { &mut day.1 } else { &mut day.0 } += 1;
        if let Some((_, c)) = chapters.iter_mut().find(|x| missed && x.0 == get(e, "chapter")) {
            match get(e, "mistake").as_str() {
                "forgot" => c.forgot += 1,
                "confused" => c.confused += 1,
                _ => {}
            }
        }
    }
    (chapters, days.into_iter().map(|(d, (ok, missed))| (d, ok, missed)).collect())
}

/// Planning avant l’examen (`kr`) : jours avec leurs cartes, et cartes qui n’y tiennent pas.
pub fn exam_plan<'a>(cards: &'a [Card], history: &[Value], exam: &str, daily: usize, today: &str) -> (Vec<(String, Vec<&'a Card>)>, Vec<&'a Card>) {
    let last: BTreeMap<&str, &str> = history.iter().filter_map(|e| Some((e.get("id")?.as_str()?, e.get("rating")?.as_str()?))).collect();
    let rank = |c: &Card| match (last.get(c.id()).copied(), c.interval()) {
        (Some("again"), _) => 0,
        (_, 0) => 1,
        (Some("easy"), _) => 3,
        _ => 2,
    };
    let mut sorted: Vec<&Card> = cards.iter().collect();
    sorted.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.due().cmp(b.due())));
    let (mut days, mut rest): (Vec<(String, Vec<&Card>)>, _) = (Vec::new(), Vec::new());
    for (i, c) in sorted.into_iter().enumerate() {
        let n = i / daily.max(1);
        let date = add_days(today, n as i64);
        if date.as_str() > exam {
            rest.push(c);
            continue;
        }
        if days.len() <= n {
            days.push((date, Vec::new()));
        }
        days[n].1.push(c);
    }
    (days, rest)
}

/// « Lentilles (2) · Ondes (1) »
pub fn chapter_counts(cards: &[&Card]) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for c in cards {
        match counts.iter_mut().find(|x| x.0 == c.chapter()) {
            Some(x) => x.1 += 1,
            None => counts.push((c.chapter(), 1)),
        }
    }
    counts.iter().map(|(c, n)| format!("{c} ({n})")).collect::<Vec<_>>().join(" · ")
}

/// Ligne d’un bilan de séance.
#[derive(Clone, Debug, PartialEq)]
pub struct Line<'a> {
    pub question: &'a str,
    pub chapter: &'a str,
    pub rating: Rating,
    pub ms: u64,
    pub confidence: &'a str,
    pub due: Option<&'a str>,
}

/// `Ar` : bilan de séance en Markdown.
pub fn report(title: &str, lines: &[Line], date: &str) -> String {
    let kept = lines.iter().filter(|l| l.rating != Rating::Again).count();
    let s = |n: usize, one: &'static str, many: &'static str| if n > 1 { many } else { one };
    let mut out = vec![
        format!("# Bilan de révision — {title}"),
        String::new(),
        format!("{date} · {} {} · {kept} {}", lines.len(), s(lines.len(), "carte", "cartes"), s(kept, "retenue", "retenues")),
        String::new(),
    ];
    for l in lines {
        out.push(format!("## {}", l.question.split_whitespace().collect::<Vec<_>>().join(" ")));
        out.push(String::new());
        out.push(format!("- Chapitre : {}", l.chapter));
        out.push(format!("- Évaluation : {}", l.rating.label()));
        out.push(format!("- Temps de rappel : {} s", (l.ms + 500) / 1000));
        if let Some((_, c)) = CONFIDENCE.iter().find(|c| c.0 == l.confidence) {
            out.push(format!("- Confiance avant révélation : {c}"));
        }
        if let Some(d) = l.due {
            out.push(format!("- Prochaine révision : {d}"));
        }
        out.push(String::new());
    }
    out.join("\n")
}

// Préparation d’une épreuve.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Passage {
    pub title: String,
    pub seconds: u32,
    pub actual: u32,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question {
    pub title: String,
    pub answer: String,
    pub ready: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exercise {
    pub title: String,
    pub minutes: u32,
    pub priority: String,
}

/// Rubrique au plus grande : trente éléments.
pub const MAX_ORAL: usize = 30;

/// Champ `oral` du paquet (`Bn`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Oral {
    /// Durée de l’épreuve en minutes, 0 si elle n’est pas dite.
    pub limit: u32,
    pub parts: Vec<Passage>,
    pub questions: Vec<Question>,
    pub exercises: Vec<Exercise>,
}

fn cut(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    };
    let mut used = 0;
    s.trim()
        .chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= max
        })
        .collect()
}

fn whole(v: Option<&Value>, max: u32) -> u32 {
    let n = match v {
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0.),
        Some(v) => v.as_f64().unwrap_or(0.),
        None => 0.,
    };
    n.floor().clamp(0., f64::from(max)) as u32
}

impl Oral {
    pub fn read(v: &Value) -> Self {
        let list = |k: &str| -> Vec<(String, &Value)> {
            let items = v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            items.iter().take(MAX_ORAL).map(|e| (cut(e.get("title"), 240), e)).filter(|e| !e.0.is_empty()).collect()
        };
        Self {
            limit: whole(v.get("limit"), 720),
            parts: list("parts")
                .into_iter()
                .map(|(title, e)| Passage { title, seconds: whole(e.get("seconds"), 3600), actual: whole(e.get("actual"), 36000), note: cut(e.get("note"), 650) })
                .collect(),
            questions: list("questions")
                .into_iter()
                .map(|(title, e)| Question { title, answer: cut(e.get("answer"), 1400), ready: e.get("ready") == Some(&Value::Bool(true)) })
                .collect(),
            exercises: list("exercises")
                .into_iter()
                .map(|(title, e)| Exercise { title, minutes: whole(e.get("minutes"), 720), priority: cut(e.get("priority"), 140) })
                .collect(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "limit": self.limit,
            "parts": self.parts.iter().map(|p| json!({ "title": p.title, "seconds": p.seconds, "actual": p.actual, "note": p.note })).collect::<Vec<_>>(),
            "questions": self.questions.iter().map(|q| json!({ "title": q.title, "answer": q.answer, "ready": q.ready })).collect::<Vec<_>>(),
            "exercises": self.exercises.iter().map(|x| json!({ "title": x.title, "minutes": x.minutes, "priority": x.priority })).collect::<Vec<_>>(),
        })
    }

    pub fn planned(&self) -> u32 {
        self.exercises.iter().map(|e| e.minutes).sum()
    }

    /// « 70 min réparties · 20 min de réserve »
    pub fn budget_line(&self) -> String {
        let used = self.planned();
        match self.limit {
            0 => format!("{used} min réparties"),
            l if l >= used => format!("{used} min réparties · {} min de réserve", l - used),
            l => format!("{used} min réparties · {} min au-delà de la durée", used - l),
        }
    }
}

/// `Gn` : minutes et secondes.
pub fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
