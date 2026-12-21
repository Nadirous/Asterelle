//! Scène du Bureau rendue hors du fil d’interface et mise en cache.
//!
//! Le premier affichage n’attend jamais la scène : un dégradé de la même famille la
//! remplace jusqu’à ce que l’exécuteur d’arrière-plan ait fini. Les tailles déjà calculées
//! sont gardées en mémoire et sur disque.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, Corners, Entity, Hsla, IntoElement, ParentElement, Pixels, RenderImage, Styled, Task,
    Window, canvas, div, linear_color_stop, linear_gradient,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::sky;
use crate::theme::{ActiveTheme, Surface};

/// Les deux images de la scène pour une taille : nette et dépolie.
pub struct SceneImages {
    pub size: (u32, u32),
    pub sharp: Arc<RenderImage>,
    pub frost: Arc<RenderImage>,
    /// Durée du calcul hors fil (ou de la lecture du cache disque).
    pub millis: f32,
    pub from_disk: bool,
}

/// Entité qui détient la scène courante et calcule la suivante en tâche de fond.
pub struct Scene {
    pub current: Option<Arc<SceneImages>>,
    pending: Option<((u32, u32), Task<()>)>,
    cache_dir: Option<PathBuf>,
}

pub fn to_render_image(px: &tiny_skia::Pixmap) -> Arc<RenderImage> {
    let mut data = px.data().to_vec();
    for p in data.as_chunks_mut::<4>().0 {
        // Prémultiplié → droit (la scène est opaque, la division ne change presque rien), RGBA → BGRA.
        let a = p[3] as f32 / 255.0;
        if a > 0.0 && a < 1.0 {
            for c in &mut p[..3] {
                *c = ((*c as f32) / a).min(255.0) as u8;
            }
        }
        p.swap(0, 2);
    }
    let img = RgbaImage::from_raw(px.width(), px.height(), data).expect("taille cohérente");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

/// Version du dessin : à incrémenter si `sky.rs` change, pour invalider le cache disque.
const SKY_VERSION: u32 = 1;

fn compute(size: (u32, u32), cache_dir: Option<PathBuf>) -> SceneImages {
    let start = Instant::now();
    let file = cache_dir.as_ref().map(|d| d.join(format!("ciel-v{SKY_VERSION}-{}x{}.png", size.0, size.1)));
    let mut from_disk = false;
    let sharp = file
        .as_ref()
        .and_then(|f| image::open(f).ok())
        .map(|img| {
            from_disk = true;
            let rgba = img.into_rgba8();
            tiny_skia::Pixmap::from_vec(rgba.into_raw(), tiny_skia::IntSize::from_wh(size.0, size.1).expect("taille"))
                .expect("pixmap")
        })
        .unwrap_or_else(|| {
            let px = sky::render(size.0, size.1, true);
            if let Some(f) = &file {
                if let Some(dir) = f.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Some(img) = RgbaImage::from_raw(px.width(), px.height(), px.data().to_vec()) {
                    // Écriture atomique : fichier temporaire puis renommage.
                    let tmp = f.with_extension("png.tmp");
                    if img.save_with_format(&tmp, image::ImageFormat::Png).is_ok() {
                        let _ = std::fs::rename(&tmp, f);
                    }
                }
            }
            px
        });
    let frost = sky::frost(&sharp, 7);
    SceneImages {
        size,
        sharp: to_render_image(&sharp),
        frost: to_render_image(&frost),
        millis: start.elapsed().as_secs_f32() * 1000.0,
        from_disk,
    }
}

impl Scene {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        Self { current: None, pending: None, cache_dir }
    }

    /// Demande la scène pour une fenêtre `view` (px logiques) à l’échelle `scale`.
    /// Ne bloque jamais : le calcul part sur l’exécuteur d’arrière-plan.
    pub fn request(&mut self, view: (f32, f32), scale: f32, cx: &mut Context<Self>) {
        let size = sky::render_size(view.0.max(320.0), view.1.max(240.0), scale);
        if self.current.as_ref().is_some_and(|c| c.size == size) || self.pending.as_ref().is_some_and(|p| p.0 == size) {
            return;
        }
        let dir = self.cache_dir.clone();
        let job = cx.background_executor().spawn(async move { compute(size, dir) });
        let task = cx.spawn(async move |this, cx| {
            let images = job.await;
            let _ = this.update(cx, |this, cx| {
                this.current = Some(Arc::new(images));
                this.pending = None;
                cx.notify();
            });
        });
        self.pending = Some((size, task));
    }

    /// Calcul synchrone, pour les captures et les mesures uniquement.
    pub fn compute_now(&mut self, view: (f32, f32), scale: f32) -> f32 {
        let size = sky::render_size(view.0, view.1, scale);
        let images = compute(size, self.cache_dir.clone());
        let ms = images.millis;
        self.current = Some(Arc::new(images));
        self.pending = None;
        ms
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// Fond provisoire, même famille de couleurs, affiché pendant le calcul.
fn placeholder() -> gpui::Background {
    linear_gradient(
        180.,
        linear_color_stop(gpui::rgb(0x150c19), 0.0),
        linear_color_stop(gpui::rgb(0x57162a), 0.7),
    )
}

/// La scène plein cadre.
pub fn backdrop(scene: &Entity<Scene>, cx: &App) -> impl IntoElement {
    let images = scene.read(cx).current.clone();
    // « Éclairage ambiant » : voile sombre sous 70 %, clair au-dessus.
    let light = cx.theme().look.lighting;
    let veil = if light < 0.7 { gpui::black().opacity((0.7 - light) * 0.6) } else { gpui::white().opacity((light - 0.7) * 0.2) };
    div().absolute().inset_0().bg(placeholder()).child(
        canvas(|_, _, _| (), move |bounds, _, window, _| {
            if let Some(images) = &images {
                let _ = window.paint_image(bounds, bounds, Corners::default(), images.sharp.clone(), 0, false);
            }
            if veil.a > 0.001 {
                window.paint_quad(gpui::fill(bounds, veil));
            }
        })
        .size_full(),
    )
}

/// Fond quadrillé ou pointillé des espaces, au pas de 24 px.
pub fn ruled(surface: Surface, ink: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |b, _, window, _| {
        let step = 24.;
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let (cols, rows) = ((w / step) as usize + 1, (h / step) as usize + 1);
        let mut dot = |x: f32, y: f32, w: f32, h: f32, round: f32| {
            let area = Bounds::new(gpui::point(b.left() + gpui::px(x), b.top() + gpui::px(y)), gpui::size(gpui::px(w), gpui::px(h)));
            window.paint_quad(gpui::fill(area, ink).corner_radii(gpui::px(round)));
        };
        match surface {
            Surface::Solid => {}
            Surface::Grid => {
                (1..cols).for_each(|i| dot(i as f32 * step, 0., 1., h, 0.));
                (1..rows).for_each(|j| dot(0., j as f32 * step, w, 1., 0.));
            }
            Surface::Dots => (1..rows).for_each(|j| (1..cols).for_each(|i| dot(i as f32 * step - 1., j as f32 * step - 1., 2., 2., 1.))),
        }
    })
    .absolute()
    .inset_0()
}

/// La scène en illustration : elle couvre la surface sans se déformer (recadrée au centre).
pub fn cover(scene: &Entity<Scene>, radius: Pixels, cx: &App) -> impl IntoElement {
    let images = scene.read(cx).current.clone();
    div().size_full().rounded(radius).bg(placeholder()).child(
        canvas(|_, _, _| (), move |bounds, _, window, _| {
            let Some(images) = &images else { return };
            let (iw, ih) = (images.size.0.max(1) as f32, images.size.1.max(1) as f32);
            let (bw, bh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let k = (bw / iw).max(bh / ih);
            let (w, h) = (iw * k, ih * k);
            let origin = gpui::point(bounds.origin.x + gpui::px((bw - w) / 2.), bounds.origin.y + gpui::px((bh - h) / 2.));
            let target = Bounds { origin, size: gpui::size(gpui::px(w), gpui::px(h)) };
            let _ = window.paint_image(bounds, target, Corners::all(radius), images.sharp.clone(), 0, false);
        })
        .size_full(),
    )
}

/// Verre dépoli : la même scène, floutée, peinte exactement sous la surface `bounds`.
/// `window_bounds` est le rectangle de la scène dans la fenêtre.
pub fn paint_frost(
    bounds: Bounds<Pixels>,
    window_bounds: Bounds<Pixels>,
    radius: Pixels,
    images: Option<&Arc<SceneImages>>,
    tint: Hsla,
    window: &mut Window,
) {
    if let Some(images) = images {
        let _ = window.paint_image(bounds, window_bounds, Corners::all(radius), images.frost.clone(), 0, false);
    }
    window.paint_quad(gpui::fill(bounds, tint).corner_radii(radius));
}

/// Fond de surface en verre : à placer en premier enfant (absolu) d’une surface arrondie.
pub fn frost_layer(scene: &Entity<Scene>, radius: Pixels, tint: Hsla, cx: &App) -> impl IntoElement {
    // Verre opaque (contraste renforcé, économie) : inutile de peindre ce qu’il cache.
    let images = scene.read(cx).current.clone().filter(|_| tint.a < 0.999);
    let shine = gpui::white().opacity(cx.theme().look.reflection * 0.12);
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        let viewport = window.viewport_size();
        let full = Bounds::new(gpui::point(gpui::px(0.), gpui::px(0.)), viewport);
        paint_frost(bounds, full, radius, images.as_ref(), tint, window);
        if shine.a > 0.001 {
            let line = Bounds::new(gpui::point(bounds.left() + radius, bounds.top()), gpui::size(bounds.size.width - radius * 2., gpui::px(1.)));
            window.paint_quad(gpui::fill(line, shine));
        }
    })
    .absolute()
    .inset_0()
}
