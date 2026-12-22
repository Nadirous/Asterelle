//! Fournisseurs de l’Assistant : portage de `desktop/providers.mjs` (0.8.2).
//!
//! OpenAI, Anthropic, Google Gemini et Ollama local. Les réponses arrivent en flux
//! (SSE, ou lignes JSON pour Ollama). La clé ne sort jamais dans un message d’erreur
//! et les redirections sont refusées.

use std::io::Read;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::runners::Cancel;

pub const STATUS: &str = "Vérifie ton accès, le modèle et ton quota.";
pub const KEY_REFUSED: &str = "Le service a refusé la clé. Vérifie-la dans l’onglet Clés ou crée-en une autre.";
pub const QUOTA_SPENT: &str = "Quota ou limite atteint chez ce service. Vérifie ton forfait ou réessaie plus tard.";
pub const UNKNOWN: &str = "Fournisseur inconnu.";
pub const INVALID: &str = "Sélectionnez un modèle. Limite de contexte de 240 000 caractères et 50 messages.";
pub const LENGTH: &str = "Choisis une longueur de réponse valide.";
pub const BROKEN: &str = "Le fournisseur a interrompu le flux.";
pub const EMPTY: &str = "Le fournisseur a renvoyé une réponse vide.";
pub const TOO_BIG: &str = "Réponse trop volumineuse.";
pub const OFFLINE: &str = "Connexion impossible. Vérifie le réseau ou le serveur Ollama.";
pub const TIMEOUT: &str = "Délai de réponse dépassé.";
pub const UNREADABLE: &str = "Réponse illisible du fournisseur.";

/// Limite de la 0.8.2 : 240 000 caractères et 50 messages.
pub const MAX_CONTEXT: usize = 240_000;
pub const MAX_MESSAGES: usize = 50;
const MAX_BUFFER: usize = 1_000_000;
/// Délai total d’une réponse (`AbortSignal.timeout(180_000)`).
pub const DEADLINE: Duration = Duration::from_secs(180);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    OpenAi,
    Anthropic,
    Gemini,
    Ollama,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::OpenAi, Provider::Anthropic, Provider::Gemini, Provider::Ollama];

    pub fn id(self) -> &'static str {
        match self {
            Provider::OpenAi => "openai",
            Provider::Anthropic => "anthropic",
            Provider::Gemini => "gemini",
            Provider::Ollama => "ollama",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Nom affiché dans l’Assistant (`Wr` du rendu 0.8.2).
    pub fn label(self) -> &'static str {
        match self {
            Provider::OpenAi => "OpenAI",
            Provider::Anthropic => "Anthropic",
            Provider::Gemini => "Google Gemini",
            Provider::Ollama => "Ollama local",
        }
    }

    /// Ollama tourne sur la machine et n’a pas de clé.
    pub fn local(self) -> bool {
        self == Provider::Ollama
    }
}

/// Adresses des services. `Endpoints::default()` vise les vrais services ;
/// les tests visent un serveur local simulé.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub openai: String,
    pub anthropic: String,
    pub gemini: String,
    pub ollama: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            openai: "https://api.openai.com".into(),
            anthropic: "https://api.anthropic.com".into(),
            gemini: "https://generativelanguage.googleapis.com".into(),
            ollama: "http://127.0.0.1:11434".into(),
        }
    }
}

impl Endpoints {
    /// Tous les fournisseurs sur la même adresse (serveur simulé).
    pub fn all(base: &str) -> Self {
        Self { openai: base.into(), anthropic: base.into(), gemini: base.into(), ollama: base.into() }
    }

    fn base(&self, p: Provider) -> &str {
        match p {
            Provider::OpenAi => &self.openai,
            Provider::Anthropic => &self.anthropic,
            Provider::Gemini => &self.gemini,
            Provider::Ollama => &self.ollama,
        }
    }

