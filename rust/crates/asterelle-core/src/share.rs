//! Partage d’un dossier de projet sur le réseau privé, fidèle à
//! `desktop/team-sharing.mjs` de la 0.8.2 : un petit serveur HTTP par adresse,
//! des messages chiffrés en AES-256-GCM (contexte `ask:<id>` et
//! `answer:<id>:<requête>`), des invitations limitées à 30 jours, une fenêtre
//! de 5 minutes contre le rejeu. Une invitation Rust ouvre un partage 0.8.2 et
//! inversement.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Map, Value, json};

use crate::disk::{Saved, validate_path};
use crate::store::Store;

pub const ROLES: [(&str, &str); 2] = [("reader", "Lecture"), ("editor", "Modification")];
const BODY_LIMIT: usize = 5_800_000;
const TEXT_LIMIT: usize = 3_950_000;
const INTERVAL: i64 = 60_000;
const MAX_INVITATIONS: usize = 35;
const MAX_REQUESTS: usize = 300;
const MAX_CONNECTIONS: usize = 16;
const PREFIX: &str = "/asterelle-partage/";

pub const BAD_INVITE: &str = "Choisis un rôle et une fin dans les 30 prochains jours.";
pub const NO_TITLE: &str = "Donne un nom à l’invitation.";
pub const TOO_MANY: &str = "Retire une invitation avant d’en créer une nouvelle.";
pub const BAD_HOST: &str = "Choisis une adresse privée de cet ordinateur.";
pub const BAD_FILE: &str = "Ce fichier d’invitation est invalide ou expiré.";
pub const BAD_URL: &str = "L’adresse du partage est invalide.";
pub const NOT_PRIVATE: &str = "Choisis un partage sur le réseau privé.";
pub const UNREACHABLE: &str = "L’ordinateur qui partage le dossier n’est pas joignable.";
pub const GONE: &str = "Ce partage n’est plus disponible.";
pub const NO_GUEST: &str = "Ouvre d’abord une invitation.";
pub const BAD_DATA: &str = "Données de partage invalides.";
pub const NOT_SHARED: &str = "Cette note ne fait pas partie du partage.";
pub const READ_ONLY: &str = "Cette invitation donne un accès en lecture.";
pub const BAD_NOTE: &str = "La note est invalide ou trop volumineuse.";
pub const CHANGED: &str = "La note a changé depuis son ouverture.";
pub const EXPIRED: &str = "L’invitation a expiré.";
pub const UNAVAILABLE: &str = "Partage indisponible.";

pub fn role_label(role: &str) -> &'static str {
    ROLES.iter().find(|(k, _)| *k == role).map_or("", |(_, l)| l)
}

/// Même règle que `privateHost` : quatre groupes de 1 à 3 chiffres.
pub fn private_host(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 4 || parts.iter().any(|p| p.is_empty() || p.len() > 3 || !p.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    match (parts[0], parts[1]) {
        ("127", _) => value == "127.0.0.1",
        ("10", _) | ("192", "168") => true,
        ("172", b) => b.len() == 2 && b.parse::<u8>().is_ok_and(|n| (16..=31).contains(&n)),
        _ => false,
    }
}

/// `127.0.0.1` puis les adresses IPv4 privées de cet ordinateur, sans doublon.
pub fn addresses() -> Vec<String> {
    let mut list = vec!["127.0.0.1".to_string()];
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        if let std::net::IpAddr::V4(ip) = iface.ip() {
            let text = ip.to_string();
            if private_host(&text) && !list.contains(&text) {
                list.push(text);
            }
        }
    }
    list
}

fn token(value: &str) -> bool {
    value.len() == 36 && value.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

fn revision(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("aléa du système");
    bytes
}

/// Coupe à `max` unités UTF-16, comme `String.prototype.slice`.
fn clip(text: &str, max: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for c in text.chars() {
        used += c.len_utf16();
        if used > max {
            break;
        }
        out.push(c);
    }
    out
}

fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// `protect` : `{n, t, d}` en base64url sans remplissage.
pub fn protect(key: &[u8; 32], value: &Value, context: &str) -> Value {
    let cipher = Aes256Gcm::new(key.into());
    let nonce = random::<12>();
    let plain = serde_json::to_string(value).expect("JSON");
    let mut sealed = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: plain.as_bytes(), aad: context.as_bytes() })
        .expect("chiffrement");
    let tag = sealed.split_off(sealed.len() - 16);
    json!({"n": URL_SAFE_NO_PAD.encode(nonce), "t": URL_SAFE_NO_PAD.encode(tag), "d": URL_SAFE_NO_PAD.encode(sealed)})
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let engine = base64::engine::GeneralPurpose::new(
        &base64::alphabet::URL_SAFE,
        base64::engine::GeneralPurposeConfig::new().with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    engine.decode(text).ok()
}

