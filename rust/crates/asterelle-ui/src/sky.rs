//! Scène du Bureau : ciel prune, planète annelée et horizon de montagnes.
//!
//! Portage fidèle de `natif/os/renderer/sky.mjs` (Canvas 2D) sur tiny-skia. Le rendu est
//! entièrement CPU et déterministe : il tourne sur l’exécuteur d’arrière-plan, jamais sur
//! le fil d’interface, puis l’image est mise en cache (mémoire et disque).

use std::f32::consts::PI;
use std::sync::OnceLock;

use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Mask, Paint, PathBuilder, Pixmap,
    PixmapPaint, Point, RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
};

const TAU: f32 = 2.0 * PI;

/// Générateur de `sky.mjs` : `seed = imul(seed, 1664525) + 1013904223 >>> 0`.
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 as f64 / 4_294_967_296.0) as f32
    }
}

fn table() -> &'static [f32] {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut rng = Rng(27182);
        (0..256 * 256).map(|_| rng.next()).collect()
    })
}

fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

fn curve(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn noise(x: f32, y: f32) -> f32 {
    let t = table();
    let at = |x: i32, y: i32| t[((y & 255) * 256 + (x & 255)) as usize];
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (a, b) = (curve(x - i as f32), curve(y - j as f32));
    (at(i, j) * (1.0 - a) + at(i + 1, j) * a) * (1.0 - b) + (at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a) * b
}

fn fbm(mut x: f32, mut y: f32, n: u32) -> f32 {
    let (mut sum, mut k) = (0.0, 0.51);
    for _ in 0..n {
        sum += k * noise(x, y);
        k *= 0.51;
        (x, y) = (x * 1.72 - y * 1.07 + 21.0, y * 1.72 + x * 1.07 + 11.0);
    }
    sum
}

/// `#rrggbb` ou `#rrggbbaa`.
fn hex(s: &str) -> Color {
    let v = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0);
    let a = if s.len() == 9 { v(7) } else { 255 };
    Color::from_rgba8(v(1), v(3), v(5), a)
}

fn stops(colors: &[(f32, &str)]) -> Vec<GradientStop> {
    colors.iter().map(|(p, c)| GradientStop::new(*p, hex(c))).collect()
}

fn paint(shader: Shader<'static>) -> Paint<'static> {
    Paint { shader, anti_alias: true, ..Paint::default() }
}

/// Ellipse de centre `(x, y)` et de rayons `(w, h)` remplie d’un dégradé radial.
fn glow(px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, colors: &[(f32, &str)], mask: Option<&Mask>) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let tr = Transform::from_row(w, 0.0, 0.0, h, x, y);
    let Some(shader) = RadialGradient::new(Point::zero(), 0.0, Point::zero(), 1.0, stops(colors), SpreadMode::Pad, tr) else {
        return;
    };
    let Some(oval) = Rect::from_ltrb(x - w, y - h, x + w, y + h).and_then(PathBuilder::from_oval) else {
        return;
    };
    px.fill_path(&oval, &paint(shader), FillRule::Winding, Transform::identity(), mask);
}

fn disk(px: &mut Pixmap, x: f32, y: f32, r: f32, shader: Shader<'static>) {
    if let Some(c) = PathBuilder::from_circle(x, y, r) {
        px.fill_path(&c, &paint(shader), FillRule::Winding, Transform::identity(), None);
    }
}

/// La planète marbrée (568 px), calculée une fois.
fn planet() -> &'static Pixmap {
    static MARBLE: OnceLock<Pixmap> = OnceLock::new();
    MARBLE.get_or_init(|| {
        let size = 568u32;
        let mut px = Pixmap::new(size, size).expect("taille valide");
        let data = px.data_mut();
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let radius = u * u + v * v;
                if radius > 1.0 {
                    continue;
                }
                let z = (1.0 - radius).sqrt();
                let i = ((y * size + x) * 4) as usize;
                let (lon, lat) = (u.atan2(z), v.asin());
                let (a, b) = (lon * 1.8 - lat * 0.6, lat * 3.0 + lon * 0.55);
                let bend = fbm(a + 3.1, b * 1.4, 5);
                let flow = fbm(a + 0.7 * bend + 2.9, b + bend * 3.0, 5);
                let storm = fbm(a * 2.0 + flow * 2.7, b * 5.0 + flow * 6.0 + bend * 3.0, 6);
                let veins = 0.5 + 0.5 * (13.0 * b + flow * 14.0 + storm * 6.0).sin();
                let cloud = clamp01(0.65 * storm + 0.22 * flow + 0.13 * veins);
                let light = clamp01(0.47 + 0.57 * (0.71 * u - 0.42 * v + 0.52 * z) + 0.27 * (cloud - 0.5));
                let limb = (1.0 - z).powf(2.4);
                let gold = light.powf(2.6);
                let glaze = (cloud - 0.59).max(0.0) * 1.6;
                let ridges = (cloud - 0.47) * (0.67 + 0.56 * light);
                let r = 65.0 + 164.0 * light + 75.0 * ridges + 74.0 * limb + 28.0 * gold;
                let g = 15.0 + 84.0 * light + 94.0 * ridges + 83.0 * gold + 95.0 * limb + 121.0 * glaze;
                let bl = 48.0 + 51.0 * light + 69.0 * ridges + 34.0 * gold + 68.0 * limb + 96.0 * glaze;
                let al = 255.0 * clamp01((1.0 - radius) * size as f32 * 0.3);
                // Pixmap prémultiplié, comme le canvas une fois composé.
                let k = al / 255.0;
                data[i] = (r.clamp(0.0, 255.0) * k) as u8;
                data[i + 1] = (g.clamp(0.0, 255.0) * k) as u8;
                data[i + 2] = (bl.clamp(0.0, 255.0) * k) as u8;
                data[i + 3] = al as u8;
            }
        }
        let r = size as f32 / 2.0;
        glow(&mut px, r, r, r, r, &[(0.0, "#ffd3b700"), (0.7, "#ffd3b700"), (0.96, "#ffc39718"), (0.995, "#ffdea798"), (1.0, "#ffdfa770")], None);
        px
    })
}

