//! « Son » du montage : coupe, fondus, bruit de fond, sonie, boucles, mixage et prise au micro.
//! Rien n’est écrit dans le carnet : une piste modifiée s’exporte en WAV.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use asterelle_studios::montage;
use asterelle_studios::montage_audio::{self as audio, Edit, FADES, Loop, Sound, TARGETS, Track};
use asterelle_ui::assets::Icon;
use asterelle_ui::components::{ButtonKind, button, field, icon, meta, segmented};
use asterelle_ui::editor::{Changed, TextEditor};
use asterelle_ui::langue::tr;
use asterelle_ui::theme::{ActiveTheme, font, radius, space};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, Bounds, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, PathPromptOptions, Pixels, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Subscription, Task, canvas, div, fill, point, px, size,
};

use crate::Shell;
use crate::curseur::{Place, Range, labelled, slider};
use crate::montage::section;
use crate::ecoute::{Output, Recorder};

/// Temps réglés au clavier : leurs cases dans `SoundState::times`.
pub const START: usize = 0;
pub const END: usize = 1;
pub const OFFSET: usize = 2;
pub const FADE_IN: usize = 3;
pub const FADE_OUT: usize = 4;
pub const NOISE_START: usize = 5;
pub const NOISE_END: usize = 6;

const TIMES: [&str; 7] = [
    "Début de la coupe (s)",
    "Fin de la coupe (s)",
    "Décalage avant la piste (s)",
    "Fondu d’entrée (s)",
    "Fondu de sortie (s)",
    "Début du bruit (s)",
    "Fin du bruit (s)",
];
/// Ce qu’un clic sur l’onde règle.
const PICKS: [(usize, &str); 4] = [(START, "Début de la coupe"), (END, "Fin de la coupe"), (NOISE_START, "Début du bruit"), (NOISE_END, "Fin du bruit")];
const COLUMNS: usize = 640;
/// La prise au micro s’arrête d’elle-même à cette durée.
const TAKE: Duration = Duration::from_secs(300);
/// Entrées enregistrées à la fois, au plus.
pub const MICS: usize = 3;

/// Piste ouverte dans l’éditeur.
pub struct Opened {
    pub name: String,
    pub sound: Arc<Sound>,
    wave: Arc<Vec<[f32; 2]>>,
    /// Réglages lus dans les champs ; un champ illisible donne une valeur refusée par `check`.
    pub edit: Edit,
    pub looped: bool,
    pub motif: Loop,
    pub target: f64,
    pub measure: SharedString,
}

/// Prise au micro.
#[derive(Default)]
pub struct Takes {
    pub inputs: Vec<(String, String)>,
    pub chosen: Vec<String>,
    /// Début de la prise en cours.
    pub since: Option<Instant>,
    pub done: Vec<(String, Arc<Vec<u8>>)>,
    pub busy: bool,
    clock: Option<Task<()>>,
}

pub struct SoundState {
    pub open: Option<Opened>,
    pub times: [Entity<TextEditor>; 7],
    pub pick: usize,
    pub sections: [bool; 4],
    pub tracks: Arc<Vec<Track>>,
    pub bpm: u32,
    pub busy: bool,
    pub takes: Takes,
    output: Option<Rc<dyn Output>>,
    recorder: Option<Arc<dyn Recorder>>,
    /// Son en cours : décalage à ajouter à la position pour la montrer sur l’onde.
    playing: Option<(bool, Task<()>)>,
    bars: [Place; 8],
    wave_place: Rc<Cell<Bounds<Pixels>>>,
    _changed: [Subscription; 7],
}

impl SoundState {
    pub fn new(cx: &mut Context<Shell>) -> Self {
        let times: [Entity<TextEditor>; 7] = std::array::from_fn(|_| cx.new(|cx| TextEditor::new("0", cx).single_line("0")));
        let _changed = std::array::from_fn(|i| cx.subscribe(&times[i], |this, _, _: &Changed, cx| this.read_sound_times(cx)));
        Self {
            open: None,
            times,
            pick: START,
            sections: [false; 4],
            tracks: Arc::default(),
            bpm: 120,
            busy: false,
            takes: Takes::default(),
            output: crate::ecoute::output().map(Rc::from),
            recorder: crate::ecoute::recorder(),
            playing: None,
            bars: Default::default(),
            wave_place: Rc::default(),
            _changed,
        }
    }

