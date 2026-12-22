//! Cartes de révision d’un projet de cours, au format de la 0.8.2 : un bloc
//! ```` ```asterelle-study ```` dans `<projet>/Révisions/Cartes de révision.md`.
//! Les cartes gardent l’ordre de leurs champs pour que le fichier écrit soit celui de la 0.8.2.

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use asterelle_core::date::{civil_from_days, days_from_civil};
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::study_tools::{Media, Oral, read_media};

static BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mR)^```asterelle-study[ \t]*\r?\n((?s:.)*?)^```[ \t]*$").expect("bloc"));
static BLANK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{([^{}\r\n]+)\}\}").expect("trou"));
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").expect("id"));

pub const TITLE: &str = "Cartes de révision";
/// Texte d’un paquet qui n’existe pas encore.
pub const EMPTY_TEXT: &str = "# Cartes de révision\n";
const MAX_INTERVAL: i64 = 3650;

pub fn deck_path(project_folder: &str) -> String {
    format!("{project_folder}/Révisions/{TITLE}.md")
}

/// Évaluation d’une carte révélée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rating {
    Again,
    Known,
    Easy,
}

pub const RATINGS: [Rating; 3] = [Rating::Again, Rating::Known, Rating::Easy];

impl Rating {
    pub fn key(self) -> &'static str {
        match self {
            Rating::Again => "again",
            Rating::Known => "known",
            Rating::Easy => "easy",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Rating::Again => "À revoir",
            Rating::Known => "Retenu",
            Rating::Easy => "Facile",
        }
    }
    pub fn parse(key: &str) -> Option<Self> {
        RATINGS.into_iter().find(|r| r.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Intervals {
    pub again: i64,
    pub known: i64,
    pub easy: i64,
}

impl Default for Intervals {
    fn default() -> Self {
        Self { again: 1, known: 3, easy: 7 }
    }
}

impl Intervals {
    fn get(&self, r: Rating) -> i64 {
        match r {
            Rating::Again => self.again,
            Rating::Known => self.known,
            Rating::Easy => self.easy,
        }
    }
    pub fn valid(&self) -> bool {
        [self.again, self.known, self.easy].iter().all(|v| (1..=365).contains(v)) && self.again <= self.known && self.known <= self.easy
    }
    fn parse(v: &Value) -> Option<Self> {
        let n = |k: &str| v.get(k).and_then(Value::as_i64).filter(|_| v.get(k).is_some_and(|x| x.is_i64() || x.is_u64()));
        Some(Self { again: n("again")?, known: n("known")?, easy: n("easy")? }).filter(Self::valid)
    }
}

/// Une carte, champs dans l’ordre du fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct Card(pub Map<String, Value>);

impl Card {
    fn str(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or("")
    }
    pub fn id(&self) -> &str {
        self.str("id")
    }
    pub fn is_cloze(&self) -> bool {
        self.str("kind") == "cloze"
    }
    pub fn prompt(&self) -> &str {
        self.str("prompt")
    }
    pub fn answer(&self) -> &str {
        self.str("answer")
    }
    pub fn chapter(&self) -> &str {
        self.str("chapter")
    }
    pub fn due(&self) -> &str {
        self.str("due")
    }
    pub fn context(&self) -> &str {
        self.str("context")
    }
    pub fn interval(&self) -> i64 {
        self.0.get("interval").and_then(Value::as_i64).unwrap_or(0)
    }
    pub fn hints(&self) -> Vec<&str> {
        self.0.get("hints").and_then(Value::as_array).map(|h| h.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
    }
    pub fn choices(&self) -> Vec<(&str, &str)> {
        self.0
            .get("choices")
            .and_then(Value::as_array)
            .map(|c| c.iter().map(|x| (x.get("label").and_then(Value::as_str).unwrap_or(""), x.get("reason").and_then(Value::as_str).unwrap_or(""))).collect())
            .unwrap_or_default()
    }
    fn masked(&self) -> bool {
        self.0.get("media").and_then(|m| m.get("type")).and_then(Value::as_str) == Some("mask")
    }
}

/// Paquet de cartes (`ur`, `yr`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Deck {
    pub intervals: Intervals,
    pub cards: Vec<Card>,
    pub history: Option<Vec<Value>>,
    exam: Option<Value>,
    pub oral: Option<Oral>,
    /// Images et sons des cartes, écrits dans la note.
    pub media: Map<String, Value>,
}

/// Date `AAAA-MM-JJ` qui existe au calendrier.
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !s.chars().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let (y, m, d) = (s[..4].parse::<i64>().unwrap_or(0), s[5..7].parse::<u32>().unwrap_or(0), s[8..].parse::<i64>().unwrap_or(0));
    (1..=12).contains(&m) && civil_from_days(days_from_civil(y, m, d)) == (y, m, d as u32)
}

/// `et` : une date plus `n` jours.
pub fn add_days(date: &str, n: i64) -> String {
    let (y, m, d) = (date[..4].parse::<i64>().unwrap_or(1970), date[5..7].parse::<u32>().unwrap_or(1), date[8..].parse::<i64>().unwrap_or(1));
    let (y, m, d) = civil_from_days(days_from_civil(y, m, d) + n);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Morceaux d’un texte à trous (`gr`) : (texte, est un trou).
pub fn cloze_parts(text: &str) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    let mut last = 0;
    for c in BLANK.captures_iter(text) {
        let (all, inner) = (c.get(0).expect("tout"), c.get(1).expect("trou"));
        if inner.as_str().trim().is_empty() {
            continue;
        }
        if all.start() > last {
            out.push((&text[last..all.start()], false));
        }
        out.push((inner.as_str(), true));
        last = all.end();
    }
    if last < text.len() {
        out.push((&text[last..], false));
    }
    out
}

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

fn cut16(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        used += c.len_utf16();
        if used > n {
            break;
        }
        out.push(c);
    }
    out
}

