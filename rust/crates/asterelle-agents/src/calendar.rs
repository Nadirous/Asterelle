//! « Relier Google Agenda » : port de `desktop/calendar-oauth.mjs` (0.8.2).
//!
//! Client OAuth « Application de bureau » choisi par l’utilisateur, autorisation
//! PKCE (S256) dans le navigateur avec retour sur `127.0.0.1`, lecture seule
//! (`calendar.events.readonly`), jeton renouvelable gardé par l’application
//! (protégé par le système, comme `safeStorage`), événements de 32 jours au plus.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const CONSENT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN: &str = "https://oauth2.googleapis.com/token";
pub const EVENTS: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
pub const SCOPE: &str = "https://www.googleapis.com/auth/calendar.events.readonly";
pub const PATH: &str = "/asterelle-agenda";

pub const BAD_CLIENT: &str = "Choisis le fichier OAuth JSON d’un client Google de type Application de bureau.";
pub const BUSY: &str = "Une autorisation est déjà en cours.";
pub const EXPIRED: &str = "L’autorisation a expiré.";
pub const DENIED: &str = "L’autorisation Google n’a pas été accordée.";
pub const CANCELLED: &str = "Cette liaison a été annulée.";
pub const NO_REFRESH: &str = "Google n’a pas fourni l’autorisation renouvelable.";
pub const NOT_RENEWED: &str = "Google n’a pas renouvelé l’autorisation. Relie à nouveau ton compte.";
pub const INCOMPLETE: &str = "La réponse de Google Agenda est incomplète.";
pub const CHANGED: &str = "La liaison a changé.";
pub const NOT_LINKED: &str = "Relie Google Agenda avant de consulter les événements.";
pub const BAD_DAY: &str = "Choisis une date d’agenda.";
pub const NO_ANSWER: &str = "Google Agenda ne répond pas pour cette période.";
pub const LINKED_PAGE: &str = "Google Agenda est relié. Tu peux revenir dans Asterelle.";
pub const INTERRUPTED_PAGE: &str = "Autorisation Google Agenda interrompue.";
pub const UNKNOWN_ROUTE: &str = "Route inconnue.";
/// Délai pour finir l’autorisation dans le navigateur.
pub const WAIT: Duration = Duration::from_secs(5 * 60);

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// Adresses de Google ; les tests les remplacent par un faux serveur local.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub consent: String,
    pub token: String,
    pub events: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self { consent: CONSENT.into(), token: TOKEN.into(), events: EVENTS.into() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub client_id: String,
    pub client_secret: String,
}

/// Liaison enregistrée, même JSON que la 0.8.2 (`{clientId, clientSecret, refresh, access, expires}`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: String,
    #[serde(default)]
    pub refresh: String,
    #[serde(default)]
    pub access: String,
    #[serde(default)]
    pub expires: i64,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Status {
    pub linked: bool,
    pub connecting: bool,
    pub expires: i64,
    pub failure: String,
}

pub type Reader = Box<dyn Fn() -> Option<Credentials> + Send + Sync>;
pub type Save = Box<dyn Fn(Option<&Credentials>) -> Result<(), String> + Send + Sync>;

