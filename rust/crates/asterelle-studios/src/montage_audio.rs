//! Éditeur audio du montage (`montage-wave-edit.mjs`, `wave.mjs` et `montage-audio.mjs` de la 0.8.2) :
//! coupe, fondus, panoramique, bruit de fond, sonie, boucles sur le tempo, mixage et contrôle du niveau.

use std::f64::consts::FRAC_PI_2;

pub const RATE: u32 = 48_000;
pub const FILE_BYTES: u64 = 70_000_000;
pub const TRACKS: usize = 4;
pub const FADES: [(&str, &str); 3] = [("linear", "Linéaire"), ("power", "Puissance constante"), ("smooth", "Progressif")];
pub const TARGETS: [(f64, &str); 3] = [(-14., "Diffusion web · −14 LUFS"), (-16., "Podcast · −16 LUFS"), (-23., "Diffusion audiovisuelle · −23 LUFS")];

pub const TOO_BIG: &str = "Choisis une piste de moins de 70 Mo pour la modifier.";
pub const UNREADABLE: &str = "Ce fichier audio ne peut pas être décodé ici.";
pub const TOO_LONG: &str = "Choisis une piste de dix minutes maximum.";
pub const BAD_FIELDS: &str = "Vérifie les temps et les niveaux de la piste.";
pub const BAD_LENGTH: &str = "Garde une sélection de 0,01 seconde à deux minutes.";
pub const BAD_NOISE: &str = "Indique un échantillon de bruit de 0,02 à 8 secondes.";
pub const SILENT: &str = "Choisis au moins 0,4 seconde de son audible.";
pub const FULL: &str = "Ce mixage contient déjà quatre pistes.";
pub const BAD_LOOP: &str = "Règle les temps et réduis la boucle pour qu’elle tienne en deux minutes.";
pub const BAD_TEMPO: &str = "Choisis un tempo de 30 à 260 BPM et des boucles d’au maximum deux minutes.";
pub const NO_PEAK: &str = "Aucun pic sonore net à moins de 750 ms de ce repère.";

fn db(v: f64) -> f64 {
    if v > 0. { 20. * v.log10() } else { f64::NEG_INFINITY }
}

/// Son stéréo ; une piste mono a ses deux côtés identiques.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl Sound {
    pub fn seconds(&self) -> f64 {
        self.left.len() as f64 / f64::from(RATE)
    }

    fn sides(&self) -> [&[f32]; 2] {
        [&self.left, &self.right]
    }
}

/// Décode la première piste sonore d’un fichier (WAV, MP3, OGG, FLAC, AAC, MP4, MKV…) en 48 kHz,
/// sur `seconds` secondes au plus.
fn decode_some(bytes: Vec<u8>, name: &str, seconds: f64) -> Option<Sound> {
    use symphonia::core::{
        errors::Error,
        formats::{TrackType, probe::Hint},
        io::MediaSourceStream,
    };
    let mut hint = Hint::new();
    if let Some((_, ext)) = name.rsplit_once('.') {
        hint.with_extension(&ext.to_lowercase());
    }
    let stream = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
    let mut format = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default()).ok()?;
    let track = format.default_track(TrackType::Audio)?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(track.codec_params.as_ref()?.audio()?, &Default::default()).ok()?;
    let (mut out, mut rate, mut block) = (Sound::default(), 0, Vec::<f32>::new());
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        let channels = audio.spec().channels().count();
        if channels == 0 || rate != 0 && rate != audio.spec().rate() {
            continue;
        }
        rate = audio.spec().rate();
        block.resize(audio.samples_interleaved(), 0.);
        audio.copy_to_slice_interleaved(&mut block);
        for frame in block.chunks_exact(channels) {
            out.left.push(frame[0]);
            out.right.push(frame[1.min(channels - 1)]);
        }
        if out.left.len() as f64 > seconds * f64::from(rate) {
            break;
        }
    }
    (rate > 0 && !out.left.is_empty()).then(|| Sound { left: resample(&out.left, rate), right: resample(&out.right, rate) })
}

