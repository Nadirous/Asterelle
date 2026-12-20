//! « Développer mon activité » du cahier de tests (classe `O4` de la 0.8.2) : dix-neuf
//! rubriques de fiches (`t4`), pipeline des opportunités, devis, cohortes et conversions.
//!
//! Les fiches vivent dans la clé `venture` du bloc `asterelle-business`. `l4` valide une
//! fiche, `u4` relit la partie entière, `d4` change les étapes du pipeline.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::drawing::num;
use crate::finance::js_string;
use crate::layout::{js, round};

/// Sorte de champ d’une fiche (`B2`, `V2`, `H2`, `U2`, `W2`, `G2`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    /// Texte d’une ligne : longueur, requis.
    Text(usize, bool),
    /// Texte de plusieurs lignes (2 000 unités) : requis.
    Long(bool),
    Date,
    /// Nombre : minimum, maximum, pas (1 ou 0,01).
    Number(f64, f64, f64),
    /// Choix dans une liste.
    Options(&'static [(&'static str, &'static str)]),
    /// Lien vers une autre fiche, une preuve, une note ou une étape : cible, requis.
    Link(&'static str, bool),
}

pub struct Sheet {
    pub kind: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub add: &'static str,
    pub fields: &'static [(&'static str, &'static str, Field)],
}

pub const GROUPS: [(&str, &str); 4] =
    [("test", "Comprendre le marché"), ("launch", "Préparer le lancement"), ("sales", "Suivre les clients"), ("market", "Faire connaître le projet")];
pub const CHANNELS: &[(&str, &str)] =
    &[("site", "Site"), ("email", "Courriel"), ("social", "Réseaux sociaux"), ("direct", "Contact direct"), ("event", "Événement"), ("other", "Autre")];
pub const STATES: &[(&str, &str)] = &[("todo", "À faire"), ("going", "En cours"), ("done", "Terminé"), ("blocked", "Bloqué")];
pub const CURRENCIES: &[(&str, &str)] = &[("EUR", "EUR"), ("USD", "USD"), ("CAD", "CAD"), ("CHF", "CHF"), ("GBP", "GBP")];
const ANSWERS: &[(&str, &str)] = &[("invite", "À inviter"), ("sent", "Invitation envoyée"), ("yes", "A accepté"), ("no", "A décliné")];
const PARTS: &[(&str, &str)] =
    &[("partners", "Partenaires"), ("resources", "Ressources"), ("revenue", "Revenus"), ("channel", "Canaux"), ("value", "Valeur"), ("cost", "Coûts")];
/// Étapes du pipeline par défaut (`c4`, identifiants sans accents).
pub const STAGES: [(&str, &str); 3] = [("decouverte", "Découverte"), ("proposition", "Proposition"), ("accord", "Accord")];

const T: Field = Field::Text(180, true);
const L: Field = Field::Long(true);
const LO: Field = Field::Long(false);
const PROOF: Field = Field::Link("proofs", false);
const NOTE: Field = Field::Link("notes", false);
const COUNT: Field = Field::Number(0., 1e6, 1.);
const PRICE: Field = Field::Number(0., 1e8, 0.01);
const CHANNEL: Field = Field::Options(CHANNELS);
const STATE: Field = Field::Options(STATES);
const CURRENCY: Field = Field::Options(CURRENCIES);

pub const SHEETS: [Sheet; 19] = [
    Sheet {
        kind: "problems",
        group: "test",
        title: "Problèmes clients",
        add: "Décrire un problème",
        fields: &[("title", "Frustration", T), ("segment", "Public ou segment", T), ("situation", "Situation observée", L), ("effect", "Conséquence", L), ("proof", "Preuve du cahier", PROOF)],
    },
    Sheet {
        kind: "interviews",
        group: "test",
        title: "Entretiens",
        add: "Noter un entretien",
        fields: &[
            ("title", "Intitulé", T),
            ("participant", "Personne ou source", T),
            ("day", "Date", Field::Date),
            ("questions", "Questions ouvertes, une par ligne", L),
            ("answers", "Réponses et citations", L),
            ("note", "Document lié", NOTE),
        ],
    },
    Sheet {
        kind: "invitations",
        group: "test",
        title: "Recruter des participants",
        add: "Suivre une invitation",
        fields: &[
            ("title", "Participant", T),
            ("segment", "Public ou segment", T),
            ("channel", "Canal", CHANNEL),
            ("state", "Réponse", Field::Options(ANSWERS)),
            ("day", "Prochain contact ou entretien", Field::Date),
            ("context", "Contexte", LO),
        ],
    },
    Sheet {
        kind: "values",
        group: "test",
        title: "Propositions de valeur",
        add: "Écrire une proposition",
        fields: &[
            ("title", "Titre", T),
            ("segment", "Public ou segment", T),
            ("need", "Besoin du public", L),
            ("promise", "Promesse concrète", L),
            ("alternative", "Alternative utilisée aujourd’hui", LO),
            ("proof", "Preuve du cahier", PROOF),
        ],
    },
    Sheet {
        kind: "pages",
        group: "test",
        title: "Préinscriptions",
        add: "Maquetter une page",
        fields: &[
            ("title", "Titre de la page", T),
            ("promise", "Promesse affichée", L),
            ("cta", "Texte du bouton", Field::Text(72, true)),
            ("context", "Informations demandées au visiteur", LO),
        ],
    },
    Sheet {
        kind: "phases",
        group: "launch",
        title: "Plan de lancement",
        add: "Préparer une étape",
        fields: &[
            ("title", "Phase", T),
            ("owner", "Responsable", T),
            ("day", "Échéance", Field::Date),
            ("work", "Travaux à faire", L),
            ("validation", "Validation attendue", L),
            ("state", "État", STATE),
        ],
    },
    Sheet {
        kind: "pilots",
        group: "launch",
        title: "Pilote",
        add: "Ajouter une condition du pilote",
        fields: &[("title", "Élément du pilote", T), ("owner", "Responsable", T), ("success", "Condition de réussite", L), ("blocker", "Obstacle principal", LO), ("state", "État", STATE)],
    },
    Sheet {
        kind: "canvas",
        group: "launch",
        title: "Canvas d’activité",
        add: "Relier un élément à sa preuve",
        fields: &[
            ("title", "Élément du modèle", T),
            ("part", "Partie du modèle", Field::Options(PARTS)),
            ("description", "Description", L),
            ("proof", "Preuve du cahier", Field::Link("proofs", true)),
        ],
    },
    Sheet {
        kind: "suppliers",
        group: "launch",
        title: "Dépendances fournisseurs",
        add: "Renseigner une prestation",
        fields: &[("title", "Prestation", T), ("supplier", "Fournisseur", T), ("fallback", "Solution de remplacement", LO), ("impact", "Impact en cas d’arrêt", L), ("note", "Document lié", NOTE)],
    },
    Sheet {
        kind: "cohorts",
        group: "launch",
        title: "Cohortes clients",
        add: "Ajouter une cohorte",
        fields: &[
            ("title", "Nom de la fiche", T),
            ("day", "Date d’arrivée", Field::Date),
            ("joined", "Arrivées", Field::Number(1., 1e6, 1.)),
            ("active7", "Actifs à 7 jours", COUNT),
            ("active30", "Actifs à 30 jours", COUNT),
            ("context", "Contexte", LO),
        ],
    },
    Sheet {
        kind: "prices",
        group: "launch",
        title: "Décisions de prix",
        add: "Noter une décision de prix",
        fields: &[
            ("title", "Offre ou variante", T),
            ("day", "Date de décision", Field::Date),
            ("currency", "Devise", CURRENCY),
            ("before", "Ancien tarif", PRICE),
            ("after", "Tarif retenu", PRICE),
            ("reason", "Raison et contexte", L),
            ("measure", "Mesure à l’appui", L),
            ("proof", "Preuve du cahier", PROOF),
        ],
    },
    Sheet {
        kind: "contacts",
        group: "sales",
        title: "Prospects",
        add: "Ajouter un prospect",
        fields: &[
            ("title", "Nom ou organisation", T),
            ("origin", "Origine du contact", T),
            ("context", "Pourquoi ce contact est pertinent", L),
            ("contact", "Coordonnée de contact", Field::Text(250, false)),
            ("note", "Document lié", NOTE),
        ],
    },
    Sheet {
        kind: "deals",
        group: "sales",
        title: "Opportunités",
        add: "Créer une opportunité",
        fields: &[
            ("title", "Nom de l’opportunité", T),
            ("contact", "Prospect", Field::Link("contacts", false)),
            ("stage", "Étape", Field::Link("stages", true)),
            ("amount", "Montant estimé", PRICE),
            ("currency", "Devise", CURRENCY),
            ("day", "Prochaine échéance", Field::Date),
            ("next", "Prochaine action", LO),
        ],
    },
    Sheet {
        kind: "products",
        group: "sales",
        title: "Catalogue",
        add: "Ajouter une variante produit",
        fields: &[
            ("title", "Produit", T),
            ("variant", "Nom de la variante", T),
            ("options", "Options, tailles ou couleurs", L),
            ("amount", "Prix unitaire HT", PRICE),
            ("currency", "Devise", CURRENCY),
            ("note", "Document lié", NOTE),
        ],
    },
    Sheet {
        kind: "onboarding",
        group: "sales",
        title: "Accueil des clients",
        add: "Préparer un dossier d’accueil",
        fields: &[
            ("title", "Client et dossier", T),
            ("owner", "Personne référente", T),
            ("tasks", "Étapes à faire, une par ligne", L),
            ("access", "Accès à demander ou vérifier", L),
            ("documents", "Documents à réunir", L),
            ("note", "Document lié", NOTE),
        ],
    },
    Sheet {
        kind: "quotes",
        group: "sales",
        title: "Devis",
        add: "Préparer un devis",
        fields: &[
            ("title", "Nom du devis", T),
            ("client", "Client ou organisation", T),
            ("currency", "Devise", CURRENCY),
            ("day", "Date de création", Field::Date),
            ("valid", "Valable jusqu’au", Field::Date),
            ("terms", "Conditions convenues", L),
            ("tax", "Taux de taxe (%)", Field::Number(0., 100., 0.01)),
        ],
    },
    Sheet {
        kind: "campaigns",
        group: "market",
        title: "Calendrier des campagnes",
        add: "Programmer une publication",
        fields: &[
            ("title", "Sujet", T),
            ("day", "Date de publication", Field::Date),
            ("channel", "Canal", CHANNEL),
            ("owner", "Responsable", T),
            ("state", "État", STATE),
            ("note", "Document lié", NOTE),
        ],
    },
    Sheet {
        kind: "briefs",
        group: "market",
        title: "Briefs de contenu",
        add: "Préparer un brief",
        fields: &[
            ("title", "Sujet", T),
            ("segment", "Public ou segment", T),
            ("objective", "Objectif mesurable", L),
            ("tone", "Ton recherché", T),
            ("format", "Format du support", T),
            ("cta", "Appel à l’action", T),
            ("note", "Document lié", NOTE),
        ],
    },
    Sheet {
        kind: "funnels",
        group: "market",
        title: "Conversions par canal",
        add: "Relever les conversions",
        fields: &[
            ("title", "Période ou campagne", T),
            ("day", "Date du relevé", Field::Date),
            ("channel", "Canal", CHANNEL),
            ("visits", "Visites", COUNT),
            ("requests", "Demandes", COUNT),
            ("sales", "Ventes", COUNT),
        ],
    },
];

/// Rubriques triées par date (`S4`).
pub const BY_DAY: [&str; 7] = ["invitations", "interviews", "phases", "cohorts", "prices", "deals", "campaigns"];
/// Regroupement de l’affichage (`C4`).
pub const GROUP_BY: [(&str, &str); 6] = [("problems", "segment"), ("values", "segment"), ("suppliers", "title"), ("products", "title"), ("canvas", "part"), ("campaigns", "day")];

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]{1,80}$").unwrap());
static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap());

