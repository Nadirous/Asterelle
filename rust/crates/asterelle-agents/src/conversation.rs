//! Conversation de l’Assistant : portage de la classe `ei` du rendu 0.8.2.
//!
//! Mêmes clés de stockage que la 0.8.2 (`conversation`, `conversation:checks`,
//! `facts`, `models`), pour reprendre l’historique sans conversion.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::providers::{MAX_CONTEXT, Message, Provider, Role};

pub const HISTORY_KEY: &str = "conversation";
pub const FACTS_KEY: &str = "facts";
pub const PARAMS_KEY: &str = "models";
pub const MAX_HISTORY: usize = 400;
const MAX_HISTORY_BYTES: usize = 2_200_000;
pub const TOO_LONG: &str = "Le contexte dépasse 240 000 caractères.";

/// Longueur de réponse (`Jr` / `Yr`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Auto,
    Short,
    Normal,
    Long,
}

impl Length {
    pub const ALL: [Length; 4] = [Length::Auto, Length::Short, Length::Normal, Length::Long];

    pub fn id(self) -> &'static str {
        match self {
            Length::Auto => "auto",
            Length::Short => "short",
            Length::Normal => "normal",
            Length::Long => "long",
        }
    }

    pub fn parse(id: &str) -> Self {
        Self::ALL.into_iter().find(|l| l.id() == id).unwrap_or(Length::Auto)
    }

    pub fn label(self) -> &'static str {
        match self {
            Length::Auto => "Libre",
            Length::Short => "Courte",
            Length::Normal => "Intermédiaire",
            Length::Long => "Détaillée",
        }
    }

    pub fn tokens(self) -> Option<u32> {
        match self {
            Length::Auto => None,
            Length::Short => Some(320),
            Length::Normal => Some(900),
            Length::Long => Some(1600),
        }
    }
}

/// Réglages des modèles (`models` en stockage local).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Params {
    #[serde(default = "ollama")]
    pub provider: String,
    #[serde(default)]
    pub models: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
}

fn ollama() -> String {
    "ollama".into()
}

impl Default for Params {
    fn default() -> Self {
        Self { provider: ollama(), models: BTreeMap::new(), length: None }
    }
}

impl Params {
    pub fn provider(&self) -> Provider {
        Provider::parse(&self.provider).unwrap_or(Provider::Ollama)
    }

    pub fn model(&self, p: Provider) -> &str {
        self.models.get(p.id()).map_or("", |m| m.trim())
    }

    pub fn length(&self) -> Length {
        self.length.as_deref().map_or(Length::Auto, Length::parse)
    }
}

/// Origine d’une réponse : ce qui a été envoyé avec la question.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub length: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub history_count: usize,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub fact_count: usize,
}

impl Provenance {
    /// `Qr` : « modèle · Courte · 3 messages précédents · note.md · 2 faits choisis ».
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = vec![self.model.clone()];
        if !self.length.is_empty() {
            parts.push(Length::parse(&self.length).label().into());
        }
        parts.push(self.project.clone());
        if self.history_count > 0 {
            parts.push(format!("{} messages précédents", self.history_count));
        }
        parts.extend(self.notes.iter().cloned());
        parts.extend(self.files.iter().cloned());
        if self.fact_count > 0 {
            parts.push(format!("{} faits choisis", self.fact_count));
        }
        parts.retain(|p| !p.is_empty());
        parts.join(" · ")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub role: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default)]
    pub date: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
}

impl Entry {
    pub fn user(text: impl Into<String>, date: f64) -> Self {
        Self { role: "user".into(), text: text.into(), provider: None, date, provenance: None }
    }

    pub fn is_user(&self) -> bool {
        self.role == "user"
    }

    /// Nom affiché au-dessus du message.
    pub fn author(&self) -> &str {
        if self.is_user() { "Toi" } else { self.provider.as_deref().unwrap_or("Assistant") }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Fact {
    pub id: String,
    pub text: String,
}

/// Pièce jointe déjà lue en texte.
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub text: String,
}

/// Ce que l’utilisateur a choisi d’envoyer avec sa question.
#[derive(Default)]
pub struct Context<'a> {
    pub history: Option<&'a [Entry]>,
    /// (chemin, texte) des notes choisies.
    pub notes: Vec<(String, String)>,
    pub facts: Vec<&'a Fact>,
    pub attachments: &'a [Attachment],
    pub project: String,
}