/// Une piste à modifier : 70 Mo et dix minutes au plus.
pub fn decode(bytes: Vec<u8>, name: &str) -> Result<Sound, &'static str> {
    if bytes.len() as u64 > FILE_BYTES {
        return Err(TOO_BIG);
    }
    let sound = decode_some(bytes, name, 601.).ok_or(UNREADABLE)?;
    if (0.01..=600.).contains(&sound.seconds()) { Ok(sound) } else { Err(TOO_LONG) }
}

/// Passage en 48 kHz par sinus cardinal fenêtré (Hann, seize lobes).
fn resample(data: &[f32], rate: u32) -> Vec<f32> {
    if rate == RATE {
        return data.to_vec();
    }
    let step = f64::from(rate) / f64::from(RATE);
    let cut = (1. / step).min(1.);
    let half = 16. / cut;
    let kernel = |d: f64| {
        let x = d * cut * std::f64::consts::PI;
        let sinc = if x.abs() < 1e-9 { 1. } else { x.sin() / x };
        sinc * (0.5 + 0.5 * (d / half * std::f64::consts::PI).cos())
    };
    (0..(data.len() as f64 / step).round() as usize)
        .map(|i| {
            let at = i as f64 * step;
            let (from, to) = ((at - half).ceil().max(0.) as usize, ((at + half).floor() as usize).min(data.len() - 1));
            let (mut sum, mut weight) = (0., 0.);
            for (j, v) in data.iter().enumerate().take(to + 1).skip(from) {
                let k = kernel(j as f64 - at);
                sum += f64::from(*v) * k;
                weight += k;
            }
            (sum / if weight.abs() < 1e-9 { 1. } else { weight }) as f32
        })
        .collect()
}

/// Réglages d’une piste, temps en secondes (`audioEdit`).
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub start: f64,
    pub end: f64,
    pub offset: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    pub shape: &'static str,
    pub pan_a: f64,
    pub pan_b: f64,
    pub gain: f64,
    pub noise_start: f64,
    pub noise_end: f64,
    pub noise: f64,
}

impl Edit {
    pub fn new(duration: f64) -> Self {
        let duration = (duration * 1000.).floor() / 1000.;
        Self {
            start: 0.,
            end: duration.min(120.),
            offset: 0.,
            fade_in: 0.,
            fade_out: 0.,
            shape: "linear",
            pan_a: 0.,
            pan_b: 0.,
            gain: 0.,
            noise_start: 0.,
            noise_end: duration.min(0.2),
            noise: 0.,
        }
    }

    pub fn length(&self) -> f64 {
        self.end - self.start
    }

    pub fn check(&self, duration: f64) -> Result<(), &'static str> {
        let ok = |v: f64, min: f64, max: f64| v.is_finite() && (min..=max).contains(&v);
        if !ok(self.start, 0., duration) || !ok(self.end, 0., duration) {
            return Err(BAD_FIELDS);
        }
        let length = self.length();
        if !(0.01..=120.).contains(&length) {
            return Err(BAD_LENGTH);
        }
        if !ok(self.noise_start, 0., duration) || !ok(self.noise_end, 0., duration) || !ok(self.noise, 0., 24.) {
            return Err(BAD_FIELDS);
        }
        if self.noise > 0. && !(0.02..=8.).contains(&(self.noise_end - self.noise_start)) {
            return Err(BAD_NOISE);
        }
        let rest = ok(self.offset, 0., 15.) && ok(self.fade_in, 0., length) && ok(self.fade_out, 0., length);
        if rest && ok(self.pan_a, -100., 100.) && ok(self.pan_b, -100., 100.) && ok(self.gain, -28., 28.) { Ok(()) } else { Err(BAD_FIELDS) }
    }
}

