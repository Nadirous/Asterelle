//! Rendu en pixels des toiles, comme le moteur de la 0.8.2 (`Ny`, `Py`) : brosses, gomme réelle,
//! symétrie, copies, maillage, modes de fusion et écrêtage. Les calques sont gardés d’un geste à
//! l’autre, avec quelques étapes pour qu’annuler reste immédiat.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::drawing::{Layer, Scene};

/// Mémoire que les étapes gardées d’un calque peuvent prendre, en octets.
const STEPS_BYTES: usize = 96 << 20;

/// Zone de pixels, bornes de fin exclues.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl Rect {
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    pub fn union(self, o: Self) -> Self {
        match (self.is_empty(), o.is_empty()) {
            (true, _) => o,
            (_, true) => self,
            _ => Self { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) },
        }
    }

    /// Zone d’une image `w` × `h` qui couvre ces bornes réelles.
    fn around(x0: f64, y0: f64, x1: f64, y1: f64, w: usize, h: usize) -> Self {
        let at = |v: f64, max: usize| v.clamp(0., max as f64) as usize;
        Self { x0: at(x0.floor(), w), y0: at(y0.floor(), h), x1: at(x1.ceil(), w), y1: at(y1.ceil(), h) }
    }
}

/// Image RVBA prémultipliée.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

fn byte(v: f32) -> u8 {
    (v + 0.5) as u8
}

