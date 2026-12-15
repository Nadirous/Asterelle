//! Cuisson des textures de la Galaxie, portée de `src/galaxy-layers.mjs` (0.8.3).
//!
//! La 0.8.3 additionnait des points et des voiles en espace linéaire (WebGL, mélange
//! additif) puis convertissait en sRGB. On refait le même calcul sur le CPU, une fois,
//! sur l’exécuteur d’arrière-plan ; le GPU n’étire ensuite qu’une image.

use std::sync::Arc;

use gpui::{Hsla, RenderImage};
use tiny_skia::Pixmap;

/// Couleurs des constellations : palette Spectrum de `atlas.mjs`, puis deux teintes de plus
/// pour que huit familles restent distinctes.
pub const SPECTRUM: [u32; 8] = [0x88d5b9, 0x89a9ff, 0xba94fb, 0xefba89, 0xed91b6, 0xb3dcf9, 0xf5d27a, 0xd6e39a];
/// Voile de fond qui unit les constellations.
pub const VEIL: u32 = 0x8463c4;
/// Orbite des repères.
pub const ORBIT: u32 = 0xc7a6fa;
/// Fond de la galaxie, identique dans les deux thèmes comme en 0.8.3.
pub const SKY: u32 = 0x0b0710;
const NUCLEUS_WHITE: [f32; 3] = [1.0, 0.96, 0.97];

pub fn hex(rgb: u32) -> [f32; 3] {
    let c = |s: u32| srgb_to_linear(((rgb >> s) & 0xff) as f32 / 255.0);
    [c(16), c(8), c(0)]
}

pub fn hsla(rgb: u32) -> Hsla {
    gpui::rgb(rgb).into()
}

pub fn constellation(g: usize) -> u32 {
    SPECTRUM[g % SPECTRUM.len()]
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Lumière accumulée en espace linéaire (prémultipliée).
pub struct Accum {
    pub w: usize,
    pub h: usize,
    rgb: Vec<[f32; 3]>,
}

impl Accum {
    pub fn new(w: usize, h: usize, base: [f32; 3]) -> Self {
        Self { w, h, rgb: vec![base; w * h] }
    }

    #[inline]
    fn add(&mut self, x: usize, y: usize, c: [f32; 3], a: f32) {
        let p = &mut self.rgb[y * self.w + x];
        p[0] += c[0] * a;
        p[1] += c[1] * a;
        p[2] += c[2] * a;
    }

    /// Image opaque : la lumière, convertie en sRGB.
    pub fn opaque(&self) -> Arc<RenderImage> {
        let mut px = Pixmap::new(self.w as u32, self.h as u32).expect("taille valide");
        for (o, p) in px.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&self.rgb) {
            for c in 0..3 {
                o[c] = (linear_to_srgb(p[c]) * 255.0).round() as u8;
            }
            o[3] = 255;
        }
        asterelle_ui::scene::to_render_image(&px)
    }

    /// Image transparente : la lumière devient couverture, pour un calque posé par-dessus.
    pub fn transparent(&self) -> Arc<RenderImage> {
        let mut px = Pixmap::new(self.w as u32, self.h as u32).expect("taille valide");
        for (o, p) in px.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&self.rgb) {
            let s = [linear_to_srgb(p[0]), linear_to_srgb(p[1]), linear_to_srgb(p[2])];
            let a = s[0].max(s[1]).max(s[2]).clamp(0.0, 1.0);
            // Prémultiplié : la couleur vaut s, la couverture a.
            for c in 0..3 {
                o[c] = (s[c].min(a) * 255.0).round() as u8;
            }
            o[3] = (a * 255.0).round() as u8;
        }
        asterelle_ui::scene::to_render_image(&px)
    }
}

// Bruit du voile, repris du shader GLSL.
fn fract(x: f32) -> f32 {
    x - x.floor()
}

fn hash(px: f32, py: f32, salt: f32) -> f32 {
    let (mut x, mut y) = (fract(px * 123.83), fract(py * 75.31));
    let d = x * (x + 19.19 + salt) + y * (y + 19.19 + salt);
    x += d;
    y += d;
    fract(x * y)
}