/// `waveEnvelope` : minimum et maximum de chaque colonne de l’onde.
pub fn envelope(sound: &Sound, width: usize) -> Vec<[f32; 2]> {
    let interval = sound.left.len() as f64 / width as f64;
    (0..width)
        .map(|i| {
            let first = (i as f64 * interval) as usize;
            let last = ((i + 1) as f64 * interval) as usize;
            sound.sides().iter().flat_map(|s| s.get(first..last.max(first + 1).min(s.len())).unwrap_or(&[])).fold([0., 0.], |[lo, hi]: [f32; 2], v| [lo.min(*v), hi.max(*v)])
        })
        .collect()
}

fn fade(shape: &str, v: f64) -> f64 {
    let v = v.clamp(0., 1.);
    match shape {
        "power" => (v * FRAC_PI_2).sin(),
        "smooth" => v * v * (3. - 2. * v),
        _ => v,
    }
}

/// `editedAudio`
pub fn edited(sound: &Sound, e: &Edit) -> Sound {
    let rate = f64::from(RATE);
    let at = |s: f64| (s * rate).round() as usize;
    let (lead, length, first) = (at(e.offset), at(e.length()), at(e.start));
    let gain = 10f64.powf(e.gain / 20.);
    let threshold = if e.noise > 0. {
        let part = &sound.left[((e.noise_start * rate) as usize).min(sound.left.len())..((e.noise_end * rate) as usize).min(sound.left.len())];
        (part.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / part.len().max(1) as f64).sqrt() * 3.
    } else {
        0.
    };
    let floor = 10f64.powf(-e.noise / 20.);
    let averaging = 1. - (-1. / (0.016 * rate)).exp();
    let (mut rolling, mut gate) = (0., 1.);
    let mut out = Sound { left: vec![0.; lead + length], right: vec![0.; lead + length] };
    for i in 0..length {
        let time = i as f64 / rate;
        let x = (e.pan_a + (e.pan_b - e.pan_a) * (i as f64 / (length.max(2) - 1) as f64)) / 100.;
        let l = f64::from(sound.left.get(first + i).copied().unwrap_or(0.));
        let r = f64::from(sound.right.get(first + i).copied().unwrap_or(0.));
        let mut scale = gain * fade(e.shape, if e.fade_in > 0. { time / e.fade_in } else { 1. }) * fade(e.shape, if e.fade_out > 0. { (e.length() - time) / e.fade_out } else { 1. });
        if threshold > 0. {
            rolling += (0.5 * (l * l + r * r) - rolling) * averaging;
            let wanted = floor + (1. - floor) * ((rolling.sqrt() - threshold * 0.6) / (threshold * 0.8)).clamp(0., 1.);
            gate += (wanted - gate) * if wanted > gate { 0.009 } else { 0.002 };
            scale *= gate;
        }
        out.left[lead + i] = (l * scale * if x > 0. { (x * FRAC_PI_2).cos() } else { 1. }) as f32;
        out.right[lead + i] = (r * scale * if x < 0. { (x * FRAC_PI_2).cos() } else { 1. }) as f32;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub beats: u32,
    pub loops: u32,
    pub start: u32,
}

impl Loop {
    pub fn check(&self, bpm: u32) -> Result<(), &'static str> {
        let known = (1..=16).contains(&self.beats) && (1..=24).contains(&self.loops) && self.start <= 64;
        if known && f64::from((self.beats * self.loops + self.start) * 60) / f64::from(bpm) <= 120. { Ok(()) } else { Err(BAD_LOOP) }
    }
}

/// `layoutLoop` : le motif répété sur le tempo, sans clic aux raccords.
pub fn layout_loop(sound: &Sound, bpm: u32, l: Loop) -> Sound {
    let rate = f64::from(RATE);
    let beat = 60. * rate / f64::from(bpm);
    let offset = (beat * f64::from(l.start)).round() as usize;
    let duration = (beat * f64::from(l.beats * l.loops)).round() as usize;
    let lay = |side: &[f32]| {
        let mut out = vec![0f32; offset + duration];
        for i in 0..l.loops {
            let start = (f64::from(i * l.beats) * beat).round() as usize;
            let stop = (f64::from((i + 1) * l.beats) * beat).round() as usize;
            let count = side.len().min(stop - start);
            for (j, v) in side[..count].iter().enumerate() {
                let edge = (j as f64 / (rate * 0.002)).min((count - 1 - j) as f64 / (rate * 0.002)).min(1.);
                out[offset + start + j] = (f64::from(*v) * edge) as f32;
            }
        }
        out
    };
    Sound { left: lay(&sound.left), right: lay(&sound.right) }
}