fn ring(px: &mut Pixmap, cx: f32, cy: f32, r: f32, half: f32) {
    const COLORS: [&str; 7] = ["#ffdeae22", "#ffd4ae77", "#ffddb08a", "#ffffddb0", "#ffecda46", "#ee87584d", "#fda27639"];
    let tr = Transform::from_translate(cx, cy).pre_rotate(-0.255_f32.to_degrees());
    for (i, c) in COLORS.iter().enumerate() {
        let radius = r * (1.85 + i as f32 * 0.016);
        let mut pb = PathBuilder::new();
        let steps = 96;
        for s in 0..=steps {
            let t = PI * half + PI * s as f32 / steps as f32;
            let (x, y) = (radius * t.cos(), radius * 0.177 * t.sin());
            if s == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
        }
        let Some(path) = pb.finish() else { continue };
        let width = if i == 3 { 1.25 } else { r * 0.014 };
        let stroke = Stroke { width, ..Stroke::default() };
        px.stroke_path(&path, &paint(Shader::SolidColor(hex(c))), &stroke, tr, None);
    }
}

/// Dessine la scène dans une image `w × h` (pixels physiques).
/// `quality` = rendu complet ; sinon version légère (planète en disque, montagnes grossières).
pub fn render(w: u32, h: u32, quality: bool) -> Pixmap {
    let mut px = Pixmap::new(w.max(1), h.max(1)).expect("taille valide");
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let mut rand = Rng(1924);
    let narrow = w / h < 1.17;
    let (pcx, pcy) = (if narrow { w * 0.78 } else { w * 0.746 }, h * if narrow { 0.237 } else { 0.325 });
    let r = (w * if narrow { 0.173 } else { 0.119 }).min(h * if narrow { 0.132 } else { 0.204 });
    let horizon = h * 0.597;
    let sky = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(0.0, h),
        stops(&[(0.0, "#150c19"), (0.24, "#2d1021"), (0.4, "#57162a"), (0.51, "#ab3a4b"), (0.597, "#fd916b"), (0.725, "#6d1e39"), (1.0, "#170914")]),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("dégradé valide");
    px.fill_rect(Rect::from_xywh(0.0, 0.0, w, h).expect("rect"), &paint(sky), Transform::identity(), None);
    glow(&mut px, pcx, h * 0.51, w * 0.61, h * 0.57, &[(0.0, "#fdb885e0"), (0.33, "#f8856377"), (0.64, "#ac3f4537"), (1.0, "#8e345800")], None);
    glow(&mut px, 0.0, h * 0.22, w * 0.66, h * 0.72, &[(0.0, "#160d1ffe"), (0.5, "#210c1cdb"), (1.0, "#230d2100")], None);
    glow(&mut px, w * 0.861, horizon, w * 0.32, h * 0.27, &[(0.0, "#fff5b9"), (0.21, "#ffd698e4"), (0.55, "#ff855777"), (1.0, "#dd556200")], None);
    let count = (w * h / 670.0).floor() as u32;
    for i in 0..count {
        let x = w * rand.next();
        let mut y = h * 0.49 * rand.next();
        if i % 3 == 0 {
            y = 0.31 * h - 0.15 * h * x / w + rand.next() * rand.next() * 0.21 * h;
        }
        let light = rand.next().powi(3);
        let c = Color::from_rgba(1.0, 235.0 / 255.0, 213.0 / 255.0, light * 0.63 + 0.09).expect("couleur");
        let s = 0.4 + light * 1.2;
        if let Some(rect) = Rect::from_xywh(x, y, s, s) {
            px.fill_rect(rect, &paint(Shader::SolidColor(c)), Transform::identity(), None);
        }
        if i % 133 == 0 {
            let size = rand.next() * 6.0 + 2.0;
            glow(&mut px, x, y, size * 1.55, size * 1.55, &[(0.0, "#ffead9aa"), (1.0, "#ffa48700")], None);
            glow(&mut px, x, y, 0.9, size, &[(0.0, "#fff9ee"), (1.0, "#fff9ee00")], None);
            glow(&mut px, x, y, size * 0.8, 0.9, &[(0.0, "#fff9ee"), (1.0, "#fff9ee00")], None);
        }
    }
    for _ in 0..120 {
        let x = rand.next() * w;
        let y = horizon - h * 0.2 * rand.next();
        let gw = w * (0.03 + 0.23 * rand.next());
        let gh = h * (0.001 + 0.006 * rand.next());
        glow(&mut px, x, y, gw, gh, &[(0.0, "#ffab8721"), (1.0, "#e74b4d00")], None);
    }
    glow(&mut px, pcx, pcy, r * 1.62, r * 1.62, &[(0.0, "#ff956472"), (0.62, "#fe956452"), (0.8, "#ff936522"), (1.0, "#ff805600")], None);
    ring(&mut px, pcx, pcy, r, 1.0);
    if quality {
        let marble = planet();
        let k = r * 2.0 / marble.width() as f32;
        let tr = Transform::from_row(k, 0.0, 0.0, k, pcx - r, pcy - r);
        let pp = PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() };
        px.draw_pixmap(0, 0, marble.as_ref(), &pp, tr, None);
    } else if let Some(shader) = RadialGradient::new(
        Point::from_xy(pcx + r * 0.63, pcy - r * 0.6),
        0.0,
        Point::from_xy(pcx + r * 0.63, pcy - r * 0.6),
        r * 2.0,
        stops(&[(0.0, "#ffe9c2"), (0.5, "#ed846c"), (1.0, "#6e1739")]),
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        disk(&mut px, pcx, pcy, r, shader);
    }
    ring(&mut px, pcx, pcy, r, 0.0);
    glow(&mut px, pcx + r * 0.9, pcy - r * 0.07, r * 0.44, r * 0.038, &[(0.0, "#fff8cd"), (1.0, "#ff9b6100")], None);
    glow(&mut px, pcx + r * 0.9, pcy - r * 0.07, r * 0.14, r * 0.14, &[(0.0, "#ffdfa7e0"), (1.0, "#ff9b6100")], None);
    disk(&mut px, w * 0.869, horizon, h * 0.036, Shader::SolidColor(hex("#ffe4b2")));

    const RIDGES: [&str; 9] = ["#d56355", "#b73f49", "#8b2b42", "#651830", "#481326", "#300d20", "#200c1a", "#160b16", "#0d0a11"];
    const FOOT: [&str; 5] = ["#ffad78", "#e5735d", "#b04954", "#80243c", "#571b35"];
    for (i, col) in RIDGES.iter().enumerate() {
        let fi = i as f32;
        let base = horizon + h * (0.003 * fi + 0.0027 * fi * fi);
        let valley = w * (0.83 - 0.024 * fi);
        let height = h * (0.1 + 0.024 * fi);
        let mut pb = PathBuilder::new();
        pb.move_to(-2.0, h);
        let step = if quality { 1.0 } else { 3.0 };
        let mut x = -2.0;
        while x <= w + 3.0 {
            let d = (x - valley) / w;
            let peak = fbm(6.0 * x / w + fi * 12.0, fi * 1.12, if quality { 7 } else { 4 });
            let ridge = height * (peak + 0.05) * (0.05 + (d * 4.9).abs().min(1.0));
            pb.line_to(x, base - ridge + h * 0.011 * (12.0 * d + fi * 0.71).sin());
            x += step;
        }
        pb.line_to(w + 5.0, h);
        pb.close();
        let Some(path) = pb.finish() else { continue };
        let foot = if i < 5 { FOOT[i] } else { col };
        let shader = LinearGradient::new(
            Point::from_xy(0.0, base - height * 0.62),
            Point::from_xy(0.0, base + h * 0.041),
            stops(&[(0.0, col), (0.81, col), (1.0, foot)]),
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(hex(col)));
        px.fill_path(&path, &paint(shader), FillRule::Winding, Transform::identity(), None);
        if i < 5 {
            let mut mask = Mask::new(px.width(), px.height()).expect("masque");
            mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
            glow(&mut px, valley, base, w * 0.18, height * 0.45, &[(0.0, "#ffc583aa"), (1.0, "#ff965100")], Some(&mask));
        }
    }
    glow(&mut px, w * 0.16, h * 0.43, w * 0.71, h * 0.55, &[(0.0, "#1c0c1abd"), (0.5, "#170d1937"), (1.0, "#260d1a00")], None);
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(0.0, h * 0.58),
        Point::from_xy(0.0, h),
        stops(&[(0.0, "#13091000"), (1.0, "#170b17a9")]),
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        px.fill_rect(Rect::from_xywh(0.0, h * 0.58, w, h * 0.42).expect("rect"), &paint(shader), Transform::identity(), None);
    }
    let _ = TAU;
    px
}

