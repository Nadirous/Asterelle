//! « Cahier de suivi scolaire » (classe `g8` de la 0.8.2) : dictionnaire, notions, chronologie,
//! résultats, rendez-vous, exposé de groupe et temps de travail, gardés sous `school` dans le
//! bloc de `Devoirs.md`.

use serde_json::{Map, Value, json};

use crate::homework::{date_ok, fold, num};
use crate::portfolio::cut;

/// Nature d’un champ (`Jb`, `Zb`, `Yb`, `Xb`, `Qb`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Line(usize),
    Long,
    /// Bornes, et décimales permises ou non.
    Number(f64, f64, bool),
    Date,
    Options(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub input: Input,
    pub required: bool,
}

#[derive(Debug)]
pub struct Section {
    pub key: &'static str,
    pub label: &'static str,
    /// Titre de la rubrique ouverte (`p8`).
    pub title: &'static str,
    pub action: &'static str,
    pub fields: &'static [Field],
}

const fn f(key: &'static str, label: &'static str, input: Input) -> Field {
    Field { key, label, input, required: true }
}

const fn free(key: &'static str, label: &'static str, input: Input) -> Field {
    Field { key, label, input, required: false }
}

const SUBJECT: Field = f("subject", "Matière", Input::Line(80));

/// `e8`.
pub static SECTIONS: [Section; 7] = [
    Section {
        key: "glossary",
        label: "Dictionnaire",
        title: "Définitions par matière",
        action: "Ajouter une définition",
        fields: &[SUBJECT, f("title", "Terme", Input::Line(200)), f("definition", "Définition", Input::Long), f("example", "Exemple court", Input::Long)],
    },
    Section {
        key: "concepts",
        label: "Notions",
        title: "Notions et prérequis",
        action: "Ajouter une notion",
        fields: &[
            SUBJECT,
            f("title", "Notion", Input::Line(200)),
            f("description", "À retenir", Input::Long),
            free("expected", "Prérequis, un par ligne", Input::Long),
            free("known", "Prérequis maîtrisés, un par ligne", Input::Long),
        ],
    },
    Section {
        key: "timeline",
        label: "Chronologie",
        title: "Événements et périodes",
        action: "Ajouter un événement ou une période",
        fields: &[
            f("title", "Événement ou période", Input::Line(200)),
            f("from", "Année de début", Input::Number(-10000., 3000., false)),
            free("to", "Année de fin", Input::Number(-10000., 3000., false)),
            free("description", "Contexte", Input::Long),
        ],
    },
    Section {
        key: "scores",
        label: "Résultats",
        title: "Progression par compétence",
        action: "Ajouter un résultat",
        fields: &[
            SUBJECT,
            f("skill", "Compétence", Input::Line(200)),
            f("title", "Devoir", Input::Line(200)),
            f("day", "Date", Input::Date),
            f("earned", "Points obtenus", Input::Number(0., 1000., true)),
            f("total", "Barème", Input::Number(0.25, 1000., true)),
        ],
    },
    Section {
        key: "meetings",
        label: "Rendez-vous",
        title: "Rendez-vous scolaires",
        action: "Préparer un rendez-vous",
        fields: &[
            f("title", "Personne ou rendez-vous", Input::Line(200)),
            f("day", "Date", Input::Date),
            f("difficulties", "Difficultés à aborder", Input::Long),
            f("works", "Travaux à montrer", Input::Long),
            f("questions", "Questions à poser", Input::Long),
        ],
    },
    Section {
        key: "groups",
        label: "Exposé de groupe",
        title: "Répartition de l’exposé",
        action: "Attribuer une partie",
        fields: &[
            f("title", "Partie de l’exposé", Input::Line(200)),
            f("owner", "Participant", Input::Line(200)),
            f("document", "Document à préparer", Input::Line(300)),
            f("rehearsal", "Date de répétition", Input::Date),
            f("done", "État", Input::Options(&[("todo", "À préparer"), ("done", "Prêt")])),
        ],
    },
    Section {
        key: "sessions",
        label: "Temps de travail",
        title: "Temps par matière",
        action: "Noter une séance",
        fields: &[
            SUBJECT,
            f("day", "Date", Input::Date),
            f("minutes", "Minutes travaillées", Input::Number(1., 720., false)),
            f("effort", "Difficulté", Input::Options(&[("easy", "Facile"), ("medium", "Moyenne"), ("hard", "Difficile")])),
            free("description", "Travail fait", Input::Long),
        ],
    },
];