/// Messages envoyés et origine retenue : même texte que la 0.8.2
/// (« Contexte sélectionné par l’utilisateur », 20 derniers messages au plus).
pub fn compose(prompt: &str, context: &Context, length: Length) -> Result<(Vec<Message>, Provenance), &'static str> {
    let prompt = prompt.trim();
    let mut blocks: Vec<String> = context.notes.iter().map(|(path, text)| format!("NOTE {path}\n{text}")).collect();
    blocks.extend(context.facts.iter().map(|f| format!("FAIT\n{}", f.text)));
    blocks.extend(context.attachments.iter().map(|a| format!("PIÈCE JOINTE {}\n{}", a.name, a.text)));
    let content = if blocks.is_empty() { prompt.to_owned() } else { format!("{prompt}\n\nContexte sélectionné par l’utilisateur\n\n{}", blocks.join("\n\n")) };
    let mut messages: Vec<Message> = context
        .history
        .map(|h| {
            h[h.len().saturating_sub(20)..]
                .iter()
                .map(|e| Message { role: if e.is_user() { Role::User } else { Role::Assistant }, content: e.text.clone() })
                .collect()
        })
        .unwrap_or_default();
    messages.push(Message::user(content));
    if messages.iter().map(|m| m.content.encode_utf16().count()).sum::<usize>() > MAX_CONTEXT {
        return Err(TOO_LONG);
    }
    let provenance = Provenance {
        model: String::new(),
        length: length.id().into(),
        project: context.project.clone(),
        history_count: messages.len() - 1,
        notes: context.notes.iter().map(|(p, _)| p.clone()).collect(),
        files: context.attachments.iter().map(|a| a.name.clone()).collect(),
        fact_count: context.facts.len(),
    };
    Ok((messages, provenance))
}

/// `persistHistory` : 400 messages au plus et environ 2,2 Mo.
pub fn trim(history: &mut Vec<Entry>) {
    if history.len() > MAX_HISTORY {
        history.drain(..history.len() - MAX_HISTORY);
    }
    while history.len() > 1 && serde_json::to_string(history).map_or(0, |s| s.encode_utf16().count()) > MAX_HISTORY_BYTES {
        history.remove(0);
    }
}

/// Export Markdown de la conversation (« Conversation Asterelle.md »).
pub fn markdown(history: &[Entry]) -> String {
    let body: Vec<String> = history
        .iter()
        .map(|e| {
            let who = if e.is_user() { "Toi" } else { e.provider.as_deref().unwrap_or("Assistant") };
            let origin = e.provenance.as_ref().map(|p| format!("\n\nOrigine · {}", p.label())).unwrap_or_default();
            format!("## {who}\n\n{}{origin}", e.text)
        })
        .collect();
    format!("# Conversation Asterelle\n\n{}", body.join("\n\n"))
}

/// Cas de vérification d’une réponse (`Br`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Case {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub must: Vec<String>,
    #[serde(default)]
    pub avoid: Vec<String>,
}

pub const CASE_INVALID: &str = "Donne un nom au cas et ajoute au moins une phrase à vérifier.";

fn lines(value: &str) -> Vec<String> {
    value.lines().map(str::trim).filter(|l| !l.is_empty()).take(12).map(|l| l.chars().take(150).collect()).collect()
}

impl Case {
    pub fn new(id: String, name: &str, must: &str, avoid: &str) -> Result<Self, &'static str> {
        let name: String = name.trim().chars().take(80).collect();
        let (must, avoid) = (lines(must), lines(avoid));
        if name.is_empty() || (must.is_empty() && avoid.is_empty()) {
            return Err(CASE_INVALID);
        }
        Ok(Self { id, name, must, avoid })
    }
}

/// `zr` : sans accents, en minuscules, espaces réduits.
fn fold(value: &str) -> String {
    let plain: String = value.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub value: String,
    pub expected: &'static str,
    pub passed: bool,
}