/// Une piste du mixage ; elle reste en mémoire le temps de la séance.
#[derive(Clone, Debug)]
pub struct Track {
    pub name: String,
    pub edit: Edit,
    pub looped: Option<Loop>,
    pub sound: Sound,
}

/// Vérifie qu’un tempo garde toutes les boucles sous deux minutes.
pub fn check_tempo(tracks: &[Track], bpm: u32) -> Result<(), &'static str> {
    if (30..=260).contains(&bpm) && tracks.iter().filter_map(|t| t.looped).all(|l| l.check(bpm).is_ok()) { Ok(()) } else { Err(BAD_TEMPO) }
}

/// Somme des pistes, ramenée sous la saturation.
pub fn mix(tracks: &[Track], bpm: u32) -> Sound {
    let laid: Vec<std::borrow::Cow<Sound>> =
        tracks.iter().map(|t| t.looped.map_or(std::borrow::Cow::Borrowed(&t.sound), |l| std::borrow::Cow::Owned(layout_loop(&t.sound, bpm, l)))).collect();
    let length = laid.iter().map(|s| s.left.len()).max().unwrap_or(0);
    let mut out = Sound { left: vec![0.; length], right: vec![0.; length] };
    for s in &laid {
        out.left.iter_mut().zip(&s.left).for_each(|(o, v)| *o += v);
        out.right.iter_mut().zip(&s.right).for_each(|(o, v)| *o += v);
    }
    let peak = out.left.iter().chain(&out.right).fold(1f32, |p, v| p.max(v.abs()));
    if peak > 1. {
        out.left.iter_mut().chain(&mut out.right).for_each(|v| *v /= peak);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    pub lufs: Option<f64>,
    pub peak: f64,
}

struct Biquad([f64; 5], [f64; 4]);

impl Biquad {
    fn next(&mut self, x: f64) -> f64 {
        let ([b0, b1, b2, a1, a2], [x1, x2, y1, y2]) = (self.0, self.1);
        let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        self.1 = [x, x1, y, y1];
        y
    }
}

/// `audioLoudness` : sonie intégrée à deux seuils et crête (ITU-R BS.1770).
pub fn loudness(sound: &Sound) -> Loudness {
    let hop = RATE as usize / 10;
    let length = sound.left.len();
    let mut sums = vec![0f64; length.div_ceil(hop)];
    let mut peak = 0f64;
    for side in sound.sides() {
        let mut shelf = Biquad([1.53512485958697, -2.69169618940638, 1.19839281085285, -1.69065929318241, 0.73248077421585], [0.; 4]);
        let mut high = Biquad([1., -2., 1., -1.99004745483398, 0.99007225036621], [0.; 4]);
        for (i, v) in side.iter().enumerate() {
            let v = f64::from(*v);
            sums[i / hop] += high.next(shelf.next(v)).powi(2);
            peak = peak.max(v.abs());
        }
    }
    let weighted = |energy: f64| -0.691 + 10. * energy.log10();
    let average = |rows: &[f64]| rows.iter().sum::<f64>() / rows.len() as f64;
    let blocks: Vec<f64> = sums.windows(4).enumerate().filter(|(i, _)| (i + 4) * hop <= length).map(|(_, w)| w.iter().sum::<f64>() / (4 * hop) as f64).collect();
    let audible: Vec<f64> = blocks.into_iter().filter(|v| weighted(*v) > -70.).collect();
    let lufs = (!audible.is_empty()).then(|| {
        let base = weighted(average(&audible));
        weighted(average(&audible.iter().copied().filter(|v| weighted(*v) > base - 10.).collect::<Vec<_>>()))
    });
    Loudness { lufs, peak: db(peak) }
}

/// Gain qui amène la sélection à la cible, en gardant 1 dB sous la saturation.
pub fn normalized(sound: &Sound, e: &Edit, target: f64) -> Result<f64, &'static str> {
    let now = loudness(&edited(sound, &Edit { offset: 0., ..e.clone() }));
    let lufs = now.lufs.ok_or(SILENT)?;
    let safe = (target - lufs).min(-1. - now.peak);
    Ok(((e.gain + safe).clamp(-28., 28.) * 10.).round() / 10.)
}