/// `reveal` : refuse une boîte mal formée, un mauvais contexte ou une clé fausse.
pub fn reveal(key: &[u8; 32], sealed: &Value, context: &str) -> Result<Value, String> {
    let field = |k: &str| sealed.get(k).and_then(Value::as_str);
    let (Some(n), Some(t), Some(d)) = (field("n"), field("t"), field("d")) else { return Err(BAD_DATA.into()) };
    if n.len() != 16 || t.len() != 22 || d.len() > BODY_LIMIT {
        return Err(BAD_DATA.into());
    }
    let (Some(nonce), Some(tag), Some(mut data)) = (decode(n), decode(t), decode(d)) else { return Err(BAD_DATA.into()) };
    if nonce.len() != 12 || tag.len() != 16 {
        return Err(BAD_DATA.into());
    }
    data.extend_from_slice(&tag);
    let cipher = Aes256Gcm::new(key.into());
    let plain = cipher
        .decrypt(Nonce::from_slice(&nonce), Payload { msg: &data, aad: context.as_bytes() })
        .map_err(|_| BAD_DATA.to_string())?;
    serde_json::from_slice(&plain).map_err(|_| BAD_DATA.to_string())
}

/// Ce que la personne remplit dans « Invitations de projet ».
pub struct Invite {
    pub host: String,
    pub role: String,
    pub title: String,
    /// Fin en millisecondes ; `None` si la date n’a pas pu être lue.
    pub expires: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub role: String,
    pub expires: i64,
}

/// Le partage ouvert par la personne invitée.
#[derive(Clone, Debug, PartialEq)]
pub struct Joined {
    pub handle: String,
    pub title: String,
    pub role: String,
    pub expires: i64,
    /// Chemins relatifs au dossier partagé, avec leur révision.
    pub notes: Vec<(String, String)>,
}

/// Note lue ou enregistrée à distance.
#[derive(Clone, Debug, PartialEq)]
pub struct Remote {
    pub path: String,
    pub rev: String,
    pub text: String,
}

pub type Accept = Arc<dyn Fn() -> bool + Send + Sync>;
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

struct Entry {
    id: String,
    key: [u8; 32],
    folder: String,
    target: Arc<Store>,
    expires: i64,
    role: String,
    title: String,
    accept: Accept,
    requests: Vec<(String, i64)>,
}

impl Entry {
    fn summary(&self) -> Summary {
        Summary { id: self.id.clone(), title: self.title.clone(), role: self.role.clone(), expires: self.expires }
    }

    fn scoped(&self, folder: &str, target: &Arc<Store>) -> bool {
        self.folder == folder && Arc::ptr_eq(&self.target, target)
    }
}

struct Server {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
}

#[derive(Clone)]
struct Guest {
    id: String,
    url: String,
    host: String,
    port: u16,
    path: String,
    key: [u8; 32],
}

#[derive(Default)]
struct State {
    servers: HashMap<String, Server>,
    invitations: Vec<Entry>,
    guests: HashMap<String, Guest>,
}

/// Invitations, serveurs et partages ouverts de cette session.
#[derive(Clone)]
pub struct Sharing {
    state: Arc<Mutex<State>>,
    clock: Clock,
}

impl Default for Sharing {
    fn default() -> Self {
        Self::new()
    }
}

impl Sharing {
    pub fn new() -> Self {
        Self::with_clock(Arc::new(now_ms))
    }

    pub fn with_clock(clock: Clock) -> Self {
        Self { state: Arc::default(), clock }
    }

    fn server(&self, host: &str) -> Result<SocketAddr, String> {
        if !addresses().iter().any(|a| a == host) {
            return Err(BAD_HOST.into());
        }
        let mut state = self.state.lock().unwrap();
        if let Some(server) = state.servers.get(host) {
            return Ok(server.addr);
        }
        let listener = TcpListener::bind((host, 0)).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        state.servers.insert(host.to_string(), Server { addr, stop: stop.clone() });
        drop(state);
        let this = self.clone();
        let open = Arc::new(AtomicUsize::new(0));
        std::thread::Builder::new()
            .name("asterelle-partage".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    if open.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                        let _ = stream.shutdown(Shutdown::Both);
                        continue;
                    }
                    open.fetch_add(1, Ordering::SeqCst);
                    let (this, open) = (this.clone(), open.clone());
                    std::thread::spawn(move || {
                        this.connection(stream);
                        open.fetch_sub(1, Ordering::SeqCst);
                    });
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(addr)
    }