fn noise(px: f32, py: f32, salt: f32) -> f32 {
    let (ix, iy) = (px.floor(), py.floor());
    let (fx, fy) = (px - ix, py - iy);
    let (wx, wy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(ix, iy, salt);
    let b = hash(ix + 1.0, iy, salt);
    let c = hash(ix, iy + 1.0, salt);
    let d = hash(ix + 1.0, iy + 1.0, salt);
    let top = a + (b - a) * wx;
    let bottom = c + (d - c) * wx;
    top + (bottom - top) * wy
}

fn fbm(mut x: f32, mut y: f32, salt: f32) -> f32 {
    let (mut v, mut a) = (0.0, 0.53);
    for _ in 0..4 {
        v += a * noise(x, y, salt);
        // mat2(1.7,-1.15,1.15,1.7) * p + 5.4 (colonnes GLSL).
        let (nx, ny) = (1.7 * x + 1.15 * y + 5.4, -1.15 * x + 1.7 * y + 5.4);
        x = nx;
        y = ny;
        a *= 0.49;
    }
    v
}

/// Couleur et intensité du voile en un point de son plan, `p` dans [-1, 1]².
fn veil_at(px: f32, py: f32, tint: [f32; 3], salt: f32, alpha: f32) -> ([f32; 3], f32) {
    let twist = fbm(px * 2.7 + 2.6, py * 2.7 + salt, salt);
    let folds = fbm(px * 5.2 + twist * 2.7, py * 5.2 + salt + twist * 1.6, salt);
    let knots = fbm(px * 12.0 + salt, py * 12.0 + folds, salt);
    let d = px * px + py * py;
    let rim = (1.0 - smoothstep(0.06, 1.0, d)) * (folds * 0.69 + knots * 0.31);
    let distance = (py + 0.26 * px + 0.32 * (twist - 0.5)) * 13.0;
    let lane = 1.0 - 0.55 * (-distance * distance).exp();
    let core = (-d * 11.0).exp() * (0.30 + folds * 0.75);
    let color = mix3(tint, [0.78, 0.68, 0.91], core * 0.33);
    (color, (alpha * (rim * lane * 0.71 + core)).max(0.0))
}

/// Ajoute un voile de nébuleuse dans le rectangle donné (pixels de texture).
/// Comme en 0.8.3, le bruit est calculé sur une petite grille (160×96) puis étiré.
pub fn veil(acc: &mut Accum, tint: [f32; 3], rect: [f32; 4], salt: f32, alpha: f32) {
    const GW: usize = 160;
    const GH: usize = 96;
    let mut grid = vec![[0.0f32; 3]; GW * GH];
    for j in 0..GH {
        for i in 0..GW {
            let u = (i as f32 + 0.5) / GW as f32 * 2.0 - 1.0;
            // L’axe v du plan monte ; la texture descend.
            let v = 1.0 - (j as f32 + 0.5) / GH as f32 * 2.0;
            let (c, a) = veil_at(u, v, tint, salt, alpha);
            grid[j * GW + i] = [c[0] * a, c[1] * a, c[2] * a];
        }
    }
    let [x0, y0, w, h] = rect;
    let (xa, ya) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
    let (xb, yb) = (((x0 + w).ceil() as usize).min(acc.w), ((y0 + h).ceil() as usize).min(acc.h));
    for y in ya..yb {
        let gy = ((y as f32 + 0.5 - y0) / h * GH as f32 - 0.5).clamp(0.0, (GH - 1) as f32);
        let (j0, ty) = (gy.floor() as usize, fract(gy));
        let j1 = (j0 + 1).min(GH - 1);
        for x in xa..xb {
            let gx = ((x as f32 + 0.5 - x0) / w * GW as f32 - 0.5).clamp(0.0, (GW - 1) as f32);
            let (i0, tx) = (gx.floor() as usize, fract(gx));
            let i1 = (i0 + 1).min(GW - 1);
            let lerp = |a: [f32; 3], b: [f32; 3], t: f32| mix3(a, b, t);
            let top = lerp(grid[j0 * GW + i0], grid[j0 * GW + i1], tx);
            let bottom = lerp(grid[j1 * GW + i0], grid[j1 * GW + i1], tx);
            acc.add(x, y, lerp(top, bottom, ty), 1.0);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Poussière : halo léger et noyau.
    Dust,
    /// Étoile de note : halo, noyau plus fort et croix de diffraction.
    Note,
}

/// Intensité d’un point à la coordonnée (px, py) de son sprite, dans [-1, 1]².
fn sprite_at(px: f32, py: f32, kind: Kind) -> (f32, f32) {
    let d = px * px + py * py;
    if d > 1.0 {
        return (0.0, 0.0);
    }
    let halo = (-d * 4.2).exp() * (1.0 - smoothstep(0.54, 1.0, d));
    let nucleus = (-d * 37.0).exp();
    let strength = match kind {
        Kind::Dust => halo * 0.25 + nucleus * 0.83,
        Kind::Note => {
            let diffraction = ((-px.abs() * 31.0).exp() + (-py.abs() * 31.0).exp()) * (-d.sqrt() * 5.5).exp();
            halo * 0.27 + nucleus * 1.25 + diffraction * 0.30
        }
    };
    (strength, nucleus)
}

/// Ajoute un point de diamètre `size` pixels, centré en (x, y).
pub fn splat(acc: &mut Accum, x: f32, y: f32, size: f32, hue: [f32; 3], glow: f32, kind: Kind) {
    let r = (size * 0.5).max(0.6);
    let (xa, xb) = ((x - r).floor().max(0.0) as usize, ((x + r).ceil() as usize).min(acc.w));
    let (ya, yb) = ((y - r).floor().max(0.0) as usize, ((y + r).ceil() as usize).min(acc.h));
    if xa >= xb || ya >= yb {
        return;
    }
    // Les très petits points ne couvrent qu’un pixel : on conserve leur énergie.
    let tiny = r < 1.2;
    for py in ya..yb {
        for px in xa..xb {
            let (u, v) = ((px as f32 + 0.5 - x) / r, (py as f32 + 0.5 - y) / r);
            let (s, nucleus) = if tiny { ((1.0 - (u * u + v * v) * 0.5).max(0.0) * 0.6, 0.6) } else { sprite_at(u, v, kind) };
            if s > 0.0 {
                acc.add(px, py, mix3(hue, NUCLEUS_WHITE, nucleus * 0.83), glow * s);
            }
        }
    }
}

/// Sprite d’étoile de note, transparent, peint par le GPU à chaque étoile visible.
pub fn flare(hue: [f32; 3], px: usize) -> Arc<RenderImage> {
    let mut acc = Accum::new(px, px, [0.0; 3]);
    let c = px as f32 / 2.0;
    splat(&mut acc, c, c, px as f32, hue, 1.0, Kind::Note);
    acc.transparent()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_space_round_trips() {
        for v in [0.0, 0.1, 0.5, 0.9, 1.0] {
            assert!((linear_to_srgb(srgb_to_linear(v)) - v).abs() < 1e-4);
        }
    }

    #[test]
    fn veil_is_strong_at_the_core_and_fades_at_the_rim() {
        let (_, core) = veil_at(0.0, 0.0, [0.5; 3], 1.0, 0.39);
        let (_, rim) = veil_at(0.98, 0.0, [0.5; 3], 1.0, 0.39);
        assert!(core > 0.1, "cœur {core}");
        assert!(rim < core * 0.2, "bord {rim}");
    }

    #[test]
    fn note_sprite_has_a_four_point_cross() {
        // Sur l’axe, la croix de diffraction éclaire plus qu’en diagonale à même distance.
        let (axis, _) = sprite_at(0.25, 0.0, Kind::Note);
        let k = 0.25 / 2f32.sqrt();
        let (diag, _) = sprite_at(k, k, Kind::Note);
        assert!(axis > diag * 1.15, "axe {axis}, diagonale {diag}");
        let (dust_axis, _) = sprite_at(0.5, 0.0, Kind::Dust);
        let k = 0.5 / 2f32.sqrt();
        let (dust_diag, _) = sprite_at(k, k, Kind::Dust);
        assert!((dust_axis - dust_diag).abs() < 1e-4);
    }

    #[test]
    fn splats_add_light_and_stay_inside_the_canvas() {
        let mut acc = Accum::new(16, 16, [0.0; 3]);
        splat(&mut acc, 8.0, 8.0, 10.0, [1.0, 0.5, 0.2], 1.0, Kind::Dust);
        splat(&mut acc, -3.0, 20.0, 10.0, [1.0; 3], 1.0, Kind::Dust);
        let centre = acc.rgb[8 * 16 + 8];
        assert!(centre[0] > 0.3);
        assert!(acc.rgb[0][0] == 0.0);
    }
}