impl Raster {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0; 4]; w * h] }
    }

    pub fn full(&self) -> Rect {
        Rect { x0: 0, y0: 0, x1: self.w, y1: self.h }
    }

    /// Tout ce qui est peint passe dans une seule teinte, pour comparer des silhouettes.
    pub fn silhouette(&mut self, color: [u8; 3]) {
        for p in &mut self.px {
            let a = u32::from(p[3]);
            for (c, v) in p.iter_mut().zip(color) {
                *c = ((u32::from(v) * a + 127) / 255) as u8;
            }
        }
    }

    /// Réduit l’image à `max` pixels de côté, en moyennant les pixels couverts.
    pub fn shrink(&self, max: usize) -> Self {
        let big = self.w.max(self.h);
        if big <= max {
            return self.clone();
        }
        let side = |v: usize| (v * max + big / 2).div_euclid(big).max(1);
        let mut out = Self::new(side(self.w), side(self.h));
        for y in 0..out.h {
            let (y0, y1) = (y * self.h / out.h, ((y + 1) * self.h / out.h).max(y * self.h / out.h + 1));
            for x in 0..out.w {
                let (x0, x1) = (x * self.w / out.w, ((x + 1) * self.w / out.w).max(x * self.w / out.w + 1));
                let mut sum = [0u32; 4];
                for row in y0..y1 {
                    for p in &self.px[row * self.w + x0..row * self.w + x1] {
                        for (s, c) in sum.iter_mut().zip(p) {
                            *s += u32::from(*c);
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                out.px[y * out.w + x] = sum.map(|s| ((s + n / 2) / n) as u8);
            }
        }
        out
    }

    fn clear(&mut self, r: Rect) {
        for y in r.y0..r.y1 {
            self.px[y * self.w + r.x0..y * self.w + r.x1].fill([0; 4]);
        }
    }

    /// Couleurs non prémultipliées, comme `getImageData`.
    pub fn straight(&self) -> Vec<u8> {
        let part = |c: u8, a: u8| if a == 0 { 0 } else { ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8 };
        self.px.iter().flat_map(|&[r, g, b, a]| [part(r, a), part(g, a), part(b, a), a]).collect()
    }

    fn from_straight(w: usize, h: usize, data: &[u8]) -> Self {
        let pre = |c: u8, a: u8| byte(f32::from(c) * f32::from(a) / 255.);
        Self { w, h, px: data.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| [pre(r, a), pre(g, a), pre(b, a), a]).collect() }
    }

    /// Morceau de l’image ; ce qui dépasse reste transparent.
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Self {
        let mut out = Self::new(w, h);
        for j in 0..h.min(self.h.saturating_sub(y)) {
            let n = w.min(self.w.saturating_sub(x));
            out.px[j * w..j * w + n].copy_from_slice(&self.px[(y + j) * self.w + x..(y + j) * self.w + x + n]);
        }
        out
    }

    /// PNG transparent qui porte la résolution de la toile (`Zu`, `Xu`).
    pub fn png(&self, dpi: i64) -> Result<Vec<u8>, String> {
        let image = image::RgbaImage::from_raw(self.w as u32, self.h as u32, self.straight()).ok_or("L’export de la toile a échoué.")?;
        let mut out = std::io::Cursor::new(Vec::new());
        image.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        let png = out.into_inner();
        let per_metre = (dpi as f64 / 0.0254).round() as u32;
        let mut chunk = b"pHYs".to_vec();
        chunk.extend(per_metre.to_be_bytes());
        chunk.extend(per_metre.to_be_bytes());
        chunk.push(1);
        let mut crc = flate2::Crc::new();
        crc.update(&chunk);
        // Signature (8) puis IHDR (25) : la résolution vient juste après.
        let (head, rest) = png.split_at(33);
        Ok([head, &9u32.to_be_bytes(), &chunk, &crc.sum().to_be_bytes(), rest].concat())
    }
}

/// Brosse d’un geste « stroke ».
#[derive(Clone, Debug)]
struct Style {
    erase: bool,
    square: bool,
    pattern: Option<bool>,
    color: [f32; 3],
    size: f64,
    opacity: f64,
    lock: bool,
    /// Axe vertical (`false`) ou horizontal (`true`), en pixels.
    mirror: Option<(bool, f64)>,
}

/// Trait posé point après point : le même code sert au geste en cours et au rendu complet.
#[derive(Clone, Debug)]
pub struct Pen {
    style: Style,
    last: Option<[f64; 3]>,
}

fn point(p: &Value) -> [f64; 3] {
    std::array::from_fn(|i| p.get(i).and_then(Value::as_f64).unwrap_or(1.))
}

impl Pen {
    pub fn new(e: &Value, w: usize, h: usize) -> Self {
        let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
        let f = |k: &str| e.get(k).and_then(Value::as_f64).unwrap_or(1.);
        let brush = s("brush");
        let mirror = match s("symmetry") {
            "vertical" => Some((false, 2. * w as f64 * f("axis"))),
            "horizontal" => Some((true, 2. * h as f64 * f("axis"))),
            _ => None,
        };
        let style = Style {
            erase: s("tool") == "erase",
            square: matches!(brush, "pixel" | "dither"),
            pattern: match brush {
                "grain" => Some(false),
                "dither" => Some(true),
                _ => None,
            },
            color: rgb(s("color")).map(|c| c as f32),
            size: f("size"),
            opacity: f("opacity"),
            lock: e.get("alphaLock").and_then(Value::as_bool).unwrap_or(false),
            mirror,
        };
        Self { style, last: None }
    }

    /// Va jusqu’à ce point et rend la zone touchée.
    pub fn to(&mut self, out: &mut Raster, p: [f64; 3]) -> Rect {
        let mut dirty = Rect { x0: 0, y0: 0, x1: 0, y1: 0 };
        if self.style.lock && self.style.erase {
            return dirty;
        }
        let Some(from) = self.last.replace(p) else { return self.dab(out, p) };
        let step = if self.style.square { 1. } else { (self.style.size * 0.16).max(0.7) };
        let n = ((p[0] - from[0]).hypot(p[1] - from[1]) / step).ceil() as usize;
        for i in 1..=n {
            let k = i as f64 / n as f64;
            dirty = dirty.union(self.dab(out, std::array::from_fn(|j| from[j] + (p[j] - from[j]) * k)));
        }
        dirty
    }

    fn dab(&self, out: &mut Raster, [x, y, force]: [f64; 3]) -> Rect {
        let s = &self.style;
        let size = s.size * (0.3 + 0.7 * force);
        let alpha = (s.opacity * (0.4 + 0.6 * force)) as f32;
        let one = self.mark(out, x, y, size, alpha);
        let twin = match s.mirror {
            Some((false, m)) if (m - x - x).abs() >= 0.5 => self.mark(out, m - x, y, size, alpha),
            Some((true, m)) if (m - y - y).abs() >= 0.5 => self.mark(out, x, m - y, size, alpha),
            _ => return one,
        };
        one.union(twin)
    }

    fn mark(&self, out: &mut Raster, x: f64, y: f64, size: f64, alpha: f32) -> Rect {
        let (w, h) = (out.w, out.h);
        if self.style.square {
            let r = (size + 0.5).floor().max(1.);
            let (x0, y0) = (x.floor() - (r / 2.).floor(), y.floor() - (r / 2.).floor());
            let rect = Rect::around(x0, y0, x0 + r, y0 + r, w, h);
            for j in rect.y0..rect.y1 {
                for i in rect.x0..rect.x1 {
                    self.blend(&mut out.px[j * w + i], i, j, alpha);
                }
            }
            return rect;
        }
        let r = size / 2.;
        let rect = Rect::around(x - r - 0.5, y - r - 0.5, x + r + 0.5, y + r + 0.5, w, h);
        let (cx, cy, r) = (x as f32 - 0.5, y as f32 - 0.5, r as f32);
        let (inside, outside) = ((r - 0.5).max(0.).powi(2), (r + 0.5).powi(2));
        for j in rect.y0..rect.y1 {
            let dy = (j as f32 - cy).powi(2);
            for i in rect.x0..rect.x1 {
                let d = dy + (i as f32 - cx).powi(2);
                if d >= outside {
                    continue;
                }
                let cover = if d <= inside { 1. } else { (r + 0.5 - d.sqrt()).min(1.) };
                self.blend(&mut out.px[j * w + i], i, j, alpha * cover);
            }
        }
        rect
    }

    /// Un pixel de brosse : `source-over`, `source-atop` (transparence verrouillée) ou `destination-out`.
    #[inline]
    fn blend(&self, p: &mut [u8; 4], x: usize, y: usize, mut a: f32) {
        let s = &self.style;
        match s.pattern {
            Some(true) if (x + y) % 2 == 1 => return,
            Some(false) => {
                let (x, y) = (x % 8, y % 8);
                let n = (x * 23 + y * 37 + x * y * 3) % 11;
                if n < 2 {
                    return;
                }
                a *= 0.28 + 0.07 * n as f32;
            }
            _ => {}
        }
        let keep = 1. - a;
        if s.erase {
            *p = p.map(|c| byte(f32::from(c) * keep));
            return;
        }
        let add = if s.lock { a * f32::from(p[3]) / 255. } else { a };
        for (c, s) in p.iter_mut().zip(s.color) {
            *c = byte(s * add + f32::from(*c) * keep);
        }
        p[3] = byte(255. * add + f32::from(p[3]) * keep);
    }
}

fn rgb(c: &str) -> [u8; 3] {
    let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

// Sélection, copies et maillage.

type Point = [f64; 2];

pub fn path_of(v: &Value) -> Vec<Point> {
    v.as_array().map(|a| a.iter().map(|p| std::array::from_fn(|i| p.get(i).and_then(Value::as_f64).unwrap_or(0.))).collect()).unwrap_or_default()
}

/// `Kp` : cadre entier d’un contour (x, y, largeur, hauteur).
pub fn frame(path: &[Point]) -> Option<[usize; 4]> {
    path.first()?;
    let low = |k: usize| path.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min).floor();
    let high = |k: usize| path.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max).ceil();
    let (x, y) = (low(0), low(1));
    Some([x, y, high(0) - x, high(1) - y].map(|v| v.max(0.) as usize))
}