fn normalize(s: &str) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.split(';').map(str::trim).collect::<Vec<_>>().join(";").to_lowercase()
}

/// `Er` : deux réponses identiques aux espaces et à la casse près.
pub fn same_answer(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

/// Saisie du formulaire de carte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardForm {
    pub cloze: bool,
    pub prompt: String,
    pub answer: String,
    pub chapter: String,
    pub hints: String,
    pub context: String,
    /// Une fausse réponse par ligne, l’explication après « | ».
    pub choices: String,
}

/// Carte validée (`_r`).
#[derive(Clone, Debug, PartialEq)]
pub struct CardInput {
    cloze: bool,
    prompt: String,
    answer: String,
    chapter: String,
    hints: Vec<String>,
    context: String,
    choices: Vec<(String, String)>,
}

pub const BAD_PROMPT: &str = "Écris une question ou un texte de 4 000 caractères maximum.";
pub const BAD_ANSWER: &str = "Écris une réponse de 4 000 caractères maximum.";
pub const NO_BLANK: &str = "Entoure les éléments à cacher avec {{ et }}.";
pub const BAD_CHAPTER: &str = "Raccourcis le chapitre ou les indices.";
pub const BAD_CHOICES: &str = "Choisis au plus cinq propositions différentes de la bonne réponse.";
pub const CARD_GONE: &str = "Cette carte a été supprimée du coffre.";
pub const CARD_CHANGED: &str = "La carte ou son échéance a changé. Passe à la suivante ou relance la séance.";