/// « −16,2 LUFS intégrés · −3 dBFS en crête »
pub fn loudness_text(l: &Loudness) -> String {
    let n = |v: f64| {
        let v = (v * 10.).round() / 10.;
        let s = if v.fract() == 0. { format!("{:.0}", v.abs()) } else { format!("{:.1}", v.abs()).replace('.', ",") };
        if v < 0. { format!("−{s}") } else { s }
    };
    let sound = l.lufs.map_or("Aucune sonie mesurable".into(), |v| format!("{} LUFS intégrés", n(v)));
    let peak = if l.peak.is_finite() { format!("{} dBFS en crête", n(l.peak)) } else { "silence".into() };
    format!("{sound} · {peak}")
}

/// `wavPCM` : WAV stéréo 16 bits.
pub fn wav(sound: &Sound) -> Vec<u8> {
    let bytes = sound.left.len() * 4;
    let mut out = Vec::with_capacity(44 + bytes);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(bytes as u32).to_le_bytes());
    for (l, r) in sound.left.iter().zip(&sound.right) {
        for v in [l, r] {
            let v = f64::from(v.clamp(-1., 1.));
            out.extend_from_slice(&((if v < 0. { v * 32768. } else { v * 32767. }) as i16).to_le_bytes());
        }
    }
    out
}

/// Passage à revoir dans le montage, temps en millisecondes.
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub clipped: bool,
    /// Instant dans la vidéo d’origine, puis dans le montage.
    pub origin: u64,
    pub time: u64,
    pub peak: f64,
    pub rms: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub peak: f64,
    pub clipped: usize,
    pub quiet: usize,
    pub passages: Vec<Passage>,
}

/// `audioLevelReport` : saturations et passages faibles des extraits gardés (début et fin en millisecondes).
pub fn level_report(sound: &Sound, cuts: &[(u64, u64)]) -> Report {
    let rate = f64::from(RATE);
    let size = (rate * 0.4).ceil() as usize;
    let mut out = Report { peak: 0., clipped: 0, quiet: 0, passages: Vec::new() };
    let mut render = 0u64;
    for &(from, to) in cuts {
        let (start, end) = ((from as f64 * rate / 1000.).round() as usize, (to as f64 * rate / 1000.).round() as usize);
        for i in (start..end).step_by(size) {
            let stop = end.min(i + size);
            let (mut squared, mut peak, mut saturated) = (0., 0f64, false);
            for side in sound.sides() {
                for v in side.get(i..stop.min(side.len())).unwrap_or(&[]) {
                    let v = f64::from(v.abs());
                    peak = peak.max(v);
                    squared += v * v;
                    saturated |= v >= 0.999;
                }
            }
            out.peak = out.peak.max(peak);
            let rms = db((squared / ((stop - i) * 2) as f64).sqrt());
            if saturated {
                out.clipped += 1;
            } else if rms < -35. {
                out.quiet += 1;
            } else {
                continue;
            }
            if out.passages.len() < 140 {
                let ms = |samples: usize| (samples as f64 / rate * 1000.).round() as u64;
                out.passages.push(Passage { clipped: saturated, origin: ms(i), time: render + ms(i - start), peak: db(peak), rms });
            }
        }
        render += to - from;
    }
    out.peak = db(out.peak);
    out
}

