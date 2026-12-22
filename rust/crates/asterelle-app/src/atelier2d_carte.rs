//! Dessin d’un niveau 2D (`jl`, `ml`, `Ml`, `Nl`, `ll` de la 0.8.2) : cases de 20 unités, mises à
//! l’échelle, peintes en rectangles et en polygones dans un seul canevas.

use std::collections::HashMap;
use std::sync::Arc;

use asterelle_studios::levels::{Facing, Layer, Level, Play, tile_of};
use asterelle_studios::mechanics::{Clip, Particle, Pose, Transition, color_value};
use gpui::{Bounds, Corners, PathBuilder, Pixels, Point, RenderImage, Rgba, Window, fill, point, px, rgb, rgba, size};

/// Côté d’une case dans le dessin d’origine.
pub(crate) const TILE: f32 = 20.;

/// Images d’une feuille de sprites, déjà découpées, par couleur de variante (0 : sans teinte).
#[derive(Default)]
pub(crate) struct Art {
    source: String,
    frames: HashMap<u32, Vec<Arc<RenderImage>>>,
}

impl Art {
    /// Prépare les images des personnages du niveau ; rien n’est refait tant que la feuille ne change pas.
    pub fn prepare(&mut self, level: &Level) {
        let Some(sheet) = level.mechanics.sprites.as_ref().and_then(|s| s.sheet.as_ref()) else {
            *self = Self::default();
            return;
        };
        let key = format!("{}×{}:{}", sheet.cell_width, sheet.cell_height, sheet.data);
        if self.source != key {
            *self = Self { source: key, frames: HashMap::new() };
        }
        let tints = level.mechanics.people.iter().flat_map(|p| &p.variants).map(|v| tint(&v.color));
        let missing: Vec<u32> = std::iter::once(0).chain(tints).filter(|c| !self.frames.contains_key(c)).collect();
        if missing.is_empty() {
            return;
        }
        let Some(img) = sheet.png().and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8()) else { return };
        for color in missing {
            let cut = (0..sheet.count() as u32).map(|i| {
                let (x, y) = (i % sheet.cols() * sheet.cell_width, i / sheet.cols() * sheet.cell_height);
                frame(&img, x, y, sheet.cell_width, sheet.cell_height, color)
            });
            let cut = cut.collect();
            self.frames.insert(color, cut);
        }
    }

    pub fn frame(&self, color: u32, index: usize) -> Option<Arc<RenderImage>> {
        self.frames.get(&color)?.get(index).cloned()
    }
}

/// Une teinte n’est jamais 0, réservé à l’image d’origine.
fn tint(hex: &str) -> u32 {
    color_value(hex) | 0x0100_0000
}

/// Découpe une image, l’agrandit sans flou et la teinte à 52 % si besoin (BGRA, comme GPUI l’attend).
fn frame(sheet: &image::RgbaImage, x: u32, y: u32, w: u32, h: u32, color: u32) -> Arc<RenderImage> {
    let zoom = (96 / w.max(h)).max(1);
    let small = image::imageops::crop_imm(sheet, x, y, w, h).to_image();
    let mut big = image::imageops::resize(&small, w * zoom, h * zoom, image::imageops::FilterType::Nearest);
    let ink = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
    for p in big.pixels_mut() {
        if color != 0 {
            for (c, i) in p.0.iter_mut().zip(ink) {
                *c = (f32::from(*c) * 0.48 + f32::from(i) * 0.52).round() as u8;
            }
        }
        p.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(big)]))
}

/// Ce qu’il faut montrer autour du niveau.
pub(crate) struct View<'a> {
    pub level: &'a Level,
    pub play: Option<&'a Play>,
    pub art: &'a Art,
    /// Case choisie, hors essai.
    pub cursor: Option<usize>,
    /// Cases marquées en attente du deuxième coin.
    pub marks: Vec<usize>,
    pub collisions: bool,
    /// Cadre affiché : colonne, ligne, largeur, hauteur.
    pub window: (usize, usize, usize, usize),
    pub still: bool,
}