impl CardForm {
    pub fn validate(&self) -> Result<CardInput, &'static str> {
        let prompt = self.prompt.trim().to_owned();
        let answer = if self.cloze { String::new() } else { self.answer.trim().to_owned() };
        let hints: Vec<String> = self.hints.trim().split('\n').map(|h| h.trim().to_owned()).filter(|h| !h.is_empty()).collect();
        if prompt.is_empty() || len16(&prompt) > 4000 {
            return Err(BAD_PROMPT);
        }
        if !self.cloze && (answer.is_empty() || len16(&answer) > 4000) {
            return Err(BAD_ANSWER);
        }
        if self.cloze && !cloze_parts(&prompt).iter().any(|p| p.1) {
            return Err(NO_BLANK);
        }
        let chapter = match self.chapter.trim() {
            "" => "Général".to_owned(),
            c => c.to_owned(),
        };
        if len16(&chapter) > 80 || hints.iter().any(|h| len16(h) > 1000) || len16(&hints.join("\n")) > 4000 {
            return Err(BAD_CHAPTER);
        }
        let context = cut16(self.context.trim(), 500);
        let choices: Vec<(String, String)> = if self.cloze {
            Vec::new()
        } else {
            self.choices
                .trim()
                .split('\n')
                .map(|line| {
                    let mut parts = line.split('|');
                    let label = cut16(parts.next().unwrap_or("").trim(), 260);
                    let reason = cut16(parts.collect::<Vec<_>>().join("|").trim(), 420);
                    (label, reason)
                })
                .filter(|c| !c.0.is_empty())
                .collect()
        };
        let distinct: HashSet<String> = choices.iter().map(|c| c.0.to_lowercase()).collect();
        if choices.len() > 5 || distinct.len() != choices.len() || choices.iter().any(|c| same_answer(&c.0, &answer)) {
            return Err(BAD_CHOICES);
        }
        Ok(CardInput { cloze: self.cloze, prompt, answer, chapter, hints, context, choices })
    }

    pub fn of(card: &Card) -> Self {
        Self {
            cloze: card.is_cloze(),
            prompt: card.prompt().to_owned(),
            answer: card.answer().to_owned(),
            chapter: card.chapter().to_owned(),
            hints: card.hints().join("\n"),
            context: card.context().to_owned(),
            choices: card.choices().iter().map(|(l, r)| format!("{l} | {r}")).collect::<Vec<_>>().join("\n"),
        }
    }
}

/// `xr` : carte neuve ou modifiée. Changer le type, la question ou la réponse la remet à aujourd’hui.
pub fn make_card(input: &CardInput, today: &str, existing: Option<&Card>, id: &str) -> Card {
    let kind = if input.cloze { "cloze" } else { "qa" };
    let changed = existing.is_some_and(|e| e.str("kind") != kind || e.prompt() != input.prompt || e.answer() != input.answer);
    let keep = existing.filter(|_| !changed);
    let mut m = existing.map(|e| e.0.clone()).unwrap_or_default();
    m.insert("kind".into(), kind.into());
    m.insert("prompt".into(), input.prompt.clone().into());
    m.insert("answer".into(), input.answer.clone().into());
    m.insert("chapter".into(), input.chapter.clone().into());
    m.insert("hints".into(), input.hints.clone().into());
    m.insert("id".into(), id.into());
    m.insert("due".into(), keep.map_or(today, |e| e.due()).into());
    m.insert("interval".into(), keep.map_or(0, Card::interval).into());
    if input.context.is_empty() {
        m.shift_remove("context");
    } else {
        m.insert("context".into(), input.context.clone().into());
    }
    if input.choices.is_empty() {
        m.shift_remove("choices");
    } else {
        m.insert("choices".into(), input.choices.iter().map(|(l, r)| json!({ "label": l, "reason": r })).collect());
    }
    if input.cloze {
        m.shift_remove("media");
    }
    Card(m)
}

/// `Sr` : prochain intervalle en jours.
pub fn next_interval(card: &Card, rating: Rating, intervals: &Intervals) -> i64 {
    match rating {
        Rating::Again => intervals.again,
        _ => MAX_INTERVAL.min(intervals.get(rating).max(card.interval() * if rating == Rating::Easy { 3 } else { 2 })),
    }
}

