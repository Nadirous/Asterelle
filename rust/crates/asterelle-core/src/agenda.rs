//! Agenda : rendez-vous, répétitions, fuseaux horaires, import et export ICS.
//! Repris de `calendar.mjs` et `calendar-series.mjs` (0.8.3). Les rendez-vous
//! gardent le format JSON de la 0.8.3 (clé `events:<coffre>`), champs inconnus compris.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use anyhow::{Result, bail};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Repeat {
    pub frequency: String,
    #[serde(default)]
    pub interval: Value,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub end: Value,
    #[serde(default)]
    pub count: Value,
    #[serde(default)]
    pub by: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Exception {
    pub on: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cancelled: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub day: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub time: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Event {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub time: String,
    pub day: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zone: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(default)]
    pub duration: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exceptions: Vec<Exception>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uid: String,
    /// Champs propres à une occurrence affichée (jamais enregistrés).
    #[serde(skip)]
    pub occurrence: Option<String>,
    #[serde(skip)]
    pub original_time: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub fn parse_day(value: &str) -> Option<NaiveDate> {
    if value.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

pub fn day_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn shift_day(value: &str, by: i64) -> String {
    parse_day(value).map(|d| day_key(d + Duration::days(by))).unwrap_or_default()
}

/// Minutes depuis minuit d’une heure `HH:MM` valide.
pub fn time_minutes(value: &str) -> Option<u32> {
    let b = value.as_bytes();
    if b.len() != 5 || b[2] != b':' || !b.iter().enumerate().all(|(i, c)| i == 2 || c.is_ascii_digit()) {
        return None;
    }
    let (h, m) = (value[..2].parse::<u32>().ok()?, value[3..].parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn clock_label(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub fn known_zone(value: &str) -> Option<chrono_tz::Tz> {
    if value.is_empty() || value.len() > 80 {
        return None;
    }
    value.parse().ok()
}

/// Libellé d’horaire : « Toute la journée », « 14:00–15:00 · 10 min avant »…
pub fn time_label(event: &Event) -> String {
    let Some(from) = time_minutes(&event.time) else { return "Toute la journée".into() };
    let zone = (!event.zone.is_empty()).then(|| format!("{} · {}", event.original_time.as_deref().unwrap_or(&event.time), event.zone));
    let mut parts = Vec::new();
    if (1..=1440).contains(&event.duration) {
        let end = from + event.duration;
        let next = if end > 1440 { " le lendemain" } else { "" };
        parts.push(format!("{}–{}{next}", event.time, clock_label(if end > 1440 { end % 1440 } else { end })));
    } else {
        parts.push(event.time.clone());
    }
    for (key, label) in [("bufferBefore", "avant"), ("bufferAfter", "après")] {
        if let Some(n) = event.extra.get(key).and_then(Value::as_u64).filter(|n| *n > 0) {
            parts.push(format!("{n} min {label}"));
        }
    }
    parts.extend(zone);
    parts.join(" · ")
}

/// Instant UTC d’une heure locale dans un fuseau ; `None` si elle n’existe pas ce jour-là.
pub fn zone_instant(day: &str, time: &str, zone: &str) -> Option<chrono::DateTime<Utc>> {
    let tz = known_zone(zone)?;
    let local = NaiveDateTime::new(parse_day(day)?, NaiveTime::parse_from_str(time, "%H:%M").ok()?);
    tz.from_local_datetime(&local).earliest().map(|d| d.with_timezone(&Utc))
}

fn split_instant(instant: chrono::DateTime<Utc>, zone: chrono_tz::Tz) -> (String, String) {
    let local = instant.with_timezone(&zone);
    (local.format("%Y-%m-%d").to_string(), local.format("%H:%M").to_string())
}

const DAYS: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub frequency: String,
    pub interval: i64,
    pub end: String,
    pub count: i64,
    pub by: Vec<String>,
}

fn number(value: &Value, default: i64) -> Option<i64> {
    match value {
        Value::Null => Some(default),
        Value::Number(n) => n.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64),
        Value::String(s) if s.is_empty() => Some(default),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// Règle de répétition validée (`None` si aucune).
pub fn calendar_repeat(repeat: Option<&Repeat>, start: &str) -> Result<Option<Rule>> {
    let Some(r) = repeat.filter(|r| matches!(r.frequency.as_str(), "daily" | "weekly" | "monthly")) else { return Ok(None) };
    let interval = number(&r.interval, 1).map(|n| if n == 0 { 1 } else { n });
    let count = number(&r.count, 0);
    let (Some(interval), Some(count)) = (interval, count) else { bail!("Vérifie le rythme de répétition.") };
    if !(1..=52).contains(&interval) || !(0..=1000).contains(&count) {
        bail!("Vérifie le rythme de répétition.");
    }
    let end: String = r.end.as_str().unwrap_or("").trim().chars().take(10).collect();
    if !end.is_empty() && (parse_day(&end).is_none() || end.as_str() < start) {
        bail!("La fin de répétition précède le début.");
    }
    let mut by: Vec<String> = Vec::new();
    for d in &r.by {
        if DAYS.contains(&d.as_str()) && !by.contains(d) {
            by.push(d.clone());
        }
    }
    Ok(Some(Rule { frequency: r.frequency.clone(), interval, end, count, by }))
}

/// Valide et nettoie un rendez-vous saisi ou importé.
pub fn calendar_entry(mut e: Event) -> Result<Event> {
    let clean = |s: &str, max: usize| s.trim().chars().take(max).collect::<String>();
    e.title = clean(&e.title, 160);
    e.day = clean(&e.day, 10);
    e.time = clean(&e.time, 5);
    e.zone = clean(&e.zone, 80);
    e.category = clean(&e.category, 60);
    let bad_time = !e.time.is_empty() && time_minutes(&e.time).is_none();
    let bad_zone = !e.zone.is_empty() && known_zone(&e.zone).is_none();
    if e.title.is_empty() || parse_day(&e.day).is_none() || bad_time || bad_zone || e.duration > 1440 {
        bail!("Vérifie le titre, la date et l’heure.");
    }
    if !e.zone.is_empty() && !e.time.is_empty() && zone_instant(&e.day, &e.time, &e.zone).is_none() {
        bail!("Cette heure n’existe pas ce jour-là dans le fuseau choisi.");
    }
    let rule = calendar_repeat(e.repeat.as_ref(), &e.day)?;
    e.repeat = rule.map(|r| Repeat {
        frequency: r.frequency,
        interval: r.interval.into(),
        end: if r.end.is_empty() { Value::Null } else { r.end.into() },
        count: r.count.into(),
        by: r.by,
    });
    let start = e.day.clone();
    e.exceptions = e
        .exceptions
        .into_iter()
        .take(200)
        .filter_map(|x| {
            let on = clean(&x.on, 10);
            if parse_day(&on).is_none() || on < start {
                return None;
            }
            if x.cancelled {
                return Some(Exception { on, cancelled: true, ..Default::default() });
            }
            let ok = parse_day(&x.day).is_some() && (x.time.is_empty() || time_minutes(&x.time).is_some());
            ok.then(|| Exception { on, cancelled: false, day: clean(&x.day, 10), time: clean(&x.time, 5) })
        })
        .collect();
    let id_ok = e.id.len() <= 120 && e.id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !id_ok {
        e.id.clear();
    }
    e.uid = e.uid.chars().take(240).collect();
    Ok(e)
}

fn matches(rule: &Rule, start: NaiveDate, day: NaiveDate) -> bool {
    match rule.frequency.as_str() {
        "daily" => (day - start).num_days() % rule.interval == 0,
        "monthly" => {
            let elapsed = (day.year() - start.year()) as i64 * 12 + day.month() as i64 - start.month() as i64;
            elapsed % rule.interval == 0 && day.day() == start.day()
        }
        _ => {
            let week_start = start - Duration::days(start.weekday().num_days_from_monday() as i64);
            let allowed: Vec<&str> = if rule.by.is_empty() {
                vec![DAYS[start.weekday().num_days_from_sunday() as usize]]
            } else {
                rule.by.iter().map(String::as_str).collect()
            };
            ((day - week_start).num_days().div_euclid(7)) % rule.interval == 0
                && allowed.contains(&DAYS[day.weekday().num_days_from_sunday() as usize])
        }
    }
}

fn display(mut row: Event, target: &str) -> Option<Event> {
    if row.zone.is_empty() || row.time.is_empty() || row.zone == target {
        return Some(row);
    }
    let instant = zone_instant(&row.day, &row.time, &row.zone)?;
    let (day, time) = split_instant(instant, known_zone(target).unwrap_or(chrono_tz::UTC));
    row.original_time = Some(std::mem::replace(&mut row.time, time));
    row.day = day;
    Some(row)
}

/// Fuseau de l’appareil (IANA), `UTC` à défaut.
pub fn local_zone() -> String {
    iana_time_zone::get_timezone().ok().filter(|z| known_zone(z).is_some()).unwrap_or_else(|| "UTC".into())
}

/// Occurrences entre deux jours inclus, dans le fuseau `target`, triées.
pub fn events_between(events: &[Event], from: &str, to: &str, target: &str) -> Vec<Event> {
    let (Some(_), Some(_)) = (parse_day(from), parse_day(to)) else { return Vec::new() };
    if from > to {
        return Vec::new();
    }
    let (beginning, ending) = (shift_day(from, -2), shift_day(to, 2));
    let mut out = Vec::new();
    for event in events {
        let Some(original) = parse_day(&event.day) else { continue };
        let Ok(Some(rule)) = calendar_repeat(event.repeat.as_ref(), &event.day) else {
            if event.repeat.is_none() && event.day >= beginning && event.day <= ending
                && let Some(shown) = display(event.clone(), target)
                && shown.day.as_str() >= from
                && shown.day.as_str() <= to
            {
                out.push(shown);
            }
            continue;
        };
        let changes: std::collections::HashMap<&str, &Exception> = event.exceptions.iter().map(|x| (x.on.as_str(), x)).collect();
        let moved: Vec<NaiveDate> = changes.keys().filter_map(|d| parse_day(d)).collect();
        let lower = moved.iter().copied().chain(parse_day(&beginning)).min().unwrap();
        let start = if rule.count > 0 { original } else { original.max(lower) };
        let last = moved.iter().copied().chain(parse_day(&ending)).max().unwrap();
        let finish = parse_day(&rule.end).map_or(last, |e| e.min(last));
        let mut yielded = 0;
        let mut day = start;
        while day <= finish {
            if day == original || matches(&rule, original, day) {
                yielded += 1;
                if rule.count > 0 && yielded > rule.count {
                    break;
                }
                let on = day_key(day);
                let change = changes.get(on.as_str());
                if (on >= beginning && on <= ending) || change.is_some() {
                    if change.is_some_and(|c| c.cancelled) {
                        day += Duration::days(1);
                        continue;
                    }
                    let mut row = event.clone();
                    row.id = format!("{}|{on}", event.id);
                    row.occurrence = Some(on.clone());
                    match change {
                        Some(c) => {
                            row.day = c.day.clone();
                            row.time = c.time.clone();
                        }
                        None => row.day = on.clone(),
                    }
                    if let Some(shown) = display(row, target)
                        && shown.day.as_str() >= from
                        && shown.day.as_str() <= to
                    {
                        out.push(shown);
                    }
                }
            }
            day += Duration::days(1);
        }
    }
    out.sort_by(|a, b| a.day.cmp(&b.day).then_with(|| a.time.cmp(&b.time)));
    out
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let text = value.replace("\r\n", "\n").replace('\r', "\n");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            ';' | ',' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn fold_line(line: &str) -> String {
    let (mut out, mut size) = (String::new(), 0);
    for c in line.chars() {
        let bytes = c.len_utf8();
        if size + bytes > 75 {
            out.push_str("\r\n ");
            size = 1;
        }
        out.push(c);
        size += bytes;
    }
    out
}

fn event_start(e: &Event, property: &str) -> String {
    let basic = e.day.replace('-', "");
    if e.time.is_empty() {
        return format!("{property};VALUE=DATE:{basic}");
    }
    let zone = if !e.zone.is_empty() && e.zone != "UTC" { format!(";TZID={}", e.zone) } else { String::new() };
    let z = if e.zone == "UTC" { "Z" } else { "" };
    format!("{property}{zone}:{basic}T{}00{z}", e.time.replace(':', ""))
}

fn repeat_lines(e: &Event) -> Result<Vec<String>> {
    let Some(rule) = calendar_repeat(e.repeat.as_ref(), &e.day)? else { return Ok(Vec::new()) };
    let mut line = format!("RRULE:FREQ={};INTERVAL={}", rule.frequency.to_uppercase(), rule.interval);
    if rule.count > 0 {
        line.push_str(&format!(";COUNT={}", rule.count));
    } else if !rule.end.is_empty() {
        line.push_str(&format!(";UNTIL={}{}", rule.end.replace('-', ""), if e.time.is_empty() { "" } else { "T235959Z" }));
    }
    if !rule.by.is_empty() {
        line.push_str(&format!(";BYDAY={}", rule.by.join(",")));
    }
    let mut lines = vec![line];
    for x in e.exceptions.iter().filter(|x| x.cancelled) {
        lines.push(event_start(&Event { day: x.on.clone(), ..e.clone() }, "EXDATE"));
    }
    Ok(lines)
}

/// Fichier ICS des rendez-vous, lignes pliées à 75 octets, fins CRLF.
pub fn calendar_file(events: &[Event], now: chrono::DateTime<Utc>) -> String {
    let stamp = now.format("%Y%m%dT%H%M%SZ").to_string();
    let mut lines: Vec<String> =
        ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Asterelle//Agenda local//FR", "CALSCALE:GREGORIAN"].map(String::from).to_vec();
    for (index, event) in events.iter().enumerate() {
        if event.title.trim().is_empty() || parse_day(&event.day).is_none() {
            continue;
        }
        let timed = time_minutes(&event.time).is_some();
        let source = Event {
            zone: if known_zone(&event.zone).is_some() { event.zone.clone() } else { String::new() },
            time: if timed { event.time.clone() } else { String::new() },
            ..event.clone()
        };
        let basic = event.day.replace('-', "");
        let id_ok = !event.id.is_empty() && event.id.len() <= 120 && event.id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        let id = if id_ok { event.id.clone() } else { format!("local-{basic}-{index}") };
        let uid = if !event.uid.is_empty() && event.uid.len() <= 240 { escape(&event.uid) } else { format!("{id}@asterelle.local") };
        lines.extend(["BEGIN:VEVENT".into(), format!("UID:{uid}"), format!("DTSTAMP:{stamp}"), event_start(&source, "DTSTART")]);
        if timed && (1..=1440).contains(&event.duration) {
            let end = time_minutes(&event.time).unwrap() + event.duration;
            let day = if end < 1440 { event.day.clone() } else { shift_day(&event.day, 1) };
            lines.push(event_start(&Event { day, time: clock_label(end % 1440), ..source.clone() }, "DTEND"));
        }
        if !event.category.is_empty() {
            lines.push(format!("CATEGORIES:{}", escape(&event.category)));
        }
        if let Ok(extra) = repeat_lines(&source) {
            lines.extend(extra);
        }
        lines.extend([format!("SUMMARY:{}", escape(&event.title)), "END:VEVENT".into()]);
        if event.repeat.is_some() {
            for x in event.exceptions.iter().filter(|x| !x.cancelled && parse_day(&x.day).is_some() && parse_day(&x.on).is_some()) {
                lines.extend([
                    "BEGIN:VEVENT".into(),
                    format!("UID:{uid}"),
                    format!("DTSTAMP:{stamp}"),
                    event_start(&Event { day: x.on.clone(), ..source.clone() }, "RECURRENCE-ID"),
                    event_start(&Event { day: x.day.clone(), time: x.time.clone(), ..source.clone() }, "DTSTART"),
                    format!("SUMMARY:{}", escape(&event.title)),
                    "END:VEVENT".into(),
                ]);
            }
        }
    }
    lines.push("END:VCALENDAR".into());
    lines.push(String::new());
    lines.iter().map(|l| fold_line(l)).collect::<Vec<_>>().join("\r\n")
}

fn ics_text(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(n @ (',' | ';' | '\\')) => out.push(n),
                Some(n) => {
                    out.push('\\');
                    out.push(n);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn ics_time(value: &str, zone: &str) -> Option<(String, String, String)> {
    let v = value.trim();
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if v.len() < 8 || !digits(&v[..8]) {
        return None;
    }
    let day = format!("{}-{}-{}", &v[..4], &v[4..6], &v[6..8]);
    let rest = &v[8..];
    let (time, utc) = if rest.is_empty() {
        (String::new(), false)
    } else {
        let r = rest.strip_prefix(['T', 't'])?;
        let (body, utc) = match r.strip_suffix(['Z', 'z']) {
            Some(b) => (b, true),
            None => (r, false),
        };
        if !(body.len() == 4 || body.len() == 6) || !digits(body) {
            return None;
        }
        (format!("{}:{}", &body[..2], &body[2..4]), utc)
    };
    let zone = if utc { "UTC".to_owned() } else { zone.to_owned() };
    let ok = parse_day(&day).is_some() && (time.is_empty() || time_minutes(&time).is_some()) && (zone.is_empty() || known_zone(&zone).is_some());
    ok.then_some((day, time, zone))
}

#[derive(Debug, PartialEq)]
pub struct Imported {
    pub entries: Vec<Event>,
    pub duplicates: usize,
    pub skipped: usize,
}

/// Lit un fichier ICS ; les rendez-vous déjà présents (même UID, ou même titre, jour et heure) sont ignorés.
pub fn read_calendar(text: &str, existing: &[Event], mut make_id: impl FnMut() -> String) -> Result<Imported> {
    if text.len() > 2_000_000 || !text.to_uppercase().contains("BEGIN:VCALENDAR") {
        bail!("Choisis un agenda ICS de moins de 2 Mo.");
    }
    type Props = Vec<(String, Vec<(String, String)>)>;
    let unfolded = text.replace("\r\n", "\n").replace('\r', "\n").replace("\n ", "").replace("\n\t", "");
    let mut rows: Vec<Props> = Vec::new();
    let mut current: Option<Props> = None;
    for raw in unfolded.split('\n') {
        let Some(at) = raw.find(':') else { continue };
        let (property, content) = (&raw[..at], &raw[at + 1..]);
        let mut parts = property.split(';');
        let key = parts.next().unwrap_or("").to_uppercase();
        if key == "BEGIN" && content.eq_ignore_ascii_case("VEVENT") {
            current = Some(Vec::new());
            continue;
        }
        if key == "END" && content.eq_ignore_ascii_case("VEVENT") {
            if let Some(event) = current.take() {
                rows.push(event);
            }
            continue;
        }
        let Some(event) = current.as_mut() else { continue };
        let zone = parts
            .find(|p| p.to_uppercase().starts_with("TZID="))
            .map(|p| p[5..].trim_matches('"').to_owned())
            .unwrap_or_default();
        match event.iter_mut().find(|(k, _)| *k == key) {
            Some((_, values)) => values.push((content.to_owned(), zone)),
            None => event.push((key, vec![(content.to_owned(), zone)])),
        }
    }
    if rows.is_empty() || rows.len() > 1000 {
        bail!("L’agenda doit contenir de 1 à 1 000 rendez-vous.");
    }
    let signature = |t: &str, d: &str, h: &str| format!("{t}\u{0}{d}\u{0}{h}");
    let mut keys: std::collections::HashSet<String> = existing
        .iter()
        .flat_map(|e| [(!e.uid.is_empty()).then(|| format!("uid:{}", e.uid)), Some(signature(&e.title, &e.day, &e.time))])
        .flatten()
        .collect();
    let (mut entries, mut duplicates, mut skipped) = (Vec::new(), 0, 0);
    let mut overrides: std::collections::HashMap<String, Vec<Exception>> = Default::default();
    for event in &rows {
        let first = |k: &str| event.iter().find(|(key, _)| key == k).and_then(|(_, v)| v.first()).cloned();
        let field = |k: &str| first(k).map(|(c, _)| c).unwrap_or_default();
        let uid = field("UID");
        let start = first("DTSTART");
        if let Some((rec, zone)) = first("RECURRENCE-ID") {
            if let Some((on, _, _)) = ics_time(&rec, &zone).filter(|_| !uid.is_empty()) {
                let list = overrides.entry(uid.clone()).or_default();
                if field("STATUS") == "CANCELLED" {
                    list.push(Exception { on, cancelled: true, ..Default::default() });
                } else if let Some((day, time, _)) = start.as_ref().and_then(|(c, z)| ics_time(c, z)) {
                    list.push(Exception { on, cancelled: false, day, time });
                }
            }
            continue;
        }
        let parsed = start.as_ref().and_then(|(c, z)| ics_time(c, z));
        let title: String = ics_text(&field("SUMMARY")).trim().chars().take(160).collect();
        let Some((day, time, zone)) = parsed.filter(|_| !title.is_empty() && field("STATUS") != "CANCELLED") else {
            skipped += 1;
            continue;
        };
        let sig = signature(&title, &day, &time);
        if (!uid.is_empty() && keys.contains(&format!("uid:{uid}"))) || keys.contains(&sig) {
            duplicates += 1;
            continue;
        }
        let rrule: std::collections::HashMap<String, String> = field("RRULE")
            .split(';')
            .filter_map(|p| p.split_once('=').map(|(k, v)| (k.to_owned(), v.to_owned())))
            .collect();
        let frequency = rrule.get("FREQ").map(|f| f.to_lowercase());
        if frequency.as_deref().is_some_and(|f| !matches!(f, "daily" | "weekly" | "monthly")) {
            skipped += 1;
            continue;
        }
        let repeat = frequency.map(|frequency| Repeat {
            frequency,
            interval: rrule.get("INTERVAL").cloned().map_or(Value::Null, Value::String),
            count: rrule.get("COUNT").cloned().map_or(Value::Null, Value::String),
            end: rrule.get("UNTIL").and_then(|u| ics_time(u, "")).map_or(Value::Null, |(d, _, _)| Value::String(d)),
            by: rrule.get("BYDAY").map(|b| b.split(',').map(String::from).collect()).unwrap_or_default(),
        });
        let exceptions: Vec<Exception> = event
            .iter()
            .filter(|(k, _)| k == "EXDATE")
            .flat_map(|(_, values)| values.iter())
            .flat_map(|(content, zone)| content.split(',').filter_map(|v| ics_time(v, zone)).map(|(on, _, _)| on).collect::<Vec<_>>())
            .map(|on| Exception { on, cancelled: true, ..Default::default() })
            .collect();
        let mut duration = 0;
        if let Some((stop_day, stop_time, _)) = first("DTEND").and_then(|(c, z)| ics_time(&c, &z))
            && !time.is_empty()
            && !stop_time.is_empty()
        {
            let at = |d: &str, t: &str| NaiveDateTime::parse_from_str(&format!("{d} {t}"), "%Y-%m-%d %H:%M").ok();
            if let (Some(a), Some(b)) = (at(&day, &time), at(&stop_day, &stop_time)) {
                duration = (b - a).num_minutes().clamp(0, 1440) as u32;
            }
        }
        let category = ics_text(&field("CATEGORIES")).split(',').next().unwrap_or("").to_owned();
        let candidate = Event { id: make_id(), title, day, time, zone, category, duration, repeat, exceptions, uid: uid.clone(), ..Default::default() };
        match calendar_entry(candidate) {
            Ok(entry) => {
                if !uid.is_empty() {
                    keys.insert(format!("uid:{uid}"));
                }
                keys.insert(sig);
                entries.push(entry);
            }
            Err(_) => skipped += 1,
        }
    }
    for entry in &mut entries {
        if let Some(extra) = overrides.get(&entry.uid) {
            entry.exceptions.extend(extra.iter().cloned());
        }
    }
    Ok(Imported { entries, duplicates, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(title: &str, day: &str, time: &str) -> Event {
        Event { id: title.to_lowercase().replace(' ', "-"), title: title.into(), day: day.into(), time: time.into(), ..Default::default() }
    }

    #[test]
    fn reads_the_events_saved_by_the_electron_app_and_keeps_unknown_fields() {
        let json = r#"[{"id":"1","title":"Révision optique","day":"2026-12-16","time":"14:00","duration":60,"bufferBefore":10,"couleur":"rose"}]"#;
        let events: Vec<Event> = serde_json::from_str(json).unwrap();
        assert_eq!(time_label(&events[0]), "14:00–15:00 · 10 min avant");
        let back = serde_json::to_value(&events).unwrap();
        assert_eq!(back[0]["couleur"], "rose");
        assert_eq!(time_label(&ev("Cours", "2026-12-16", "")), "Toute la journée");
    }

    #[test]
    fn weekly_series_with_exceptions_expand_like_the_original() {
        let mut e = ev("Cours", "2026-12-07", "09:00");
        e.repeat = Some(Repeat { frequency: "weekly".into(), interval: 1.into(), by: vec!["MO".into(), "WE".into()], ..Default::default() });
        e.exceptions = vec![
            Exception { on: "2026-12-09".into(), cancelled: true, ..Default::default() },
            Exception { on: "2026-12-14".into(), cancelled: false, day: "2026-12-15".into(), time: "10:30".into() },
        ];
        let e = calendar_entry(e).unwrap();
        let rows = events_between(&[e], "2026-12-07", "2026-12-20", "Europe/Paris");
        let shown: Vec<(String, String)> = rows.iter().map(|r| (r.day.clone(), r.time.clone())).collect();
        assert_eq!(
            shown,
            [("2026-12-07".into(), "09:00".into()), ("2026-12-15".into(), "10:30".into()), ("2026-12-16".into(), "09:00".into())]
        );
        assert_eq!(rows[1].occurrence.as_deref(), Some("2026-12-14"));
    }

    #[test]
    fn count_end_and_monthly_rules_are_respected() {
        let mut daily = ev("Lecture", "2026-12-01", "");
        daily.repeat = Some(Repeat { frequency: "daily".into(), interval: 2.into(), count: 3.into(), ..Default::default() });
        let days: Vec<String> = events_between(&[daily], "2026-12-01", "2026-12-31", "UTC").into_iter().map(|e| e.day).collect();
        assert_eq!(days, ["2026-12-01", "2026-12-03", "2026-12-05"]);
        let mut monthly = ev("Loyer", "2026-01-31", "");
        monthly.repeat = Some(Repeat { frequency: "monthly".into(), interval: 1.into(), end: "2026-05-31".into(), ..Default::default() });
        let days: Vec<String> = events_between(&[monthly], "2026-01-01", "2026-12-31", "UTC").into_iter().map(|e| e.day).collect();
        assert_eq!(days, ["2026-01-31", "2026-03-31", "2026-05-31"], "pas de 31 en février ni en avril");
        let mut bad = ev("x", "2026-01-01", "");
        bad.repeat = Some(Repeat { frequency: "daily".into(), interval: 60.into(), ..Default::default() });
        assert!(calendar_entry(bad).is_err());
    }

    #[test]
    fn zones_convert_and_nonexistent_hours_are_refused() {
        let mut e = ev("Appel", "2026-12-16", "09:00");
        e.zone = "America/New_York".into();
        let rows = events_between(&[calendar_entry(e).unwrap()], "2026-12-16", "2026-12-16", "Europe/Paris");
        assert_eq!(rows[0].time, "15:00");
        assert_eq!(time_label(&rows[0]), "15:00 · 09:00 · America/New_York");
        let mut gap = ev("Trou", "2026-03-29", "02:30");
        gap.zone = "Europe/Paris".into();
        assert!(calendar_entry(gap).unwrap_err().to_string().contains("n’existe pas"));
    }

    #[test]
    fn ics_export_then_import_round_trips_and_skips_duplicates() {
        let mut e = ev("Réunion, équipe; projet", "2026-12-16", "23:30");
        e.duration = 90;
        e.category = "Travail".into();
        e.repeat = Some(Repeat { frequency: "weekly".into(), interval: 1.into(), count: 4.into(), ..Default::default() });
        e.exceptions = vec![Exception { on: "2026-12-23".into(), cancelled: true, ..Default::default() }];
        let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
        let file = calendar_file(&[e.clone()], now);
        assert!(file.contains("DTEND:20261217T010000\r\n"), "fin le lendemain");
        assert!(file.contains("SUMMARY:Réunion\\, équipe\\; projet"));
        assert!(file.contains("RRULE:FREQ=WEEKLY;INTERVAL=1;COUNT=4"));
        assert!(file.lines().all(|l| l.len() <= 76));
        let mut n = 0;
        let imported = read_calendar(&file, &[], || {
            n += 1;
            format!("id{n}")
        })
        .unwrap();
        assert_eq!(imported.entries.len(), 1);
        let back = &imported.entries[0];
        assert_eq!((back.title.as_str(), back.duration, back.category.as_str()), ("Réunion, équipe; projet", 90, "Travail"));
        assert_eq!(back.exceptions, e.exceptions);
        let again = read_calendar(&file, &imported.entries, || "x".into()).unwrap();
        assert_eq!((again.entries.len(), again.duplicates), (0, 1));
        assert!(read_calendar("pas un agenda", &[], || "x".into()).is_err());
    }

    /// `ASTERELLE_EXPORT_ICS=fichier` : écrit l’ICS d’un jeu fixe, comparé à celui de la 0.8.3.
    #[test]
    fn exports_ics_for_the_electron_comparison() {
        let Ok(target) = std::env::var("ASTERELLE_EXPORT_ICS") else { return };
        let json = r#"[{"id":"r1","title":"Réunion, équipe; projet","day":"2026-12-16","time":"23:30","duration":90,"category":"Travail","zone":"Europe/Paris",
 "repeat":{"frequency":"weekly","interval":1,"count":4,"by":["WE","FR"]},"exceptions":[{"on":"2026-12-23","cancelled":true},{"on":"2026-12-18","day":"2026-12-19","time":"10:00"}]},
 {"title":"Journée longue titre avec beaucoup de mots accentués éèàçù pour plier la ligne au bon endroit","day":"2026-12-20"}]"#;
        let events: Vec<Event> = serde_json::from_str(json).unwrap();
        std::fs::write(target, calendar_file(&events, Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap())).unwrap();
    }

    #[test]
    fn ics_import_reads_folded_lines_zones_and_moved_occurrences() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a@b\r\nDTSTART;TZID=Europe/Paris:20261207T090000\r\nDTEND;TZID=Europe/Paris:20261207T100000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO\r\nSUMMARY:Cours de\r\n  physique\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a@b\r\nRECURRENCE-ID;TZID=Europe/Paris:20261214T090000\r\nDTSTART;TZID=Europe/Paris:20261215T110000\r\nSUMMARY:Cours\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Sans date\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let imported = read_calendar(ics, &[], || "id".into()).unwrap();
        assert_eq!(imported.skipped, 1);
        let e = &imported.entries[0];
        assert_eq!((e.title.as_str(), e.zone.as_str(), e.duration), ("Cours de physique", "Europe/Paris", 60));
        assert_eq!(e.exceptions, [Exception { on: "2026-12-14".into(), cancelled: false, day: "2026-12-15".into(), time: "11:00".into() }]);
    }
}
