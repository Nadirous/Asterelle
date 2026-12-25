//! « Tables de données » (`vault-tables.mjs` de la 0.8.2) : petites tables typées et liées entre
//! elles, gardées dans une seule note du coffre, avec un formulaire HTML à remplir hors ligne.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

/// Note qui garde les tables.
pub const PATH: &str = "Données/Tables.md";
pub const MAX_TABLES: usize = 24;
pub const MAX_FIELDS: usize = 32;
pub const MAX_ROWS: usize = 500;
pub const MAX_CHOICES: usize = 20;
/// Taille d’un fichier de réponses.
pub const MAX_ANSWERS: usize = 2_000_000;
pub const MAX_NOTE: usize = 4_000_000;

pub const UNREADABLE: &str = "Les tables ne peuvent pas être lues dans le coffre.";
pub const PARTIAL: &str = "Une partie des tables n’est pas lisible : la note reste comme elle est. Ouvre « Données/Tables.md » pour la vérifier.";
pub const TOO_BIG: &str = "La note des tables dépasserait 4 Mo.";
pub const WRONG_FILE: &str = "Ce fichier correspond à un autre formulaire ou contient trop de réponses.";
pub const WRONG_SIZE: &str = "Choisis un fichier JSON de moins de 2 Mo.";
pub const LINKED: &str = "Cette ligne est liée depuis une autre table. Retire d’abord le lien.";
pub const GONE: &str = "Cette table n’est plus disponible.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Text,
    Number,
    Date,
    Choice,
    Check,
    Relation,
}

impl Type {
    pub const ALL: [Self; 6] = [Self::Text, Self::Number, Self::Date, Self::Choice, Self::Check, Self::Relation];

    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Date => "date",
            Self::Choice => "choice",
            Self::Check => "check",
            Self::Relation => "relation",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Texte",
            Self::Number => "Nombre",
            Self::Date => "Date",
            Self::Choice => "Choix",
            Self::Check => "Case à cocher",
            Self::Relation => "Lien vers une autre table",
        }
    }

    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// Ce que chaque type garde en plus de son nom.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Extra {
    Choice { options: Vec<String> },
    Number { min: Option<f64>, max: Option<f64> },
    Relation { target: String },
    None {},
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Field {
    pub id: String,
    pub name: String,
    #[serde(rename = "type", serialize_with = "type_key")]
    pub kind: Type,
    pub required: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

fn type_key<S: serde::Serializer>(kind: &Type, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(kind.key())
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub values: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Table {
    pub id: String,
    pub name: String,
    pub fields: Vec<Field>,
    pub rows: Vec<Row>,
}

/// Champ tel qu’il est saisi.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub name: String,
    pub kind: String,
    pub required: bool,
    pub options: String,
    pub min: String,
    pub max: String,
    pub target: String,
}

static FENCE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?m)^```asterelle-tables\r?\n((?s:.*?))^```[ \t]*\r?$").ok());