    /// Remplace la sortie et les micros du système (essais et captures).
    pub fn use_devices(&mut self, output: Rc<dyn Output>, recorder: Arc<dyn Recorder>) {
        (self.output, self.recorder) = (Some(output), Some(recorder));
    }
}

/// « 12,3 », sans zéro inutile.
fn short(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

fn exact(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

fn signed(v: f64) -> String {
    let n = short(v.abs());
    if v < 0. { format!("−{n}") } else { n }
}

impl Shell {
    pub fn sound_state(&mut self) -> Option<&mut SoundState> {
        self.projets.montage.as_mut().map(|s| &mut s.sound)
    }

    fn sound_open(&mut self) -> Option<&mut Opened> {
        self.sound_state()?.open.as_mut()
    }

    /// Reprend dans les réglages les temps écrits dans les champs.
    fn read_sound_times(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state() else { return };
        let v = s.times.each_ref().map(|t| t.read(cx).text().trim().replace(',', ".").parse::<f64>().unwrap_or(f64::NAN));
        if let Some(o) = s.open.as_mut() {
            let e = &mut o.edit;
            (e.start, e.end, e.offset, e.fade_in, e.fade_out) = (v[START], v[END], v[OFFSET], v[FADE_IN], v[FADE_OUT]);
            (e.noise_start, e.noise_end) = (v[NOISE_START], v[NOISE_END]);
            o.measure = SharedString::default();
        }
        cx.notify();
    }

    pub fn set_sound_time(&mut self, slot: usize, value: f64, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state() else { return };
        s.times[slot].clone().update(cx, |t, cx| t.set_text(exact(value), cx));
    }

    /// Ouvre une piste, ou le son d’une vidéo, dans l’éditeur.
    pub fn open_sound(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let read = {
            let name = name.clone();
            move || read_sound(&path, &name)
        };
        self.load_sound(name, read, cx);
    }

    fn load_sound(&mut self, name: String, read: impl FnOnce() -> Result<Sound, &'static str> + Send + 'static, cx: &mut Context<Self>) {
        self.stop_sound(cx);
        let Some(s) = self.sound_state().filter(|s| !s.busy) else { return };
        s.busy = true;
        cx.notify();
        let work = cx.background_executor().spawn(async move { read().map(|s| (audio::envelope(&s, COLUMNS), s)) });
        cx.spawn(async move |this, cx| {
            let read = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(s) = this.sound_state() else { return };
                s.busy = false;
                let (wave, sound) = match read {
                    Ok(r) => r,
                    Err(e) => return this.tell(e, true, cx),
                };
                let edit = Edit::new(sound.seconds());
                let times = [edit.start, edit.end, edit.offset, edit.fade_in, edit.fade_out, edit.noise_start, edit.noise_end];
                s.open = Some(Opened {
                    name,
                    sound: Arc::new(sound),
                    wave: Arc::new(wave),
                    edit,
                    looped: false,
                    motif: Loop { beats: 2, loops: 4, start: 0 },
                    target: -16.,
                    measure: SharedString::default(),
                });
                for (i, v) in times.into_iter().enumerate() {
                    this.set_sound_time(i, v, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_sound(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = answer.await else { return };
            let _ = this.update(cx, |this, cx| paths.pop().map(|p| this.open_sound(p, cx)));
        })
        .detach();
    }

    /// Change un réglage de la piste ouverte.
    pub fn set_sound(&mut self, change: impl FnOnce(&mut Opened), cx: &mut Context<Self>) {
        if let Some(o) = self.sound_open() {
            o.measure = SharedString::default();
            change(o);
        }
        cx.notify();
    }

    /// Un clic sur l’onde place le repère choisi.
    pub fn wave_click(&mut self, ratio: f64, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state() else { return };
        let pick = s.pick;
        let Some(length) = s.open.as_ref().map(|o| (o.sound.seconds() * 1000.).floor() / 1000.) else { return };
        self.set_sound_time(pick, ratio.clamp(0., 1.) * length, cx);
    }

    /// Piste ouverte et ses réglages vérifiés.
    fn sound_ready(&mut self, cx: &mut Context<Self>) -> Option<(String, Arc<Sound>, Edit)> {
        let o = self.sound_open()?;
        let ready = (o.name.clone(), o.sound.clone(), o.edit.clone());
        match ready.2.check((ready.1.seconds() * 1000.).floor() / 1000.) {
            Ok(()) => Some(ready),
            Err(e) => {
                self.tell(e, true, cx);
                None
            }
        }
    }

    /// Calcule hors du fil de l’interface, puis rend la main avec le résultat.
    fn sound_job<T: Send + 'static>(&mut self, work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state().filter(|s| !s.busy) else { return };
        s.busy = true;
        cx.notify();
        let work = cx.background_executor().spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(s) = this.sound_state() {
                    s.busy = false;
                    then(this, done, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Mesure la sonie de la sélection, après l’avoir amenée à la cible si `align`.
    pub fn measure_sound(&mut self, align: bool, cx: &mut Context<Self>) {
        let Some((_, sound, mut edit)) = self.sound_ready(cx) else { return };
        let target = self.sound_open().map_or(-16., |o| o.target);
        let work = move || {
            if align {
                edit.gain = audio::normalized(&sound, &edit, target)?;
            }
            Ok((edit.gain, audio::loudness_text(&audio::loudness(&audio::edited(&sound, &Edit { offset: 0., ..edit })))))
        };
        let then = |this: &mut Self, done: Result<(f64, String), &'static str>, cx: &mut Context<Self>| match done {
            Ok((gain, text)) => this.set_sound(|o| (o.edit.gain, o.measure) = (gain, text.into()), cx),
            Err(e) => this.tell(e, true, cx),
        };
        self.sound_job(work, then, cx);
    }

    /// Lit la sélection d’origine, ou la piste avec ses réglages.
    pub fn play_sound(&mut self, original: bool, cx: &mut Context<Self>) {
        let Some((_, sound, edit)) = self.sound_ready(cx) else { return };
        let edit = if original { Edit { start: edit.start, end: edit.end, ..Edit::new(sound.seconds()) } } else { edit };
        self.sound_job(move || audio::wav(&audio::edited(&sound, &edit)), |this, wav, cx| this.play_wav(wav, true, cx), cx);
    }

    /// Joue un son préparé ; `piste` montre sa position sur l’onde.
    fn play_wav(&mut self, wav: Vec<u8>, piste: bool, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state() else { return };
        let Some(output) = s.output.clone() else { return self.tell("La lecture du son n’est pas disponible sur ce système", true, cx) };
        output.play(wav);
        let follow = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(60)).await;
                let go = this.update(cx, |this, cx| {
                    let Some(s) = this.sound_state() else { return false };
                    let on = s.output.as_ref().is_some_and(|o| o.position().is_some());
                    if !on {
                        s.playing = None;
                    }
                    cx.notify();
                    on
                });
                if !matches!(go, Ok(true)) {
                    break;
                }
            }
        });
        if let Some(s) = self.sound_state() {
            s.playing = Some((piste, follow));
        }
        cx.notify();
    }

    pub fn stop_sound(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.sound_state()
            && s.playing.take().is_some()
            && let Some(o) = &s.output
        {
            o.stop();
        }
        cx.notify();
    }

    pub fn export_sound(&mut self, cx: &mut Context<Self>) {
        let Some((name, sound, edit)) = self.sound_ready(cx) else { return };
        let name = format!("{} - montage.wav", crate::album::visible(&name));
        self.sound_job(move || audio::wav(&audio::edited(&sound, &edit)), |this, wav, cx| this.save_export(name, wav, "Piste WAV exportée", cx), cx);
    }

    /// Ajoute la piste réglée au mixage, en boucle sur le tempo si c’est demandé.
    pub fn add_to_mix(&mut self, cx: &mut Context<Self>) {
        let Some((name, sound, edit)) = self.sound_ready(cx) else { return };
        let Some(s) = self.sound_state() else { return };
        let looped = s.open.as_ref().filter(|o| o.looped).map(|o| o.motif);
        let refused = if s.tracks.len() >= audio::TRACKS { Some(audio::FULL) } else { looped.and_then(|l| l.check(s.bpm).err()) };
        if let Some(e) = refused {
            return self.tell(e, true, cx);
        }
        let work = move || {
            let laid = if looped.is_some() { Edit { offset: 0., ..edit.clone() } } else { edit.clone() };
            Track { sound: audio::edited(&sound, &laid), name, edit, looped }
        };
        let then = |this: &mut Self, track, cx: &mut Context<Self>| {
            if let Some(s) = this.sound_state() {
                Arc::make_mut(&mut s.tracks).push(track);
            }
            this.tell("Piste ajoutée au mixage", false, cx);
        };
        self.sound_job(work, then, cx);
    }

    pub fn remove_track(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(s) = self.sound_state()
            && i < s.tracks.len()
        {
            Arc::make_mut(&mut s.tracks).remove(i);
        }
        cx.notify();
    }

    pub fn set_tempo(&mut self, bpm: u32, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state() else { return };
        match audio::check_tempo(&s.tracks, bpm) {
            Ok(()) => s.bpm = bpm,
            Err(e) => return self.tell(e, true, cx),
        }
        cx.notify();
    }

    fn mixed(&mut self, then: impl FnOnce(&mut Self, Vec<u8>, &mut Context<Self>) + 'static, cx: &mut Context<Self>) {
        let Some((tracks, bpm)) = self.sound_state().map(|s| (s.tracks.clone(), s.bpm)).filter(|(t, _)| !t.is_empty()) else { return };
        self.sound_job(move || audio::wav(&audio::mix(&tracks, bpm)), then, cx);
    }

    pub fn play_mix(&mut self, cx: &mut Context<Self>) {
        self.mixed(|this, wav, cx| this.play_wav(wav, false, cx), cx);
    }

    pub fn export_mix(&mut self, cx: &mut Context<Self>) {
        self.mixed(|this, wav, cx| this.save_export("Mixage.wav".into(), wav, "Mixage WAV exporté", cx), cx);
    }

    /// Cherche les micros branchés.
    pub fn find_mics(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state().filter(|s| !s.takes.busy) else { return };
        let Some(mics) = s.recorder.clone() else { return self.tell("La prise au micro n’est pas disponible sur ce système", true, cx) };
        s.takes.busy = true;
        cx.notify();
        let work = cx.background_executor().spawn(async move { mics.inputs() });
        cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(s) = this.sound_state() else { return };
                s.takes.busy = false;
                match found {
                    Ok(list) if !list.is_empty() => {
                        s.takes.chosen = vec![list[0].0.clone()];
                        s.takes.inputs = list;
                    }
                    Ok(_) => this.tell("Aucun micro branché", true, cx),
                    Err(()) => this.tell("Le micro n’est pas accessible. Vérifie l’autorisation dans les réglages de Windows.", true, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_mic(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(t) = self.sound_state().map(|s| &mut s.takes).filter(|t| t.since.is_none()) else { return };
        if let Some(i) = t.chosen.iter().position(|c| c == id) {
            t.chosen.remove(i);
        } else if t.chosen.len() < MICS {
            t.chosen.push(id.to_owned());
        } else {
            return self.tell("Choisis au plus trois entrées", true, cx);
        }
        cx.notify();
    }

    pub fn start_take(&mut self, cx: &mut Context<Self>) {
        self.stop_sound(cx);
        let Some(s) = self.sound_state().filter(|s| !s.takes.busy && s.takes.since.is_none() && !s.takes.chosen.is_empty()) else { return };
        let Some(mics) = s.recorder.clone() else { return };
        s.takes.busy = true;
        let ids = s.takes.chosen.clone();
        cx.notify();
        let opened = mics.clone();
        let work = cx.background_executor().spawn(async move { opened.start(&ids) });
        cx.spawn(async move |this, cx| {
            let started = work.await;
            let kept = this.update(cx, |this, cx| {
                let Some(t) = this.sound_state().map(|s| &mut s.takes) else { return false };
                t.busy = false;
                if started.is_err() {
                    this.tell("Une des entrées n’a pas pu être ouverte. Choisis une autre combinaison.", true, cx);
                    return true;
                }
                t.since = Some(Instant::now());
                t.clock = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_millis(250)).await;
                        let go = this.update(cx, |this, cx| {
                            cx.notify();
                            let over = this.sound_state().and_then(|s| s.takes.since).is_none_or(|s| s.elapsed() >= TAKE);
                            if over {
                                this.end_take(cx);
                            }
                            !over
                        });
                        if !matches!(go, Ok(true)) {
                            break;
                        }
                    }
                }));
                cx.notify();
                true
            });
            // La page a été fermée pendant l’ouverture du micro.
            if !matches!(kept, Ok(true)) && started.is_ok() {
                cx.background_executor().spawn(async move { mics.stop() }).await.ok();
            }
        })
        .detach();
    }

    pub fn end_take(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.sound_state() else { return };
        if s.takes.since.take().is_none() {
            return;
        }
        let Some(mics) = s.recorder.clone() else { return };
        s.takes.busy = true;
        let t = &s.takes;
        let names: Vec<String> = t.chosen.iter().map(|id| t.inputs.iter().find(|i| i.0 == *id).map_or("Micro".into(), |i| i.1.clone())).collect();
        cx.notify();
        let work = cx.background_executor().spawn(async move { mics.stop() });
        cx.spawn(async move |this, cx| {
            let takes = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(t) = this.sound_state().map(|s| &mut s.takes) else { return };
                (t.busy, t.clock) = (false, None);
                match takes {
                    Ok(list) => {
                        t.done = names.into_iter().zip(list.into_iter().map(Arc::new)).collect();
                        this.tell("Prise terminée", false, cx);
                    }
                    Err(()) => this.tell("Une entrée audio a interrompu la prise", true, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Coupe le son et le micro quand la page se ferme.
    pub(crate) fn leave_sound(&mut self, cx: &mut Context<Self>) {
        self.stop_sound(cx);
        self.end_take(cx);
    }

    pub fn edit_take(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(wav) = self.sound_state().and_then(|s| s.takes.done.get(i)).map(|t| t.1.clone()) else { return };
        self.load_sound(format!("Prise audio, piste {}.wav", i + 1), move || audio::decode(wav.to_vec(), "prise.wav"), cx);
    }

    fn export_take(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(wav) = self.sound_state().and_then(|s| s.takes.done.get(i)).map(|t| t.1.to_vec()) else { return };
        self.save_export(format!("Prise audio - piste {}.wav", i + 1), wav, "Piste exportée", cx);
    }

    pub(crate) fn render_sound(&mut self, wide: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let editor = self.sound_card(cx).into_any_element();
        let side = div().flex().flex_col().gap(space::S4).children(self.mix_card(cx)).child(self.takes_card(cx));
        if wide {
            vec![div().flex().items_start().gap(space::S4).child(div().flex_1().min_w(px(0.)).child(editor)).child(side.w(px(400.)).flex_none()).into_any_element()]
        } else {
            vec![editor, side.into_any_element()]
        }
    }

    fn wave_view(&self, s: &SoundState, o: &Opened, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let length = o.sound.seconds();
        let (wave, cell, place) = (o.wave.clone(), s.wave_place.clone(), s.wave_place.clone());
        let part = |a: f64, b: f64| (a.is_finite() && b.is_finite() && b > a).then_some(((a / length) as f32, (b / length) as f32));
        let cut = part(o.edit.start, o.edit.end);
        let noise = part(o.edit.noise_start, o.edit.noise_end).filter(|_| o.edit.noise > 0.);
        let head = s.playing.as_ref().filter(|p| p.0).and_then(|_| s.output.as_ref()?.position()).map(|p| ((p - o.edit.offset + o.edit.start).max(o.edit.start) / length) as f32);
        div()
            .id("onde")
            .role(gpui::Role::Image)
            .aria_label(tr("Forme d’onde de la piste", cx))
            .w_full()
            .h(px(132.))
            .rounded(radius::CONTROL)
            .overflow_hidden()
            .bg(t.deep)
            .cursor_pointer()
            .child(
                canvas(
                    move |b, _, _| cell.set(b),
                    move |b, _, window, _| {
                        let (w, h) = (b.size.width, b.size.height);
                        let mut area = |from: f32, to: f32, color: gpui::Hsla| {
                            window.paint_quad(fill(Bounds::new(point(b.origin.x + w * from, b.origin.y), size(w * (to - from).max(0.), h)), color));
                        };
                        if let Some((a, z)) = cut {
                            area(a, z, t.accent.opacity(0.16));
                        }
                        if let Some((a, z)) = noise {
                            area(a, z, t.text_muted.opacity(0.35));
                        }
                        let step = w / wave.len().max(1) as f32;
                        let middle = b.origin.y + h / 2.;
                        for (i, [low, high]) in wave.iter().enumerate() {
                            let at = i as f32 / wave.len() as f32;
                            let inside = cut.is_some_and(|(a, z)| (a..=z).contains(&at));
                            let color = if inside { t.accent } else { t.text_muted.opacity(0.55) };
                            let tall = (h * ((high - low) * 0.44)).max(px(1.));
                            window.paint_quad(fill(Bounds::new(point(b.origin.x + step * i as f32, middle - h * (high * 0.44)), size(step.max(px(0.6)), tall)), color));
                        }
                        let mut line = |at: f32, color: gpui::Hsla| {
                            let x = (b.origin.x + w * at).min(b.right() - px(2.));
                            window.paint_quad(fill(Bounds::new(point(x, b.origin.y), size(px(2.), h)), color));
                        };
                        if let Some((a, z)) = cut {
                            line(a, t.text_secondary);
                            line(z, t.text_secondary);
                        }
                        if let Some(at) = head {
                            line(at, t.text);
                        }
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let b = place.get();
                    this.wave_click(f64::from(e.position.x - b.origin.x) / f64::from(b.size.width).max(1.), cx);
                }),
            )
    }

    fn sound_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let open = button("ouvrir-piste", "Ouvrir une piste", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.pick_sound(cx)));
        let mut card = section("editeur-audio", "Éditeur audio", Some(open.into_any_element()), cx);
        let Some(s) = self.projets.montage.as_ref().map(|s| &s.sound) else { return card };
        let Some(o) = &s.open else {
            let text = if s.busy { "Lecture de la piste…" } else { "Ouvre un fichier WAV, MP3, OGG, FLAC, M4A, ou une vidéo pour prendre son son." };
            return card.child(self.quiet(tr(text, cx), cx));
        };
        let time = |i: usize, cx: &mut Context<Self>| field(TIMES[i], s.times[i].clone(), cx).flex_1().min_w(px(150.));
        let picks = PICKS.iter().enumerate().map(|(i, &(slot, label))| {
            let pick = cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.sound_state() {
                    s.pick = slot;
                }
                cx.notify();
            });
            (label.into(), div().id(("repere-onde", i)).on_click(pick))
        });
        let picks = picks.collect::<Vec<_>>();
        let at = PICKS.iter().position(|p| p.0 == s.pick).unwrap_or(0);
        card = card
            .child(meta(format!("{} · {} s", o.name, short(o.sound.seconds())), cx))
            .child(self.wave_view(s, o, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(space::S2)
                    .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Un clic sur l’onde place", cx)))
                    .child(segmented("reperes-onde", picks, at, cx)),
            )
            .child(div().flex().flex_wrap().gap(space::S3).child(time(START, cx)).child(time(END, cx)).child(time(OFFSET, cx)));

        let level = |i: usize, label: &'static str, value: f64, range: Range, unit: &str, set: fn(&mut Opened, f64), cx: &mut Context<Self>| {
            let bar = slider(("reglage-son", i), label, value, range, &s.bars[i], move |this: &mut Shell, v, cx| this.set_sound(|o| set(o, v), cx), cx);
            labelled(label, format!("{}{unit}", signed(value)), bar, cx)
        };
        let whole = |min, max| Range { min, max, step: 1. };
        for (i, title) in ["Fondus et espace stéréo", "Bruit de fond", "Sonie", "Boucle sur le tempo du mixage"].into_iter().enumerate() {
            let shown = s.sections[i];
            let toggle = button(("section-son", i), title, ButtonKind::Ghost, cx)
                .child(icon(if shown { Icon::ChevronDown } else { Icon::ChevronRight }, 16., t.text_muted))
                .flex_row_reverse()
                .aria_expanded(shown)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.sound_state() {
                        s.sections[i] = !s.sections[i];
                    }
                    cx.notify();
                }));
            card = card.child(div().flex().ml(px(-16.)).child(toggle));
            if !shown {
                continue;
            }
            let body = div().flex().flex_col().gap(space::S3).pb(space::S2);
            card = card.child(match i {
                0 => {
                    let shapes = FADES.iter().enumerate().map(|(i, &(k, l))| (l.into(), div().id(("courbe", i)).on_click(cx.listener(move |this, _, _, cx| this.set_sound(|o| o.edit.shape = k, cx))))).collect::<Vec<_>>();
                    body.child(div().flex().flex_wrap().gap(space::S3).child(time(FADE_IN, cx)).child(time(FADE_OUT, cx)))
                        .child(div().flex().child(segmented("courbe", shapes, FADES.iter().position(|f| f.0 == o.edit.shape).unwrap_or(0), cx)))
                        .child(level(0, "Panoramique au début", o.edit.pan_a, whole(-100., 100.), " %", |o, v| o.edit.pan_a = v.round(), cx))
                        .child(level(1, "Panoramique à la fin", o.edit.pan_b, whole(-100., 100.), " %", |o, v| o.edit.pan_b = v.round(), cx))
                }
                1 => body
                    .child(self.quiet(tr("Choisis un court passage avec le bruit seul. Les passages sous ce niveau seront atténués.", cx), cx))
                    .child(div().flex().flex_wrap().gap(space::S3).child(time(NOISE_START, cx)).child(time(NOISE_END, cx)))
                    .child(level(2, "Atténuation du bruit", o.edit.noise, whole(0., 24.), " dB", |o, v| o.edit.noise = v.round(), cx)),
                2 => {
                    let targets = TARGETS.iter().enumerate().map(|(i, &(v, l))| (l.into(), div().id(("cible", i)).on_click(cx.listener(move |this, _, _, cx| this.set_sound(|o| o.target = v, cx))))).collect::<Vec<_>>();
                    body.child(level(3, "Gain", o.edit.gain, Range { min: -28., max: 28., step: 0.1 }, " dB", |o, v| o.edit.gain = (v * 10.).round() / 10., cx))
                        .child(div().flex().child(segmented("cible", targets, TARGETS.iter().position(|f| f.0 == o.target).unwrap_or(1), cx)))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(space::S2)
                                .child(button("mesurer", "Mesurer le niveau", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.measure_sound(false, cx))))
                                .child(button("ajuster", "Ajuster à la cible", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.measure_sound(true, cx)))),
                        )
                        .when(!o.measure.is_empty(), |d| d.child(div().font_family(font::MONO).text_size(px(13.)).text_color(t.text).child(o.measure.clone())))
                }
                _ => {
                    let align = ["Piste simple", "Motif répété"].into_iter().enumerate();
                    let align = align.map(|(i, l)| (l.into(), div().id(("motif", i)).on_click(cx.listener(move |this, _, _, cx| this.set_sound(|o| o.looped = i == 1, cx))))).collect::<Vec<_>>();
                    let body = body.child(div().flex().child(segmented("motif", align, usize::from(o.looped), cx)));
                    if o.looped {
                        body.child(level(4, "Longueur du motif", o.motif.beats.into(), whole(1., 16.), " t.", |o, v| o.motif.beats = v.round() as u32, cx))
                            .child(level(5, "Répétitions du motif", o.motif.loops.into(), whole(1., 24.), " ×", |o, v| o.motif.loops = v.round() as u32, cx))
                            .child(level(6, "Départ dans le mixage", o.motif.start.into(), whole(0., 64.), " t.", |o, v| o.motif.start = v.round() as u32, cx))
                    } else {
                        body
                    }
                }
            });
        }
        let playing = s.playing.is_some();
        card.child(
            div()
                .flex()
                .flex_wrap()
                .gap(space::S2)
                .when(s.busy, |d| d.opacity(0.6))
                .child(button("exporter-piste", "Exporter en WAV", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.export_sound(cx))))
                .when(!playing, |d| {
                    d.child(button("ecouter-piste", "Écouter la piste modifiée", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.play_sound(false, cx))))
                        .child(button("ecouter-original", "Écouter l’original", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.play_sound(true, cx))))
                })
                .when(playing, |d| d.child(button("arreter-son", "Arrêter", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.stop_sound(cx)))))
                .child(button("ajouter-mixage", "Ajouter la piste au mixage", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.add_to_mix(cx)))),
        )
    }

    fn mix_card(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = cx.theme().clone();
        let s = self.projets.montage.as_ref().map(|s| &s.sound).filter(|s| !s.tracks.is_empty())?;
        let mut card = section("mixage", "Mixage", None, cx);
        let bar = slider("tempo", "Tempo du mixage", s.bpm.into(), Range { min: 30., max: 260., step: 1. }, &s.bars[7], |this: &mut Shell, v, cx| this.set_tempo(v.round() as u32, cx), cx);
        for (i, track) in s.tracks.iter().enumerate() {
            let when = match track.looped {
                Some(l) => format!("Temps {} · {} temps × {}", l.start, l.beats, l.loops),
                None => format!("{} s → {} s", short(track.edit.offset), short(track.edit.offset + track.edit.length())),
            };
            card = card.child(
                div()
                    .min_h(px(40.))
                    .flex()
                    .items_center()
                    .gap(space::S2)
                    .child(div().flex_1().min_w(px(0.)).flex().flex_col().child(div().truncate().text_size(px(14.)).text_color(t.text).child(track.name.clone())).child(meta(when, cx)))
                    .child(button(("retirer-piste", i), "Retirer", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.remove_track(i, cx)))),
            );
        }
        let tempo = div()
            .flex()
            .items_center()
            .gap(space::S3)
            .child(div().text_size(px(13.)).text_color(t.text_secondary).child(tr("Tempo", cx)))
            .child(bar)
            .child(div().font_family(font::MONO).text_size(px(12.)).text_color(t.text_muted).child(format!("{} BPM", s.bpm)));
        Some(
            card.child(tempo).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::S2)
                    .child(button("ecouter-mixage", "Écouter le mixage", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.play_mix(cx))))
                    .child(button("exporter-mixage", "Exporter le mixage", ButtonKind::Ghost, cx).on_click(cx.listener(|this, _, _, cx| this.export_mix(cx)))),
            ),
        )
    }

    fn takes_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.theme().clone();
        let mut card = section("prise-audio", "Enregistrer des pistes", None, cx);
        let Some(s) = self.projets.montage.as_ref().map(|s| &s.sound) else { return card };
        let k = &s.takes;
        if k.inputs.is_empty() {
            card = card
                .child(self.quiet(tr("Enregistre jusqu’à trois micros à la fois, chacun sur sa piste, cinq minutes au plus.", cx), cx))
                .child(div().flex().child(button("chercher-micros", "Afficher les micros", ButtonKind::Secondary, cx).on_click(cx.listener(|this, _, _, cx| this.find_mics(cx)))));
        }
        let rows = k.inputs.iter().enumerate().map(|(i, (id, name))| {
            let on = k.chosen.contains(id);
            let id = id.clone();
            div()
                .id(("micro", i))
                .role(gpui::Role::CheckBox)
                .aria_label(name.clone())
                .aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
                .tab_index(0)
                .min_h(px(36.))
                .px(space::S2)
                .flex()
                .items_center()
                .gap(space::S2)
                .rounded(radius::ROW)
                .cursor_pointer()
                .hover(|s| s.bg(t.raised))
                .focus_visible(|s| s.bg(t.raised))
                .child(icon(if on { Icon::SquareCheck } else { Icon::Square }, 16., if on { t.accent } else { t.text_muted }))
                .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(14.)).text_color(t.text).child(name.clone()))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_mic(&id, cx)))
        });
        let rows = rows.collect::<Vec<_>>();
        card = card.child(div().flex().flex_col().children(rows));
        if let Some(since) = k.since {
            let time = montage::clock(since.elapsed().as_secs() as i64 * 1000);
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::S3)
                    .child(button("finir-prise", "Terminer la prise", ButtonKind::Primary, cx).on_click(cx.listener(|this, _, _, cx| this.end_take(cx))))
                    .child(div().font_family(font::MONO).text_size(px(13.)).text_color(t.negative).child(time)),
            );
        } else if !k.inputs.is_empty() {
            let ready = !k.chosen.is_empty() && !k.busy;
            card = card.child(div().flex().child(
                button("commencer-prise", "Enregistrer les pistes", ButtonKind::Secondary, cx).when(!ready, |b| b.opacity(0.5)).on_click(cx.listener(|this, _, _, cx| this.start_take(cx))),
            ));
        }
        for (i, (name, _)) in k.done.iter().enumerate() {
            card = card.child(
                div()
                    .min_h(px(40.))
                    .flex()
                    .items_center()
                    .gap(space::S1)
                    .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(14.)).text_color(t.text).child(format!("Piste {} · {name}", i + 1)))
                    .child(button(("modifier-prise", i), "Modifier", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.edit_take(i, cx))))
                    .child(button(("exporter-prise", i), "Exporter", ButtonKind::Ghost, cx).on_click(cx.listener(move |this, _, _, cx| this.export_take(i, cx)))),
            );
        }
        card
    }
}

fn read_sound(path: &Path, name: &str) -> Result<Sound, &'static str> {
    let size = std::fs::metadata(path).map_err(|_| audio::UNREADABLE)?.len();
    if size > audio::FILE_BYTES {
        return Err(audio::TOO_BIG);
    }
    audio::decode(std::fs::read(path).map_err(|_| audio::UNREADABLE)?, name)
}