    /// `invite` : crée l’invitation et rend le fichier à transmettre.
    pub fn invite(&self, folder: &str, target: &Arc<Store>, values: &Invite, accept: Accept) -> Result<(Value, Summary), String> {
        let now = (self.clock)();
        let until = match values.expires {
            Some(until) if ROLES.iter().any(|(k, _)| *k == values.role) && until > now && until - now <= 30 * 86_400_000 => until,
            _ => return Err(BAD_INVITE.into()),
        };
        if values.title.trim().is_empty() || utf16_len(&values.title) > 110 {
            return Err(NO_TITLE.into());
        }
        {
            let mut state = self.state.lock().unwrap();
            state.invitations.retain(|e| e.expires >= now);
            if state.invitations.len() >= MAX_INVITATIONS {
                return Err(TOO_MANY.into());
            }
        }
        let addr = self.server(&values.host)?;
        let id = uuid::Uuid::new_v4().to_string();
        let key = random::<32>();
        let url = format!("http://{}:{}{PREFIX}{id}", values.host, addr.port());
        let entry = Entry {
            id: id.clone(),
            key,
            folder: folder.to_string(),
            target: target.clone(),
            expires: until,
            role: values.role.clone(),
            title: values.title.trim().to_string(),
            accept,
            requests: Vec::new(),
        };
        let summary = entry.summary();
        let invitation = json!({
            "version": 1, "id": id, "url": url, "expires": until, "role": entry.role,
            "title": entry.title, "key": URL_SAFE_NO_PAD.encode(key),
        });
        self.state.lock().unwrap().invitations.push(entry);
        Ok((invitation, summary))
    }

    pub fn list(&self, folder: &str, target: &Arc<Store>) -> Vec<Summary> {
        let state = self.state.lock().unwrap();
        state.invitations.iter().filter(|e| e.scoped(folder, target)).map(Entry::summary).collect()
    }

    pub fn revoke(&self, folder: &str, target: &Arc<Store>, id: &str) -> bool {
        let mut state = self.state.lock().unwrap();
        let Some(i) = state.invitations.iter().position(|e| e.id == id) else { return false };
        if !state.invitations[i].scoped(folder, target) {
            return false;
        }
        state.invitations.remove(i);
        true
    }