pub fn sheet(kind: &str) -> Option<&'static Sheet> {
    SHEETS.iter().find(|s| s.kind == kind)
}

/// Première rubrique d’un groupe (`w4`).
pub fn first_tool(group: &str) -> &'static str {
    match group {
        "launch" => "phases",
        "sales" => "contacts",
        "market" => "campaigns",
        _ => "problems",
    }
}

/// Nom affiché d’une fiche (`E4`).
pub fn name(item: &Value, kind: &str) -> String {
    js_string(item.get(if kind == "products" { "variant" } else { "title" }))
}

pub fn option_label(options: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    options.iter().find(|o| o.0 == key).map(|o| o.1)
}

fn cut(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for ch in s.chars() {
        used += ch.len_utf16();
        if used > n {
            break;
        }
        out.push(ch);
    }
    out
}

/// `r4` : texte nettoyé, coupé.
fn clip(v: Option<&Value>, n: usize) -> String {
    cut(js_string(v).trim(), n)
}

/// `i4` : date réelle `AAAA-MM-JJ` (année à quatre chiffres sans zéro devant).
pub fn day_ok(s: &str) -> bool {
    if !DAY.is_match(s) {
        return false;
    }
    let (y, m, d) = (s[..4].parse::<i64>().unwrap_or(0), s[5..7].parse::<i64>().unwrap_or(0), s[8..].parse::<i64>().unwrap_or(0));
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    y >= 1000 && (1..=days).contains(&d)
}

