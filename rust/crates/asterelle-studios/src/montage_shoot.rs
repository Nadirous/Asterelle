//! Préparation du tournage d’un projet vidéo (`production` du carnet de montage de la 0.8.2) :
//! rendez-vous et feuille de service, matériel, repérages photo et plan lumière.

use chrono::NaiveDate;
use serde_json::{Map, Value, json};

pub const NO_NAME: &str = "Donne un nom à cet élément.";
pub const BAD_DAY: &str = "Choisis le jour et l’heure du rendez-vous.";
pub const NO_SHOT: &str = "Choisis le plan lié à cet élément.";
pub const BAD_PLACE: &str = "La position doit se trouver entre 5 et 95 % du plan.";
pub const BAD_PHOTO: &str = "Choisis une photo PNG, JPEG ou WebP de moins de 300 Ko.";
pub const TOO_MANY: &str = "Le carnet de tournage contient trop d’éléments.";
pub const TWICE: &str = "Deux éléments du tournage ont le même identifiant.";
pub const NO_DAY: &str = "Ajoute un rendez-vous pour ce jour.";
/// Taille maximale d’une photo de repérage.
pub const PHOTO_BYTES: usize = 300_000;

pub const GEAR_STATES: [(&str, &str); 4] = [("needed", "À prévoir"), ("reserved", "Réservé"), ("packed", "Dans le sac"), ("returned", "Rendu")];
pub const LIGHT_TYPES: [(&str, &str); 5] = [("subject", "Sujet"), ("key", "Source"), ("soft", "Diffuseur"), ("camera", "Caméra"), ("fill", "Réflecteur")];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Days,
    Gear,
    Locations,
    Lights,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Days, Part::Gear, Part::Locations, Part::Lights];

    pub fn key(self) -> &'static str {
        ["days", "gear", "locations", "lights"][self as usize]
    }

    /// Titre de la fiche.
    pub fn title(self) -> &'static str {
        ["Rendez-vous", "Matériel", "Repérage photo", "Élément du plan lumière"][self as usize]
    }

    pub fn limit(self) -> usize {
        if self == Part::Locations { 10 } else { 100 }
    }
}