    pub fn models(&self, p: Provider) -> String {
        let path = match p {
            Provider::OpenAi | Provider::Anthropic => "/v1/models",
            Provider::Gemini => "/v1beta/models",
            Provider::Ollama => "/api/tags",
        };
        format!("{}{path}", self.base(p))
    }
}

fn headers(p: Provider, key: &str) -> Vec<(&'static str, String)> {
    match p {
        Provider::Anthropic => vec![("x-api-key", key.into()), ("anthropic-version", "2023-06-01".into())],
        Provider::Gemini => vec![("x-goog-api-key", key.into())],
        Provider::OpenAi => vec![("Authorization", format!("Bearer {key}"))],
        Provider::Ollama => vec![],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    pub fn id(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

impl Message {
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: Role::User, content: content.into() }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: Role::Assistant, content: content.into() }
    }
}

/// Vérifications de `streamChat` avant tout envoi.
pub fn validate(model: &str, messages: &[Message], max_tokens: Option<u32>) -> Result<(), &'static str> {
    let total: usize = messages.iter().map(|m| m.content.encode_utf16().count()).sum();
    if model.trim().is_empty() || model.encode_utf16().count() > 250 || messages.is_empty() || messages.len() > MAX_MESSAGES || total > MAX_CONTEXT {
        return Err(INVALID);
    }
    if max_tokens.is_some_and(|t| !(64..=2048).contains(&t)) {
        return Err(LENGTH);
    }
    Ok(())
}

/// URL et corps de la requête de discussion, identiques à `chatRequest` de la 0.8.2.
pub fn chat_request(p: Provider, ends: &Endpoints, model: &str, messages: &[Message], max_tokens: Option<u32>) -> (String, Value) {
    let list: Vec<Value> = messages.iter().map(|m| json!({"role": m.role.id(), "content": m.content})).collect();
    let base = ends.base(p);
    match p {
        Provider::OpenAi => {
            let mut body = json!({"model": model, "messages": list, "stream": true});
            if let Some(t) = max_tokens {
                body["max_completion_tokens"] = t.into();
            }
            (format!("{base}/v1/chat/completions"), body)
        }
        Provider::Anthropic => {
            (format!("{base}/v1/messages"), json!({"model": model, "messages": list, "max_tokens": max_tokens.unwrap_or(2048), "stream": true}))
        }
        Provider::Gemini => {
            let contents: Vec<Value> = messages
                .iter()
                .map(|m| json!({"role": if m.role == Role::Assistant { "model" } else { "user" }, "parts": [{"text": m.content}]}))
                .collect();
            let mut body = json!({"contents": contents});
            if let Some(t) = max_tokens {
                body["generationConfig"] = json!({"maxOutputTokens": t});
            }
            (format!("{base}/v1beta/models/{}:streamGenerateContent?alt=sse", encode(model)), body)
        }
        Provider::Ollama => {
            let mut body = json!({"model": model, "messages": list, "stream": true});
            if let Some(t) = max_tokens {
                body["options"] = json!({"num_predict": t});
            }
            (format!("{base}/api/chat"), body)
        }
    }
}

/// `encodeURIComponent`.
fn encode(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Morceau de texte d’un évènement (`delta` de la 0.8.2).
pub fn delta(p: Provider, obj: &Value) -> Result<Option<String>, &'static str> {
    if !obj.get("error").is_none_or(Value::is_null) || obj.get("type").and_then(Value::as_str) == Some("error") {
        return Err(BROKEN);
    }
    let text = match p {
        Provider::OpenAi => obj.pointer("/choices/0/delta/content").and_then(Value::as_str).map(str::to_owned),
        Provider::Anthropic => (obj.get("type").and_then(Value::as_str) == Some("content_block_delta"))
            .then(|| obj.pointer("/delta/text").and_then(Value::as_str).map(str::to_owned))
            .flatten(),
        Provider::Gemini => obj.pointer("/candidates/0/content/parts").and_then(Value::as_array).map(|parts| {
            parts.iter().map(|part| part.get("text").and_then(Value::as_str).unwrap_or("")).collect::<String>()
        }),
        Provider::Ollama => obj.pointer("/message/content").and_then(Value::as_str).map(str::to_owned),
    };
    Ok(text)
}