fn id_ok(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| ID.is_match(s))
}

/// `Number(x)` de JavaScript.
pub fn js_num(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => {
            let t = s.trim();
            let radix = |p: &str, r: u32| t.strip_prefix(p).or_else(|| t.strip_prefix(&p.to_uppercase())).map(|d| i64::from_str_radix(d, r).map_or(f64::NAN, |v| v as f64));
            if t.is_empty() {
                0.
            } else if let Some(v) = radix("0x", 16).or_else(|| radix("0o", 8)).or_else(|| radix("0b", 2)) {
                v
            } else if t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')) {
                t.parse().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}

/// `o4` : montant en centimes.
fn cents(v: f64) -> f64 {
    round(v * 100.)
}

/// `n4` : une ligne par étape, 40 au plus.
pub fn lines(v: Option<&Value>) -> Vec<String> {
    js_string(v).split('\n').map(str::trim).filter(|s| !s.is_empty()).take(40).map(str::to_owned).collect()
}

/// `l4` : fiche validée.
pub fn card(kind: &str, input: &Map<String, Value>, id: &str) -> Result<Value, String> {
    let sheet = sheet(kind).filter(|_| ID.is_match(id)).ok_or("Choisis une fiche du projet.")?;
    let mut out = Map::new();
    out.insert("id".into(), id.into());
    for (key, label, field) in sheet.fields {
        let max = match field {
            Field::Text(n, _) => *n,
            Field::Long(_) => 2000,
            // `n.max || 600` : la borne d’un nombre sert aussi de longueur.
            Field::Number(_, max, _) => *max as usize,
            _ => 600,
        };
        let r = clip(input.get(*key), max);
        if r.is_empty() {
            let required = !matches!(field, Field::Text(_, false) | Field::Long(false) | Field::Link(_, false));
            if required {
                return Err(format!("Renseigne « {label} »."));
            }
            out.insert((*key).into(), "".into());
            continue;
        }
        let value = match field {
            Field::Date if !day_ok(&r) => return Err("Vérifie la date.".into()),
            Field::Options(options) if !options.iter().any(|o| o.0 == r) => return Err(format!("Choisis « {label} ».")),
            Field::Number(min, max, step) => {
                let a = js_num(Some(&Value::from(r.replacen(',', ".", 1))));
                if !a.is_finite() || a < *min || a > *max || (*step == 1. && a.fract() != 0.) {
                    return Err(format!("Vérifie « {label} »."));
                }
                num(if *step == 0.01 { cents(a) / 100. } else { a })
            }
            _ => Value::from(r),
        };
        out.insert((*key).into(), value);
    }
    let n = |k: &str| out.get(k).and_then(Value::as_f64).unwrap_or(0.);
    if kind == "cohorts" && (n("active7") > n("joined") || n("active30") > n("joined")) {
        return Err("Les clients actifs ne peuvent pas dépasser les arrivées.".into());
    }
    if kind == "funnels" && (n("requests") > n("visits") || n("sales") > n("requests")) {
        return Err("Les ventes, demandes et visites doivent être dans l’ordre du parcours.".into());
    }
    if kind == "quotes" && out["valid"].as_str() < out["day"].as_str() {
        return Err("La validité précède la création du devis.".into());
    }
    match kind {
        "pages" => {
            let views = js_num(input.get("views"));
            let views = if views.is_nan() { 0. } else { views.clamp(0., 1e6) };
            out.insert("views".into(), num(views));
            let signups: Vec<Value> = match input.get("signups") {
                Some(Value::Array(a)) => a
                    .iter()
                    .take(300)
                    .filter_map(|e| {
                        let contact = clip(e.get("contact"), 200);
                        let day = e.get("day").and_then(Value::as_str).filter(|d| day_ok(d))?;
                        (!contact.is_empty()).then(|| json!({"contact": contact, "day": day}))
                    })
                    .collect(),
                _ => vec![],
            };
            out.insert("signups".into(), Value::Array(signups));
        }
        "onboarding" => {
            let tasks = lines(out.get("tasks"));
            let done: Vec<Value> = match input.get("done") {
                Some(Value::Array(a)) => a.iter().filter(|d| d.as_str().is_some_and(|d| tasks.iter().any(|t| t == d))).take(40).cloned().collect(),
                _ => vec![],
            };
            out.insert("done".into(), Value::Array(done));
        }
        "quotes" => {
            let list: Vec<Value> = match input.get("lines") {
                Some(Value::Array(a)) => a
                    .iter()
                    .take(80)
                    .filter_map(|e| {
                        let label = clip(e.get("label"), 200);
                        let (q, u) = (js_num(e.get("quantity")), js_num(e.get("unit")));
                        (id_ok(e.get("id")) && !label.is_empty() && q.is_finite() && q > 0. && q <= 1e5 && (0. ..=1e8).contains(&u))
                            .then(|| json!({"id": e["id"], "label": label, "quantity": num(q), "unit": num(cents(u) / 100.)}))
                    })
                    .collect(),
                _ => vec![],
            };
            out.insert("lines".into(), Value::Array(list));
        }
        _ => {}
    }
    Ok(Value::Object(out))
}

fn default_stages() -> Value {
    Value::Array(STAGES.iter().map(|(id, label)| json!({"id": id, "label": label})).collect())
}

/// `u4` : relit la partie `venture`, fiche par fiche.
pub fn normalize(e: Option<&Value>) -> Value {
    let mut out = Map::new();
    for sheet in &SHEETS {
        let list: Vec<Value> = e
            .and_then(|e| e.get(sheet.kind))
            .and_then(Value::as_array)
            .map_or(&[][..], |a| &a[..a.len().min(300)])
            .iter()
            .filter_map(|x| card(sheet.kind, x.as_object()?, x.get("id")?.as_str()?).ok())
            .collect();
        out.insert(sheet.kind.into(), Value::Array(list));
    }
    let stages: Option<Vec<Value>> = e.and_then(|e| e.get("stages")).and_then(Value::as_array).map(|a| {
        a.iter().take(12).filter(|s| id_ok(s.get("id")) && !clip(s.get("label"), 90).is_empty()).cloned().collect()
    });
    out.insert("stages".into(), match stages {
        Some(s) if !s.is_empty() => Value::Array(s),
        _ => default_stages(),
    });
    Value::Object(out)
}

/// `d4` : nouvelles étapes du pipeline ; une opportunité sans étape va à la première.
pub fn set_stages(data: &Value, text: &str, make_id: &mut dyn FnMut() -> String) -> Result<Value, String> {
    let mut labels: Vec<String> = Vec::new();
    for l in lines(Some(&Value::from(text))) {
        let l = cut(&l, 90);
        if !labels.contains(&l) {
            labels.push(l);
        }
    }
    if labels.is_empty() || labels.len() > 12 {
        return Err("Renseigne entre une et douze étapes du pipeline.".into());
    }
    let old = data["stages"].as_array().cloned().unwrap_or_default();
    let label_of = |s: &Value| js_string(s.get("label"));
    let stages: Vec<Value> = labels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let id = match old.iter().find(|s| label_of(s) == *l) {
                Some(s) => s["id"].clone(),
                None => match old.get(i).filter(|s| !labels.contains(&label_of(s))) {
                    Some(s) => s["id"].clone(),
                    None => Value::from(make_id()),
                },
            };
            json!({"id": id, "label": l})
        })
        .collect();
    let first = stages[0]["id"].clone();
    let deals: Vec<Value> = data["deals"]
        .as_array()
        .map_or(vec![], |a| a.clone())
        .into_iter()
        .map(|d| {
            if stages.iter().any(|s| s["id"] == d["stage"]) {
                d
            } else {
                let mut m = d.as_object().cloned().unwrap_or_default();
                m.insert("stage".into(), first.clone());
                Value::Object(m)
            }
        })
        .collect();
    let mut out = data.as_object().cloned().unwrap_or_default();
    out.insert("stages".into(), Value::Array(stages));
    out.insert("deals".into(), Value::Array(deals));
    Ok(Value::Object(out))
}

