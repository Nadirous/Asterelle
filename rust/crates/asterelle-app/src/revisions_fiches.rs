//! Formulaires des révisions : import d’un tableau, intervalles, examen, retard, carte audio et
//! préparation d’une épreuve. Chaque envoi rend le paquet entier, prêt à être écrit.

use asterelle_studios::study::{self, Deck, Intervals};
use asterelle_studios::study_tools::{self as tools, Exercise, MAX_ORAL, Oral, Passage, Question};

use crate::forms::Kind;

/// Écran montré une fois le paquet écrit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Stay,
    Schedule,
    Oral,
}

/// Paquet modifié, message à montrer et suite.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub deck: Box<Deck>,
    pub done: String,
    pub next: Next,
}

/// Contexte d’un formulaire : ligne modifiée, chapitre choisi, jour et fichier joint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setting {
    pub index: Option<usize>,
    pub chapter: String,
    pub today: String,
    /// Nom et contenu : tableau lu, ou son en base64.
    pub file: Option<(String, String)>,
}

pub fn form(op: &'static str, set: Setting, deck: &Deck) -> Kind {
    let v = |k: &str, label: &str, value: String, long: bool| (k.to_owned(), label.to_owned(), value, long);
    let mut toggles = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let oral = deck.oral.clone().unwrap_or_default();
    let editing = set.index.is_some();
    let (title, values, confirm) = match op {
        "exam" => {
            let (date, daily) = deck.exam().map_or((set.today.clone(), 6), |(d, n)| (d.to_owned(), n));
            let values = vec![v("date", "Date de l’examen (AAAA-MM-JJ)", date, false), v("daily", "Cartes par jour", daily.to_string(), false)];
            ("Planifier un examen", values, "Voir le planning")
        }
        "catch-up" => {
            notes.push("Les cartes en retard sont réparties à partir d’aujourd’hui, les plus anciennes d’abord.".into());
            ("Répartir le retard", vec![v("daily", "Cartes par jour", "6".into(), false)], "Répartir les cartes")
        }
        "intervals" => {
            notes.push("Nombre de jours avant le prochain rappel. Les cartes retenues s’espacent au fil des séances.".into());
            let i = deck.intervals;
            let values = vec![v("again", "À revoir", i.again.to_string(), false), v("known", "Retenu", i.known.to_string(), false), v("easy", "Facile", i.easy.to_string(), false)];
            ("Intervalles de révision", values, "Enregistrer les intervalles")
        }
        "import" => {
            notes.push("Une question et une réponse par ligne. Ajoute, si besoin, une colonne Chapitre et une colonne Indices.".into());
            ("Importer des cartes", vec![v("table", "Colle le tableau", String::new(), true)], "Importer le tableau")
        }
        "audio" => {
            if let Some((name, _)) = &set.file {
                notes.push(format!("Fichier de prononciation : {name}"));
            }
            let chapter = if set.chapter.is_empty() { "Général".to_owned() } else { set.chapter.clone() };
            let values = vec![
                v("chapter", "Chapitre", chapter, false),
                v("prompt", "Consigne à afficher", "Écoute, puis écris le mot.".into(), false),
                v("answer", "Orthographe à retrouver", String::new(), false),
            ];
            ("Carte audio à deux faces", values, "Créer la carte audio")
        }
        "limit" => {
            let limit = if oral.limit == 0 { 90 } else { oral.limit };
            ("Durée de l’épreuve", vec![v("limit", "Durée totale de l’épreuve (min)", limit.to_string(), false)], "Appliquer la durée")
        }
        "parts" => {
            let p = set.index.and_then(|i| oral.parts.get(i)).cloned().unwrap_or(Passage { seconds: 60, ..Default::default() });
            let values = vec![
                v("title", "Nom du passage", p.title, false),
                v("seconds", "Objectif en secondes", p.seconds.max(1).to_string(), false),
                v("note", "Point à retravailler", p.note, true),
            ];
            (if editing { EDIT } else { "Ajouter un passage" }, values, "Enregistrer")
        }
        "questions" => {
            let q = set.index.and_then(|i| oral.questions.get(i)).cloned().unwrap_or_default();
            toggles.push(("ready".to_owned(), "Réponse prête".to_owned(), q.ready));
            let values = vec![v("title", "Question ou relance", q.title, false), v("answer", "Réponse à préparer", q.answer, true)];
            (if editing { EDIT } else { "Préparer une question" }, values, "Enregistrer")
        }
        _ => {
            let x = set.index.and_then(|i| oral.exercises.get(i)).cloned().unwrap_or(Exercise { minutes: 10, ..Default::default() });
            let values = vec![
                v("title", "Exercice", x.title, false),
                v("minutes", "Temps prévu en minutes", x.minutes.max(1).to_string(), false),
                v("priority", "Priorité ou stratégie", x.priority, false),
            ];
            (if editing { EDIT } else { "Ajouter un exercice" }, values, "Enregistrer")
        }
    };
    Kind::Study { op, title: title.to_owned(), values, toggles, notes, confirm, set: Box::new(set), base: Box::new(deck.clone()) }
}