/// Taille de rendu de `sky.mjs` : densité ≤ 1,35, plafonnée à 2250 × 1350.
pub fn render_size(view_w: f32, view_h: f32, device_scale: f32) -> (u32, u32) {
    let scale = 1.35_f32.min(device_scale).min(2250.0 / view_w).min(1350.0 / view_h);
    ((view_w * scale).round() as u32, (view_h * scale).round() as u32)
}

/// Flou de verre : réduction ×4 puis trois passes de flou boîte (≈ gaussien).
/// Renvoie une image RGBA prémultipliée de taille réduite ; le GPU l’étire à l’affichage.
pub fn frost(src: &Pixmap, radius: usize) -> Pixmap {
    let f = 4u32;
    let (w, h) = ((src.width() / f).max(1), (src.height() / f).max(1));
    let mut small = Pixmap::new(w, h).expect("taille");
    let pp = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    small.draw_pixmap(0, 0, src.as_ref(), &pp, Transform::from_scale(1.0 / f as f32, 1.0 / f as f32), None);
    let (w, h) = (w as usize, h as usize);
    let mut buf: Vec<[f32; 4]> = small.data().as_chunks::<4>().0.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]).collect();
    let mut tmp = buf.clone();
    for _ in 0..3 {
        box_pass(&buf, &mut tmp, w, h, radius, true);
        box_pass(&tmp, &mut buf, w, h, radius, false);
    }
    for (o, p) in small.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&buf) {
        for c in 0..4 {
            o[c] = p[c].round().clamp(0.0, 255.0) as u8;
        }
    }
    small
}