/// `f4` : pourcentage à une décimale.
pub fn rate(part: f64, total: f64) -> f64 {
    if total == 0. { 0. } else { round(part / total * 1e3) / 10. }
}

/// `p4` : montant en unités, formaté comme `Intl.NumberFormat('fr-FR', {style: 'currency'})`.
pub fn money(v: f64, currency: &str) -> String {
    // Arrondi au centime sur l’écriture décimale la plus courte, demi vers l’extérieur, comme ICU.
    let s = format!("{}", v.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let digits: Vec<u32> = frac.chars().filter_map(|c| c.to_digit(10)).collect();
    let mut c = int.parse::<i64>().unwrap_or(0) * 100 + i64::from(digits.first().copied().unwrap_or(0)) * 10 + i64::from(digits.get(1).copied().unwrap_or(0));
    if digits.get(2).is_some_and(|d| *d >= 5) {
        c += 1;
    }
    crate::budget::money(if v < 0. { -c } else { c }, currency)
}

/// Totaux d’un devis (`m4`) : hors taxe, taxe, total.
pub struct Totals {
    pub net: f64,
    pub tax: f64,
    pub total: f64,
}

pub fn totals(quote: &Value) -> Totals {
    let net: f64 = quote["lines"].as_array().map_or(0., |l| l.iter().map(|x| round(cents(js_num(x.get("unit"))) * js_num(x.get("quantity")))).sum());
    let tax = round(net * js_num(quote.get("tax")) / 100.);
    Totals { net: net / 100., tax: tax / 100., total: (net + tax) / 100. }
}

/// `g4` : devis en Markdown.
pub fn quote_markdown(quote: &Value) -> String {
    let t = totals(quote);
    let currency = js_string(quote.get("currency"));
    let m = |v: f64| money(v, &currency);
    let s = |k: &str| js_string(quote.get(k));
    let mut out = vec![format!("# {}", s("title")), String::new(), format!("Client · {}", s("client")), format!("Émis le {}", s("day")), format!("Valable jusqu’au {}", s("valid")), String::new()];
    for l in quote["lines"].as_array().map_or(&[][..], Vec::as_slice) {
        let (q, u) = (js_num(l.get("quantity")), js_num(l.get("unit")));
        out.push(format!("- {} · {} × {} · {}", js_string(l.get("label")), js(q), m(u), m(cents(u * q) / 100.)));
    }
    out.extend([
        String::new(),
        format!("Total HT · {}", m(t.net)),
        format!("Taxe {} % · {}", js(js_num(quote.get("tax"))), m(t.tax)),
        format!("Total · {}", m(t.total)),
        String::new(),
        "## Conditions".into(),
        String::new(),
        s("terms"),
        String::new(),
    ]);
    out.join("\n")
}

/// Conversions par canal (`h4`) : libellé, visites, demandes, ventes.
pub fn funnels(list: &[Value]) -> Vec<(String, f64, f64, f64)> {
    let mut out: Vec<(String, String, f64, f64, f64)> = Vec::new();
    for f in list {
        let channel = js_string(f.get("channel"));
        let i = match out.iter().position(|o| o.0 == channel) {
            Some(i) => i,
            None => {
                out.push((channel.clone(), option_label(CHANNELS, &channel).unwrap_or("").to_owned(), 0., 0., 0.));
                out.len() - 1
            }
        };
        out[i].2 += js_num(f.get("visits"));
        out[i].3 += js_num(f.get("requests"));
        out[i].4 += js_num(f.get("sales"));
    }
    out.into_iter().map(|o| (o.1, o.2, o.3, o.4)).collect()
}

/// Fiches d’une rubrique qui contiennent la recherche, triées comme la 0.8.2.
pub fn visible<'a>(data: &'a Value, kind: &str, query: &str) -> Vec<&'a Value> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<&Value> = data[kind]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|x| x.as_object().is_some_and(|m| m.values().filter_map(Value::as_str).collect::<Vec<_>>().join(" ").to_lowercase().contains(&q)))
        .collect();
    if BY_DAY.contains(&kind) {
        out.sort_by(|a, b| js_string(a.get("day")).cmp(&js_string(b.get("day"))).then_with(|| crate::budget::collate(&js_string(a.get("title")), &js_string(b.get("title")))));
    }
    out
}