fn is_id(value: &str) -> bool {
    (1..=80).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn clean(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

fn choices(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in clean(text, 2500).lines().map(|l| clean(l, 90)).filter(|l| !l.is_empty()) {
        if !out.contains(&line) && out.len() < MAX_CHOICES {
            out.push(line);
        }
    }
    out
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Nombre saisi avec une virgule ou un point.
fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").replace(['\u{a0}', '\u{202f}', ' '], "").parse().ok().filter(|n: &f64| n.is_finite())
}

/// Champ vérifié, prêt à garder.
pub fn field(draft: &Draft, id: &str) -> Result<Field, String> {
    let name = clean(&draft.name, 180);
    let kind = Type::of(&draft.kind).filter(|_| is_id(id) && !name.is_empty()).ok_or("Choisis un nom et un type de champ.")?;
    let extra = match kind {
        Type::Choice => {
            let options = choices(&draft.options);
            if options.len() < 2 {
                return Err("Renseigne au moins deux valeurs possibles.".into());
            }
            Extra::Choice { options }
        }
        Type::Number => {
            let limit = |text: &str| if text.trim().is_empty() { Ok(None) } else { number(text).map(Some).ok_or("Vérifie le minimum et le maximum.") };
            let (min, max) = (limit(&draft.min)?, limit(&draft.max)?);
            if min.zip(max).is_some_and(|(min, max)| max < min) {
                return Err("Vérifie le minimum et le maximum.".into());
            }
            Extra::Number { min, max }
        }
        Type::Relation => {
            let target = clean(&draft.target, 80);
            if !is_id(&target) {
                return Err("Choisis la table liée.".into());
            }
            Extra::Relation { target }
        }
        _ => Extra::None {},
    };
    Ok(Field { id: id.to_owned(), name, kind, required: draft.required, extra })
}

/// Tables lues, et si la note contient des parties qu’elles ne reprennent pas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf {
    pub tables: Vec<Table>,
    /// Une réécriture perdrait quelque chose.
    pub partial: bool,
}

fn read_field(raw: &Value) -> Option<Field> {
    let text = |key: &str| raw[key].as_str().unwrap_or_default().to_owned();
    let limit = |key: &str| match &raw[key] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let options = raw["options"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default();
    let draft = Draft {
        name: text("name"),
        kind: text("type"),
        required: raw["required"] == Value::Bool(true) || raw["required"] == "on",
        options,
        min: limit("min"),
        max: limit("max"),
        target: text("target"),
    };
    field(&draft, raw["id"].as_str()?).ok()
}

fn read_row(raw: &Value, partial: &mut bool) -> Option<Row> {
    let (id, name) = (raw["id"].as_str().filter(|i| is_id(i))?, clean(raw["name"].as_str()?, 180));
    let all = raw["values"].as_object().filter(|_| !name.is_empty())?;
    let values: BTreeMap<String, Value> = all.iter().filter(|(k, v)| is_id(k) && (v.is_string() || v.is_boolean() || v.is_number())).map(|(k, v)| (k.clone(), v.clone())).collect();
    *partial |= values.len() != all.len();
    Some(Row { id: id.to_owned(), name, values })
}

/// Lit les tables de la note.
pub fn read(text: &str) -> Result<Shelf, String> {
    let Some(found) = FENCE.as_ref().and_then(|f| f.captures(text)) else { return Ok(Shelf::default()) };
    let raw: Vec<Value> = serde_json::from_str(&found[1]).map_err(|_| UNREADABLE)?;
    let mut partial = raw.len() > MAX_TABLES;
    let mut tables = vec![];
    let none = vec![];
    for row in raw.iter().take(MAX_TABLES) {
        let (Some(id), name) = (row["id"].as_str().filter(|i| is_id(i)), clean(row["name"].as_str().unwrap_or_default(), 180)) else {
            partial = true;
            continue;
        };
        if name.is_empty() {
            partial = true;
            continue;
        }
        let (all_fields, all_rows) = (row["fields"].as_array().unwrap_or(&none), row["rows"].as_array().unwrap_or(&none));
        let fields: Vec<Field> = all_fields.iter().take(MAX_FIELDS).filter_map(read_field).collect();
        let rows: Vec<Row> = all_rows.iter().take(MAX_ROWS).filter_map(|r| read_row(r, &mut partial)).collect();
        partial |= fields.len() != all_fields.len() || rows.len() != all_rows.len();
        tables.push(Table { id: id.to_owned(), name, fields, rows });
    }
    Ok(Shelf { tables, partial })
}

/// Texte de la note avec ces tables ; le reste de la note ne bouge pas.
pub fn write(text: &str, tables: &[Table]) -> Result<String, String> {
    let json = serde_json::to_string(tables).map_err(|_| UNREADABLE)?;
    let block = format!("```asterelle-tables\n{json}\n```");
    let out = match FENCE.as_ref().and_then(|f| f.find(text)) {
        Some(at) => {
            let end = if at.as_str().ends_with('\r') { at.end() - 1 } else { at.end() };
            format!("{}{block}{}", &text[..at.start()], &text[end..])
        }
        None => format!("{}\n\n{block}\n", if text.trim().is_empty() { "# Tables de données" } else { text.trim_end() }),
    };
    if out.len() > MAX_NOTE { Err(TOO_BIG.into()) } else { Ok(out) }
}

/// Modifie les tables d’une note, sans jamais réécrire une note lue en partie.
pub fn change(text: &str, edit: impl FnOnce(&mut Vec<Table>) -> Result<(), String>) -> Result<String, String> {
    let mut shelf = read(text)?;
    if shelf.partial {
        return Err(PARTIAL.into());
    }
    edit(&mut shelf.tables)?;
    write(text, &shelf.tables)
}

fn is_day(value: &str) -> bool {
    value.len() == 10 && chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok()
}

/// Valeur d’un champ, vérifiée ; `input` est un texte ou un booléen.
pub fn value(field: &Field, input: &Value, tables: &[Table]) -> Result<Value, String> {
    let name = &field.name;
    if field.kind == Type::Check {
        let on = input == &Value::Bool(true) || input == "on";
        return if !on && field.required { Err(format!("Coche « {name} ».")) } else { Ok(on.into()) };
    }
    let text = match input {
        Value::String(s) => clean(s, 1000),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    if text.is_empty() {
        return if field.required { Err(format!("Remplis « {name} ».")) } else { Ok("".into()) };
    }
    match &field.extra {
        Extra::Number { min, max } => {
            let n = number(&text).filter(|n| min.is_none_or(|m| *n >= m) && max.is_none_or(|m| *n <= m)).ok_or_else(|| format!("« {name} » dépasse les limites du champ."))?;
            // Un entier reste écrit comme un entier.
            return Ok(if n.fract() == 0. && n.abs() < 9e15 { Value::from(n as i64) } else { Value::from(n) });
        }
        Extra::Choice { options } if !options.contains(&text) => return Err(format!("Choisis une valeur pour « {name} ».")),
        Extra::Relation { target } if !tables.iter().any(|t| t.id == *target && t.rows.iter().any(|r| r.id == text)) => {
            return Err(format!("Sélectionne un enregistrement valide pour « {name} »."));
        }
        _ => {}
    }
    if field.kind == Type::Date && !is_day(&text) {
        return Err(format!("Vérifie la date de « {name} »."));
    }
    Ok(text.into())
}

fn values(table: &Table, tables: &[Table], given: &BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, String> {
    table.fields.iter().map(|f| Ok((f.id.clone(), value(f, given.get(&f.id).unwrap_or(&Value::Null), tables)?))).collect()
}

fn find<'a>(tables: &'a mut [Table], id: &str) -> Result<&'a mut Table, String> {
    tables.iter_mut().find(|t| t.id == id).ok_or_else(|| GONE.into())
}

pub fn add_table(tables: &mut Vec<Table>, id: &str, name: &str) -> Result<(), String> {
    let name = clean(name, 180);
    if name.is_empty() || tables.len() >= MAX_TABLES {
        return Err("Indique le nom de la table. Le coffre accepte 24 tables.".into());
    }
    tables.push(Table { id: id.to_owned(), name, fields: vec![], rows: vec![] });
    Ok(())
}

pub fn add_field(tables: &mut [Table], table: &str, draft: &Draft) -> Result<(), String> {
    if draft.kind == "relation" && !tables.iter().any(|t| t.id == draft.target && t.id != table) {
        return Err("Choisis la table liée.".into());
    }
    let table = find(tables, table)?;
    if table.fields.len() >= MAX_FIELDS {
        return Err("Une table peut contenir 32 champs.".into());
    }
    table.fields.push(field(draft, &new_id())?);
    Ok(())
}

/// Ajoute une ligne, ou change celle que `id` désigne, à sa place.
pub fn put_row(tables: &mut [Table], table: &str, id: Option<&str>, name: &str, given: &BTreeMap<String, Value>) -> Result<(), String> {
    let name = clean(name, 180);
    let current = find(tables, table)?.clone();
    if name.is_empty() || (id.is_none() && current.rows.len() >= MAX_ROWS) {
        return Err("Renseigne l’intitulé. Une table peut contenir jusqu’à 500 lignes.".into());
    }
    let mut checked = values(&current, tables, given)?;
    let rows = &mut find(tables, table)?.rows;
    match id {
        Some(id) => {
            let row = rows.iter_mut().find(|r| r.id == id).ok_or("Cette ligne n’est plus disponible.")?;
            // Les valeurs d’un champ inconnu restent dans la note.
            let mut kept = std::mem::take(&mut row.values);
            kept.append(&mut checked);
            *row = Row { id: id.to_owned(), name, values: kept };
        }
        None => rows.push(Row { id: new_id(), name, values: checked }),
    }
    Ok(())
}

/// Retire une ligne qu’aucune autre ne désigne.
pub fn remove_row(tables: &mut [Table], table: &str, id: &str) -> Result<(), String> {
    let used = tables.iter().any(|other| {
        other
            .fields
            .iter()
            .filter(|f| matches!(&f.extra, Extra::Relation { target } if target == table))
            .any(|f| other.rows.iter().any(|r| r.values.get(&f.id).is_some_and(|v| v == id)))
    });
    if used {
        return Err(LINKED.into());
    }
    find(tables, table)?.rows.retain(|r| r.id != id);
    Ok(())
}

/// Ajoute les réponses d’un formulaire ; toutes ou aucune.
pub fn import_answers(tables: &mut [Table], table: &str, json: &str) -> Result<usize, String> {
    let current = find(tables, table)?.clone();
    if json.is_empty() || json.len() > MAX_ANSWERS {
        return Err(WRONG_SIZE.into());
    }
    let content: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|_| "Ce fichier n’est pas un fichier de réponses lisible.")?;
    let records = content["records"].as_array().filter(|r| content["table"] == table && current.rows.len() + r.len() <= MAX_ROWS).ok_or(WRONG_FILE)?;
    let mut added = vec![];
    for item in records {
        let name = clean(item["name"].as_str().unwrap_or_default(), 180);
        let given = item["values"].as_object().filter(|_| !name.is_empty()).ok_or("Une réponse est illisible.")?;
        let given = given.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        added.push(Row { id: new_id(), name, values: values(&current, tables, &given)? });
    }
    let count = added.len();
    find(tables, table)?.rows.extend(added);
    Ok(count)
}

/// Changement demandé par un formulaire.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Table { id: String, name: String },
    Field { table: String, draft: Draft },
    Row { table: String, id: Option<String>, name: String, values: BTreeMap<String, Value> },
    RemoveRow { table: String, id: String },
    Answers { table: String, json: String },
}