/// `desktopCalendarClient` : seul un client « installed » au format Google est accepté.
pub fn desktop_client(source: &Value) -> Result<Client, String> {
    let c = &source["installed"];
    let id = c["client_id"].as_str().unwrap_or("");
    let secret = c["client_secret"].as_str();
    let id_ok = id.strip_suffix(".apps.googleusercontent.com").is_some_and(|p| !p.is_empty() && p.chars().all(|ch| ch == '-' || ch.is_ascii_alphanumeric()));
    match secret {
        Some(s) if id_ok && (5..=200).contains(&s.encode_utf16().count()) => Ok(Client { client_id: id.into(), client_secret: s.into() }),
        _ => Err(BAD_CLIENT.into()),
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn opaque() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("aléa système");
    B64.encode(bytes)
}

/// `pkce` : défi S256 du vérificateur.
pub fn challenge(verifier: &str) -> String {
    B64.encode(Sha256::digest(verifier.as_bytes()))
}

fn same(left: Option<&str>, right: &str) -> bool {
    let Some(left) = left else { return false };
    left.len() == right.len() && left.bytes().zip(right.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// `limit` : texte coupé à 240 unités, vide si ce n’est pas une chaîne.
fn limit(value: &Value) -> String {
    let Some(s) = value.as_str() else { return String::new() };
    let mut out = String::new();
    let mut units = 0;
    for ch in s.chars() {
        units += ch.len_utf16();
        if units > 240 {
            break;
        }
        out.push(ch);
    }
    out
}

fn iso_day(value: &str) -> bool {
    value.len() == 10 && value.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

fn iso_ms(ms: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(ms).map(|d| d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()).unwrap_or_default()
}

struct Flow {
    id: u64,
    client: Client,
    state: String,
    verifier: String,
    redirect: String,
    used: bool,
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    pending: Option<Flow>,
    failure: String,
}

struct Inner {
    ends: Endpoints,
    read: Reader,
    save: Save,
    state: Mutex<State>,
    renewal: Mutex<()>,
    next: AtomicU64,
}

/// `CalendarOAuth` de la 0.8.2.
#[derive(Clone)]
pub struct CalendarOAuth {
    inner: Arc<Inner>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(10)).timeout(Duration::from_secs(15)).build()
}

impl CalendarOAuth {
    pub fn new(ends: Endpoints, read: Reader, save: Save) -> Self {
        Self { inner: Arc::new(Inner { ends, read, save, state: Mutex::default(), renewal: Mutex::new(()), next: AtomicU64::new(1) }) }
    }

    pub fn status(&self) -> Status {
        let stored = (self.inner.read)();
        let st = self.inner.state.lock().unwrap();
        Status {
            linked: stored.as_ref().is_some_and(|c| !c.refresh.is_empty()),
            connecting: st.pending.is_some(),
            expires: stored.map_or(0, |c| c.expires),
            failure: st.failure.clone(),
        }
    }

    /// Ouvre la page de consentement ; le retour du navigateur est attendu cinq minutes.
    pub fn approve(&self, config: &Value, open: impl FnOnce(&str) -> Result<(), String>) -> Result<Status, String> {
        let client = desktop_client(config)?;
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (state, verifier) = (opaque(), opaque());
        let redirect = format!("http://127.0.0.1:{port}{PATH}");
        let stop = Arc::new(AtomicBool::new(false));
        let id = self.inner.next.fetch_add(1, Ordering::Relaxed);
        {
            let mut st = self.inner.state.lock().unwrap();
            if st.pending.is_some() {
                return Err(BUSY.into());
            }
            st.failure.clear();
            st.pending = Some(Flow { id, client: client.clone(), state: state.clone(), verifier: verifier.clone(), redirect: redirect.clone(), used: false, stop: stop.clone() });
        }
        let this = self.clone();
        std::thread::spawn(move || this.serve(listener, id, stop));
        let params = [
            ("client_id", client.client_id.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("access_type", "offline"),
            ("prompt", "consent"),
            ("state", state.as_str()),
            ("code_challenge", &challenge(&verifier)),
            ("code_challenge_method", "S256"),
        ];
        let query = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(params).finish();
        if let Err(e) = open(&format!("{}?{query}", self.inner.ends.consent)) {
            self.end(Some(id));
            return Err(e);
        }
        Ok(self.status())
    }

    fn serve(&self, listener: TcpListener, id: u64, stop: Arc<AtomicBool>) {
        let deadline = Instant::now() + WAIT;
        while !stop.load(Ordering::Relaxed) {
            if Instant::now() >= deadline {
                let mut st = self.inner.state.lock().unwrap();
                if st.pending.as_ref().is_some_and(|f| f.id == id) {
                    st.failure = EXPIRED.into();
                    st.pending = None;
                }
                return;
            }
            match listener.accept() {
                Ok((stream, _)) => self.answer(stream, id),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => std::thread::sleep(Duration::from_millis(40)),
            }
        }
    }

    fn answer(&self, mut stream: TcpStream, id: u64) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut head = Vec::new();
        let mut buf = [0u8; 1024];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 16 * 1024 {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => head.extend_from_slice(&buf[..n]),
            }
        }
        let text = String::from_utf8_lossy(&head);
        let mut first = text.lines().next().unwrap_or("").split(' ');
        let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
        let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok();
        let param = |name: &str| url.as_ref().and_then(|u| u.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned()));
        let route = {
            let st = self.inner.state.lock().unwrap();
            st.pending.as_ref().filter(|f| f.id == id && !f.used).is_some_and(|f| {
                method == "GET" && url.as_ref().is_some_and(|u| u.path() == PATH) && same(param("state").as_deref(), &f.state)
            })
        };
        if !route {
            return reply(&mut stream, 404, "text/plain", UNKNOWN_ROUTE, false);
        }
        match self.callback(id, param("code")) {
            Ok(()) => reply(&mut stream, 200, "text/plain; charset=utf-8", LINKED_PAGE, true),
            Err(e) => {
                self.inner.state.lock().unwrap().failure = limit(&Value::String(e));
                reply(&mut stream, 400, "text/plain; charset=utf-8", INTERRUPTED_PAGE, false);
            }
        }
        self.end(Some(id));
    }

    fn callback(&self, id: u64, code: Option<String>) -> Result<(), String> {
        let code = code.filter(|c| !c.is_empty() && c.encode_utf16().count() <= 1500).ok_or(DENIED)?;
        let (client, verifier, redirect) = {
            let mut st = self.inner.state.lock().unwrap();
            let f = st.pending.as_mut().filter(|f| f.id == id).ok_or(CANCELLED)?;
            f.used = true;
            (f.client.clone(), f.verifier.clone(), f.redirect.clone())
        };
        let result = self.token(&[("grant_type", "authorization_code"), ("code", &code), ("code_verifier", &verifier), ("redirect_uri", &redirect)], &client)?;
        if !self.inner.state.lock().unwrap().pending.as_ref().is_some_and(|f| f.id == id) {
            return Err(CANCELLED.into());
        }
        let refresh = result["refresh_token"].as_str().filter(|r| !r.is_empty()).ok_or(NO_REFRESH)?;
        let creds = Credentials {
            client_id: client.client_id,
            client_secret: client.client_secret,
            refresh: refresh.into(),
            access: result["access_token"].as_str().unwrap_or("").into(),
            expires: now_ms() + (1000. * result["expires_in"].as_f64().unwrap_or(0.)) as i64,
        };
        (self.inner.save)(Some(&creds))
    }

    /// Arrête l’attente du navigateur (celle donnée, ou celle en cours).
    fn end(&self, id: Option<u64>) {
        let mut st = self.inner.state.lock().unwrap();
        if let Some(f) = st.pending.as_ref()
            && id.is_none_or(|id| f.id == id)
        {
            f.stop.store(true, Ordering::Relaxed);
            st.pending = None;
        }
    }

    pub fn cancel(&self) {
        self.end(None);
    }

    fn token(&self, fields: &[(&str, &str)], client: &Client) -> Result<Value, String> {
        let mut form: Vec<(&str, &str)> = fields.to_vec();
        form.push(("client_id", &client.client_id));
        form.push(("client_secret", &client.client_secret));
        let response = agent().post(&self.inner.ends.token).send_form(&form).map_err(|_| NOT_RENEWED.to_string())?;
        let result: Value = response.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or(INCOMPLETE)?;
        let expires = result["expires_in"].as_f64();
        if !result["access_token"].is_string() || !expires.is_some_and(|e| e.is_finite() && e > 0.) {
            return Err(INCOMPLETE.into());
        }
        Ok(result)
    }

    fn refresh(&self, entry: &Credentials) -> Result<Credentials, String> {
        let _one = self.inner.renewal.lock().unwrap();
        // Un autre appel vient peut-être de renouveler : on repart du jeton enregistré.
        if let Some(stored) = (self.inner.read)().filter(|s| s.refresh == entry.refresh && s.access != entry.access && s.expires > now_ms() + 60_000) {
            return Ok(stored);
        }
        let client = Client { client_id: entry.client_id.clone(), client_secret: entry.client_secret.clone() };
        let result = self.token(&[("grant_type", "refresh_token"), ("refresh_token", &entry.refresh)], &client)?;
        if (self.inner.read)().map(|s| s.refresh) != Some(entry.refresh.clone()) {
            return Err(CHANGED.into());
        }
        let updated = Credentials {
            access: result["access_token"].as_str().unwrap_or("").into(),
            refresh: result["refresh_token"].as_str().filter(|r| !r.is_empty()).unwrap_or(&entry.refresh).into(),
            expires: now_ms() + (1000. * result["expires_in"].as_f64().unwrap_or(0.)) as i64,
            ..entry.clone()
        };
        (self.inner.save)(Some(&updated))?;
        Ok(updated)
    }

    /// Événements du jour donné et des 31 suivants, au format des rendez-vous de la 0.8.2.
    pub fn list(&self, day: &str) -> Result<Vec<Value>, String> {
        let mut entry = (self.inner.read)().filter(|c| !c.refresh.is_empty()).ok_or(NOT_LINKED)?;
        let start = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok().filter(|_| iso_day(day)).ok_or(BAD_DAY)?;
        if entry.access.is_empty() || entry.expires < now_ms() + 60_000 {
            entry = self.refresh(&entry)?;
        }
        let start_ms = start.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis();
        let query = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs([
                ("timeMin", iso_ms(start_ms)),
                ("timeMax", iso_ms(start_ms + 32 * 86_400_000)),
                ("singleEvents", "true".into()),
                ("orderBy", "startTime".into()),
                ("maxResults", "250".into()),
            ])
            .finish();
        let url = format!("{}?{query}", self.inner.ends.events);
        let fetch = |access: &str| agent().get(&url).set("Authorization", &format!("Bearer {access}")).call().map_err(Box::new);
        let response = match fetch(&entry.access) {
            Err(e) if matches!(*e, ureq::Error::Status(401, _)) => {
                entry = self.refresh(&entry)?;
                fetch(&entry.access)
            }
            other => other,
        }
        .map_err(|_| NO_ANSWER.to_string())?;
        let data: Value = response.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or(NO_ANSWER)?;
        Ok(data["items"].as_array().map(|items| items.iter().take(250).filter_map(event).collect()).unwrap_or_default())
    }

    pub fn disconnect(&self) -> Result<(), String> {
        self.end(None);
        self.inner.state.lock().unwrap().failure.clear();
        (self.inner.save)(None)
    }
}

/// Un événement Google devenu rendez-vous (même forme que la 0.8.2).
fn event(row: &Value) -> Option<Value> {
    if row["status"] == "cancelled" {
        return None;
    }
    let title = Some(limit(&row["summary"])).filter(|t| !t.is_empty()).unwrap_or_else(|| "Rendez-vous Google Agenda".into());
    let uid = format!("google:{}", limit(&row["id"]));
    if let Some(day) = row["start"]["date"].as_str().filter(|d| iso_day(d)) {
        return Some(json!({"day": day, "time": "", "title": title, "uid": uid, "duration": 0}));
    }
    let parse = |v: &Value| v.as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp_millis());
    let begins = parse(&row["start"]["dateTime"])?;
    let duration = parse(&row["end"]["dateTime"]).map_or(0, |ends| ((ends - begins) as f64 / 60_000.).round().clamp(0., 1440.) as i64);
    let iso = iso_ms(begins);
    Some(json!({"day": &iso[..10], "time": &iso[11..16], "zone": "UTC", "duration": duration, "title": title, "uid": uid, "category": "Google Agenda"}))
}