/// `Cr` : la carte évaluée, avec sa nouvelle échéance.
pub fn rate(card: &Card, rating: Rating, intervals: &Intervals, today: &str) -> Card {
    let interval = next_interval(card, rating, intervals);
    let mut m = card.0.clone();
    m.insert("interval".into(), interval.into());
    m.insert("due".into(), add_days(today, interval).into());
    Card(m)
}

/// Face d’une carte (`Tr`) : question montrée, réponse de référence, texte comparé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub question: String,
    pub solution: String,
    pub comparison: String,
}

pub fn face(card: &Card, reverse: bool) -> Face {
    if card.is_cloze() {
        let parts = cloze_parts(card.prompt());
        return Face {
            question: parts.iter().map(|(t, b)| if *b { "[…]" } else { t }).collect(),
            solution: parts.iter().map(|p| p.0).collect(),
            comparison: parts.iter().filter(|p| p.1).map(|p| p.0.trim()).collect::<Vec<_>>().join(" ; "),
        };
    }
    let reverse = reverse && !card.masked();
    let (q, s) = if reverse { (card.answer(), card.prompt()) } else { (card.prompt(), card.answer()) };
    Face { question: q.to_owned(), solution: s.to_owned(), comparison: s.to_owned() }
}

pub fn queue<'a>(cards: &'a [Card], today: &str, chapter: &str, practice: bool, alternate: bool) -> Vec<&'a Card> {
    queue_with(cards, today, chapter, practice, None, alternate)
}

/// `wr` : cartes dues (ou toutes en entraînement), par échéance ou mélangées ; chapitres alternés sur demande.
pub fn queue_with<'a>(cards: &'a [Card], today: &str, chapter: &str, practice: bool, random: Option<&mut dyn FnMut() -> f64>, alternate: bool) -> Vec<&'a Card> {
    let mut out: Vec<&Card> = cards.iter().filter(|c| (chapter.is_empty() || c.chapter() == chapter) && (practice || c.due() <= today)).collect();
    out.sort_by(|a, b| a.due().cmp(b.due()));
    if let Some(random) = random {
        crate::study_tools::shuffle(&mut out, random);
    }
    if !alternate || !chapter.is_empty() {
        return out;
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut rounds: Vec<Vec<&Card>> = Vec::new();
    for c in out {
        let n = seen.entry(c.chapter()).or_default();
        if rounds.len() <= *n {
            rounds.push(Vec::new());
        }
        rounds[*n].push(c);
        *n += 1;
    }
    rounds.concat()
}

/// `Dr` : étale les cartes en retard, `daily` par jour à partir d’aujourd’hui.
pub fn spread(cards: &[Card], today: &str, daily: usize, chapter: &str) -> Vec<Card> {
    let mut late: Vec<&Card> = cards.iter().filter(|c| c.due() < today && (chapter.is_empty() || c.chapter() == chapter)).collect();
    late.sort_by(|a, b| a.due().cmp(b.due()));
    let plan: BTreeMap<String, String> = late.iter().enumerate().map(|(i, c)| (c.id().to_owned(), add_days(today, (i / daily.max(1)) as i64))).collect();
    cards
        .iter()
        .map(|c| match plan.get(c.id()) {
            Some(due) => {
                let mut m = c.0.clone();
                m.insert("due".into(), due.clone().into());
                Card(m)
            }
            None => c.clone(),
        })
        .collect()
}

