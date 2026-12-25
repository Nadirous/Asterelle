//! Lecture à voix haute avec la voix de Windows, sur l’ordinateur. Rien n’est envoyé en ligne.

use std::rc::Rc;

use futures::future::BoxFuture;
use gpui::{App, AppContext, Context, Entity, Global};

pub const NO_VOICE: &str = "La voix de lecture du système est indisponible";
pub const RATES: (f32, f32) = (0.6, 1.5);

/// Ce qui est lu : une note ou la dernière réponse de l’Assistant. Une seule lecture à la fois.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Note,
    Answer,
}

/// Lecture en cours, phrase après phrase.
pub struct Voice {
    speaker: Option<Rc<dyn Speaker>>,
    source: Source,
    lines: Vec<String>,
    at: usize,
    /// Numéro de la phrase demandée : une fin qui arrive après un arrêt est ignorée.
    turn: u64,
    reading: bool,
    paused: bool,
    rate: f32,
    status: &'static str,
}

struct Shared(Entity<Voice>);
impl Global for Shared {}

/// La voix de l’application, créée à la première demande.
pub fn shared(cx: &mut App) -> Entity<Voice> {
    if !cx.has_global::<Shared>() {
        let voice = cx.new(|_| Voice { speaker: None, source: Source::Note, lines: Vec::new(), at: 0, turn: 0, reading: false, paused: false, rate: 1., status: "" });
        cx.set_global(Shared(voice));
    }
    cx.global::<Shared>().0.clone()
}

impl Voice {
    /// Remplace la voix du système (essais et captures).
    pub fn use_speaker(&mut self, speaker: Rc<dyn Speaker>) {
        self.speaker = Some(speaker);
    }