/// Lecture du flux, octet par octet, comme la boucle de `streamChat`.
pub struct Stream {
    provider: Provider,
    remainder: Vec<u8>,
    events: Vec<String>,
    pub received: bool,
}

impl Stream {
    pub fn new(provider: Provider) -> Self {
        Self { provider, remainder: Vec::new(), events: Vec::new(), received: false }
    }

    fn consume(&mut self, raw: &str, on_text: &mut dyn FnMut(&str)) -> Result<(), &'static str> {
        if raw.trim().is_empty() || raw == "[DONE]" {
            return Ok(());
        }
        let value: Value = serde_json::from_str(raw).map_err(|_| UNREADABLE)?;
        if let Some(text) = delta(self.provider, &value)?.filter(|t| !t.is_empty()) {
            self.received = true;
            on_text(&text);
        }
        Ok(())
    }

    fn line(&mut self, value: &str, on_text: &mut dyn FnMut(&str)) -> Result<(), &'static str> {
        let value = value.strip_suffix('\r').unwrap_or(value);
        if self.provider == Provider::Ollama {
            return self.consume(value, on_text);
        }
        if let Some(data) = value.strip_prefix("data:") {
            self.events.push(data.trim_start().to_owned());
        }
        if value.is_empty() && !self.events.is_empty() {
            let joined = std::mem::take(&mut self.events).join("\n");
            self.consume(&joined, on_text)?;
        }
        Ok(())
    }

    pub fn feed(&mut self, chunk: &[u8], on_text: &mut dyn FnMut(&str)) -> Result<(), &'static str> {
        self.remainder.extend_from_slice(chunk);
        while let Some(end) = self.remainder.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.remainder.drain(..=end).collect();
            let text = String::from_utf8_lossy(&line[..line.len() - 1]).into_owned();
            self.line(&text, on_text)?;
        }
        if self.remainder.len() > MAX_BUFFER || self.events.iter().map(String::len).sum::<usize>() > MAX_BUFFER {
            return Err(TOO_BIG);
        }
        Ok(())
    }

    pub fn finish(mut self, on_text: &mut dyn FnMut(&str)) -> Result<(), &'static str> {
        let rest = String::from_utf8_lossy(&std::mem::take(&mut self.remainder)).into_owned();
        self.line(&rest, on_text)?;
        self.line("", on_text)?;
        if self.received { Ok(()) } else { Err(EMPTY) }
    }
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(10)).timeout(timeout).build()
}

fn status(code: u16, p: Provider) -> String {
    match code {
        401 | 403 if p != Provider::Ollama => KEY_REFUSED.into(),
        402 | 429 => QUOTA_SPENT.into(),
        _ => format!("Le service a répondu avec le code HTTP {code}. {STATUS}"),
    }
}

/// Message français d’une erreur de transport, sans l’URL ni la clé.
fn transport(error: ureq::Error, p: Provider) -> String {
    match error {
        ureq::Error::Status(code, _) => status(code, p),
        ureq::Error::Transport(t) => {
            let timed_out = t.kind() == ureq::ErrorKind::Io
                && std::error::Error::source(&t)
                    .and_then(|s| s.downcast_ref::<std::io::Error>())
                    .is_some_and(|e| matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock));
            if timed_out { TIMEOUT.into() } else { OFFLINE.into() }
        }
    }
}

fn ok(response: ureq::Response, p: Provider) -> Result<ureq::Response, String> {
    if (200..300).contains(&response.status()) { Ok(response) } else { Err(status(response.status(), p)) }
}