/// Part de chaque pixel du cadre couverte par le contour (règle non nulle).
fn coverage(path: &[Point], [x, y, w, h]: [usize; 4]) -> Vec<f32> {
    const ROWS: usize = 8;
    let mut out = vec![0f32; w * h];
    let mut hits: Vec<(f64, i32)> = Vec::new();
    for sub in 0..h * ROWS {
        let level = y as f64 + (sub as f64 + 0.5) / ROWS as f64;
        hits.clear();
        for (i, a) in path.iter().enumerate() {
            let b = path[(i + 1) % path.len()];
            if (a[1] <= level) != (b[1] <= level) {
                hits.push((a[0] + (b[0] - a[0]) * (level - a[1]) / (b[1] - a[1]), if a[1] < b[1] { 1 } else { -1 }));
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let line = &mut out[sub / ROWS * w..(sub / ROWS + 1) * w];
        let mut turn = 0;
        for pair in hits.windows(2) {
            turn += pair[0].1;
            if turn == 0 {
                continue;
            }
            let (from, to) = (pair[0].0 - x as f64, pair[1].0 - x as f64);
            for (i, cell) in line.iter_mut().enumerate().take(to.ceil().max(0.) as usize).skip(from.floor().max(0.) as usize) {
                *cell += ((to.min(i as f64 + 1.) - from.max(i as f64)).max(0.) / ROWS as f64) as f32;
            }
        }
    }
    out
}

/// Ce que le contour contient, détouré, dans son cadre.
fn cut(src: &Raster, path: &[Point], at: [usize; 4]) -> (Raster, Vec<f32>) {
    let [x, y, w, h] = at;
    let cover = coverage(path, at);
    let mut out = src.crop(x, y, w, h);
    for (p, c) in out.px.iter_mut().zip(&cover) {
        *p = p.map(|v| byte(f32::from(v) * c.min(1.)));
    }
    (out, cover)
}

/// `Zp` : copie en miroir de la sélection, en geste « bitmap » (`horizontal` retourne la gauche et la droite).
pub fn mirror(layer: &Raster, path: &[Point], horizontal: bool, id: &str) -> Option<Value> {
    let at = frame(path).filter(|a| a[2] > 0 && a[3] > 0)?;
    let [x, y, w, h] = at;
    let piece = cut(layer, path, at).0;
    let mut out = Raster::new(w, h);
    for j in 0..h {
        for i in 0..w {
            out.px[j * w + i] = if horizontal { piece.px[j * w + w - 1 - i] } else { piece.px[(h - 1 - j) * w + i] };
        }
    }
    let mut zip = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(6));
    zip.write_all(&out.straight()).ok()?;
    let data = base64::engine::general_purpose::STANDARD.encode(zip.finish().ok()?);
    Some(json!({ "type": "bitmap", "id": id, "x": x, "y": y, "w": w, "h": h, "data": data }))
}

/// `Qp` : image collée ; des données abîmées ne dessinent rien.
fn paste(out: &mut Raster, e: &Value) {
    let n = |k: &str| e.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
    let (x, y, w, h) = (n("x"), n("y"), n("w"), n("h"));
    if w == 0 || h == 0 || x + w > out.w || y + h > out.h {
        return;
    }
    let Ok(zip) = base64::engine::general_purpose::STANDARD.decode(e.get("data").and_then(Value::as_str).unwrap_or("")) else { return };
    let mut data = Vec::new();
    // Un octet de plus que prévu suffit à refuser une image trop longue.
    if flate2::read::DeflateDecoder::new(&zip[..]).take((w * h * 4) as u64 + 1).read_to_end(&mut data).is_err() || data.len() != w * h * 4 {
        return;
    }
    let piece = Raster::from_straight(w, h, &data);
    for j in 0..h {
        for i in 0..w {
            over(&mut out.px[(y + j) * out.w + x + i], piece.px[j * w + i]);
        }
    }
}

#[inline]
fn over(d: &mut [u8; 4], s: [u8; 4]) {
    match s[3] {
        0 => {}
        255 => *d = s,
        a => {
            let keep = 255 - u32::from(a);
            for (d, s) in d.iter_mut().zip(s) {
                *d = (u32::from(s) + (u32::from(*d) * keep + 127) / 255).min(255) as u8;
            }
        }
    }
}

/// `$p` : neuf points du maillage, le centre déplacé.
pub fn mesh([x, y, w, h]: [f64; 4], cx: f64, cy: f64) -> [Point; 9] {
    std::array::from_fn(|i| if i == 4 { [x + w * cx, y + h * cy] } else { [x + (i % 3) as f64 * w / 2., y + (i / 3) as f64 * h / 2.] })
}

/// `tm` : étire la sélection autour du centre déplacé. Chaque pixel est cherché dans l’image
/// d’origine, sans les fines coutures que laissent huit triangles peints un à un.
fn warp(out: &mut Raster, e: &Value) {
    let path = path_of(&e["path"]);
    let Some(at @ [x, y, w, h]) = frame(&path).filter(|a| a[2] > 0 && a[3] > 0) else { return };
    let (piece, cover) = cut(out, &path, at);
    let size = [0., 0., w as f64, h as f64];
    let f = |k: &str| e.get(k).and_then(Value::as_f64).unwrap_or(0.5);
    let (from, to) = (mesh(size, 0.5, 0.5), mesh(size, f("x"), f("y")));
    let mut sides = Vec::new();
    for t in [0, 1, 3, 4] {
        for tri in [[t, t + 1, t + 4], [t, t + 4, t + 3]] {
            let [a, b, c] = tri.map(|i| to[i]);
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            let area = u[0] * v[1] - u[1] * v[0];
            if area.abs() > 1e-9 {
                sides.push((a, u, v, area, tri.map(|i| from[i])));
            }
        }
    }
    let texel = |i: i64, j: i64| if i < 0 || j < 0 || i >= w as i64 || j >= h as i64 { [0; 4] } else { piece.px[j as usize * w + i as usize] };
    for j in 0..h {
        for i in 0..w {
            let c = cover[j * w + i].min(1.);
            if c <= 0. || x + i >= out.w || y + j >= out.h {
                continue;
            }
            let p = [i as f64 + 0.5, j as f64 + 0.5];
            let inside = sides.iter().find_map(|(a, u, v, area, src)| {
                let d = [p[0] - a[0], p[1] - a[1]];
                let (s, t) = ((d[0] * v[1] - d[1] * v[0]) / area, (u[0] * d[1] - u[1] * d[0]) / area);
                (s >= -1e-6 && t >= -1e-6 && s + t <= 1. + 1e-6)
                    .then(|| -> Point { std::array::from_fn(|k| src[0][k] + (src[1][k] - src[0][k]) * s + (src[2][k] - src[0][k]) * t) })
            });
            let color = inside.map_or([0.; 4], |q| {
                let (fx, fy) = (q[0] - 0.5, q[1] - 0.5);
                let (ix, iy) = (fx.floor(), fy.floor());
                let (kx, ky) = ((fx - ix) as f32, (fy - iy) as f32);
                let (ix, iy) = (ix as i64, iy as i64);
                let near = [(0, 0, (1. - kx) * (1. - ky)), (1, 0, kx * (1. - ky)), (0, 1, (1. - kx) * ky), (1, 1, kx * ky)];
                let mut sum = [0f32; 4];
                for (dx, dy, k) in near {
                    for (s, v) in sum.iter_mut().zip(texel(ix + dx, iy + dy)) {
                        *s += f32::from(v) * k;
                    }
                }
                sum
            });
            let d = &mut out.px[(y + j) * out.w + x + i];
            // Le bord du contour garde sa part du dessin d’origine.
            for (d, s) in d.iter_mut().zip(color) {
                *d = byte((s * c + f32::from(*d) * (1. - c)).min(255.));
            }
        }
    }
}

fn apply(out: &mut Raster, e: &Value) {
    match e.get("type").and_then(Value::as_str) {
        Some("warp") => warp(out, e),
        Some("bitmap") => paste(out, e),
        _ => {
            let mut pen = Pen::new(e, out.w, out.h);
            for p in e.get("points").and_then(Value::as_array).into_iter().flatten() {
                pen.to(out, point(p));
            }
        }
    }
}

// Calques.

/// Étapes gardées d’un calque : nombre de gestes et image, dans l’ordre ; la dernière est à jour.
#[derive(Default)]
struct Kept {
    strokes: Vec<Arc<Value>>,
    steps: Vec<(usize, Raster)>,
}

/// Calques d’une toile, gardés d’un rendu à l’autre.
#[derive(Default)]
pub struct Rasters {
    size: (usize, usize),
    layers: HashMap<String, Kept>,
}

impl Rasters {
    /// Met les calques à jour ; ceux qui ont disparu sont oubliés.
    pub fn update(&mut self, scene: &Scene) {
        let size = (scene.width as usize, scene.height as usize);
        if self.size != size {
            *self = Self { size, layers: HashMap::new() };
        }
        self.layers.retain(|id, _| scene.layers.iter().any(|l| l.id == *id));
        for l in &scene.layers {
            self.refresh(l);
        }
    }

    fn refresh(&mut self, l: &Layer) {
        let (w, h) = self.size;
        let kept = self.layers.entry(l.id.clone()).or_default();
        let same = kept.strokes.iter().zip(&l.strokes).take_while(|(a, b)| Arc::ptr_eq(a, b) || a == b).count();
        let total = l.strokes.len();
        kept.steps.retain(|s| s.0 <= same);
        if kept.steps.last().is_none_or(|s| s.0 != total) {
            let (mut n, mut image) = kept.steps.last().cloned().unwrap_or_else(|| (0, Raster::new(w, h)));
            for e in &l.strokes[n..] {
                if n + 8 == total && kept.steps.last().is_none_or(|s| s.0 != n) {
                    kept.steps.push((n, image.clone()));
                }
                apply(&mut image, e);
                n += 1;
            }
            kept.steps.push((total, image));
            let most = (STEPS_BYTES / (w * h * 4).max(1)).clamp(2, 8);
            while kept.steps.len() > most {
                // La plus proche de sa voisine part la première ; les deux dernières restent.
                let gap = |i: usize| kept.steps[i].0 - if i == 0 { 0 } else { kept.steps[i - 1].0 };
                let drop = (0..kept.steps.len() - 2).min_by_key(|&i| gap(i)).unwrap_or(0);
                kept.steps.remove(drop);
            }
        }
        kept.strokes.clone_from(&l.strokes);
    }

    pub fn layer(&self, id: &str) -> Option<&Raster> {
        self.layers.get(id)?.steps.last().map(|s| &s.1)
    }

    /// `compose` : calques visibles fondus dans `out`, sur `zone` seulement. `draft` remplace un
    /// calque par sa version en cours de dessin ; `group` ne garde qu’un groupe, même caché.
    pub fn compose(&self, scene: &Scene, draft: Option<(&str, &Raster)>, group: Option<&str>, zone: Rect, out: &mut Raster) {
        out.clear(zone);
        let shown = |l: &Layer| match group {
            Some(g) => l.group == g,
            None => scene.group_visible(&l.group),
        };
        for (at, l) in scene.layers.iter().enumerate() {
            if !l.visible || l.opacity == 0. || !shown(l) {
                continue;
            }
            let image = match draft {
                Some((id, d)) if id == l.id => Some(d),
                _ => self.layer(&l.id),
            };
            let Some(image) = image else { continue };
            let mask = if l.clip.is_empty() {
                None
            } else {
                let base = scene.layers[..at].iter().find(|b| b.id == l.clip);
                let Some(base) = base.filter(|b| b.visible && b.opacity > 0. && scene.group_visible(&b.group)) else { continue };
                self.layer(&base.id).map(|r| (r, base.opacity as f32))
            };
            let (alpha, plain) = (l.opacity as f32, l.blend == "source-over");
            for y in zone.y0..zone.y1 {
                for i in y * out.w + zone.x0..y * out.w + zone.x1 {
                    let s = image.px[i];
                    if s[3] == 0 {
                        continue;
                    }
                    let k = alpha * mask.map_or(1., |(m, o)| f32::from(m.px[i][3]) / 255. * o);
                    if plain && k == 1. {
                        over(&mut out.px[i], s);
                    } else {
                        mix(&mut out.px[i], s, k, &l.blend);
                    }
                }
            }
        }
    }
}

/// Fusion du W3C sur couleurs prémultipliées, `k` étant l’opacité du calque.
fn mix(d: &mut [u8; 4], s: [u8; 4], k: f32, blend: &str) {
    let s = s.map(|v| f32::from(v) / 255. * k);
    let b = d.map(|v| f32::from(v) / 255.);
    let (sa, ba) = (s[3], b[3]);
    if sa <= 0. {
        return;
    }
    let mode = |s: f32, b: f32| match blend {
        "multiply" => s * b,
        "screen" => s + b - s * b,
        "overlay" if b <= 0.5 => 2. * s * b,
        "overlay" => 1. - 2. * (1. - s) * (1. - b),
        "darken" => s.min(b),
        "lighten" => s.max(b),
        _ => s,
    };
    for i in 0..3 {
        let both = if ba > 0. { sa * ba * mode((s[i] / sa).min(1.), (b[i] / ba).min(1.)) } else { 0. };
        d[i] = byte((s[i] * (1. - ba) + b[i] * (1. - sa) + both).min(1.) * 255.);
    }
    d[3] = byte((sa + ba - sa * ba).min(1.) * 255.);
}

// Vue à l’écran.

/// Toile montrée dans une image de `w` × `h` pixels d’écran, tournée autour de son centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub w: usize,
    pub h: usize,
    pub doc: (f64, f64),
    /// Pixels d’écran par pixel de toile.
    pub scale: f64,
    /// Rotation en degrés.
    pub angle: f64,
    pub grey: bool,
    /// Pixels nets quand la vue agrandit.
    pub sharp: bool,
    /// Côté d’un carreau du fond, en pixels d’écran.
    pub tile: f64,
    pub paper: [[u8; 3]; 2],
}