/// `Vr` : chaque phrase attendue doit apparaître, chaque phrase à éviter doit manquer.
pub fn audit(answer: &str, cases: &[Case]) -> Vec<(String, Vec<Check>)> {
    let text = fold(answer);
    cases
        .iter()
        .map(|case| {
            let mut checks: Vec<Check> =
                case.must.iter().map(|v| Check { value: v.clone(), expected: "à trouver", passed: text.contains(&fold(v)) }).collect();
            checks.extend(case.avoid.iter().map(|v| Check { value: v.clone(), expected: "à éviter", passed: !text.contains(&fold(v)) }));
            (case.name.clone(), checks)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_written_by_0_8_2_is_read_and_written_back_with_the_same_shape() {
        let raw = r#"[{"role":"user","text":"Bonjour","date":1700000000000},
            {"role":"assistant","text":"Salut","provider":"Ollama local","date":1700000001000,
             "provenance":{"model":"llama3","length":"short","project":"","historyCount":2,"notes":["A.md"],"files":[],"factCount":1}}]"#;
        let history: Vec<Entry> = serde_json::from_str(raw).unwrap();
        assert_eq!(history[1].author(), "Ollama local");
        assert_eq!(history[0].author(), "Toi");
        let label = history[1].provenance.as_ref().unwrap().label();
        assert_eq!(label, "llama3 · Courte · 2 messages précédents · A.md · 1 faits choisis");
        let back = serde_json::to_value(&history).unwrap();
        assert_eq!(back[1]["provenance"]["historyCount"], 2);
        assert!(back[0].get("provider").is_none());
        let params: Params = serde_json::from_str(r#"{"provider":"anthropic","models":{"anthropic":" claude-x "},"length":"long"}"#).unwrap();
        assert_eq!((params.provider(), params.model(Provider::Anthropic), params.length()), (Provider::Anthropic, "claude-x", Length::Long));
        assert_eq!(serde_json::from_str::<Params>("{}").unwrap().provider(), Provider::Ollama);
    }

    #[test]
    fn the_context_is_sent_with_the_same_words_and_limits_as_0_8_2() {
        let history: Vec<Entry> = (0..30).map(|i| Entry::user(format!("m{i}"), 0.0)).collect();
        let fact = Fact { id: "f".into(), text: "Je vis à Lyon".into() };
        let files = [Attachment { name: "plan.txt".into(), text: "étapes".into() }];
        let context = Context {
            history: Some(&history),
            notes: vec![("Projets/A.md".into(), "Texte A".into())],
            facts: vec![&fact],
            attachments: &files,
            project: "Jeu".into(),
        };
        let (messages, origin) = compose("  Résume  ", &context, Length::Short).unwrap();
        assert_eq!(messages.len(), 21, "20 messages précédents au plus");
        assert_eq!(messages[0].content, "m10");
        assert_eq!(
            messages[20].content,
            "Résume\n\nContexte sélectionné par l’utilisateur\n\nNOTE Projets/A.md\nTexte A\n\nFAIT\nJe vis à Lyon\n\nPIÈCE JOINTE plan.txt\nétapes"
        );
        assert_eq!((origin.history_count, origin.fact_count, origin.project.as_str()), (20, 1, "Jeu"));
        let (alone, _) = compose("Bonjour", &Context::default(), Length::Auto).unwrap();
        assert_eq!(alone, [Message::user("Bonjour")]);
        let big = Context { notes: vec![("B.md".into(), "x".repeat(MAX_CONTEXT))], ..Context::default() };
        assert_eq!(compose("q", &big, Length::Auto).unwrap_err(), TOO_LONG);
    }

    #[test]
    fn history_is_trimmed_and_exported_like_0_8_2() {
        let mut history: Vec<Entry> = (0..410).map(|i| Entry::user(format!("m{i}"), 0.0)).collect();
        trim(&mut history);
        assert_eq!((history.len(), history[0].text.as_str()), (400, "m10"));
        let mut heavy = vec![Entry::user("a".repeat(1_500_000), 0.0), Entry::user("b".repeat(1_000_000), 0.0)];
        trim(&mut heavy);
        assert_eq!(heavy.len(), 1, "le plus ancien part d’abord");
        let mut answer = Entry::user("Réponse", 0.0);
        answer.role = "assistant".into();
        answer.provider = Some("OpenAI".into());
        answer.provenance = Some(Provenance { model: "gpt".into(), ..Provenance::default() });
        let md = markdown(&[Entry::user("Question", 0.0), answer]);
        assert_eq!(md, "# Conversation Asterelle\n\n## Toi\n\nQuestion\n\n## OpenAI\n\nRéponse\n\nOrigine · gpt");
    }

    #[test]
    fn answer_checks_ignore_accents_and_case() {
        assert_eq!(Case::new("1".into(), "  ", "x", "").unwrap_err(), CASE_INVALID);
        assert_eq!(Case::new("1".into(), "Nom", " \n ", "").unwrap_err(), CASE_INVALID);
        let case = Case::new("1".into(), "Sécurité", "Ne PARTAGE pas ta clé\n\n", "mot de passe").unwrap();
        assert_eq!(case.must, ["Ne PARTAGE pas ta clé"]);
        let result = audit("Conseil : ne   partage pas ta cle. Change ton Mot de passe.", &[case]);
        assert_eq!(result[0].0, "Sécurité");
        assert!(result[0].1[0].passed);
        assert!(!result[0].1[1].passed, "phrase à éviter trouvée");
    }
}