struct Brush<'a> {
    window: &'a mut Window,
    origin: Point<Pixels>,
    scale: f32,
}

impl Brush<'_> {
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        point(self.origin.x + px(x * self.scale), self.origin.y + px(y * self.scale))
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: impl Into<gpui::Hsla>) {
        let b = Bounds::new(self.at(x, y), size(px(w * self.scale), px(h * self.scale)));
        self.window.paint_quad(fill(b, color.into()));
    }

    fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, line: f32, color: Rgba) {
        self.rect(x, y, w, line, color);
        self.rect(x, y + h - line, w, line, color);
        self.rect(x, y + line, line, h - 2. * line, color);
        self.rect(x + w - line, y + line, line, h - 2. * line, color);
    }

    fn shape(&mut self, points: &[(f32, f32)], color: Rgba) {
        let mut p = PathBuilder::fill();
        for (i, (x, y)) in points.iter().enumerate() {
            let at = self.at(*x, *y);
            if i == 0 { p.move_to(at) } else { p.line_to(at) }
        }
        p.close();
        if let Ok(path) = p.build() {
            self.window.paint_path(path, color);
        }
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, color: Rgba) {
        let mut p = PathBuilder::stroke(px(width * self.scale));
        p.move_to(self.at(a.0, a.1));
        p.line_to(self.at(b.0, b.1));
        if let Ok(path) = p.build() {
            self.window.paint_path(path, color);
        }
    }
}