    fn connection(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        let (code, body) = match read_request(&mut stream, Instant::now() + Duration::from_secs(20)) {
            Ok(request) => self.route(request),
            Err(_) => (400, json!({"error": "Message refusé."})),
        };
        let text = body.to_string();
        let reason = match code {
            200 => "OK",
            400 => "Bad Request",
            403 => "Forbidden",
            404 => "Not Found",
            _ => "Too Many Requests",
        };
        let head = format!(
            "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            text.len()
        );
        let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(text.as_bytes()));
        let _ = stream.flush();
        let _ = stream.shutdown(Shutdown::Both);
    }

    fn route(&self, request: Request) -> (u16, Value) {
        let unavailable = || (404, json!({"error": UNAVAILABLE}));
        let id = request.target.strip_prefix(PREFIX).filter(|id| token(id)).map(str::to_string);
        let (Some(id), true, true) = (id, request.method == "POST", request.content_type.as_deref() == Some("application/json")) else {
            return unavailable();
        };
        let (key, accept) = {
            let state = self.state.lock().unwrap();
            match state.invitations.iter().find(|e| e.id.eq_ignore_ascii_case(&id)) {
                Some(e) => (e.key, e.accept.clone()),
                None => return unavailable(),
            }
        };
        if !accept() {
            return unavailable();
        }
        let Ok(sealed) = serde_json::from_slice::<Value>(&request.body) else { return (400, json!({"error": "Message refusé."})) };
        let Ok(command) = reveal(&key, &sealed, &format!("ask:{id}")) else { return (403, json!({"error": "Accès refusé."})) };
        let now = (self.clock)();
        let asked = command.get("request").and_then(Value::as_str).filter(|r| token(r)).map(str::to_string);
        let time = command.get("time").and_then(Value::as_f64).filter(|t| t.is_finite());
        let (Some(asked), Some(time)) = (asked, time) else { return (403, json!({"error": "Message périmé."})) };
        if (time - now as f64).abs() > (5 * INTERVAL) as f64 {
            return (403, json!({"error": "Message périmé."}));
        }
        {
            let mut state = self.state.lock().unwrap();
            let Some(entry) = state.invitations.iter_mut().find(|e| e.id.eq_ignore_ascii_case(&id)) else { return unavailable() };
            entry.requests.retain(|(_, t)| *t >= now - 10 * INTERVAL);
            if entry.requests.iter().any(|(r, _)| *r == asked) || entry.requests.len() >= MAX_REQUESTS {
                return (429, json!({"error": "Message déjà reçu ou limite atteinte."}));
            }
            entry.requests.push((asked.clone(), now));
        }
        let data = match self.command(&id, &command, now) {
            Ok(data) => json!({"ok": true, "data": data}),
            Err(error) => json!({"ok": false, "error": clip(&error, 320)}),
        };
        (200, protect(&key, &data, &format!("answer:{id}:{asked}")))
    }

    fn command(&self, id: &str, command: &Value, now: i64) -> Result<Value, String> {
        let (folder, target, accept, role, title, expires) = {
            let state = self.state.lock().unwrap();
            let e = state.invitations.iter().find(|e| e.id.eq_ignore_ascii_case(id)).ok_or(UNAVAILABLE)?;
            (e.folder.clone(), e.target.clone(), e.accept.clone(), e.role.clone(), e.title.clone(), e.expires)
        };
        if expires <= now {
            return Err(EXPIRED.into());
        }
        let snapshot = target.snapshot().map_err(|e| e.to_string())?;
        if !accept() {
            return Err(UNAVAILABLE.into());
        }
        let prefix = format!("{folder}/");
        let records: Vec<_> = snapshot.notes.iter().filter(|n| n.path.starts_with(&prefix)).collect();
        let kind = command.get("kind").and_then(Value::as_str).unwrap_or("");
        if kind == "list" {
            let notes: Vec<Value> =
                records.iter().take(300).map(|n| json!({"path": &n.path[prefix.len()..], "rev": n.rev})).collect();
            return Ok(json!({"title": title, "role": role, "expires": expires, "notes": notes}));
        }
        if kind != "read" && kind != "save" {
            return Err("Action non disponible.".into());
        }
        let relative = command.get("path").and_then(Value::as_str).ok_or("Chemin Markdown non valide.")?;
        validate_path(relative, true).map_err(|e| e.to_string())?;
        let path = format!("{prefix}{relative}");
        let note = records.iter().find(|n| n.path == path).ok_or(NOT_SHARED)?;
        if kind == "read" {
            return Ok(json!({"path": relative, "rev": note.rev, "text": note.text}));
        }
        if role != "editor" {
            return Err(READ_ONLY.into());
        }
        let text = command.get("text").and_then(Value::as_str).filter(|t| t.len() <= TEXT_LIMIT);
        let rev = command.get("rev").and_then(Value::as_str).filter(|r| revision(r));
        let (Some(text), Some(rev)) = (text, rev) else { return Err(BAD_NOTE.into()) };
        if rev != note.rev {
            return Err(CHANGED.into());
        }
        match target.save(&path, text, Some(rev)).map_err(|e| e.to_string())? {
            Saved::Written { rev } => Ok(json!({"rev": rev, "path": relative, "text": text})),
            Saved::Conflict { .. } => Err(CHANGED.into()),
        }
    }

    /// `join` : vérifie le fichier d’invitation puis lit la liste des notes.
    pub fn join(&self, invite: &Value) -> Result<Joined, String> {
        let id = invite.get("id").and_then(Value::as_str).filter(|id| token(id));
        let key = invite
            .get("key")
            .and_then(Value::as_str)
            .filter(|k| k.len() == 43 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'));
        let expires = invite.get("expires").and_then(Value::as_f64).filter(|e| e.is_finite());
        let version = invite.get("version").and_then(Value::as_f64) == Some(1.0);
        let (true, Some(id), Some(key), Some(expires)) = (version, id, key, expires) else { return Err(BAD_FILE.into()) };
        if expires <= (self.clock)() as f64 {
            return Err(BAD_FILE.into());
        }
        let url = invite.get("url").and_then(Value::as_str).and_then(|u| url::Url::parse(u).ok()).ok_or(BAD_URL)?;
        let host = url.host_str().unwrap_or("").to_string();
        let path = format!("{PREFIX}{id}");
        if url.scheme() != "http"
            || !private_host(&host)
            || url.port().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some_and(|q| !q.is_empty())
            || url.fragment().is_some_and(|f| !f.is_empty())
            || url.path() != path
        {
            return Err(NOT_PRIVATE.into());
        }
        let key: [u8; 32] = decode(key).and_then(|k| k.try_into().ok()).ok_or(BAD_FILE)?;
        let guest = Guest { id: id.to_string(), url: url.to_string(), host, port: url.port().unwrap_or(80), path, key };
        let list = self.call(&guest, "list", &Value::Null)?;
        let handle = uuid::Uuid::new_v4().to_string();
        self.state.lock().unwrap().guests.insert(handle.clone(), guest);
        let text = |k: &str| list.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let notes = list
            .get("notes")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| Some((r.get("path")?.as_str()?.to_string(), r.get("rev")?.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Joined {
            handle,
            title: text("title"),
            role: text("role"),
            expires: list.get("expires").and_then(Value::as_f64).unwrap_or(0.0) as i64,
            notes,
        })
    }

    /// `remote` : `list`, `read` ou `save` sur le partage ouvert.
    pub fn remote(&self, handle: &str, kind: &str, value: &Value) -> Result<Value, String> {
        let guest = self.state.lock().unwrap().guests.get(handle).cloned();
        let Some(guest) = guest.filter(|_| matches!(kind, "list" | "read" | "save")) else { return Err(NO_GUEST.into()) };
        self.call(&guest, kind, value)
    }

    pub fn read(&self, handle: &str, path: &str) -> Result<Remote, String> {
        remote_note(self.remote(handle, "read", &json!({"path": path}))?)
    }

    pub fn save(&self, handle: &str, note: &Remote) -> Result<Remote, String> {
        remote_note(self.remote(handle, "save", &json!({"path": note.path, "rev": note.rev, "text": note.text}))?)
    }

    /// Envoie une commande chiffrée ; `JSON.stringify` omet les champs absents.
    fn call(&self, guest: &Guest, kind: &str, value: &Value) -> Result<Value, String> {
        let request = uuid::Uuid::new_v4().to_string();
        let mut command = Map::new();
        command.insert("kind".into(), json!(kind));
        command.insert("request".into(), json!(request));
        command.insert("time".into(), json!((self.clock)()));
        for field in ["path", "rev", "text"] {
            if let Some(v) = value.get(field).filter(|v| !v.is_null()) {
                command.insert(field.into(), v.clone());
            }
        }
        let body = protect(&guest.key, &Value::Object(command), &format!("ask:{}", guest.id)).to_string();
        let (status, answer) = post(guest, &body).map_err(|_| UNREACHABLE.to_string())?;
        if (300..400).contains(&status) {
            return Err(UNREACHABLE.into());
        }
        if !(200..300).contains(&status) {
            return Err(GONE.into());
        }
        let answer: Value = serde_json::from_slice(&answer).map_err(|_| BAD_DATA.to_string())?;
        let message = reveal(&guest.key, &answer, &format!("answer:{}:{request}", guest.id))?;
        if message.get("ok") != Some(&Value::Bool(true)) {
            return Err(message.get("error").and_then(Value::as_str).unwrap_or("").to_string());
        }
        Ok(message.get("data").cloned().unwrap_or(Value::Null))
    }

    /// Adresse du partage ouvert (affichée à la personne invitée).
    pub fn guest_url(&self, handle: &str) -> Option<String> {
        self.state.lock().unwrap().guests.get(handle).map(|g| g.url.clone())
    }

    pub fn shutdown(&self) {
        let mut state = self.state.lock().unwrap();
        state.guests.clear();
        state.invitations.clear();
        for (_, server) in state.servers.drain() {
            server.stop.store(true, Ordering::SeqCst);
            let _ = TcpStream::connect_timeout(&server.addr, Duration::from_millis(200));
        }
    }
}

fn remote_note(value: Value) -> Result<Remote, String> {
    let text = |k: &str| value.get(k).and_then(Value::as_str).map(str::to_string);
    match (text("path"), text("rev"), text("text")) {
        (Some(path), Some(rev), Some(text)) => Ok(Remote { path, rev, text }),
        _ => Err(BAD_DATA.into()),
    }
}

struct Request {
    method: String,
    target: String,
    content_type: Option<String>,
    body: Vec<u8>,
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn read_request(stream: &mut TcpStream, deadline: Instant) -> std::io::Result<Request> {
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "requête");
    let mut buf = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    let head_end = loop {
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 64 * 1024 || Instant::now() > deadline {
            return Err(bad());
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Err(bad());
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
    let mut content_type = None;
    let mut length = None;
    let mut chunked = false;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim().to_string();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-type" => content_type = Some(value),
            "content-length" => length = value.parse::<usize>().ok(),
            "transfer-encoding" => chunked = value.eq_ignore_ascii_case("chunked"),
            _ => {}
        }
    }
    let mut body = buf[head_end + 4..].to_vec();
    if chunked {
        loop {
            if let Some(decoded) = dechunk(&body)? {
                body = decoded;
                break;
            }
            if body.len() > BODY_LIMIT + 64 * 1024 || Instant::now() > deadline {
                return Err(bad());
            }
            let n = stream.read(&mut chunk)?;
            if n == 0 {
                return Err(bad());
            }
            body.extend_from_slice(&chunk[..n]);
        }
    } else {
        let length = length.unwrap_or(0);
        if length > BODY_LIMIT {
            return Err(bad());
        }
        while body.len() < length {
            if Instant::now() > deadline {
                return Err(bad());
            }
            let n = stream.read(&mut chunk)?;
            if n == 0 {
                return Err(bad());
            }
            body.extend_from_slice(&chunk[..n]);
        }
        body.truncate(length);
    }
    if body.len() > BODY_LIMIT {
        return Err(bad());
    }
    Ok(Request { method, target, content_type, body })
}

/// Corps « chunked » complet, ou `None` s’il manque encore des octets.
fn dechunk(data: &[u8]) -> std::io::Result<Option<Vec<u8>>> {
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "chunk");
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        let Some(end) = find(&data[at..], b"\r\n") else { return Ok(None) };
        let line = std::str::from_utf8(&data[at..at + end]).map_err(|_| bad())?;
        let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16).map_err(|_| bad())?;
        at += end + 2;
        if size == 0 {
            return Ok(Some(out));
        }
        if data.len() < at + size + 2 {
            return Ok(None);
        }
        out.extend_from_slice(&data[at..at + size]);
        at += size + 2;
        if out.len() > BODY_LIMIT {
            return Err(bad());
        }
    }
}