/// Ajoute, remplace ou retire une fiche (`editor` et `update`).
pub fn set(data: &Value, kind: &str, id: Option<&str>, item: Option<Value>) -> Result<Value, String> {
    let list = data[kind].as_array().cloned().unwrap_or_default();
    if id.is_none() && list.len() >= 300 {
        return Err("Cette rubrique contient déjà 300 fiches.".into());
    }
    let list: Vec<Value> = match id {
        Some(id) => list.into_iter().filter_map(|x| if x["id"].as_str() == Some(id) { item.clone() } else { Some(x) }).collect(),
        None => list.into_iter().chain(item).collect(),
    };
    let mut out = data.as_object().cloned().unwrap_or_default();
    out.insert(kind.into(), Value::Array(list));
    Ok(Value::Object(out))
}

/// Fiche tapée par-dessus l’ancienne : les champs absents du formulaire restent.
pub fn edit(kind: &str, existing: Option<&Value>, fields: &[(String, String)], id: &str) -> Result<Value, String> {
    let mut input = existing.and_then(Value::as_object).cloned().unwrap_or_default();
    for (k, v) in fields {
        input.insert(k.clone(), Value::from(v.clone()));
    }
    card(kind, &input, id)
}

/// Ajoute une ligne à un devis (`line`).
pub fn add_line(quote: &Value, label: &str, quantity: &str, unit: &str, id: &str) -> Result<Value, String> {
    let lines = quote["lines"].as_array().cloned().unwrap_or_default();
    if lines.len() >= 80 {
        return Err("Ce devis contient déjà 80 lignes.".into());
    }
    let mut input = quote.as_object().cloned().unwrap_or_default();
    let mut next = lines.clone();
    next.push(json!({"label": label, "quantity": quantity, "unit": unit, "id": id}));
    input.insert("lines".into(), Value::Array(next));
    let out = card("quotes", &input, &js_string(quote.get("id")))?;
    if out["lines"].as_array().map_or(0, Vec::len) <= lines.len() {
        return Err("Vérifie le libellé et le prix.".into());
    }
    Ok(out)
}