/// Peint le niveau dans `bounds`.
pub(crate) fn paint(view: &View, bounds: Bounds<Pixels>, window: &mut Window) {
    let (x0, y0, w, h) = view.window;
    let scale = f32::from(bounds.size.width) / (w as f32 * TILE);
    let origin = point(bounds.origin.x - px(x0 as f32 * TILE * scale), bounds.origin.y - px(y0 as f32 * TILE * scale));
    let b = &mut Brush { window, origin, scale };
    let (level, play) = (view.level, view.play);
    for y in y0..(y0 + h).min(level.height) {
        for x in x0..(x0 + w).min(level.width) {
            cell(b, view, y * level.width + x, x as f32 * TILE, y as f32 * TILE);
        }
    }
    if play.is_none() {
        for z in level.mechanics.logic.iter().flat_map(|l| &l.zones) {
            let (x, y) = (z.min[0] as f32 * TILE, z.min[1] as f32 * TILE);
            let (w, h) = ((z.max[0] - z.min[0] + 1) as f32 * TILE, (z.max[1] - z.min[1] + 1) as f32 * TILE);
            b.rect(x, y, w, h, rgba(0xab8c_ff2a));
            b.frame(x, y, w, h, 1., rgb(0xe2bbff));
        }
    }
    let now = play.map_or(0, |p| p.elapsed);
    for p in level.mechanics.platforms.iter().flatten() {
        if play.is_none() {
            let ((ax, ay), (bx, by)) = (level.xy(p.route.start), level.xy(p.route.end));
            let (dx, dy) = ((bx - ax) as f32, (by - ay) as f32);
            let steps = (dx.abs() + dy.abs()) * TILE / 6.;
            let at = |s: f32| (ax as f32 * TILE + 10. + dx * TILE * s / steps, ay as f32 * TILE + 10. + dy * TILE * s / steps);
            for i in 0..steps as usize {
                b.line(at(i as f32), at(i as f32 + 0.5), 1., rgb(0xffdc96));
            }
        }
        let (x, y, _) = p.route.at(level, now);
        let (x, y) = (x as f32 * TILE, y as f32 * TILE);
        b.rect(x + 1., y + 9., 18., 8., rgb(0x484674));
        b.rect(x + 1., y + 6., 18., 8., rgb(0xffd992));
        b.frame(x + 3.5, y + 7.5, 13., 5., 1., rgb(0x7b4a57));
    }
    for m in &view.marks {
        let (x, y) = level.xy(*m);
        b.frame(x as f32 * TILE + 3., y as f32 * TILE + 3., 14., 14., 2., rgb(0xe2bbff));
    }
    if let Some(c) = view.cursor.filter(|_| play.is_none()) {
        let (x, y) = level.xy(c);
        b.frame(x as f32 * TILE + 1., y as f32 * TILE + 1., 18., 18., 2., rgb(0xfff0bb));
    }
    let people = level.mechanics.people.as_ref();
    for a in people.iter().flat_map(|p| &p.actors) {
        let (x, y, _) = a.route.at(level, now);
        let (x, y) = (x as f32 * TILE, y as f32 * TILE);
        let variant = people.and_then(|p| p.variant(&a.variant));
        let sprites = level.mechanics.sprites.as_ref();
        let clip = sprites.and_then(|s| s.state(Pose::Walk).filter(|_| a.route.start != a.route.end).or_else(|| s.state(Pose::Idle)));
        if !sprite(b, view, clip, x, y, now, variant.map(|v| (v.color.as_str(), v.speed))) {
            person(b, x, y, variant.map_or(0x8cd9aa, |v| color_value(&v.color)), Facing::Down);
        }
        if play.is_some_and(|p| p.near.contains(&a.id)) {
            b.rect(x + 9., y - 2., 2., 4., rgb(0xfff0bb));
            b.rect(x + 9., y + 3., 2., 1., rgb(0xfff0bb));
        }
    }
    let Some(play) = play else { return };
    particles(b, level, play);
    let raft = level.mechanics.platforms.iter().flatten().find(|p| Some(&p.id) == play.riding.as_ref());
    let (x, y) = match raft {
        Some(p) => {
            let (x, y, _) = p.route.at(level, play.elapsed);
            (x as f32 * TILE, y as f32 * TILE)
        }
        None => {
            let (x, y) = level.xy(play.index);
            (x as f32 * TILE, y as f32 * TILE)
        }
    };
    let lift = play.lift(level) as f32;
    if lift > 0. {
        let ring: Vec<(f32, f32)> = (0..16).map(|i| (i as f32 / 16. * std::f32::consts::TAU).sin_cos()).map(|(s, c)| (x + 10. + c * 6., y + 17. + s * 2.)).collect();
        b.shape(&ring, rgba(0x2624_3585));
    }
    let hero = people.and_then(|p| p.variant(&p.player));
    if !sprite(b, view, play.clip(level), x, y - lift, play.elapsed - play.pose_since, hero.map(|v| (v.color.as_str(), v.speed))) {
        person(b, x, y - lift, hero.map_or(0xdb83a0, |v| color_value(&v.color)), play.facing);
    }
    if let Some(e) = level.mechanics.effects.as_ref().filter(|e| play.transition && !view.still && e.transition != Transition::Off) {
        let left = 1. - play.elapsed as f32 / e.duration as f32;
        if left > 0. {
            let (fw, fh) = (w as f32 * TILE, h as f32 * TILE);
            let (fx, fy) = (x0 as f32 * TILE, y0 as f32 * TILE);
            match e.transition {
                Transition::Fade => b.rect(fx, fy, fw, fh, gpui::Hsla::from(rgb(0x1a142a)).opacity(left)),
                _ => b.rect(fx, fy, (fw * left).ceil(), fh, rgb(0x1a142a)),
            }
        }
    }
}