fn reply(stream: &mut TcpStream, code: u16, kind: &str, body: &str, safe: bool) {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        _ => "Not Found",
    };
    let extra = if safe { "Cache-Control: no-store\r\nContent-Security-Policy: default-src 'none'\r\n" } else { "" };
    let _ = write!(stream, "HTTP/1.1 {code} {reason}\r\nContent-Type: {kind}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Faux Google : jeton et événements, chaque requête est notée.
    struct Fake {
        base: String,
        seen: Arc<Mutex<Vec<(String, String, String)>>>,
        tokens: Arc<Mutex<Vec<Value>>>,
        events: Arc<Mutex<Vec<(u16, Value)>>>,
    }

    fn fake() -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let tokens: Arc<Mutex<Vec<Value>>> = Arc::default();
        let events: Arc<Mutex<Vec<(u16, Value)>>> = Arc::default();
        let (s, t, e) = (seen.clone(), tokens.clone(), events.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut data = Vec::new();
                let mut buf = [0u8; 4096];
                let body = loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    data.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&data).to_string();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let len = text.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                        if data.len() >= end + 4 + len || n == 0 {
                            break text;
                        }
                    }
                    if n == 0 {
                        break text;
                    }
                };
                let line = body.lines().next().unwrap().to_owned();
                let auth = body.lines().find_map(|l| l.strip_prefix("Authorization: ").or_else(|| l.strip_prefix("authorization: "))).unwrap_or("").to_owned();
                let payload = body.split("\r\n\r\n").nth(1).unwrap_or("").to_owned();
                s.lock().unwrap().push((line.clone(), auth, payload));
                let (code, answer) = if line.starts_with("POST /token") {
                    (200, t.lock().unwrap().remove(0))
                } else {
                    e.lock().unwrap().remove(0)
                };
                let text = answer.to_string();
                let _ = write!(stream, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
            }
        });
        Fake { base, seen, tokens, events }
    }

    fn oauth(f: &Fake) -> (CalendarOAuth, Arc<Mutex<Option<Credentials>>>) {
        let store: Arc<Mutex<Option<Credentials>>> = Arc::default();
        let (r, w) = (store.clone(), store.clone());
        let ends = Endpoints { consent: "https://accounts.example/auth".into(), token: format!("{}/token", f.base), events: format!("{}/events", f.base) };
        (CalendarOAuth::new(ends, Box::new(move || r.lock().unwrap().clone()), Box::new(move |c| {
            *w.lock().unwrap() = c.cloned();
            Ok(())
        })), store)
    }

    fn config() -> Value {
        json!({"installed": {"client_id": "123-abc.apps.googleusercontent.com", "client_secret": "secret-123"}})
    }

    fn get(url: &str) -> (u16, String) {
        let u = url::Url::parse(url).unwrap();
        let mut s = TcpStream::connect((u.host_str().unwrap(), u.port().unwrap())).unwrap();
        let target = match u.query() {
            Some(q) => format!("{}?{q}", u.path()),
            None => u.path().to_owned(),
        };
        write!(s, "GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        (out[9..12].parse().unwrap(), out.split("\r\n\r\n").nth(1).unwrap_or("").to_owned())
    }

    fn consent(o: &CalendarOAuth) -> HashMap<String, String> {
        let mut opened = String::new();
        o.approve(&config(), |u| {
            opened = u.to_owned();
            Ok(())
        })
        .unwrap();
        assert!(opened.starts_with("https://accounts.example/auth?"));
        url::Url::parse(&opened).unwrap().query_pairs().into_owned().collect()
    }

    #[test]
    fn only_a_desktop_google_client_is_accepted() {
        assert_eq!(desktop_client(&config()), Ok(Client { client_id: "123-abc.apps.googleusercontent.com".into(), client_secret: "secret-123".into() }));
        for bad in [
            json!({"web": {"client_id": "123-abc.apps.googleusercontent.com", "client_secret": "secret-123"}}),
            json!({"installed": {"client_id": "x.example.com", "client_secret": "secret-123"}}),
            json!({"installed": {"client_id": ".apps.googleusercontent.com", "client_secret": "secret-123"}}),
            json!({"installed": {"client_id": "a_b.apps.googleusercontent.com", "client_secret": "secret-123"}}),
            json!({"installed": {"client_id": "123-abc.apps.googleusercontent.com", "client_secret": "abc"}}),
            json!({"installed": {"client_id": "123-abc.apps.googleusercontent.com"}}),
        ] {
            assert_eq!(desktop_client(&bad), Err(BAD_CLIENT.into()), "{bad}");
        }
    }

    #[test]
    fn the_browser_returns_with_pkce_and_the_link_is_kept() {
        let f = fake();
        let (o, store) = oauth(&f);
        let q = consent(&o);
        assert_eq!(
            (q["response_type"].as_str(), q["scope"].as_str(), q["access_type"].as_str(), q["prompt"].as_str(), q["code_challenge_method"].as_str()),
            ("code", SCOPE, "offline", "consent", "S256")
        );
        assert!(q["redirect_uri"].starts_with("http://127.0.0.1:") && q["redirect_uri"].ends_with(PATH));
        assert!(o.status().connecting);
        assert_eq!(o.approve(&config(), |_| Ok(())), Err(BUSY.into()));

        // Mauvais état, mauvaise route : refusés sans couper l’attente.
        assert_eq!(get(&format!("{}?code=x&state=faux", q["redirect_uri"])), (404, UNKNOWN_ROUTE.into()));
        let other = q["redirect_uri"].replace(PATH, "/autre");
        assert_eq!(get(&format!("{other}?code=x&state={}", q["state"])).0, 404);
        assert!(o.status().connecting);

        f.tokens.lock().unwrap().push(json!({"access_token": "a1", "refresh_token": "r1", "expires_in": 3600}));
        let (code, page) = get(&format!("{}?code=c0de&state={}", q["redirect_uri"], q["state"]));
        assert_eq!((code, page.as_str()), (200, LINKED_PAGE));
        let saved = store.lock().unwrap().clone().unwrap();
        assert_eq!((saved.refresh.as_str(), saved.access.as_str(), saved.client_id.as_str()), ("r1", "a1", "123-abc.apps.googleusercontent.com"));
        assert!(saved.expires > now_ms() + 3_500_000);
        let st = o.status();
        assert!(st.linked && !st.connecting && st.failure.is_empty());
        // Le serveur a reçu le vérificateur dont le défi a été envoyé à Google.
        let body = f.seen.lock().unwrap()[0].2.clone();
        let form: HashMap<String, String> = url::form_urlencoded::parse(body.as_bytes()).into_owned().collect();
        assert_eq!(challenge(&form["code_verifier"]), q["code_challenge"]);
        assert_eq!((form["grant_type"].as_str(), form["code"].as_str(), form["client_secret"].as_str()), ("authorization_code", "c0de", "secret-123"));
        assert_eq!(form["redirect_uri"], q["redirect_uri"]);
        // Une seule utilisation : le retour suivant ne répond plus.
        assert!(TcpStream::connect(q["redirect_uri"].trim_start_matches("http://").trim_end_matches(PATH)).is_err() || !o.status().connecting);
        // JSON enregistré au format de la 0.8.2.
        assert_eq!(serde_json::to_value(&saved).unwrap().as_object().unwrap().keys().collect::<Vec<_>>(), ["clientId", "clientSecret", "refresh", "access", "expires"]);
    }

    #[test]
    fn a_refused_consent_or_a_missing_refresh_token_is_reported() {
        let f = fake();
        let (o, store) = oauth(&f);
        let q = consent(&o);
        let (code, page) = get(&format!("{}?error=access_denied&state={}", q["redirect_uri"], q["state"]));
        assert_eq!((code, page.as_str()), (400, INTERRUPTED_PAGE));
        assert_eq!(o.status(), Status { linked: false, connecting: false, expires: 0, failure: DENIED.into() });

        let q = consent(&o);
        assert!(o.status().failure.is_empty());
        f.tokens.lock().unwrap().push(json!({"access_token": "a1", "expires_in": 3600}));
        assert_eq!(get(&format!("{}?code=c&state={}", q["redirect_uri"], q["state"])).0, 400);
        assert_eq!(o.status().failure, NO_REFRESH);
        f.tokens.lock().unwrap().push(json!({"refresh_token": "r"}));
        let q = consent(&o);
        get(&format!("{}?code=c&state={}", q["redirect_uri"], q["state"]));
        assert_eq!(o.status().failure, INCOMPLETE);
        assert!(store.lock().unwrap().is_none());
        // Annuler l’attente libère la place.
        let _ = consent(&o);
        o.cancel();
        assert!(!o.status().connecting);
    }

    #[test]
    fn events_are_read_renewed_and_shaped_like_0_8_2() {
        let f = fake();
        let (o, store) = oauth(&f);
        assert_eq!(o.list("2026-12-01"), Err(NOT_LINKED.into()));
        let past = Credentials { client_id: "c.apps.googleusercontent.com".into(), client_secret: "secret".into(), refresh: "r1".into(), access: "old".into(), expires: now_ms() - 1 };
        *store.lock().unwrap() = Some(past);
        assert_eq!(o.list("2026-13-01"), Err(BAD_DAY.into()));
        assert_eq!(o.list("2026-1-01"), Err(BAD_DAY.into()));
        // Jeton périmé : renouvelé avant la lecture ; un 401 en redemande un.
        f.tokens.lock().unwrap().extend([json!({"access_token": "a2", "expires_in": 3600}), json!({"access_token": "a3", "expires_in": 3600, "refresh_token": "r2"})]);
        let items = json!({"items": [
            {"id": "jour", "summary": "Anniversaire", "start": {"date": "2026-12-03"}},
            {"id": "x", "status": "cancelled", "summary": "Annulé", "start": {"date": "2026-12-04"}},
            {"id": "cours", "summary": "Cours", "start": {"dateTime": "2026-12-05T09:30:00+01:00"}, "end": {"dateTime": "2026-12-05T11:00:00+01:00"}},
            {"id": "long", "start": {"dateTime": "2026-12-06T08:00:00Z"}, "end": {"dateTime": "2026-12-09T08:00:00Z"}},
            {"id": "sans", "summary": "Sans date", "start": {}},
        ]});
        f.events.lock().unwrap().extend([(401, json!({})), (200, items)]);
        let events = o.list("2026-12-01").unwrap();
        assert_eq!(
            events,
            vec![
                json!({"day": "2026-12-03", "time": "", "title": "Anniversaire", "uid": "google:jour", "duration": 0}),
                json!({"day": "2026-12-05", "time": "08:30", "zone": "UTC", "duration": 90, "title": "Cours", "uid": "google:cours", "category": "Google Agenda"}),
                json!({"day": "2026-12-06", "time": "08:00", "zone": "UTC", "duration": 1440, "title": "Rendez-vous Google Agenda", "uid": "google:long", "category": "Google Agenda"}),
            ]
        );
        let seen = f.seen.lock().unwrap().clone();
        assert!(seen[0].0.starts_with("POST /token") && seen[0].2.contains("grant_type=refresh_token") && seen[0].2.contains("refresh_token=r1"));
        assert!(seen[1].0.contains("timeMin=2026-12-01T00%3A00%3A00.000Z") && seen[1].0.contains("timeMax=2027-01-02T00%3A00%3A00.000Z"));
        assert!(seen[1].0.contains("singleEvents=true&orderBy=startTime&maxResults=250"));
        assert_eq!(seen[1].1, "Bearer a2");
        assert_eq!(seen[3].1, "Bearer a3");
        assert_eq!(store.lock().unwrap().as_ref().map(|c| (c.access.clone(), c.refresh.clone())), Some(("a3".into(), "r2".into())));
        // Google en panne, puis déconnexion.
        f.events.lock().unwrap().push((500, json!({})));
        assert_eq!(o.list("2026-12-01"), Err(NO_ANSWER.into()));
        o.disconnect().unwrap();
        assert!(store.lock().unwrap().is_none() && !o.status().linked);
    }
}