/// Libellé d’un état ou d’un type, premier choix par défaut.
pub fn label(list: &[(&'static str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|(k, _)| *k == id).map_or("", |(_, l)| l)
}

fn clip(v: &Value, max: usize) -> String {
    v.as_str().map(|s| s.trim().chars().take(max).collect()).unwrap_or_default()
}

fn is_photo(data: &str) -> bool {
    let Some(rest) = ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,"].iter().find_map(|p| data.strip_prefix(p)) else { return false };
    let body = rest.trim_end_matches('=');
    rest.len() - body.len() <= 2 && !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

/// `productionEntry` : une fiche vérifiée et bornée, prête à être écrite.
pub fn entry(part: Part, v: &Value) -> Result<Value, &'static str> {
    let (id, name) = (clip(&v["id"], 72), clip(&v["name"], 90));
    if id.is_empty() || name.is_empty() {
        return Err(NO_NAME);
    }
    let pick = |list: &[(&str, &str)], v: &Value, or: &str| v.as_str().filter(|s| list.iter().any(|(k, _)| k == s)).unwrap_or(or).to_owned();
    let mut out = Map::new();
    let mut put = |key: &str, value: Value| out.insert(key.into(), value);
    put("id", id.into());
    put("name", name.into());
    match part {
        Part::Days => {
            let (date, time) = (clip(&v["date"], 10), clip(&v["time"], 5));
            let day = date.len() == 10 && NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_ok_and(|d| d.to_string() == date);
            let hour = time.len() == 5 && chrono::NaiveTime::parse_from_str(&time, "%H:%M").is_ok_and(|t| t.format("%H:%M").to_string() == time);
            if !day || !hour {
                return Err(BAD_DAY);
            }
            put("date", date.into());
            put("time", time.into());
            put("place", clip(&v["place"], 120).into());
            put("contact", clip(&v["contact"], 180).into());
            put("notes", clip(&v["notes"], 320).into());
        }
        Part::Gear => {
            for key in ["owner", "lender", "returner"] {
                put(key, clip(&v[key], 105).into());
            }
            put("state", pick(&GEAR_STATES, &v["state"], "needed").into());
        }
        Part::Locations | Part::Lights => {
            let shot = clip(&v["shot"], 64);
            if shot.is_empty() {
                return Err(NO_SHOT);
            }
            put("shot", shot.into());
            if part == Part::Locations {
                let image = match &v["image"] {
                    Value::Null | Value::Bool(false) => "",
                    Value::String(s) => s,
                    _ => return Err(BAD_PHOTO),
                };
                if image.len() > 420_000 || !image.is_empty() && !is_photo(image) {
                    return Err(BAD_PHOTO);
                }
                put("image", image.into());
                put("access", clip(&v["access"], 320).into());
                put("notes", clip(&v["notes"], 320).into());
            } else {
                let place = |v: &Value| {
                    let n = v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())?;
                    (n.fract() == 0. && (5. ..=95.).contains(&n)).then_some(n as i64)
                };
                let (Some(x), Some(y)) = (place(&v["x"]), place(&v["y"])) else { return Err(BAD_PLACE) };
                put("type", pick(&LIGHT_TYPES, &v["type"], "key").into());
                put("x", x.into());
                put("y", y.into());
                put("notes", clip(&v["notes"], 200).into());
            }
        }
    }
    Ok(Value::Object(out))
}

/// `productionBook` : les quatre listes, vérifiées.
pub fn book(v: Option<&Value>) -> Result<Value, &'static str> {
    let mut out = json!({ "days": [], "gear": [], "locations": [], "lights": [] });
    let Some(v) = v.filter(|v| !v.is_null()) else { return Ok(out) };
    for part in Part::ALL {
        let rows = match &v[part.key()] {
            Value::Null => continue,
            Value::Array(rows) if rows.len() <= part.limit() => rows,
            _ => return Err(TOO_MANY),
        };
        let rows: Vec<Value> = rows.iter().map(|r| entry(part, r)).collect::<Result<_, _>>()?;
        let mut seen = std::collections::HashSet::new();
        if !rows.iter().all(|r| seen.insert(r["id"].as_str().unwrap_or(""))) {
            return Err(TWICE);
        }
        out[part.key()] = rows.into();
    }
    Ok(out)
}

/// Lignes d’une partie du carnet vérifié.
pub fn rows(book: &Value, part: Part) -> &[Value] {
    book[part.key()].as_array().map_or(&[], Vec::as_slice)
}

/// Ajoute, remplace (`id` connu) ou retire (`fiche` absente) une fiche.
pub fn change(book_now: Option<&Value>, part: Part, id: Option<&str>, sheet: Option<&Value>) -> Result<Value, String> {
    let mut next = book(book_now)?;
    let list = next[part.key()].as_array_mut().expect("liste");
    let at = id.and_then(|id| list.iter().position(|r| r["id"] == id));
    if id.is_some() && at.is_none() {
        return Err("Le carnet a changé. Rouvre cet élément.".into());
    }
    match (at, sheet) {
        (Some(i), None) => {
            list.remove(i);
        }
        (Some(i), Some(s)) => list[i] = entry(part, s)?,
        (None, Some(s)) => list.push(entry(part, s)?),
        (None, None) => {}
    }
    Ok(book(Some(&next))?)
}

/// Jours de tournage, chacun avec ses rendez-vous dans l’ordre des heures.
pub fn days(book: &Value) -> Vec<(String, Vec<&Value>)> {
    let mut out: std::collections::BTreeMap<String, Vec<&Value>> = Default::default();
    for r in rows(book, Part::Days) {
        out.entry(text(r, "date").into()).or_default().push(r);
    }
    for list in out.values_mut() {
        list.sort_by_key(|r| text(r, "time").to_owned());
    }
    out.into_iter().collect()
}

pub fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or("")
}