fn cell(b: &mut Brush, view: &View, i: usize, x: f32, y: f32) {
    let (level, play) = (view.level, view.play);
    let ground = level.cell(Layer::Ground, i);
    b.rect(x, y, TILE, TILE, rgb(ground.and_then(tile_of).map_or(0x27283b, |t| t.color)));
    if let Some(key) = ground {
        let (cx, cy) = level.xy(i);
        let r = ((cx * 3 + cy * 7) % 7) as f32;
        let (water, slate) = (key == "water", key == "slate");
        let speck = rgba(0xefe3_d521);
        b.rect(x + 3. + r, y + 6., if water { 6. } else { 2. }, if water { 1. } else { 2. }, speck);
        b.rect(x + 13. - r, y + 15., if slate { 6. } else { 5. }, 1., speck);
        edges(b, level, i, key, x, y);
    }
    if let Some(d) = level.cell(Layer::Decor, i) {
        decor(b, d, x, y);
    }
    let taken = play.is_some_and(|p| p.collected.contains(&i) || p.picked.contains(&i));
    if let Some(o) = level.cell(Layer::Objects, i).filter(|o| !taken && !(play.is_some() && *o == "spawn")) {
        object(b, o, x, y, level.facings.get(&i).copied().unwrap_or(Facing::Down));
    }
    match level.cell(Layer::Walls, i) {
        Some("gate") => gate(b, x, y, play.is_some_and(|p| p.open_gates.contains(&i))),
        Some("hurdle") => hurdle(b, x, y),
        _ => {}
    }
    if view.collisions && level.blocked(i, None) {
        solid(b, x, y);
    }
    if play.is_none() {
        // Quadrillage : un trait en haut et à gauche suffit, la case voisine ferme le sien.
        b.rect(x, y, TILE, 0.5, rgba(0x1915_2352));
        b.rect(x, y, 0.5, TILE, rgba(0x1915_2352));
    }
}

/// `Ol` : bords clairs et sombres entre deux sols différents.
fn edges(b: &mut Brush, level: &Level, i: usize, key: &str, x: f32, y: f32) {
    if key == "grass" || key == "moss" {
        return;
    }
    let other = |f: Facing| level.neighbour(i, f).is_some_and(|n| level.cell(Layer::Ground, n) != Some(key));
    let (up, right, down, left) = (other(Facing::Up), other(Facing::Right), other(Facing::Down), other(Facing::Left));
    let (light, dark) = match key {
        "water" => (0xadccc4, 0x346170),
        "clay" => (0xc89872, 0x855b4f),
        _ => (0x9a9daf, 0x51566c),
    };
    let one = |on: bool| if on { 1. } else { 0. };
    if up {
        b.rect(x + one(left), y, 20. - one(left) - one(right), 2., rgb(light));
    }
    if left {
        b.rect(x, y + one(up), 2., 20. - one(up) - one(down), rgb(light));
    }
    if right {
        b.rect(x + 18., y + one(up), 2., 20. - one(up) - one(down), rgb(dark));
    }
    if down {
        b.rect(x + one(left), y + 18., 20. - one(left) - one(right), 2., rgb(dark));
    }
}

/// `Ml`
fn decor(b: &mut Brush, key: &str, x: f32, y: f32) {
    b.rect(x + 4., y + 15., 13., 3., rgba(0x2525_3866));
    let ink = rgb(tile_of(key).map_or(0xffffff, |t| t.color));
    let mut all = |rects: &[(f32, f32, f32, f32)], color: Rgba| {
        for (dx, dy, w, h) in rects {
            b.rect(x + dx, y + dy, *w, *h, color);
        }
    };
    match key {
        "pine" => {
            all(&[(9., 3., 3., 12.), (6., 7., 9., 7.), (4., 11., 13., 4.)], ink);
            all(&[(9., 15., 3., 3.)], rgb(0x544d4b));
        }
        "stone" => {
            all(&[(5., 7., 11., 9.), (7., 5., 7., 3.)], ink);
            all(&[(7., 13., 9., 3.)], rgb(0x6b687e));
        }
        "flowers" => all(&[(5., 8., 4., 4.), (12., 5., 4., 4.), (13., 13., 3., 3.)], ink),
        _ => all(&[(4., 7., 13., 3.), (4., 12., 13., 3.), (5., 5., 2., 12.), (14., 5., 2., 12.)], ink),
    }
}