/// Pic sonore le plus fort à moins de 750 ms d’un repère de l’image, en secondes.
pub fn peak_near(sound: &Sound, at: f64) -> Result<f64, &'static str> {
    let rate = f64::from(RATE);
    let from = ((at - 0.75).max(0.) * rate) as usize;
    let to = (((at + 0.75) * rate) as usize).min(sound.left.len());
    let mut best = (0f32, 0);
    for (i, v) in sound.left.iter().enumerate().take(to).skip(from) {
        if v.abs() > best.0 {
            best = (v.abs(), i);
        }
    }
    if best.0 < 0.005 { Err(NO_PEAK) } else { Ok((best.1 as f64 / rate * 1000.).round() / 1000.) }
}

/// Décalage médian son − image de repères en millisecondes.
pub fn median_shift(points: &[(i64, i64)]) -> Option<f64> {
    let mut all: Vec<i64> = points.iter().map(|(picture, sound)| sound - picture).collect();
    all.sort_unstable();
    let m = all.len() / 2;
    match all.len() {
        0 => None,
        n if n % 2 == 1 => Some(all[m] as f64),
        _ => Some((all[m - 1] + all[m]) as f64 / 2.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-4, "{a} ≠ {b}");
    }

    /// Une seconde et demie : bruit faible, puis deux sinus.
    fn sample() -> Sound {
        let side = |f: f64| {
            (0..72_000)
                .map(|i| {
                    let t = i as f64 / 48_000.;
                    (if t < 0.3 { 0.004 * (t * 9000.).sin() } else { 0.4 * (t * f * std::f64::consts::TAU).sin() }) as f32
                })
                .collect()
        };
        Sound { left: side(440.), right: side(660.) }
    }

    #[test]
    fn edits_match_the_reference_sample_for_sample() {
        let s = sample();
        let e = Edit { start: 0.1, end: 1.3, offset: 0.25, fade_in: 0.2, fade_out: 0.3, shape: "smooth", pan_a: -60., pan_b: 80., gain: 3., noise_start: 0., noise_end: 0.2, noise: 12. };
        e.check(s.seconds()).unwrap();
        let out = edited(&s, &e);
        assert_eq!(out.left.len(), REFERENCE_LENGTH);
        for (i, l, r) in REFERENCE {
            close(out.left[i].into(), l);
            close(out.right[i].into(), r);
        }
        let l = loudness(&out);
        close(l.lufs.unwrap(), REFERENCE_LUFS);
        close(l.peak, REFERENCE_PEAK);
        let looped = layout_loop(&out, 137, Loop { beats: 3, loops: 2, start: 5 });
        assert_eq!(looped.left.len(), REFERENCE_LOOP.0);
        close(looped.left.iter().map(|v| f64::from(v.abs())).sum::<f64>() / 1000., REFERENCE_LOOP.1);
    }

    #[test]
    fn fields_stay_in_their_bounds() {
        let base = Edit::new(200.);
        assert_eq!((base.end, base.noise_end), (120., 0.2));
        let check = |f: fn(&mut Edit)| {
            let mut e = base.clone();
            f(&mut e);
            e.check(200.)
        };
        assert_eq!(check(|e| e.end = 130.), Err(BAD_LENGTH));
        assert_eq!(check(|e| e.end = 0.005), Err(BAD_LENGTH));
        assert_eq!(check(|e| e.start = -1.), Err(BAD_FIELDS));
        assert_eq!(check(|e| e.gain = f64::NAN), Err(BAD_FIELDS));
        assert_eq!(check(|e| (e.end, e.fade_in) = (2., 3.)), Err(BAD_FIELDS));
        assert_eq!(check(|e| (e.noise, e.noise_end) = (6., 0.01)), Err(BAD_NOISE));
        assert_eq!(check(|_| ()), Ok(()));
        assert_eq!(Loop { beats: 16, loops: 24, start: 0 }.check(120), Err(BAD_LOOP));
        assert_eq!(Loop { beats: 4, loops: 8, start: 64 }.check(120), Ok(()));
    }

    #[test]
    fn a_wave_file_goes_out_and_comes_back() {
        let s = sample();
        let back = decode(wav(&s), "essai.wav").unwrap();
        assert_eq!(back.left.len(), s.left.len());
        assert!(back.right.iter().zip(&s.right).all(|(a, b)| (a - b).abs() < 1e-3));
        assert_eq!(decode(b"rien du tout".to_vec(), "x.mp3"), Err(UNREADABLE));
        // Un fichier à 24 kHz garde sa durée et sa hauteur.
        let mut bytes = wav(&s);
        bytes[24..28].copy_from_slice(&24_000u32.to_le_bytes());
        bytes[28..32].copy_from_slice(&96_000u32.to_le_bytes());
        let slow = decode(bytes, "lent.wav").unwrap();
        close(slow.seconds(), 3.);
        for i in (40_000..100_000).step_by(777) {
            let t = i as f64 / 96_000.;
            assert!((f64::from(slow.left[i]) - 0.4 * (t * 440. * std::f64::consts::TAU).sin()).abs() < 0.01, "échantillon {i}");
        }
    }

    #[test]
    fn the_mix_never_clips_and_the_target_is_reached() {
        let s = sample();
        let loud = edited(&s, &Edit { gain: 20., ..Edit::new(1.5) });
        let track = |looped| Track { name: "a".into(), edit: Edit::new(1.5), looped, sound: loud.clone() };
        let out = mix(&[track(None), track(Some(Loop { beats: 2, loops: 4, start: 1 }))], 120);
        assert_eq!(out.left.len(), 48_000 * 9 / 2);
        close(out.left.iter().chain(&out.right).fold(0f32, |p, v| p.max(v.abs())).into(), 1.);
        assert_eq!(check_tempo(&[track(Some(Loop { beats: 16, loops: 14, start: 0 }))], 100), Err(BAD_TEMPO));
        let e = Edit { start: 0.4, ..Edit::new(1.5) };
        let gain = normalized(&s, &e, -23.).unwrap();
        let after = loudness(&edited(&s, &Edit { gain, ..e.clone() })).lufs.unwrap();
        assert!((after + 23.).abs() < 0.06, "{after}");
        assert_eq!(normalized(&Sound { left: vec![0.; 48_000], right: vec![0.; 48_000] }, &Edit::new(1.), -16.), Err(SILENT));
        assert_eq!(loudness_text(&Loudness { lufs: Some(-16.04), peak: f64::NEG_INFINITY }), "−16 LUFS intégrés · silence");
    }

    #[test]
    fn levels_peaks_and_shifts_are_found() {
        let mut s = sample();
        s.left[40_000] = 1.;
        let report = level_report(&s, &[(800, 1200), (0, 280)]);
        assert_eq!((report.clipped, report.quiet, report.peak), (1, 1, 0.));
        assert_eq!((report.passages[1].clipped, report.passages[1].origin, report.passages[1].time), (false, 0, 400));
        close(peak_near(&s, 0.5).unwrap(), 0.833);
        assert_eq!(peak_near(&s, 9.), Err(NO_PEAK));
        assert_eq!(median_shift(&[(0, 40), (100, 120), (200, 230), (300, 310)]), Some(25.));
        assert_eq!(median_shift(&[]), None);
        let wave = envelope(&s, 640);
        assert!(wave.len() == 640 && wave[355][1] == 1. && wave[10][1] < 0.01);
    }

    const REFERENCE_LENGTH: usize = 69600;
    const REFERENCE: [(usize, f64, f64); 5] = [(14000, -0.00007846, -0.00005082), (22011, -0.55093378, -0.38202241), (30007, 0.22167635, -0.31085995), (47013, -0.15338817, 0.24457951), (66005, 0.01091004, -0.03686843)];
    const REFERENCE_LUFS: f64 = -7.17147803;
    const REFERENCE_PEAK: f64 = -4.95880017;
    const REFERENCE_LOOP: (usize, f64) = (231240, 25.98350421);
}