/// Liste des modèles (`testProvider`) : au plus 100 identifiants, sans `models/`.
pub fn test_provider(p: Provider, key: &str, ends: &Endpoints) -> Result<Vec<String>, String> {
    let mut request = agent(Duration::from_secs(12)).get(&ends.models(p));
    for (name, value) in headers(p, key) {
        request = request.set(name, &value);
    }
    let response = ok(request.call().map_err(|e| transport(e, p))?, p)?;
    let mut raw = Vec::new();
    response.into_reader().take(8 * 1024 * 1024).read_to_end(&mut raw).map_err(|_| OFFLINE.to_owned())?;
    let data: Value = serde_json::from_slice(&raw).map_err(|_| UNREADABLE.to_owned())?;
    let rows = data.get("data").or_else(|| data.get("models")).and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(rows
        .iter()
        .take(100)
        .filter_map(|row| row.get("id").or_else(|| row.get("name")).and_then(Value::as_str))
        .map(|id| id.strip_prefix("models/").unwrap_or(id).to_owned())
        .filter(|id| !id.is_empty())
        .collect())
}

pub struct Chat<'a> {
    pub provider: Provider,
    pub model: &'a str,
    pub messages: &'a [Message],
    pub key: &'a str,
    pub max_tokens: Option<u32>,
}

/// Fin d’une réponse : complète ou interrompue à la demande.
#[derive(Debug, PartialEq)]
pub struct Done {
    pub cancelled: bool,
}

/// Envoie la conversation et rend le texte au fil de l’eau (`streamChat`).
/// La lecture du réseau tourne sur son propre fil : un arrêt rend la main en moins de 50 ms.
pub fn stream_chat(chat: &Chat, ends: &Endpoints, cancel: &Cancel, on_text: &mut dyn FnMut(&str)) -> Result<Done, String> {
    let provider = chat.provider;
    validate(chat.model, chat.messages, chat.max_tokens)?;
    let (url, body) = chat_request(chat.provider, ends, chat.model.trim(), chat.messages, chat.max_tokens);
    let mut request = agent(DEADLINE).post(&url).set("Content-Type", "application/json");
    for (name, value) in headers(chat.provider, chat.key) {
        request = request.set(name, &value);
    }
    let body = body.to_string();
    let (tx, rx) = mpsc::channel::<Result<Vec<u8>, String>>();
    std::thread::spawn(move || {
        let response = match request.send_string(&body).map_err(|e| transport(e, provider)).and_then(|r| ok(r, provider)) {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(Err(e));
                return;
            }
        };
        let mut reader = response.into_reader();
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tx.send(Ok(buf[..n].to_vec())).is_err() {
                        return;
                    }
                }
                Err(e) => {
                    let message = if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) { TIMEOUT } else { OFFLINE };
                    let _ = tx.send(Err(message.into()));
                    return;
                }
            }
        }
    });
    let mut stream = Stream::new(chat.provider);
    loop {
        if cancel.aborted() {
            return if cancel.expired() { Err(TIMEOUT.into()) } else { Ok(Done { cancelled: true }) };
        }
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Ok(chunk)) => stream.feed(&chunk, on_text)?,
            Ok(Err(e)) => return Err(e),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    stream.finish(on_text)?;
    Ok(Done { cancelled: false })
}

pub mod simulated {
    //! Serveur HTTP local qui joue les quatre fournisseurs, sans aucun appel payant.
    //! Sert aux tests et au mode « clients simulés » de l’aperçu.

    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::{Value, json};

    /// Requête reçue : ligne de départ, en-têtes (en minuscules) et corps.
    #[derive(Clone, Debug, Default)]
    pub struct Seen {
        pub line: String,
        pub headers: Vec<(String, String)>,
        pub body: String,
    }

    impl Seen {
        pub fn header(&self, name: &str) -> Option<&str> {
            self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
        }
    }

    pub type Reply = Arc<dyn Fn(&Seen) -> (u16, Vec<(u64, Vec<u8>)>) + Send + Sync>;