impl View {
    /// Réduction qui garde la toile tournée dans son cadre (`viewScale`).
    pub fn fit(w: f64, h: f64, angle: f64) -> f64 {
        let (s, c) = angle.to_radians().sin_cos();
        let (s, c) = (s.abs(), c.abs());
        (w / (w * c + h * s)).min(h / (w * s + h * c)).min(1.)
    }

    pub fn to_doc(&self, x: f64, y: f64) -> Point {
        let (s, c) = self.angle.to_radians().sin_cos();
        let (x, y) = (x - self.w as f64 / 2., y - self.h as f64 / 2.);
        [self.doc.0 / 2. + (x * c + y * s) / self.scale, self.doc.1 / 2. + (-x * s + y * c) / self.scale]
    }

    pub fn to_screen(&self, x: f64, y: f64) -> Point {
        let (s, c) = self.angle.to_radians().sin_cos();
        let (x, y) = ((x - self.doc.0 / 2.) * self.scale, (y - self.doc.1 / 2.) * self.scale);
        [self.w as f64 / 2. + x * c - y * s, self.h as f64 / 2. + x * s + y * c]
    }

    /// Repeint en BVRA (couleurs non prémultipliées) la part de l’écran que touche `zone`.
    pub fn paint(&self, src: &Raster, zone: Rect, out: &mut [u8]) {
        let corners = [(zone.x0, zone.y0), (zone.x1, zone.y0), (zone.x0, zone.y1), (zone.x1, zone.y1)].map(|(x, y)| self.to_screen(x as f64, y as f64));
        let (low, high) = corners.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
        let part = Rect::around(low[0] - 2., low[1] - 2., high[0] + 2., high[1] + 2., self.w, self.h);
        // Une vue réduite fait la moyenne des pixels de toile couverts, une vue tournée adoucit ses bords.
        let turned = self.angle != 0.;
        let n = ((1. / self.scale).ceil() as usize).clamp(if turned && !self.sharp { 2 } else { 1 }, 4);
        let origin = self.to_doc(0., 0.);
        let (s, c) = self.angle.to_radians().sin_cos();
        let (right, down) = ([c / self.scale, -s / self.scale], [s / self.scale, c / self.scale]);
        let smooth = self.scale > 1. && !self.sharp;
        let row = |y: usize, line: &mut [u8]| {
            for x in part.x0..part.x1 {
                let mut sum = [0f32; 4];
                let mut seen = 0f32;
                let mut paper = [0f32; 3];
                for sub in 0..n * n {
                    let (fx, fy) = (x as f64 + ((sub % n) as f64 + 0.5) / n as f64, y as f64 + ((sub / n) as f64 + 0.5) / n as f64);
                    let (u, v) = (origin[0] + right[0] * fx + down[0] * fy, origin[1] + right[1] * fx + down[1] * fy);
                    if u < 0. || v < 0. || u >= self.doc.0 || v >= self.doc.1 {
                        continue;
                    }
                    seen += 1.;
                    let odd = ((u * self.scale / self.tile) as usize + (v * self.scale / self.tile) as usize) % 2;
                    for (p, c) in paper.iter_mut().zip(self.paper[odd]) {
                        *p += f32::from(c);
                    }
                    if smooth {
                        let (a, b) = (u - 0.5, v - 0.5);
                        let (kx, ky) = ((a - a.floor()) as f32, (b - b.floor()) as f32);
                        let clamp = |v: f64, max: usize| v.clamp(0., max as f64 - 1.) as usize;
                        let (x0, x1, y0, y1) = (clamp(a.floor(), src.w), clamp(a.floor() + 1., src.w), clamp(b.floor(), src.h), clamp(b.floor() + 1., src.h));
                        for (i, j, k) in [(x0, y0, (1. - kx) * (1. - ky)), (x1, y0, kx * (1. - ky)), (x0, y1, (1. - kx) * ky), (x1, y1, kx * ky)] {
                            for (s, c) in sum.iter_mut().zip(src.px[j * src.w + i]) {
                                *s += f32::from(c) * k;
                            }
                        }
                    } else {
                        for (s, c) in sum.iter_mut().zip(src.px[v as usize * src.w + u as usize]) {
                            *s += f32::from(c);
                        }
                    }
                }
                let cell = &mut line[x * 4..x * 4 + 4];
                if seen == 0. {
                    cell.fill(0);
                    continue;
                }
                let keep = 1. - sum[3] / seen / 255.;
                let mut color: [f32; 3] = std::array::from_fn(|i| sum[i] / seen + paper[i] / seen * keep);
                if self.grey {
                    color = [color[0] * 0.2126 + color[1] * 0.7152 + color[2] * 0.0722; 3];
                }
                cell.copy_from_slice(&[byte(color[2].min(255.)), byte(color[1].min(255.)), byte(color[0].min(255.)), byte(255. * seen / (n * n) as f32)]);
            }
        };
        if part.is_empty() {
            return;
        }
        let rows = &mut out[part.y0 * self.w * 4..part.y1 * self.w * 4];
        // Une toile entière se partage entre quelques fils ; un trait reste sur le fil de l’écran.
        let count = part.y1 - part.y0;
        let fils = if count * (part.x1 - part.x0) * n * n < 200_000 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) };
        let step = count.div_ceil(fils);
        let paint = |k: usize, block: &mut [u8]| {
            for (i, line) in block.chunks_mut(self.w * 4).enumerate() {
                row(part.y0 + k * step + i, line);
            }
        };
        if fils == 1 {
            return paint(0, rows);
        }
        std::thread::scope(|scope| {
            for (k, block) in rows.chunks_mut(step * self.w * 4).enumerate() {
                let paint = &paint;
                scope.spawn(move || paint(k, block));
            }
        });
    }
}