pub fn section(key: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|s| s.key == key)
}

/// `String(e ?? "")` : texte d’une valeur gardée ou saisie.
pub fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), |f| if f.fract() == 0. { format!("{f:.0}") } else { f.to_string() }),
        Some(v) => v.to_string(),
    }
}

/// `t8` : texte comparable, sans accents ni majuscules.
fn plain(s: &str) -> String {
    fold(s).trim().to_owned()
}

fn id_ok(id: &str) -> bool {
    (1..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `i8` : fiche vérifiée, avec les messages de la 0.8.2. Les nombres acceptent la virgule.
pub fn entry(section_key: &str, get: impl Fn(&str) -> String, id: &str) -> Result<Value, String> {
    let Some(s) = section(section_key).filter(|_| id_ok(id)) else { return Err("Cette fiche n’est plus disponible.".into()) };
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    for field in s.fields {
        let raw = get(field.key).trim().to_owned();
        if raw.is_empty() {
            if field.required {
                return Err(format!("Renseigne « {} ».", field.label));
            }
            out.insert(field.key.into(), json!(""));
            continue;
        }
        let v = match field.input {
            Input::Date => {
                if !date_ok(Some(&json!(raw))) {
                    return Err("Vérifie la date.".into());
                }
                json!(raw)
            }
            Input::Options(options) => {
                if !options.iter().any(|o| o.0 == raw) {
                    return Err(format!("Choisis {}.", field.label.to_lowercase()));
                }
                json!(raw)
            }
            Input::Number(min, max, decimals) => match raw.replace(',', ".").parse::<f64>() {
                Ok(n) if n.is_finite() && (min..=max).contains(&n) && (decimals || n.fract() == 0.) => num(n),
                _ => return Err(format!("Vérifie « {} ».", field.label)),
            },
            Input::Line(max) => json!(cut(&raw, max)),
            Input::Long => json!(cut(&raw, 2000)),
        };
        out.insert(field.key.into(), v);
    }
    let n = |k: &str| out.get(k).and_then(Value::as_f64);
    if section_key == "scores" && n("earned") > n("total") {
        return Err("Les points obtenus dépassent le barème.".into());
    }
    if section_key == "timeline" && n("to").is_some() && n("to") < n("from") {
        return Err("L’année de fin précède le début.".into());
    }
    Ok(Value::Object(out))
}

/// `a8` : cahier lisible, fiches abîmées ignorées, 200 fiches par rubrique.
pub fn clean(v: Option<&Value>) -> Value {
    let mut out = Map::new();
    for s in &SECTIONS {
        let list = v.and_then(|v| v.get(s.key)).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let kept = list.iter().take(200).filter_map(|e| entry(s.key, |k| text(e.get(k)), &text(e.get("id"))).ok()).collect();
        out.insert(s.key.into(), Value::Array(kept));
    }
    Value::Object(out)
}

/// Ajoute, remplace ou retire une fiche ; rend le cahier de devoirs complet.
pub fn apply(book: &Value, key: &str, id: &str, get: impl Fn(&str) -> String, remove: bool, new_id: &str) -> Result<Value, String> {
    let mut school = clean(book.get("school"));
    let Some(list) = school.get_mut(key).and_then(Value::as_array_mut) else { return Err("Cette fiche n’est plus disponible.".into()) };
    let at = list.iter().position(|e| e["id"] == id);
    match at {
        None if !id.is_empty() || remove => return Err("Cette fiche n’est plus disponible.".into()),
        None if list.len() >= 200 => return Err("Cette rubrique contient déjà 200 fiches.".into()),
        None => list.push(entry(key, get, new_id)?),
        Some(i) if remove => {
            list.remove(i);
        }
        Some(i) => list[i] = entry(key, get, id)?,
    }
    let mut next = book.clone();
    next["school"] = school;
    Ok(next)
}

/// Fiches affichées : recherche dans tous les champs, ordre de la rubrique.
pub fn shown(school: &Value, key: &str, query: &str) -> Vec<Value> {
    let q = plain(query);
    let mut list: Vec<Value> = school[key]
        .as_array()
        .map(|a| a.iter().filter(|e| e.as_object().is_some_and(|o| plain(&o.values().map(|v| text(Some(v))).collect::<Vec<_>>().join(" ")).contains(&q))).cloned().collect())
        .unwrap_or_default();
    match key {
        "timeline" => list.sort_by(|a, b| year(a, "from").total_cmp(&year(b, "from"))),
        "groups" => list.sort_by_key(|e| text(e.get("rehearsal"))),
        _ => {}
    }
    list
}

fn lines(v: Option<&Value>) -> Vec<String> {
    text(v).split('\n').map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect()
}

/// `o8` : prérequis d’une notion, maîtrisés ou à revoir.
pub fn needs(e: &Value) -> Vec<(String, bool)> {
    let known: Vec<String> = lines(e.get("known")).iter().map(|l| plain(l)).collect();
    lines(e.get("expected")).into_iter().map(|l| (l.clone(), known.contains(&plain(&l)))).collect()
}

fn year(e: &Value, k: &str) -> f64 {
    e[k].as_f64().unwrap_or(0.)
}

/// `d8` : « 52 av. J.-C. ».
pub fn year_label(n: f64) -> String {
    if n < 0. { format!("{} av. J.-C.", -n) } else { n.to_string() }
}

/// `f8`.
pub fn span_label(e: &Value) -> String {
    let from = year(e, "from");
    match e["to"].as_f64() {
        Some(to) if to != from => format!("{} – {}", year_label(from), year_label(to)),
        _ => year_label(from),
    }
}

/// `s8` : place et longueur de chaque période, en pourcentage de la frise.
pub fn timeline(entries: &[Value]) -> Vec<(Value, f64, f64)> {
    let mut list = entries.to_vec();
    list.sort_by(|a, b| year(a, "from").total_cmp(&year(b, "from")).then_with(|| plain(&text(a.get("title"))).cmp(&plain(&text(b.get("title"))))));
    let end = |e: &Value| e["to"].as_f64().unwrap_or(year(e, "from"));
    let Some(first) = list.first().map(|e| year(e, "from")) else { return vec![] };
    let last = list.iter().map(end).fold(f64::MIN, f64::max);
    let span = (last - first).max(1.);
    list.into_iter()
        .map(|e| {
            let (from, to) = (year(&e, "from"), end(&e));
            (e, 100. * (from - first) / span, 100. * (to - from) / span)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub label: String,
    /// Date, devoir et pourcentage obtenu.
    pub points: Vec<(String, String, f64)>,
}

/// `c8` : progression par matière et compétence.
pub fn progress(entries: &[Value]) -> Vec<Progress> {
    let mut out: Vec<((String, String), Progress)> = vec![];
    for e in entries {
        let (subject, skill) = (text(e.get("subject")), text(e.get("skill")));
        let key = (plain(&subject), plain(&skill));
        let percent = (year(e, "earned") / year(e, "total") * 1000.).round() / 10.;
        let point = (text(e.get("day")), text(e.get("title")), percent);
        match out.iter_mut().find(|p| p.0 == key) {
            Some(p) => p.1.points.push(point),
            None => out.push((key, Progress { label: format!("{subject} · {skill}"), points: vec![point] })),
        }
    }
    out.into_iter()
        .map(|(_, mut p)| {
            p.points.sort_by(|a, b| a.0.cmp(&b.0));
            p
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Worked {
    pub subject: String,
    pub minutes: i64,
    /// Séances faciles, moyennes, difficiles.
    pub efforts: [usize; 3],
}

/// `l8` : temps par matière, du plus long au plus court.
pub fn worked(entries: &[Value]) -> Vec<Worked> {
    let mut out: Vec<Worked> = vec![];
    for e in entries {
        let subject = text(e.get("subject"));
        let i = out.iter().position(|w| plain(&w.subject) == plain(&subject)).unwrap_or_else(|| {
            out.push(Worked { subject, minutes: 0, efforts: [0; 3] });
            out.len() - 1
        });
        out[i].minutes += year(e, "minutes") as i64;
        if let Some(k) = ["easy", "medium", "hard"].iter().position(|k| e["effort"] == *k) {
            out[i].efforts[k] += 1;
        }
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.minutes));
    out
}

/// `m8` : titre d’une fiche.
pub fn entry_title(e: &Value, key: &str) -> String {
    let title = text(e.get("title"));
    if !title.is_empty() {
        return title;
    }
    let base = format!("{} · {}", text(e.get("subject")), text(e.get("day")));
    if key == "sessions" { format!("{base} · {}", crate::homework::duration(year(e, "minutes") as i64)) } else { base }
}