    pub fn reads(&self, source: Source) -> bool {
        self.reading && self.source == source
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Phrase en cours de lecture.
    pub fn line(&self, source: Source) -> Option<usize> {
        self.reads(source).then_some(self.at)
    }

    pub fn status(&self, source: Source) -> &'static str {
        if self.source == source { self.status } else { "" }
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// La nouvelle vitesse sert dès la phrase suivante.
    pub fn set_rate(&mut self, rate: f32, cx: &mut Context<Self>) {
        self.rate = (rate * 10.).round().clamp(RATES.0 * 10., RATES.1 * 10.) / 10.;
        cx.notify();
    }

    pub fn start(&mut self, source: Source, lines: Vec<String>, cx: &mut Context<Self>) {
        self.stop(cx);
        self.source = source;
        self.status = "";
        if lines.is_empty() {
            self.status = "Il n’y a aucun paragraphe à lire";
        } else {
            if self.speaker.is_none() {
                self.speaker = system().map(Rc::from);
            }
            (self.lines, self.at, self.reading, self.paused) = (lines, 0, true, false);
            self.next(cx);
        }
        cx.notify();
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        let Some(line) = self.lines.get(self.at) else {
            self.reading = false;
            self.status = "Fin de la lecture";
            return cx.notify();
        };
        let Some(speaker) = &self.speaker else {
            self.reading = false;
            self.status = NO_VOICE;
            return cx.notify();
        };
        self.status = "Lecture en cours";
        let done = speaker.say(line, self.rate);
        cx.spawn(async move |this, cx| {
            let how = done.await;
            let _ = this.update(cx, |this, cx| {
                if this.turn != turn {
                    return;
                }
                if how.is_ok() {
                    this.at += 1;
                    this.next(cx);
                } else {
                    this.reading = false;
                    this.status = NO_VOICE;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        let Some(speaker) = self.speaker.as_ref().filter(|_| self.reading) else { return };
        self.paused = !self.paused;
        if self.paused {
            speaker.pause();
            self.status = "Lecture en pause";
        } else {
            speaker.resume();
            self.status = "Lecture en cours";
        }
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if !self.reading {
            return;
        }
        self.turn += 1;
        self.reading = false;
        self.paused = false;
        self.status = "Lecture arrêtée";
        if let Some(speaker) = &self.speaker {
            speaker.stop();
        }
        cx.notify();
    }
}

/// Découpe un paragraphe en phrases de 520 caractères au plus, coupées entre deux mots.
pub fn sentences(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let (mut now, mut size) = (String::new(), 0);
    let words: Vec<&str> = text.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        let len = word.chars().count();
        if size + len > 520 && size > 0 {
            out.push(std::mem::take(&mut now));
            size = 0;
        }
        if size > 0 {
            now.push(' ');
            size += 1;
        }
        now.push_str(word);
        size += len;
        if words.get(i + 1).is_some_and(|next| ends_sentence(&now, next)) {
            out.push(std::mem::take(&mut now));
            size = 0;
        }
    }
    if size > 0 {
        out.push(now);
    }
    out
}

/// « mot. Suite » finit une phrase ; « M. Dupont », « p. 12 » et « ex. le mot » non.
fn ends_sentence(said: &str, next: &str) -> bool {
    let bare = said.trim_end_matches(['»', '”', '"', ')', ']', ' ']);
    // Guillemet fermant ou « ? » détaché par une espace : la phrase finit après lui.
    if next.chars().all(|c| matches!(c, '»' | '”' | '"' | ')' | ']' | '?' | '!' | ';' | ':' | '…')) {
        return false;
    }
    let starts = next.trim_start_matches(['«', '“', '"', '(', '[', '—', '–']).chars().next().is_none_or(|c| !c.is_lowercase());
    if bare.ends_with(['!', '?', '…']) {
        return starts;
    }
    let Some(stem) = bare.rsplit(' ').next().and_then(|w| w.strip_suffix('.')) else { return false };
    let short = stem.chars().count() == 1 && stem.chars().all(char::is_alphabetic)
        || matches!(stem, "Mme" | "Mlle" | "MM" | "Dr" | "Pr" | "St" | "Ste" | "av" | "cf" | "chap" | "env" | "fig" | "art" | "vol");
    starts && !short
}

/// Une voix lit un texte à la fois. `say` se termine à la fin du texte ; un nouvel appel ou
/// `stop` coupe le précédent, dont l’attente finit alors en erreur.
pub trait Speaker {
    fn say(&self, text: &str, rate: f32) -> BoxFuture<'static, Result<(), ()>>;
    fn pause(&self);
    fn resume(&self);
    fn stop(&self);
}

/// Voix muette des captures d’écran : passe les premières phrases, puis reste sur la suivante.
pub struct Mute(pub std::cell::Cell<usize>);

impl Speaker for Mute {
    fn say(&self, _: &str, _: f32) -> BoxFuture<'static, Result<(), ()>> {
        let left = self.0.get();
        self.0.set(left.saturating_sub(1));
        if left > 0 { Box::pin(async { Ok(()) }) } else { Box::pin(std::future::pending()) }
    }
    fn pause(&self) {}
    fn resume(&self) {}
    fn stop(&self) {}
}

/// Voix du système, française si elle existe.
#[cfg(not(windows))]
pub fn system() -> Option<Box<dyn Speaker>> {
    None
}

#[cfg(windows)]
pub fn system() -> Option<Box<dyn Speaker>> {
    windows_voice::Voice::new().ok().map(|v| Box::new(v) as Box<dyn Speaker>)
}

#[cfg(windows)]
mod windows_voice {
    use std::sync::{Arc, Mutex};

    use futures::FutureExt;
    use futures::channel::oneshot;
    use futures::future::BoxFuture;
    use windows::Foundation::TypedEventHandler;
    use windows::Media::Core::MediaSource;
    use windows::Media::Playback::MediaPlayer;
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    use windows::core::{HSTRING, Result};

    #[derive(Default)]
    struct Turn {
        /// Numéro du texte demandé en dernier : une synthèse finie trop tard n’est pas jouée.
        id: u64,
        paused: bool,
        end: Option<oneshot::Sender<std::result::Result<(), ()>>>,
    }

    impl Turn {
        fn finish(&mut self, how: std::result::Result<(), ()>) {
            if let Some(end) = self.end.take() {
                let _ = end.send(how);
            }
        }
    }

    pub struct Voice {
        synth: SpeechSynthesizer,
        player: MediaPlayer,
        turn: Arc<Mutex<Turn>>,
    }

    impl Voice {
        pub fn new() -> Result<Self> {
            let synth = SpeechSynthesizer::new()?;
            for voice in SpeechSynthesizer::AllVoices()? {
                if voice.Language()?.to_string().to_lowercase().starts_with("fr") {
                    synth.SetVoice(&voice)?;
                    break;
                }
            }
            let player = MediaPlayer::new()?;
            let turn = Arc::new(Mutex::new(Turn::default()));
            let ended = turn.clone();
            player.MediaEnded(&TypedEventHandler::new(move |_, _| {
                ended.lock().unwrap().finish(Ok(()));
                Ok(())
            }))?;
            let failed = turn.clone();
            player.MediaFailed(&TypedEventHandler::new(move |_, _| {
                failed.lock().unwrap().finish(Err(()));
                Ok(())
            }))?;
            Ok(Self { synth, player, turn })
        }
    }

    impl super::Speaker for Voice {
        fn say(&self, text: &str, rate: f32) -> BoxFuture<'static, std::result::Result<(), ()>> {
            let (end, wait) = oneshot::channel();
            let id = {
                let mut turn = self.turn.lock().unwrap();
                turn.id += 1;
                turn.paused = false;
                turn.end = Some(end);
                turn.id
            };
            let (synth, player, turn, text) = (self.synth.clone(), self.player.clone(), self.turn.clone(), HSTRING::from(text));
            std::thread::spawn(move || {
                let play = || -> Result<()> {
                    synth.Options()?.SetSpeakingRate(rate.into())?;
                    let stream = synth.SynthesizeTextToStreamAsync(&text)?.get()?;
                    let source = MediaSource::CreateFromStream(&stream, &stream.ContentType()?)?;
                    let turn = turn.lock().unwrap();
                    if turn.id == id {
                        player.SetSource(&source)?;
                        if !turn.paused {
                            player.Play()?;
                        }
                    }
                    Ok(())
                };
                if play().is_err() {
                    let mut turn = turn.lock().unwrap();
                    if turn.id == id {
                        turn.finish(Err(()));
                    }
                }
            });
            wait.map(|r| r.unwrap_or(Err(()))).boxed()
        }

        fn pause(&self) {
            self.turn.lock().unwrap().paused = true;
            let _ = self.player.Pause();
        }

        fn resume(&self) {
            self.turn.lock().unwrap().paused = false;
            let _ = self.player.Play();
        }

        fn stop(&self) {
            let mut turn = self.turn.lock().unwrap();
            turn.id += 1;
            turn.end = None;
            drop(turn);
            let _ = self.player.Pause();
        }
    }

    impl Drop for Voice {
        fn drop(&mut self) {
            super::Speaker::stop(self);
            let _ = self.player.Close();
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::cell::RefCell;

    use futures::FutureExt;
    use futures::channel::oneshot;
    use gpui::TestAppContext;

    use super::*;

    /// Fausse voix : note ce qui lui est demandé et finit une phrase sur commande.
    #[derive(Default)]
    pub struct Fake {
        pub said: RefCell<Vec<String>>,
        end: RefCell<Option<oneshot::Sender<Result<(), ()>>>>,
    }

    impl Fake {
        pub fn finish(&self, how: Result<(), ()>) {
            let _ = self.end.borrow_mut().take().unwrap().send(how);
        }
    }

    impl Speaker for Fake {
        fn say(&self, text: &str, rate: f32) -> BoxFuture<'static, Result<(), ()>> {
            let (tx, rx) = oneshot::channel();
            *self.end.borrow_mut() = Some(tx);
            self.said.borrow_mut().push(format!("{rate} {text}"));
            rx.map(|r| r.unwrap_or(Err(()))).boxed()
        }
        fn pause(&self) {
            self.said.borrow_mut().push("pause".into());
        }
        fn resume(&self) {
            self.said.borrow_mut().push("reprise".into());
        }
        fn stop(&self) {
            self.said.borrow_mut().push("arrêt".into());
            *self.end.borrow_mut() = None;
        }
    }

    #[test]
    fn a_paragraph_is_read_sentence_by_sentence() {
        assert_eq!(
            sentences("M. Dupont vient à 8 h. Il lit la p. 12 : « Où vas-tu ? » Puis il part… et revient. Fin"),
            ["M. Dupont vient à 8 h. Il lit la p. 12 : « Où vas-tu ? »", "Puis il part… et revient.", "Fin"]
        );
        let long = sentences(&"abcdefghi ".repeat(120));
        assert!(long.len() == 3 && long.iter().all(|l| l.chars().count() <= 520), "{long:?}");
        assert!(sentences("  \n ").is_empty());
    }

    #[gpui::test]
    fn the_voice_follows_pause_speed_stop_and_failure(cx: &mut TestAppContext) {
        let fake = Rc::new(Fake::default());
        let voice = cx.update(shared);
        voice.update(cx, |v, cx| {
            v.use_speaker(fake.clone());
            v.start(Source::Note, vec!["Un.".into(), "Deux.".into(), "Trois.".into()], cx);
            v.set_rate(1.24, cx);
        });
        fake.finish(Ok(()));
        cx.run_until_parked();
        voice.update(cx, |v, cx| {
            assert_eq!((v.line(Source::Note), v.line(Source::Answer), v.status(Source::Note)), (Some(1), None, "Lecture en cours"));
            v.toggle_pause(cx);
            assert_eq!((v.paused(), v.status(Source::Note)), (true, "Lecture en pause"));
            v.toggle_pause(cx);
            // Une autre lecture coupe celle-ci ; la fin de l’ancienne ne la fait pas avancer.
            v.start(Source::Answer, vec!["Réponse.".into()], cx);
            assert!(!v.reads(Source::Note));
        });
        cx.run_until_parked();
        assert_eq!(voice.read_with(cx, |v, _| v.line(Source::Answer)), Some(0));
        fake.finish(Ok(()));
        cx.run_until_parked();
        voice.update(cx, |v, cx| {
            assert_eq!((v.reads(Source::Answer), v.status(Source::Answer)), (false, "Fin de la lecture"));
            v.start(Source::Note, Vec::new(), cx);
            assert_eq!(v.status(Source::Note), "Il n’y a aucun paragraphe à lire");
            v.set_rate(9., cx);
            v.start(Source::Note, vec!["Quatre.".into()], cx);
        });
        fake.finish(Err(()));
        cx.run_until_parked();
        assert_eq!(voice.read_with(cx, |v, _| v.status(Source::Note)), NO_VOICE);
        assert_eq!(*fake.said.borrow(), ["1 Un.", "1.2 Deux.", "pause", "reprise", "arrêt", "1.2 Réponse.", "1.5 Quatre."]);
    }
}