// Couleurs.

fn hex(c: [f64; 3]) -> String {
    let [r, g, b] = c.map(|v| (v + 0.5).floor().clamp(0., 255.) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum()
}

fn wide(c: &str) -> [f64; 3] {
    rgb(c).map(f64::from)
}

/// `By` : cinq couleurs dominantes et distinctes d’une image RVBA.
pub fn sample(pixels: &[u8]) -> Vec<String> {
    let mut place: HashMap<[u8; 3], usize> = HashMap::new();
    let mut bins: Vec<([f64; 3], f64)> = Vec::new();
    for &[r, g, b, a] in pixels.as_chunks::<4>().0 {
        if a < 100 {
            continue;
        }
        let i = *place.entry([r >> 4, g >> 4, b >> 4]).or_insert_with(|| {
            bins.push(([0.; 3], 0.));
            bins.len() - 1
        });
        for (s, c) in bins[i].0.iter_mut().zip([r, g, b]) {
            *s += f64::from(c);
        }
        bins[i].1 += 1.;
    }
    bins.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out: Vec<[f64; 3]> = Vec::new();
    for (sum, n) in bins {
        let c = sum.map(|s| s / n);
        if out.iter().all(|o| apart(c, *o) > 1296.) {
            out.push(c);
            if out.len() == 5 {
                break;
            }
        }
    }
    out.into_iter().map(hex).collect()
}

pub const HARMONIES: [(&str, &str); 3] = [("neighbors", "Couleurs voisines"), ("opposite", "Couleur complémentaire"), ("triad", "Trois teintes")];

/// `Vy` : teinte en degrés, saturation et clarté de 0 à 1.
pub fn hsl(color: &str) -> [f64; 3] {
    let [r, g, b] = wide(color).map(|v| v / 255.);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let (span, light) = (high - low, f64::midpoint(high, low));
    if span == 0. {
        return [0., 0., light];
    }
    let h = if high == r {
        (g - b) / span
    } else if high == g {
        (b - r) / span + 2.
    } else {
        (r - g) / span + 4.
    };
    [(h * 60.).rem_euclid(360.), span / (1. - (2. * light - 1.).abs()), light]
}

/// `Hy` : couleur écrite « #rrggbb ».
pub fn from_hsl([h, s, l]: [f64; 3]) -> String {
    let h = h.rem_euclid(360.);
    let full = (1. - (2. * l - 1.).abs()) * s;
    let half = full * (1. - ((h / 60.) % 2. - 1.).abs());
    let base = match (h / 60.) as usize {
        0 => [full, half, 0.],
        1 => [half, full, 0.],
        2 => [0., full, half],
        3 => [0., half, full],
        4 => [half, 0., full],
        _ => [full, 0., half],
    };
    hex(base.map(|v| (v + l - full / 2.) * 255.))
}

/// `Uy` : cinq couleurs accordées à celle de départ.
pub fn harmony(color: &str, kind: &str) -> Vec<String> {
    let [hue, depth, light] = hsl(color);
    let turns: [(f64, f64); 5] = match kind {
        "opposite" => [(-18., 0.18), (0., 0.), (158., -0.05), (180., 0.09), (205., 0.21)],
        "triad" => [(0., 0.), (120., -0.08), (120., 0.17), (240., -0.08), (240., 0.15)],
        _ => [(-52., 0.12), (-25., -0.11), (0., 0.), (24., 0.1), (47., 0.18)],
    };
    turns.into_iter().map(|(turn, lift)| from_hsl([hue + turn, depth.clamp(0.24, 0.96), (light + lift).clamp(0.12, 0.88)])).collect()
}

/// `Wy` : mélange de deux pigments, par absorption de la lumière.
pub fn pigment(a: &str, b: &str, dose: f64) -> String {
    let dose = dose.clamp(0., 1.);
    let absorb = |c: f64| {
        let c = c / 255.;
        -(if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }).max(0.003).ln()
    };
    let (a, b) = (wide(a).map(absorb), wide(b).map(absorb));
    hex(std::array::from_fn(|i| {
        let v = (-(a[i] * (1. - dose) + b[i] * dose)).exp();
        255. * if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }
    }))
}