/// `Nl`
fn object(b: &mut Brush, key: &str, x: f32, y: f32, facing: Facing) {
    b.rect(x + 3., y + 3., 14., 14., rgb(0x22263b));
    let ink = rgb(tile_of(key).map_or(0xffffff, |t| t.color));
    match key {
        "crystal" => b.shape(&[(x + 10., y + 4.), (x + 15., y + 9.), (x + 10., y + 16.), (x + 5., y + 9.)], ink),
        "exit" => {
            b.rect(x + 6., y + 5., 8., 11., ink);
            b.rect(x + 8., y + 7., 4., 9., rgb(0x8c5749));
        }
        "checkpoint" => {
            b.rect(x + 6., y + 4., 2., 12., ink);
            b.rect(x + 8., y + 4., 7., 6., ink);
        }
        "switch" | "item" => {
            b.rect(x + 6., y + 6., 8., 8., ink);
            b.rect(x + 8., y + 8., if key == "switch" { 4. } else { 2. }, 2., rgb(0x413450));
        }
        _ => {
            let (dx, dy) = facing.delta();
            let (dx, dy) = (dx as f32, dy as f32);
            b.shape(
                &[(x + 10. + dx * 5., y + 10. + dy * 5.), (x + 10. - dx * 3. + dy * 4., y + 10. - dy * 3. - dx * 4.), (x + 10. - dx * 3. - dy * 4., y + 10. - dy * 3. + dx * 4.)],
                ink,
            );
        }
    }
}

/// `ul` : personnage d’origine.
fn person(b: &mut Brush, x: f32, y: f32, color: u32, facing: Facing) {
    b.rect(x + 4., y + 3., 12., 15., rgb(0x212238));
    b.rect(x + 6., y + 5., 8., 7., rgb(0xede2ad));
    b.rect(x + 6., y + 12., 8., 4., rgb(color));
    let (dx, dy) = facing.delta();
    b.rect(x + 9. + dx as f32 * 2., y + 9. + dy as f32, 2., 2., rgb(0x30253b));
}

/// `ll` : image de l’animation, posée au bas de la case.
fn sprite(b: &mut Brush, view: &View, clip: Option<&Clip>, x: f32, y: f32, ms: u64, variant: Option<(&str, u32)>) -> bool {
    let (Some(clip), Some(sheet)) = (clip, view.level.mechanics.sprites.as_ref().and_then(|s| s.sheet.as_ref())) else { return false };
    let index = clip.frame(ms, variant.map_or(100, |v| v.1));
    let Some(image) = view.art.frame(variant.map_or(0, |v| tint(v.0)), index) else { return false };
    let zoom = (TILE / sheet.cell_width as f32).min(TILE / sheet.cell_height as f32);
    let (w, h) = (sheet.cell_width as f32 * zoom, sheet.cell_height as f32 * zoom);
    let at = Bounds::new(b.at(x + (TILE - w) / 2., y + TILE - h), size(px(w * b.scale), px(h * b.scale)));
    b.window.paint_image(at, at, Corners::default(), image, 0, false).is_ok()
}

/// `Al`
fn particles(b: &mut Brush, level: &Level, play: &Play) {
    let Some(e) = level.mechanics.effects.as_ref().filter(|e| e.particle != Particle::Off) else { return };
    let spark = [(e.cell, play.elapsed - play.elapsed % 850)];
    let list: &[(usize, u64)] = if e.particle == Particle::Spark { &spark } else { &play.particles };
    let ink = gpui::Hsla::from(rgb(color_value(&e.color)));
    for (at, since) in list {
        let (x, y) = level.xy(*at);
        let life = if e.particle == Particle::Trail { 400. } else { 850. };
        let age = play.elapsed.saturating_sub(*since) as f32 / life;
        for i in 0..e.intensity {
            let n = if e.particle == Particle::Spark { (age + i as f32 / e.intensity as f32) % 1. } else { age };
            if n >= 1. {
                continue;
            }
            let turn = i as f32 * 2.399_963;
            let far = n * if e.particle == Particle::Dust { 12. } else { 17. };
            let up = n * if e.particle == Particle::Spark { 14. } else { 4. };
            let side = if e.particle == Particle::Trail {
                3. + (i % 2) as f32
            } else if i % 3 == 0 {
                3.
            } else {
                1.
            };
            let alpha = (1. - n) * if e.particle == Particle::Dust { 0.48 } else { 0.9 };
            b.rect(x as f32 * TILE + 10. + turn.cos() * far, y as f32 * TILE + 14. + turn.sin() * far - up, side, side, ink.opacity(alpha));
        }
    }
}