/// Les renseignements d’une fiche sur une ligne, sans les champs vides.
pub fn summary(part: Part, r: &Value) -> String {
    let parts = match part {
        Part::Days => vec![text(r, "time").into(), text(r, "place").into(), text(r, "contact").into()],
        Part::Gear => vec![label(&GEAR_STATES, text(r, "state")).into(), text(r, "owner").into(), text(r, "lender").into(), text(r, "returner").into()],
        Part::Locations => vec![text(r, "access").into(), text(r, "notes").into()],
        Part::Lights => vec![label(&LIGHT_TYPES, text(r, "type")).to_owned(), format!("{} %, {} %", r["x"], r["y"]), text(r, "notes").into()],
    };
    parts.into_iter().filter(|p: &String| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// `callSheet` : la feuille de service d’un jour, en Markdown.
pub fn call_sheet(title: &str, date: &str, book: &Value) -> Result<String, &'static str> {
    let Some((_, entries)) = days(book).into_iter().find(|(d, _)| d == date) else { return Err(NO_DAY) };
    let plain = |s: &str| {
        let mut out = String::new();
        let mut gap = false;
        for c in s.chars() {
            if matches!(c, '\r' | '\n') {
                if !gap {
                    out.push(' ');
                }
                gap = true;
                continue;
            }
            gap = false;
            if matches!(c, '\\' | '<' | '>' | '`' | '*' | '_') {
                out.push('\\');
            }
            out.push(c);
        }
        out
    };
    let more = |before: &str, s: &str| if s.is_empty() { String::new() } else { format!("{before}{}", plain(s)) };
    let mut out = vec![format!("# Feuille de service · {}", plain(title)), String::new(), format!("Date · {date}"), String::new(), "## Horaires".into()];
    out.extend(entries.iter().map(|r| format!("- {} · {}{}{}", text(r, "time"), plain(text(r, "name")), more(" · ", text(r, "place")), more(" · ", text(r, "notes")))));
    out.extend([String::new(), "## Contacts".into()]);
    let mut seen = std::collections::HashSet::new();
    for line in entries.iter().filter(|r| !text(r, "contact").is_empty()).map(|r| format!("- {}", plain(text(r, "contact")))) {
        if seen.insert(line.clone()) {
            out.push(line);
        }
    }
    out.extend([String::new(), "## Matériel".into()]);
    out.extend(rows(book, Part::Gear).iter().map(|r| {
        format!(
            "- {} · {}{}{}{}",
            plain(text(r, "name")),
            label(&GEAR_STATES, text(r, "state")),
            more(" · Apporté par ", text(r, "owner")),
            more(" · Prêt de ", text(r, "lender")),
            more(" · Rapporté par ", text(r, "returner"))
        )
    }));
    out.push(String::new());
    Ok(out.join("\n"))
}

/// Adresse `data:` d’une image PNG, JPEG ou WebP lisible.
pub fn data_url(bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    let kind = match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpeg",
        image::ImageFormat::WebP => "webp",
        _ => return None,
    };
    image::load_from_memory(bytes).ok()?;
    Some(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Une photo choisie sur le disque, vérifiée puis rangée dans la fiche.
pub fn photo(bytes: &[u8]) -> Result<String, &'static str> {
    if bytes.len() > PHOTO_BYTES {
        return Err(BAD_PHOTO);
    }
    data_url(bytes).ok_or(BAD_PHOTO)
}

/// Image d’une adresse `data:` gardée dans un carnet, dont le plus grand côté fait au plus `max` pixels.
pub fn picture(data: &str, max: u32) -> Option<image::RgbaImage> {
    use base64::Engine;
    let (_, body) = data.split_once(";base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(body).ok()?;
    let image = image::load_from_memory(&bytes).ok()?;
    let image = if image.width().max(image.height()) > max { image.thumbnail(max, max) } else { image };
    Some(image.to_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_is_checked_and_bounded_like_the_reference() {
        let day = entry(Part::Days, &json!({ "id": "a", "name": " Lever du jour ", "date": "2026-12-16", "time": "07:30", "place": "Toit" })).unwrap();
        assert_eq!(day, json!({ "id": "a", "name": "Lever du jour", "date": "2026-12-16", "time": "07:30", "place": "Toit", "contact": "", "notes": "" }));
        for bad in [json!({ "id": "a", "name": "x", "date": "2026-02-30", "time": "07:30" }), json!({ "id": "a", "name": "x", "date": "2026-02-03", "time": "24:00" })] {
            assert_eq!(entry(Part::Days, &bad), Err(BAD_DAY));
        }
        assert_eq!(entry(Part::Gear, &json!({ "id": "a", "name": " " })), Err(NO_NAME));
        assert_eq!(entry(Part::Gear, &json!({ "id": "a", "name": "Trépied", "state": "perdu" })).unwrap()["state"], "needed");
        assert_eq!(entry(Part::Lights, &json!({ "id": "a", "name": "Face", "x": 50, "y": 50 })), Err(NO_SHOT));
        assert_eq!(entry(Part::Lights, &json!({ "id": "a", "name": "Face", "shot": "p", "x": 4, "y": 50 })), Err(BAD_PLACE));
        assert_eq!(entry(Part::Lights, &json!({ "id": "a", "name": "Face", "shot": "p", "x": "12", "y": 95 })).unwrap()["x"], 12);
        assert_eq!(entry(Part::Locations, &json!({ "id": "a", "name": "Toit", "shot": "p", "image": "data:image/svg+xml;base64,AAAA" })), Err(BAD_PHOTO));
        assert!(entry(Part::Locations, &json!({ "id": "a", "name": "Toit", "shot": "p", "image": "data:image/png;base64,AAA=" })).is_ok());
    }

    #[test]
    fn the_book_changes_one_sheet_at_a_time_within_its_limits() {
        let one = change(None, Part::Gear, None, Some(&json!({ "id": "g", "name": "Micro" }))).unwrap();
        let two = change(Some(&one), Part::Gear, Some("g"), Some(&json!({ "id": "g", "name": "Micro cravate", "state": "packed" }))).unwrap();
        assert_eq!(rows(&two, Part::Gear)[0]["name"], "Micro cravate");
        assert!(change(Some(&two), Part::Gear, Some("absent"), None).is_err());
        assert!(change(Some(&two), Part::Gear, None, Some(&json!({ "id": "g", "name": "Double" }))).unwrap_err() == TWICE);
        assert_eq!(rows(&change(Some(&two), Part::Gear, Some("g"), None).unwrap(), Part::Gear).len(), 0);
        let many: Vec<Value> = (0..11).map(|i| json!({ "id": i.to_string(), "name": "x", "shot": "p" })).collect();
        assert_eq!(book(Some(&json!({ "locations": many }))), Err(TOO_MANY));
    }

    #[test]
    fn the_call_sheet_lists_the_day_its_contacts_and_the_gear() {
        let b = book(Some(&json!({
            "days": [
                { "id": "2", "name": "Prise 2", "date": "2026-12-16", "time": "10:00", "contact": "Léa 06" },
                { "id": "1", "name": "Mise *en* place", "date": "2026-12-16", "time": "08:00", "place": "Toit", "contact": "Léa 06", "notes": "Porte\nnord" },
                { "id": "3", "name": "Autre jour", "date": "2026-12-17", "time": "08:00" }
            ],
            "gear": [{ "id": "g", "name": "Micro", "state": "reserved", "owner": "Sam", "lender": "MJC", "returner": "Léa" }]
        })))
        .unwrap();
        assert_eq!(
            call_sheet("Clip_1", "2026-12-16", &b).unwrap(),
            "# Feuille de service · Clip\\_1\n\nDate · 2026-12-16\n\n## Horaires\n- 08:00 · Mise \\*en\\* place · Toit · Porte nord\n- 10:00 · Prise 2\n\n## Contacts\n- Léa 06\n\n## Matériel\n- Micro · Réservé · Apporté par Sam · Prêt de MJC · Rapporté par Léa\n"
        );
        assert_eq!(call_sheet("x", "2026-12-18", &b), Err(NO_DAY));
        assert_eq!(days(&b).len(), 2);
        assert_eq!(summary(Part::Gear, &rows(&b, Part::Gear)[0]), "Réservé · Sam · MJC · Léa");
    }

    #[test]
    fn a_location_photo_is_a_real_small_image() {
        let mut png = Vec::new();
        image::RgbaImage::new(4, 3).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert!(is_photo(&photo(&png).unwrap()));
        assert_eq!(photo(b"GIF89a"), Err(BAD_PHOTO));
        assert_eq!(photo(&png[..20]), Err("Cette photo est illisible."));
    }
}