const EDIT: &str = "Modifier la préparation";

fn whole(text: &str, low: i64, high: i64) -> Option<i64> {
    text.trim().parse::<i64>().ok().filter(|n| (low..=high).contains(n))
}

fn put<T>(list: &mut Vec<T>, index: Option<usize>, item: Option<T>) -> Result<(), String> {
    match (index, item) {
        (Some(i), Some(item)) if i < list.len() => list[i] = item,
        (Some(i), None) if i < list.len() => {
            list.remove(i);
        }
        (None, Some(_)) if list.len() >= MAX_ORAL => return Err("Tu peux préparer jusqu’à 30 éléments par rubrique.".into()),
        (None, Some(item)) => list.push(item),
        _ => {}
    }
    Ok(())
}

/// Applique le formulaire au paquet (`saveForm`, `editor`).
pub fn build(op: &str, base: &Deck, set: &Setting, f: &[(String, String)], on: bool, remove: bool) -> Result<Outcome, String> {
    let get = |k: &str| f.iter().find(|x| x.0 == k).map(|x| x.1.trim().to_owned()).unwrap_or_default();
    let mut deck = base.clone();
    let mut next = Next::Stay;
    let mut done = String::new();
    let daily = || whole(&get("daily"), 1, 100).map(|n| n as usize).ok_or("Choisis entre 1 et 100 cartes par jour.");
    match op {
        "exam" => {
            let (date, daily) = (get("date"), daily()?);
            if !study::valid_date(&date) || date < set.today {
                return Err("Choisis une date d’examen valide.".into());
            }
            deck.set_exam(&date, daily);
            next = Next::Schedule;
        }
        "catch-up" => {
            deck.cards = study::spread(&deck.cards, &set.today, daily()?, &set.chapter);
            done = "Cartes en retard réparties".into();
        }
        "intervals" => {
            let n = |k: &str| whole(&get(k), 1, 365).unwrap_or(0);
            let i = Intervals { again: n("again"), known: n("known"), easy: n("easy") };
            if !i.valid() {
                return Err("Saisis des intervalles croissants, de 1 à 365 jours.".into());
            }
            deck.intervals = i;
            done = "Intervalles enregistrés".into();
        }
        "import" => {
            let pasted = f.first().map(|x| x.1.as_str()).unwrap_or_default();
            let table = match &set.file {
                Some(_) if !pasted.trim().is_empty() => return Err("Choisis le fichier ou le tableau collé.".into()),
                Some((_, text)) => text.as_str(),
                None => pasted,
            };
            let (cards, twice) = tools::import_table(table, &deck.cards, &set.chapter, &set.today, &mut asterelle_studios::carnet::fresh_id)?;
            done = tools::import_line(cards.len(), twice);
            deck.cards.extend(cards);
        }
        "audio" => {
            let (_, data) = set.file.clone().ok_or("Choisis une courte prononciation de moins de 720 Ko.")?;
            tools::add_media_cards(&mut deck, data, &get("chapter"), &get("prompt"), &[(get("answer"), None)], &set.today)?;
            done = "Carte créée".into();
        }
        _ => {
            let mut oral = deck.oral.take().unwrap_or_default();
            let title = get("title");
            if op != "limit" && !remove && title.is_empty() {
                return Err("Écris un nom.".into());
            }
            let minutes = |k: &str| whole(&get(k), 1, 720).map(|n| n as u32).ok_or("Saisis un temps de 1 à 720 minutes.");
            match op {
                "limit" => oral.limit = minutes("limit")?,
                "parts" => {
                    let old = set.index.and_then(|i| oral.parts.get(i)).cloned().unwrap_or_default();
                    let item = if remove {
                        None
                    } else {
                        let seconds = whole(&get("seconds"), 1, 3600).ok_or("Saisis un objectif de 1 à 3 600 secondes.")? as u32;
                        Some(Passage { title, seconds, note: get("note"), ..old })
                    };
                    put(&mut oral.parts, set.index, item)?;
                }
                "questions" => put(&mut oral.questions, set.index, (!remove).then(|| Question { title, answer: get("answer"), ready: on }))?,
                _ => {
                    let item = if remove { None } else { Some(Exercise { title, minutes: minutes("minutes")?, priority: get("priority") }) };
                    put(&mut oral.exercises, set.index, item)?;
                }
            }
            // Mêmes longueurs que la 0.8.2 (`Bn`).
            deck.oral = Some(Oral::read(&oral.to_json()));
            next = Next::Oral;
        }
    }
    Ok(Outcome { deck: Box::new(deck), done, next })
}