fn box_pass(src: &[[f32; 4]], dst: &mut [[f32; 4]], w: usize, h: usize, r: usize, horizontal: bool) {
    let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
    let idx = |o: usize, i: usize| if horizontal { o * w + i } else { i * w + o };
    let norm = 1.0 / (2 * r + 1) as f32;
    for o in 0..outer {
        let mut acc = [0.0f32; 4];
        for k in 0..=2 * r {
            let i = k.saturating_sub(r).min(inner - 1);
            let p = src[idx(o, i)];
            for c in 0..4 {
                acc[c] += p[c];
            }
        }
        for i in 0..inner {
            let out = &mut dst[idx(o, i)];
            for c in 0..4 {
                out[c] = acc[c] * norm;
            }
            let add = (i + r + 1).min(inner - 1);
            let sub = i.saturating_sub(r);
            let (pa, ps) = (src[idx(o, add)], src[idx(o, sub)]);
            for c in 0..4 {
                acc[c] += pa[c] - ps[c];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_matches_javascript_generator() {
        // generator(1924) en JavaScript : 0.4673..., 0.6406...
        let mut r = Rng(1924);
        let a = r.next();
        assert!((a - ((1924u32.wrapping_mul(1_664_525).wrapping_add(1_013_904_223)) as f32 / 4_294_967_296.0)).abs() < 1e-6);
    }

    #[test]
    fn scene_is_deterministic_and_warm_at_the_horizon() {
        let a = render(320, 200, false);
        let b = render(320, 200, false);
        assert_eq!(a.data(), b.data());
        // Haut du ciel sombre et prune, horizon orangé.
        let at = |x: u32, y: u32| {
            let i = ((y * 320 + x) * 4) as usize;
            (a.data()[i], a.data()[i + 1], a.data()[i + 2])
        };
        let (r, g, bl) = at(20, 2);
        assert!(r < 50 && g < 30 && bl < 50, "ciel {r} {g} {bl}");
        let (r, g, _) = at(270, 110);
        assert!(r > 180 && g > 90, "horizon {r} {g}");
    }

    #[test]
    fn frost_preserves_average_light() {
        let src = render(256, 160, false);
        let blurred = frost(&src, 6);
        let mean = |p: &Pixmap| p.data().as_chunks::<4>().0.iter().map(|c| c[0] as f64).sum::<f64>() / (p.width() * p.height()) as f64;
        assert!((mean(&src) - mean(&blurred)).abs() < 6.0);
    }

    #[test]
    fn render_size_follows_sky_mjs() {
        assert_eq!(render_size(1440.0, 900.0, 2.0), (1944, 1215));
        assert_eq!(render_size(2560.0, 1440.0, 1.0), (2250, 1266));
    }
}