/// POST minimal sans suivre de redirection, 15 s au plus.
fn post(guest: &Guest, body: &str) -> std::io::Result<(u16, Vec<u8>)> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let addr: SocketAddr = format!("{}:{}", guest.host, guest.port)
        .parse()
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "adresse"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(15))?;
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    stream.set_write_timeout(Some(Duration::from_secs(15)))?;
    let head = format!(
        "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        guest.path,
        guest.host,
        guest.port,
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()?;
    let mut raw = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        if Instant::now() > deadline || raw.len() > BODY_LIMIT * 2 {
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "délai"));
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&chunk[..n]);
    }
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "réponse");
    let end = find(&raw, b"\r\n\r\n").ok_or_else(bad)?;
    let head = String::from_utf8_lossy(&raw[..end]).into_owned();
    let status = head.split(' ').nth(1).and_then(|s| s.parse::<u16>().ok()).ok_or_else(bad)?;
    let chunked = head
        .lines()
        .any(|l| l.split_once(':').is_some_and(|(n, v)| n.trim().eq_ignore_ascii_case("transfer-encoding") && v.trim().eq_ignore_ascii_case("chunked")));
    let rest = &raw[end + 4..];
    let body = if chunked { dechunk(rest)?.ok_or_else(bad)? } else { rest.to_vec() };
    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_hosts_follow_the_0_8_2_rule() {
        for ok in ["127.0.0.1", "10.0.0.4", "192.168.1.20", "172.16.0.1", "172.31.255.9", "10.999.1.1"] {
            assert!(private_host(ok), "{ok}");
        }
        for bad in ["127.0.0.2", "172.15.0.1", "172.32.0.1", "8.8.8.8", "localhost", "192.168.1", "10.0.0.1.5", "10.0.0.1234"] {
            assert!(!private_host(bad), "{bad}");
        }
        assert_eq!(addresses()[0], "127.0.0.1");
        assert_eq!(role_label("editor"), "Modification");
    }

    #[test]
    fn boxes_open_only_with_the_same_key_and_context() {
        let key = [7u8; 32];
        let value = json!({"kind": "list", "time": 1_700_000_000_000_i64});
        let sealed = protect(&key, &value, "ask:x");
        assert_eq!(sealed["n"].as_str().unwrap().len(), 16);
        assert_eq!(sealed["t"].as_str().unwrap().len(), 22);
        assert_eq!(reveal(&key, &sealed, "ask:x").unwrap(), value);
        assert_eq!(reveal(&key, &sealed, "ask:y").unwrap_err(), BAD_DATA);
        assert_eq!(reveal(&[8u8; 32], &sealed, "ask:x").unwrap_err(), BAD_DATA);
        let mut cut = sealed.clone();
        cut["n"] = json!("abc");
        assert_eq!(reveal(&key, &cut, "ask:x").unwrap_err(), BAD_DATA);
        assert_eq!(clip("éé", 1), "é");
    }

    const DAY: i64 = 86_400_000;

    struct Fixture {
        _dir: tempfile::TempDir,
        root: std::path::PathBuf,
        store: Arc<Store>,
    }

    fn vault() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("coffre");
        std::fs::create_dir_all(root.join("Projets/Jeux/Mon jeu")).unwrap();
        std::fs::write(root.join("Projets/Jeux/Mon jeu/Mon jeu.md"), "# Mon jeu\n").unwrap();
        std::fs::write(root.join("Projets/Jeux/Mon jeu/Idées.md"), "Une idée\r\n").unwrap();
        std::fs::write(root.join("Privé.md"), "secret").unwrap();
        let (store, _) = Store::open(&root, &dir.path().join("recup")).unwrap();
        Fixture { root, store, _dir: dir }
    }

    fn invite(role: &str, title: &str, expires: Option<i64>) -> Invite {
        Invite { host: "127.0.0.1".into(), role: role.into(), title: title.into(), expires }
    }

    const FOLDER: &str = "Projets/Jeux/Mon jeu";

    #[test]
    fn a_guest_reads_and_edits_only_the_shared_folder() {
        let f = vault();
        let host = Sharing::new();
        let guest = Sharing::new();
        let yes: Accept = Arc::new(|| true);
        let now = now_ms();
        let (file, summary) = host.invite(FOLDER, &f.store, &invite("reader", "  Équipe  ", Some(now + DAY)), yes.clone()).unwrap();
        let keys: Vec<&str> = file.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["version", "id", "url", "expires", "role", "title", "key"]);
        assert_eq!(summary.title, "Équipe");
        assert_eq!(file["key"].as_str().unwrap().len(), 43);
        assert!(file["url"].as_str().unwrap().starts_with("http://127.0.0.1:"));
        assert_eq!(host.list(FOLDER, &f.store), std::slice::from_ref(&summary));
        assert!(host.list("Projets/Jeux/Autre", &f.store).is_empty());

        let joined = guest.join(&file).unwrap();
        assert_eq!((joined.title.as_str(), joined.role.as_str(), joined.expires), ("Équipe", "reader", now + DAY));
        let mut paths: Vec<&str> = joined.notes.iter().map(|(p, _)| p.as_str()).collect();
        paths.sort();
        assert_eq!(paths, ["Idées.md", "Mon jeu.md"]);
        let note = guest.read(&joined.handle, "Idées.md").unwrap();
        assert_eq!(note.text, "Une idée\n", "le texte arrive normalisé comme dans le coffre");
        assert_eq!(guest.read(&joined.handle, "../Privé.md").unwrap_err(), "Chemin Markdown non valide.");
        assert_eq!(guest.read(&joined.handle, "Absente.md").unwrap_err(), NOT_SHARED);
        let edited = Remote { text: "Changé".into(), ..note.clone() };
        assert_eq!(guest.save(&joined.handle, &edited).unwrap_err(), READ_ONLY);
        assert_eq!(guest.remote("inconnu", "list", &Value::Null).unwrap_err(), NO_GUEST);
        assert_eq!(guest.remote(&joined.handle, "delete", &Value::Null).unwrap_err(), NO_GUEST);

        let (file, _) = host.invite(FOLDER, &f.store, &invite("editor", "Écriture", Some(now + DAY)), yes).unwrap();
        let joined = guest.join(&file).unwrap();
        let note = guest.read(&joined.handle, "Idées.md").unwrap();
        let saved = guest.save(&joined.handle, &Remote { text: "Deux idées\n".into(), ..note.clone() }).unwrap();
        assert_eq!(std::fs::read_to_string(f.root.join("Projets/Jeux/Mon jeu/Idées.md")).unwrap(), "Deux idées\r\n", "fins de ligne du fichier gardées");
        assert_ne!(saved.rev, note.rev);
        assert_eq!(guest.save(&joined.handle, &Remote { text: "Ancienne".into(), ..note }).unwrap_err(), CHANGED);
        let bad = Remote { rev: "abc".into(), ..saved.clone() };
        assert_eq!(guest.save(&joined.handle, &bad).unwrap_err(), BAD_NOTE);
        assert_eq!(std::fs::read_to_string(f.root.join("Privé.md")).unwrap(), "secret");

        let id = file["id"].as_str().unwrap();
        assert!(!host.revoke("Projets/Jeux/Autre", &f.store, id));
        assert!(host.revoke(FOLDER, &f.store, id));
        assert_eq!(guest.read(&joined.handle, "Idées.md").unwrap_err(), GONE);
        host.shutdown();
        assert_eq!(guest.join(&file).unwrap_err(), UNREACHABLE);
    }

    #[test]
    fn replays_stale_messages_and_closed_vaults_are_refused() {
        let f = vault();
        let clock = Arc::new(std::sync::atomic::AtomicI64::new(now_ms()));
        let c = clock.clone();
        let host = Sharing::with_clock(Arc::new(move || c.load(Ordering::SeqCst)));
        let open = Arc::new(AtomicBool::new(true));
        let o = open.clone();
        let now = clock.load(Ordering::SeqCst);
        let (file, _) =
            host.invite(FOLDER, &f.store, &invite("reader", "Rejeu", Some(now + DAY)), Arc::new(move || o.load(Ordering::SeqCst))).unwrap();
        let guest = Sharing::new();
        let joined = guest.join(&file).unwrap();
        let g = guest.state.lock().unwrap().guests[&joined.handle].clone();

        // Le même message envoyé deux fois.
        let command = json!({"kind": "list", "request": uuid::Uuid::new_v4().to_string(), "time": now});
        let body = protect(&g.key, &command, &format!("ask:{}", g.id)).to_string();
        assert_eq!(post(&g, &body).unwrap().0, 200);
        let (status, answer) = post(&g, &body).unwrap();
        assert_eq!(status, 429);
        assert_eq!(serde_json::from_slice::<Value>(&answer).unwrap()["error"], "Message déjà reçu ou limite atteinte.");

        // Une mauvaise clé, un contexte faux, un message trop vieux.
        let forged = protect(&[1u8; 32], &command, &format!("ask:{}", g.id)).to_string();
        assert_eq!(post(&g, &forged).unwrap().0, 403);
        let old = json!({"kind": "list", "request": uuid::Uuid::new_v4().to_string(), "time": now - 6 * INTERVAL});
        let (status, answer) = post(&g, &protect(&g.key, &old, &format!("ask:{}", g.id)).to_string()).unwrap();
        assert_eq!((status, serde_json::from_slice::<Value>(&answer).unwrap()["error"].clone()), (403, json!("Message périmé.")));
        assert_eq!(post(&g, "pas du json").unwrap().0, 400);
        let other = Guest { path: format!("{PREFIX}{}", uuid::Uuid::new_v4()), ..g.clone() };
        assert_eq!(post(&other, &body).unwrap().0, 404);

        // Le coffre a changé chez la personne qui partage.
        open.store(false, Ordering::SeqCst);
        assert_eq!(guest.read(&joined.handle, "Idées.md").unwrap_err(), GONE);
        open.store(true, Ordering::SeqCst);

        // Invitation expirée : la réponse chiffrée le dit.
        clock.store(now + DAY + 1, Ordering::SeqCst);
        let late = Sharing::with_clock(Arc::new(move || now + DAY + 1));
        let g2 = Guest { ..g.clone() };
        let command = json!({"kind": "list", "request": uuid::Uuid::new_v4().to_string(), "time": now + DAY + 1});
        let request = command["request"].as_str().unwrap().to_string();
        let (status, answer) = post(&g2, &protect(&g.key, &command, &format!("ask:{}", g.id)).to_string()).unwrap();
        assert_eq!(status, 200);
        let message = reveal(&g.key, &serde_json::from_slice(&answer).unwrap(), &format!("answer:{}:{request}", g.id)).unwrap();
        assert_eq!(message, json!({"ok": false, "error": EXPIRED}));
        drop(late);
        host.shutdown();
    }

    #[test]
    fn invitations_and_files_are_checked_like_0_8_2() {
        let f = vault();
        let host = Sharing::new();
        let yes: Accept = Arc::new(|| true);
        let now = now_ms();
        for (values, error) in [
            (invite("owner", "A", Some(now + DAY)), BAD_INVITE),
            (invite("reader", "A", Some(now - 1)), BAD_INVITE),
            (invite("reader", "A", Some(now + 31 * DAY)), BAD_INVITE),
            (invite("reader", "A", None), BAD_INVITE),
            (invite("reader", "   ", Some(now + DAY)), NO_TITLE),
            (invite("reader", &"é".repeat(111), Some(now + DAY)), NO_TITLE),
            (Invite { host: "8.8.8.8".into(), ..invite("reader", "A", Some(now + DAY)) }, BAD_HOST),
        ] {
            assert_eq!(host.invite(FOLDER, &f.store, &values, yes.clone()).unwrap_err(), error);
        }
        for i in 0..MAX_INVITATIONS {
            host.invite(FOLDER, &f.store, &invite("reader", &format!("N{i}"), Some(now + DAY)), yes.clone()).unwrap();
        }
        assert_eq!(host.invite(FOLDER, &f.store, &invite("reader", "Trop", Some(now + DAY)), yes.clone()).unwrap_err(), TOO_MANY);
        let (good, _) = {
            host.shutdown();
            host.invite(FOLDER, &f.store, &invite("reader", "Bon", Some(now + DAY)), yes).unwrap()
        };
        let guest = Sharing::new();
        let with = |key: &str, value: Value| {
            let mut v = good.clone();
            v[key] = value;
            v
        };
        let id = good["id"].as_str().unwrap();
        let port = good["url"].as_str().unwrap().rsplit(':').next().unwrap().split('/').next().unwrap().to_string();
        for (file, error) in [
            (with("version", json!(2)), BAD_FILE),
            (with("id", json!("x")), BAD_FILE),
            (with("key", json!("court")), BAD_FILE),
            (with("expires", json!(now - 1)), BAD_FILE),
            (with("url", json!("pas une adresse")), BAD_URL),
            (with("url", json!(format!("https://127.0.0.1:{port}{PREFIX}{id}"))), NOT_PRIVATE),
            (with("url", json!(format!("http://8.8.8.8:{port}{PREFIX}{id}"))), NOT_PRIVATE),
            (with("url", json!(format!("http://127.0.0.1{PREFIX}{id}"))), NOT_PRIVATE),
            (with("url", json!(format!("http://127.0.0.1:{port}{PREFIX}{id}?x=1"))), NOT_PRIVATE),
            (with("url", json!(format!("http://a:b@127.0.0.1:{port}{PREFIX}{id}"))), NOT_PRIVATE),
            (with("url", json!(format!("http://127.0.0.1:{port}/autre/{id}"))), NOT_PRIVATE),
        ] {
            assert_eq!(guest.join(&file).unwrap_err(), error, "{file}");
        }
        assert!(guest.join(&good).is_ok());
        host.shutdown();
    }

    #[test]
    fn chunked_bodies_are_read_whole() {
        assert_eq!(dechunk(b"3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n").unwrap().unwrap(), b"abcde");
        assert_eq!(dechunk(b"3\r\nab").unwrap(), None);
    }
}