    fn read(stream: &std::net::TcpStream) -> Option<Seen> {
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let mut request = Seen::default();
        reader.read_line(&mut request.line).ok()?;
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':')?;
            let (name, value) = (name.to_ascii_lowercase(), value.trim().to_owned());
            if name == "content-length" {
                length = value.parse().ok()?;
            }
            request.headers.push((name, value));
        }
        let mut body = vec![0; length.min(4 * 1024 * 1024)];
        reader.read_exact(&mut body).ok()?;
        request.body = String::from_utf8(body).ok()?;
        Some(request)
    }

    /// Démarre le serveur sur 127.0.0.1 ; chaque réponse est une suite de (attente en ms, octets).
    pub fn serve(reply: Reply) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("port local");
        let base = format!("http://{}", listener.local_addr().expect("adresse locale"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let reply = reply.clone();
                let log = log.clone();
                std::thread::spawn(move || {
                    let Some(request) = read(&stream) else { return };
                    let (code, parts) = reply(&request);
                    if let Ok(mut log) = log.lock() {
                        log.push(request);
                    }
                    let head = format!("HTTP/1.1 {code} X\r\nContent-Type: text/event-stream\r\nConnection: close\r\nLocation: http://127.0.0.1:1/\r\n\r\n");
                    if stream.write_all(head.as_bytes()).is_err() {
                        return;
                    }
                    for (wait, bytes) in parts {
                        std::thread::sleep(Duration::from_millis(wait));
                        if stream.write_all(&bytes).and_then(|_| stream.flush()).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        (base, seen)
    }

    /// Évènement d’un morceau de texte au format du fournisseur visé par l’adresse.
    fn chunk(path: &str, text: &str) -> Vec<u8> {
        if path.contains("/api/chat") {
            return format!("{}\n", json!({"message": {"content": text}})).into_bytes();
        }
        let value = if path.contains("/v1/messages") {
            json!({"type": "content_block_delta", "delta": {"text": text}})
        } else if path.contains("streamGenerateContent") {
            json!({"candidates": [{"content": {"parts": [{"text": text}]}}]})
        } else {
            json!({"choices": [{"delta": {"content": text}}]})
        };
        format!("data: {value}\n\n").into_bytes()
    }

    /// Réponse simulée de l’aperçu : dit ce qui a été reçu, mot à mot.
    pub fn assistant(pace_ms: u64) -> Reply {
        Arc::new(move |seen: &Seen| {
            let path = seen.line.split_whitespace().nth(1).unwrap_or("").to_owned();
            if seen.line.starts_with("GET") {
                let list = if path.contains("/api/tags") {
                    json!({"models": [{"name": "llama3.2:3b"}, {"name": "mistral:7b"}]})
                } else if path.contains("/v1beta/") {
                    json!({"models": [{"name": "models/gemini-simule"}]})
                } else {
                    json!({"data": [{"id": "modele-simule"}]})
                };
                return (200, vec![(0, list.to_string().into_bytes())]);
            }
            let body: Value = serde_json::from_str(&seen.body).unwrap_or(Value::Null);
            let count = body.get("messages").or_else(|| body.get("contents")).and_then(Value::as_array).map_or(0, Vec::len);
            let context = body
                .pointer("/messages")
                .or_else(|| body.pointer("/contents"))
                .and_then(Value::as_array)
                .and_then(|m| m.last())
                .map(|m| m.to_string().contains("Contexte sélectionné"))
                .unwrap_or(false);
            let text = format!(
                "Réponse simulée : aucun service n’a été appelé. J’ai reçu {count} message{}{}. Avec un vrai modèle, la réponse s’écrirait ici au fil de l’eau.",
                if count > 1 { "s" } else { "" },
                if context { " et le contexte que tu as choisi" } else { "" },
            );
            let mut parts: Vec<(u64, Vec<u8>)> = text.split_inclusive(' ').map(|w| (pace_ms, chunk(&path, w))).collect();
            if !path.contains("/api/chat") {
                parts.push((0, b"data: [DONE]\n\n".to_vec()));
            }
            (200, parts)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::simulated::{Reply, serve};
    use super::*;
    use std::sync::Arc;
    use std::time::Instant;

    fn collect(p: Provider, chunks: &[&[u8]]) -> Result<String, &'static str> {
        let mut out = String::new();
        let mut stream = Stream::new(p);
        for c in chunks {
            stream.feed(c, &mut |t| out.push_str(t))?;
        }
        stream.finish(&mut |t| out.push_str(t))?;
        Ok(out)
    }

    #[test]
    fn each_provider_reads_its_own_stream_even_cut_in_the_middle_of_a_letter() {
        let openai = "data: {\"choices\":[{\"delta\":{\"content\":\"Bon\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"jour é\"}}]}\r\n\r\ndata: [DONE]\n\n";
        let bytes = openai.as_bytes();
        let cut = openai.find('é').unwrap() + 1; // au milieu des deux octets de « é »
        assert_eq!(collect(Provider::OpenAi, &[&bytes[..cut], &bytes[cut..]]).unwrap(), "Bonjour é");

        let anthropic = "event: message_start\ndata: {\"type\":\"message_start\"}\n\nevent: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"Salut\"}}\n\n";
        assert_eq!(collect(Provider::Anthropic, &[anthropic.as_bytes()]).unwrap(), "Salut");

        let gemini = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"A\"},{\"text\":\"B\"}]}}]}\n\n";
        assert_eq!(collect(Provider::Gemini, &[gemini.as_bytes()]).unwrap(), "AB");

        // Ollama : une ligne JSON par morceau, dernière ligne sans retour.
        let ollama = "{\"message\":{\"content\":\"Un\"}}\n{\"message\":{\"content\":\" deux\"},\"done\":true}";
        assert_eq!(collect(Provider::Ollama, &[ollama.as_bytes()]).unwrap(), "Un deux");

        // Un évènement sur plusieurs lignes `data:` est recollé.
        let multi = "data: {\"choices\":[{\"delta\":\ndata: {\"content\":\"x\"}}]}\n\n";
        assert_eq!(collect(Provider::OpenAi, &[multi.as_bytes()]).unwrap(), "x");
    }

    #[test]
    fn an_error_event_an_empty_answer_or_a_huge_line_stop_the_stream() {
        assert_eq!(collect(Provider::Anthropic, &[b"data: {\"type\":\"error\",\"error\":{}}\n\n"]), Err(BROKEN));
        assert_eq!(collect(Provider::OpenAi, &[b"data: {\"error\":{\"message\":\"sk-secret\"}}\n\n"]), Err(BROKEN));
        assert_eq!(collect(Provider::OpenAi, &[b"data: [DONE]\n\n"]), Err(EMPTY));
        let big = vec![b'a'; MAX_BUFFER + 1];
        assert_eq!(collect(Provider::Ollama, &[&big]), Err(TOO_BIG));
    }

    #[test]
    fn requests_follow_the_0_8_2_shape_for_each_provider() {
        let ends = Endpoints::default();
        let messages = [Message::user("Bonjour"), Message::assistant("Salut"), Message::user("Et alors")];
        let (url, body) = chat_request(Provider::OpenAi, &ends, "gpt-x", &messages, Some(320));
        assert_eq!(url, "https://api.openai.com/v1/chat/completions");
        assert_eq!(body["max_completion_tokens"], 320);
        assert_eq!(body["stream"], true);
        let (_, body) = chat_request(Provider::Anthropic, &ends, "claude-x", &messages, None);
        assert_eq!(body["max_tokens"], 2048);
        let (url, body) = chat_request(Provider::Gemini, &ends, "gemini/pro x", &messages, Some(900));
        assert_eq!(url, "https://generativelanguage.googleapis.com/v1beta/models/gemini%2Fpro%20x:streamGenerateContent?alt=sse");
        assert_eq!(body["contents"][1]["role"], "model");
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 900);
        let (url, body) = chat_request(Provider::Ollama, &ends, "llama", &messages, Some(1600));
        assert_eq!(url, "http://127.0.0.1:11434/api/chat");
        assert_eq!(body["options"]["num_predict"], 1600);
        assert_eq!(headers(Provider::Anthropic, "k")[1], ("anthropic-version", "2023-06-01".into()));
        assert!(headers(Provider::Ollama, "k").is_empty());
    }

    #[test]
    fn invalid_requests_are_refused_before_any_network_call() {
        let one = [Message::user("x")];
        assert_eq!(validate(" ", &one, None), Err(INVALID));
        assert_eq!(validate("m", &[], None), Err(INVALID));
        assert_eq!(validate("m", &vec![Message::user("x"); 51], None), Err(INVALID));
        assert_eq!(validate("m", &[Message::user("é".repeat(MAX_CONTEXT + 1))], None), Err(INVALID));
        assert_eq!(validate("m", &one, Some(63)), Err(LENGTH));
        assert_eq!(validate("m", &one, Some(2049)), Err(LENGTH));
        assert!(validate("m", &one, Some(2048)).is_ok());
    }

    fn sse(parts: &[&str]) -> Vec<(u64, Vec<u8>)> {
        parts.iter().map(|p| (5, format!("data: {{\"choices\":[{{\"delta\":{{\"content\":\"{p}\"}}}}]}}\n\n").into_bytes())).collect()
    }

    #[test]
    fn a_simulated_server_streams_the_answer_with_the_key_in_the_right_header() {
        let reply: Reply = Arc::new(|_| (200, sse(&["Une ", "réponse"])));
        let (base, seen) = serve(reply);
        let messages = [Message::user("Bonjour")];
        let chat = Chat { provider: Provider::OpenAi, model: " gpt-x ", messages: &messages, key: "sk-test", max_tokens: Some(320) };
        let mut parts = Vec::new();
        let done = stream_chat(&chat, &Endpoints::all(&base), &Cancel::new(DEADLINE), &mut |t| parts.push(t.to_owned())).unwrap();
        assert_eq!(done, Done { cancelled: false });
        assert_eq!(parts.concat(), "Une réponse");
        let seen = seen.lock().unwrap();
        assert!(seen[0].line.starts_with("POST /v1/chat/completions "));
        assert_eq!(seen[0].header("authorization"), Some("Bearer sk-test"));
        let body: Value = serde_json::from_str(&seen[0].body).unwrap();
        assert_eq!(body["model"], "gpt-x", "le modèle est rogné");
    }

    #[test]
    fn http_errors_redirects_and_closed_ports_give_french_messages_without_the_key() {
        let reply: Reply = Arc::new(|seen| if seen.line.contains("/api/tags") { (302, vec![]) } else { (401, vec![(0, b"{\"error\":\"bad key sk-secret\"}".to_vec())]) });
        let (base, _) = serve(reply);
        let ends = Endpoints::all(&base);
        let messages = [Message::user("x")];
        let chat = Chat { provider: Provider::Anthropic, model: "m", messages: &messages, key: "sk-secret", max_tokens: None };
        let error = stream_chat(&chat, &ends, &Cancel::new(DEADLINE), &mut |_| {}).unwrap_err();
        assert_eq!(error, KEY_REFUSED);
        assert!(!error.contains("sk-secret"));
        let redirect = test_provider(Provider::Ollama, "", &ends).unwrap_err();
        assert!(redirect.contains("302"), "redirection refusée : {redirect}");
        let closed = Endpoints::all("http://127.0.0.1:9");
        assert_eq!(test_provider(Provider::Ollama, "", &closed).unwrap_err(), OFFLINE);
    }

    /// A13.03 : clé refusée, quota épuisé et panne se distinguent, sans recopier la réponse du service.
    #[test]
    fn a_refused_key_and_a_spent_quota_have_their_own_message() {
        for (code, provider, expected) in [
            (401, Provider::OpenAi, KEY_REFUSED.to_owned()),
            (403, Provider::Gemini, KEY_REFUSED.to_owned()),
            (402, Provider::Anthropic, QUOTA_SPENT.to_owned()),
            (429, Provider::Anthropic, QUOTA_SPENT.to_owned()),
            (500, Provider::Anthropic, format!("Le service a répondu avec le code HTTP 500. {STATUS}")),
            (403, Provider::Ollama, format!("Le service a répondu avec le code HTTP 403. {STATUS}")),
        ] {
            let (base, _) = serve(Arc::new(move |_| (code, vec![(0, b"sk-secret".to_vec())])));
            assert_eq!(test_provider(provider, "sk-secret", &Endpoints::all(&base)).unwrap_err(), expected, "code {code}");
        }
    }

    #[test]
    fn model_lists_are_read_for_every_provider() {
        let reply: Reply = Arc::new(|seen| {
            let body = if seen.line.contains("/api/tags") {
                "{\"models\":[{\"name\":\"llama3:8b\"}]}"
            } else if seen.line.contains("/v1beta/models") {
                "{\"models\":[{\"name\":\"models/gemini-pro\"}]}"
            } else {
                "{\"data\":[{\"id\":\"m1\"},{\"id\":\"\"},{\"id\":\"m2\"}]}"
            };
            (200, vec![(0, body.as_bytes().to_vec())])
        });
        let (base, seen) = serve(reply);
        let ends = Endpoints::all(&base);
        assert_eq!(test_provider(Provider::OpenAi, "k", &ends).unwrap(), ["m1", "m2"]);
        assert_eq!(test_provider(Provider::Gemini, "g", &ends).unwrap(), ["gemini-pro"]);
        assert_eq!(test_provider(Provider::Ollama, "", &ends).unwrap(), ["llama3:8b"]);
        let seen = seen.lock().unwrap();
        assert_eq!(seen[1].header("x-goog-api-key"), Some("g"));
        assert_eq!(seen[2].header("authorization"), None, "Ollama sans clé");
    }

    #[test]
    fn the_preview_server_answers_in_the_format_of_each_provider() {
        let (base, _) = serve(super::simulated::assistant(0));
        let ends = Endpoints::all(&base);
        let messages = [Message::user("Bonjour"), Message::assistant("Salut"), Message::user("Question\n\nContexte sélectionné par l’utilisateur\n\nFAIT\nx")];
        for p in Provider::ALL {
            let chat = Chat { provider: p, model: "m", messages: &messages, key: "k", max_tokens: None };
            let mut text = String::new();
            stream_chat(&chat, &ends, &Cancel::new(DEADLINE), &mut |t| text.push_str(t)).unwrap();
            assert!(text.starts_with("Réponse simulée : aucun service n’a été appelé. J’ai reçu 3 messages et le contexte"), "{p:?} : {text}");
            assert!(!test_provider(p, "k", &ends).unwrap().is_empty());
        }
    }

    #[test]
    fn stopping_returns_quickly_even_when_the_server_is_slow() {
        let reply: Reply = Arc::new(|_| (200, vec![(0, sse(&["début"]).remove(0).1), (10_000, b"data: [DONE]\n\n".to_vec())]));
        let (base, _) = serve(reply);
        let messages = [Message::user("x")];
        let chat = Chat { provider: Provider::OpenAi, model: "m", messages: &messages, key: "k", max_tokens: None };
        let cancel = Arc::new(Cancel::new(DEADLINE));
        let stopper = cancel.clone();
        let mut got = String::new();
        let start = Instant::now();
        let done = stream_chat(&chat, &Endpoints::all(&base), &cancel, &mut |t| {
            got.push_str(t);
            stopper.stop();
        })
        .unwrap();
        assert_eq!(done, Done { cancelled: true });
        assert_eq!(got, "début");
        assert!(start.elapsed() < Duration::from_secs(2), "arrêt en {:?}", start.elapsed());
        // Délai total dépassé : message de la 0.8.2.
        let expired = Cancel::new(Duration::from_millis(100));
        assert_eq!(stream_chat(&chat, &Endpoints::all(&base), &expired, &mut |_| {}).unwrap_err(), TIMEOUT);
    }
}