/// Coche ou décoche une étape d’accueil (`tick`).
pub fn tick(item: &Value, index: usize) -> Option<Value> {
    let task = lines(item.get("tasks")).into_iter().nth(index)?;
    let mut out = item.as_object()?.clone();
    let mut done = item["done"].as_array().cloned().unwrap_or_default();
    match done.iter().position(|d| d.as_str() == Some(task.as_str())) {
        Some(i) => {
            done.remove(i);
        }
        None => done.push(task.into()),
    }
    out.insert("done".into(), Value::Array(done));
    Some(Value::Object(out))
}

/// Demande laissée sur une maquette de préinscription (`landing`).
pub fn signup(page: &Value, contact: &str, today: &str) -> Result<Value, String> {
    let contact = contact.trim().to_lowercase();
    let signups = page["signups"].as_array().cloned().unwrap_or_default();
    if signups.iter().any(|s| s["contact"].as_str() == Some(contact.as_str())) {
        return Err("Cette adresse a déjà laissé une demande.".into());
    }
    if signups.len() >= 300 {
        return Err("Cette maquette contient déjà 300 demandes.".into());
    }
    let mut out = page.as_object().cloned().unwrap_or_default();
    let mut next = signups;
    next.push(json!({"contact": contact, "day": today}));
    out.insert("signups".into(), Value::Array(next));
    Ok(Value::Object(out))
}

/// Ouverture de la maquette : une vue de plus.
pub fn viewed(page: &Value) -> Value {
    let mut out = page.as_object().cloned().unwrap_or_default();
    out.insert("views".into(), num(js_num(page.get("views")) + 1.));
    Value::Object(out)
}