fn valid_card(t: &Value, ids: &mut HashSet<String>, media: &Map<String, Value>) -> Option<Card> {
    let m = t.as_object()?;
    let s = |k: &str| m.get(k).and_then(Value::as_str);
    let id = s("id").filter(|i| ID.is_match(i))?;
    let kind = s("kind").filter(|k| *k == "qa" || *k == "cloze")?;
    s("chapter").filter(|c| !c.trim().is_empty())?;
    let prompt = s("prompt").filter(|p| !p.trim().is_empty())?;
    if kind == "qa" {
        s("answer").filter(|a| !a.trim().is_empty())?;
    } else if !cloze_parts(prompt).iter().any(|p| p.1) {
        return None;
    }
    m.get("hints").and_then(Value::as_array).filter(|h| h.iter().all(Value::is_string))?;
    s("due").filter(|d| valid_date(d))?;
    m.get("interval").and_then(Value::as_i64).filter(|i| (0..=MAX_INTERVAL).contains(i) && m["interval"].as_f64().is_some_and(|f| f.fract() == 0.))?;
    if !ids.insert(id.to_owned()) {
        return None;
    }
    if let Some(c) = m.get("context")
        && !c.as_str().is_some_and(|c| len16(c) <= 500)
    {
        return None;
    }
    if let Some(c) = m.get("choices") {
        let ok = c.as_array().is_some_and(|c| {
            c.len() <= 5
                && c.iter().all(|x| {
                    let l = x.get("label").and_then(Value::as_str);
                    let r = x.get("reason").and_then(Value::as_str);
                    matches!((l, r), (Some(l), Some(r)) if !l.is_empty() && len16(l) <= 260 && len16(r) <= 420)
                })
        });
        if !ok {
            return None;
        }
    }
    let mut card = m.clone();
    card.shift_remove("media");
    card.insert("answer".into(), if kind == "qa" { m["answer"].clone() } else { "".into() });
    if let Some(media) = Media::read(m, media) {
        card.insert("media".into(), media.to_json());
    }
    Some(Card(card))
}

impl Deck {
    /// `yr` : `None` si le bloc manque ou n’est pas lisible.
    pub fn parse(text: &str) -> Option<Self> {
        let raw: Value = serde_json::from_str(BLOCK.captures(text)?.get(1)?.as_str()).ok()?;
        if raw.get("version").and_then(Value::as_i64) != Some(1) || raw.get("version").is_some_and(|v| v.as_f64() != Some(1.)) {
            return None;
        }
        let intervals = Intervals::parse(raw.get("intervals")?)?;
        let media = read_media(raw.get("media"));
        let mut ids = HashSet::new();
        let cards = raw.get("cards")?.as_array()?.iter().map(|c| valid_card(c, &mut ids, &media)).collect::<Option<Vec<_>>>()?;
        let history = match raw.get("history") {
            None => None,
            Some(h) => {
                let h = h.as_array()?;
                let kept: Vec<Value> = h
                    .iter()
                    .filter(|e| {
                        e.get("id").and_then(Value::as_str).is_some_and(|i| ID.is_match(i))
                            && e.get("date").and_then(Value::as_str).is_some_and(valid_date)
                            && e.get("chapter").and_then(Value::as_str).is_some_and(|c| len16(c) <= 80)
                            && e.get("rating").and_then(Value::as_str).and_then(Rating::parse).is_some()
                    })
                    .cloned()
                    .collect();
                Some(kept[kept.len().saturating_sub(3000)..].to_vec())
            }
        };
        let exam = raw.get("exam").filter(|e| {
            e.get("date").and_then(Value::as_str).is_some_and(valid_date) && e.get("daily").and_then(Value::as_i64).is_some_and(|d| (1..=100).contains(&d))
        });
        let oral = raw.get("oral").filter(|o| !matches!(o, Value::Null | Value::Bool(false)) && o.as_str() != Some("") && o.as_f64() != Some(0.));
        Some(Self { intervals, cards, history, exam: exam.cloned(), oral: oral.map(Oral::read), media })
    }

    /// Examen prévu : date et cartes par jour.
    pub fn exam(&self) -> Option<(&str, usize)> {
        let e = self.exam.as_ref()?;
        Some((e.get("date")?.as_str()?, e.get("daily")?.as_u64()? as usize))
    }

    pub fn set_exam(&mut self, date: &str, daily: usize) {
        self.exam = Some(json!({ "date": date, "daily": daily }));
    }