impl Edit {
    pub fn apply(&self, tables: &mut Vec<Table>) -> Result<(), String> {
        match self {
            Self::Table { id, name } => add_table(tables, id, name),
            Self::Field { table, draft } => add_field(tables, table, draft),
            Self::Row { table, id, name, values } => put_row(tables, table, id.as_deref(), name, values),
            Self::RemoveRow { table, id } => remove_row(tables, table, id),
            Self::Answers { table, json } => import_answers(tables, table, json).map(|_| ()),
        }
    }

    /// Ce que l’application dit une fois l’écriture faite.
    pub fn done(&self) -> &'static str {
        match self {
            Self::Table { .. } => "Table créée",
            Self::Field { .. } => "Champ ajouté",
            Self::Row { .. } => "Ligne enregistrée",
            Self::RemoveRow { .. } => "Ligne retirée",
            Self::Answers { .. } => "Réponses ajoutées",
        }
    }
}

/// Texte d’une cellule.
pub fn shown(field: &Field, value: Option<&Value>, tables: &[Table]) -> String {
    match (&field.extra, value) {
        (_, None | Some(Value::Null)) => String::new(),
        (Extra::Relation { target }, Some(Value::String(id))) if !id.is_empty() => {
            tables.iter().find(|t| t.id == *target).and_then(|t| t.rows.iter().find(|r| r.id == *id)).map_or("Ligne indisponible".into(), |r| r.name.clone())
        }
        (_, Some(Value::Bool(on))) => if *on { "Oui" } else { "Non" }.into(),
        (_, Some(Value::Number(n))) => n.to_string().replace('.', ","),
        (_, Some(Value::String(s))) if field.kind == Type::Date => match s.split('-').collect::<Vec<_>>()[..] {
            [y, m, d] => format!("{d}/{m}/{y}"),
            _ => s.clone(),
        },
        (_, Some(Value::String(s))) => s.clone(),
        (_, Some(other)) => other.to_string(),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn input(field: &Field, tables: &[Table]) -> String {
    let attributes = format!(" name=\"{}\" aria-label=\"{}\"{}", field.id, escape(&field.name), if field.required { " required" } else { "" });
    let select = |options: Vec<(String, String)>| {
        let options: String = options.iter().map(|(id, label)| format!("<option value=\"{}\">{}</option>", escape(id), escape(label))).collect();
        format!("<select{attributes}><option value=\"\">Sélectionner</option>{options}</select>")
    };
    match &field.extra {
        Extra::Choice { options } => select(options.iter().map(|o| (o.clone(), o.clone())).collect()),
        Extra::Relation { target } => select(tables.iter().find(|t| t.id == *target).map(|t| t.rows.iter().map(|r| (r.id.clone(), r.name.clone())).collect()).unwrap_or_default()),
        Extra::Number { min, max } => {
            let limit = |name: &str, v: &Option<f64>| v.map(|v| format!(" {name}=\"{v}\"")).unwrap_or_default();
            format!("<input type=\"number\" step=\"any\"{attributes}{}{}>", limit("min", min), limit("max", max))
        }
        Extra::None {} if field.kind == Type::Check => format!("<input type=\"checkbox\"{attributes}>"),
        Extra::None {} => format!("<input type=\"{}\" maxlength=\"1000\"{attributes}>", if field.kind == Type::Date { "date" } else { "text" }),
    }
}

/// Page HTML autonome : on y répond sans Asterelle, puis on importe le fichier de réponses.
pub fn form_file(table: &Table, tables: &[Table]) -> String {
    let fields: String = table.fields.iter().map(|f| format!("<label>{}{}</label>", escape(&f.name), input(f, tables))).collect();
    include_str!("tables_form.html").replace("{{fields}}", &fields).replace("{{table}}", &table.id).replace("{{name}}", &escape(&table.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(name: &str, kind: &str) -> Draft {
        Draft { name: name.into(), kind: kind.into(), ..Default::default() }
    }

    fn library() -> Vec<Table> {
        let mut t = vec![];
        add_table(&mut t, "auteurs", " Auteurs ").unwrap();
        add_table(&mut t, "livres", "Livres").unwrap();
        put_row(&mut t, "auteurs", None, "Colette", &BTreeMap::new()).unwrap();
        add_field(&mut t, "livres", &Draft { target: "auteurs".into(), required: true, ..draft("Auteur", "relation") }).unwrap();
        add_field(&mut t, "livres", &Draft { min: "0".into(), max: "20,5".into(), ..draft("Note", "number") }).unwrap();
        add_field(&mut t, "livres", &Draft { options: "Lu\nÀ lire\nLu\n".into(), ..draft("État", "choice") }).unwrap();
        add_field(&mut t, "livres", &draft("Fini le", "date")).unwrap();
        add_field(&mut t, "livres", &draft("Prêté", "check")).unwrap();
        t
    }

    fn filled(t: &[Table], values: [&str; 4]) -> BTreeMap<String, Value> {
        t[1].fields.iter().zip(values).map(|(f, v)| (f.id.clone(), v.into())).collect()
    }

    #[test]
    fn typed_rows_are_checked_linked_and_written_back() {
        let mut t = library();
        let colette = t[0].rows[0].id.clone();
        let good = filled(&t, [&colette, "18,5", "Lu", "2026-02-28"]);
        put_row(&mut t, "livres", None, "Sido", &good).unwrap();
        for (bad, message) in [
            (["", "1", "Lu", ""], "Remplis « Auteur »."),
            (["ailleurs", "1", "Lu", ""], "Sélectionne un enregistrement valide pour « Auteur »."),
            ([&colette, "21", "Lu", ""], "« Note » dépasse les limites du champ."),
            ([&colette, "1", "Perdu", ""], "Choisis une valeur pour « État »."),
            ([&colette, "1", "Lu", "2026-02-30"], "Vérifie la date de « Fini le »."),
        ] {
            let given = filled(&t, bad);
            assert_eq!(put_row(&mut t, "livres", None, "Refus", &given).unwrap_err(), message);
        }
        let shown: Vec<String> = t[1].fields.iter().map(|f| shown(f, t[1].rows[0].values.get(&f.id), &t)).collect();
        assert_eq!(shown, ["Colette", "18,5", "Lu", "28/02/2026", "Non"]);
        // La note se relit à l’identique, et le texte autour ne bouge pas.
        let note = write("# Mes données\r\n\r\nTexte à moi", &t).unwrap();
        assert!(note.starts_with("# Mes données\r\n\r\nTexte à moi\n\n```asterelle-tables\n[{\"id\":\"auteurs\",\"name\":\"Auteurs\",\"fields\":[],"));
        assert_eq!(read(&note).unwrap(), Shelf { tables: t.clone(), partial: false });
        // Une ligne désignée ailleurs ne part pas.
        assert_eq!(remove_row(&mut t, "auteurs", &colette).unwrap_err(), LINKED);
        let sido = t[1].rows[0].id.clone();
        remove_row(&mut t, "livres", &sido).unwrap();
        remove_row(&mut t, "auteurs", &colette).unwrap();
        assert!(t.iter().all(|t| t.rows.is_empty()));
    }

    #[test]
    fn tables_of_the_desktop_app_open_and_unknown_parts_are_never_lost() {
        let note = "# Tables de données\n\n```asterelle-tables\n[{\"id\":\"a\",\"name\":\"Livres\",\"fields\":[{\"id\":\"n\",\"name\":\"Note\",\"type\":\"number\",\"required\":false,\"min\":0,\"max\":null}],\"rows\":[{\"id\":\"r\",\"name\":\"Sido\",\"values\":{\"n\":18}}]}]\n```\n";
        let shelf = read(note).unwrap();
        assert!(!shelf.partial);
        assert_eq!(write(note, &shelf.tables).unwrap().replace("\"min\":0.0", "\"min\":0"), note);
        // Un type venu d’une version plus récente : lisible, mais la note n’est pas réécrite.
        let newer = note.replace("\"type\":\"number\"", "\"type\":\"couleur\"");
        assert!(read(&newer).unwrap().partial);
        assert_eq!(change(&newer, |_| Ok(())).unwrap_err(), PARTIAL);
        assert_eq!(read(&note.replace("[{\"id\":\"a\"", "[{oups")).unwrap_err(), UNREADABLE);
        assert_eq!(read("# Rien").unwrap(), Shelf::default());
    }

    #[test]
    fn a_form_is_filled_elsewhere_and_its_answers_come_back_together() {
        let mut t = library();
        t[1].name = "Livres <prêtés>".into();
        let (page, colette) = (form_file(&t[1], &t), t[0].rows[0].id.clone());
        assert!(page.contains("<h1>Livres &lt;prêtés&gt;</h1>") && page.contains("asterelle-form:livres") && page.contains(">Colette</option>"));
        assert!(page.contains("max=\"20.5\"") && !page.contains("{{"));
        let ids: Vec<String> = t[1].fields.iter().map(|f| f.id.clone()).collect();
        let answers = |table: &str, second: &str| {
            serde_json::json!({ "table": table, "records": [
                { "name": "Sido", "values": { &ids[0]: colette, &ids[1]: "12", &ids[4]: "on" } },
                { "name": "Chéri", "values": { &ids[0]: second } },
            ]})
            .to_string()
        };
        assert_eq!(import_answers(&mut t, "livres", &answers("auteurs", &colette)).unwrap_err(), WRONG_FILE);
        assert_eq!(import_answers(&mut t, "livres", &answers("livres", "perdu")).unwrap_err(), "Sélectionne un enregistrement valide pour « Auteur ».");
        assert!(t[1].rows.is_empty(), "une réponse refusée n’en laisse passer aucune");
        assert_eq!(import_answers(&mut t, "livres", &answers("livres", &colette)), Ok(2));
        assert_eq!((t[1].rows[0].values[&ids[1]].clone(), t[1].rows[0].values[&ids[4]].clone()), (12.into(), true.into()));
    }
}