/// `Gy` : rang de la couleur de la palette la plus proche.
pub fn nearest(color: &str, palette: &[String]) -> usize {
    let c = wide(color);
    let mut best = (0, f64::INFINITY);
    for (i, p) in palette.iter().enumerate() {
        let d = apart(c, wide(p));
        if d < best.1 {
            best = (i, d);
        }
    }
    best.0
}

/// `Ky` : nuancier Adobe (`.ase`).
pub fn swatches(name: &str, colors: &[String]) -> Vec<u8> {
    let mut out = b"ASEF\0\x01\0\0".to_vec();
    out.extend((colors.len() as u32).to_be_bytes());
    let short = String::from_utf16_lossy(&name.encode_utf16().take(80).collect::<Vec<_>>());
    for (i, c) in colors.iter().enumerate() {
        let label: Vec<u16> = format!("{short} {} {c}", i + 1).encode_utf16().chain([0]).collect();
        out.extend([0, 1]);
        out.extend((2 + label.len() as u32 * 2 + 18).to_be_bytes());
        out.extend((label.len() as u16).to_be_bytes());
        out.extend(label.iter().flat_map(|u| u.to_be_bytes()));
        out.extend(b"RGB ");
        out.extend(wide(c).iter().flat_map(|v| ((v / 255.) as f32).to_be_bytes()));
        out.extend([0, 2]);
    }
    out
}

/// `xm` : point stabilisé, entre le dernier posé et le pointeur.
pub fn steady(last: [f64; 3], p: [f64; 3], strength: f64) -> [f64; 3] {
    if strength == 0. {
        return p;
    }
    let k = 1. - strength.clamp(0., 95.) / 100.;
    let at = |i: usize| ((last[i] + (p[i] - last[i]) * k) * 100. + 0.5).floor() / 100.;
    [at(0), at(1), p[2]]
}