/// `ml` : minicarte, sept unités par case.
pub(crate) fn paint_minimap(level: &Level, play: &Play, bounds: Bounds<Pixels>, window: &mut Window) {
    let scale = f32::from(bounds.size.width) / (level.width as f32 * 7.);
    let b = &mut Brush { window, origin: bounds.origin, scale };
    b.rect(0., 0., level.width as f32 * 7., level.height as f32 * 7., rgb(0x25213a));
    for i in 0..level.width * level.height {
        if level.minimap.fog && !play.discovered.contains(&i) {
            continue;
        }
        let (x, y) = level.xy(i);
        let (x, y) = (x as f32 * 7., y as f32 * 7.);
        let color = if level.blocked(i, Some(play)) {
            0x675977
        } else if play.trail.contains(&i) {
            0xa2beb2
        } else {
            0x48435d
        };
        b.rect(x, y, 6., 6., rgb(color));
        if let Some(o) = level.cell(Layer::Objects, i).filter(|o| *o != "spawn" && !play.collected.contains(&i) && !play.picked.contains(&i)).and_then(tile_of) {
            b.rect(x + 1., y + 1., 4., 4., rgb(o.color));
        }
    }
    let (x, y) = level.xy(play.index);
    b.rect(x as f32 * 7., y as f32 * 7., 6., 6., rgb(0xfff0c1));
}

/// Vignette d’une tuile dans la palette, avec le dessin de la carte.
pub(crate) fn paint_tile(key: &'static str, bounds: Bounds<Pixels>, window: &mut Window) {
    let b = &mut Brush { window, origin: bounds.origin, scale: f32::from(bounds.size.width) / TILE };
    let Some(tile) = tile_of(key) else { return };
    match tile.layer {
        Layer::Ground => {
            b.rect(0., 0., TILE, TILE, rgb(tile.color));
            b.rect(4., 6., 3., 2., rgba(0xefe3_d540));
            b.rect(11., 14., 5., 1., rgba(0xefe3_d540));
        }
        Layer::Decor => {
            b.rect(0., 0., TILE, TILE, rgb(0x556650));
            decor(b, key, 0., 0.);
        }
        Layer::Objects => {
            b.rect(0., 0., TILE, TILE, rgb(0x27283b));
            object(b, key, 0., 0., Facing::Down);
        }
        Layer::Walls => {
            b.rect(0., 0., TILE, TILE, rgb(0x27283b));
            match key {
                "gate" => gate(b, 0., 0., false),
                "hurdle" => hurdle(b, 0., 0.),
                _ => solid(b, 0., 0.),
            }
        }
    }
}

fn gate(b: &mut Brush, x: f32, y: f32, open: bool) {
    let color = if open { rgba(0xe5b7_d37a) } else { rgb(tile_of("gate").map_or(0xe5b7d3, |t| t.color)) };
    b.rect(x + 4., y + 3., 2., 14., color);
    b.rect(x + 14., y + 3., 2., 14., color);
    if !open {
        b.rect(x + 6., y + 5., 8., 2., color);
        b.rect(x + 6., y + 12., 8., 2., color);
    }
}

fn hurdle(b: &mut Brush, x: f32, y: f32) {
    b.rect(x + 2., y + 11., 16., 6., rgb(tile_of("hurdle").map_or(0xc48f6a, |t| t.color)));
    b.rect(x + 2., y + 9., 16., 3., rgb(0xffdbab));
}

fn solid(b: &mut Brush, x: f32, y: f32) {
    b.rect(x, y, TILE, TILE, rgba(0xed7f_7551));
    b.frame(x, y, TILE, TILE, 1., rgb(0xffb8a3));
    b.line((x + 2., y + 18.), (x + 18., y + 2.), 1., rgb(0xffb8a3));
}