    /// Fichier joint d’une carte, avec son contenu en base64.
    pub fn card_media(&self, card: &Card) -> Option<(Media, &str)> {
        let m = Media::read(&card.0, &self.media)?;
        let (Media::Audio { asset } | Media::Mask { asset, .. }) = &m;
        let data = self.media.get(asset)?.as_str()?;
        Some((m, data))
    }

    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("version".into(), 1.into());
        m.insert("intervals".into(), json!({ "again": self.intervals.again, "known": self.intervals.known, "easy": self.intervals.easy }));
        m.insert("cards".into(), self.cards.iter().map(|c| Value::Object(c.0.clone())).collect());
        if let Some(h) = &self.history {
            m.insert("history".into(), Value::Array(h.clone()));
        }
        if let Some(e) = &self.exam {
            m.insert("exam".into(), e.clone());
        }
        if let Some(o) = &self.oral {
            m.insert("oral".into(), o.to_json());
        }
        if !self.media.is_empty() {
            m.insert("media".into(), Value::Object(self.media.clone()));
        }
        Value::Object(m)
    }

    /// `br` : remplace le bloc, ou l’ajoute en fin de note.
    pub fn write_into(&self, text: &str) -> String {
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let block = ["```asterelle-study", &self.to_json().to_string(), "```"].join(nl);
        if let Some(m) = BLOCK.find(text) {
            return format!("{}{}{}", &text[..m.start()], block, &text[m.end()..]);
        }
        let sep = if text.ends_with(nl) { nl.to_owned() } else { nl.repeat(2) };
        format!("{text}{sep}{block}{nl}")
    }

    /// Ajoute une évaluation à l’historique (3 000 au plus).
    pub fn record(&mut self, card: &Card, today: &str, rating: Rating, mistake: Option<&str>) {
        let mut e = json!({ "id": card.id(), "date": today, "chapter": card.chapter(), "rating": rating.key() });
        if let Some(m) = mistake.filter(|m| ["forgot", "confused"].contains(m)).filter(|_| rating == Rating::Again) {
            e["mistake"] = m.into();
        }
        let h = self.history.get_or_insert_with(Vec::new);
        h.push(e);
        if h.len() > 3000 {
            h.drain(..h.len() - 3000);
        }
    }

    pub fn chapters(&self) -> Vec<&str> {
        let mut c: Vec<&str> = self.cards.iter().map(Card::chapter).collect();
        c.sort_by_key(|a| a.to_lowercase());
        c.dedup();
        c
    }

    pub fn due_count(&self, today: &str, chapter: &str) -> usize {
        self.cards.iter().filter(|c| (chapter.is_empty() || c.chapter() == chapter) && c.due() <= today).count()
    }
}

/// « 3 cartes à revoir aujourd’hui », « À jour pour aujourd’hui » ou rien.
pub fn due_line(due: usize, total: usize) -> String {
    match (due, total) {
        (0, 0) => String::new(),
        (0, _) => "À jour pour aujourd’hui".into(),
        (1, _) => "1 carte à revoir aujourd’hui".into(),
        (n, _) => format!("{n} cartes à revoir aujourd’hui"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_blanks() {
        assert!(valid_date("2028-02-29") && !valid_date("2026-02-30") && !valid_date("2026-2-03"));
        assert_eq!(add_days("2026-12-30", 3), "2027-01-02");
        assert_eq!(cloze_parts("a {{ }} b {{c}}"), [("a {{ }} b ", false), ("c", true)]);
    }

    #[test]
    fn due_lines_read_in_french() {
        assert_eq!(due_line(0, 0), "");
        assert_eq!(due_line(0, 4), "À jour pour aujourd’hui");
        assert_eq!(due_line(1, 4), "1 carte à revoir aujourd’hui");
        assert_eq!(due_line(3, 4), "3 cartes à revoir aujourd’hui");
    }
}
