//! Toile à l’écran : calques en pixels, trait en cours et image montrée, repeints au plus petit.

use std::sync::Arc;

use asterelle_studios::drawing::Scene;
use asterelle_studios::drawing_raster::{Pen, Raster, Rasters, Rect, View};
use gpui::{Bounds, Pixels, Point, RenderImage, Window};
use serde_json::Value;

/// Damier du fond transparent, comme la 0.8.2.
const PAPER: [[u8; 3]; 2] = [[0xee, 0xea, 0xf0], [0xdb, 0xd8, 0xdf]];

/// Réglages de la vue, hors contenu.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Look {
    pub angle: f64,
    pub grey: bool,
    pub sharp: bool,
}

/// Trait en cours : copie du calque sur laquelle il est posé.
struct Draft {
    layer: String,
    image: Raster,
    pen: Pen,
}

#[derive(Default)]
pub(crate) struct Art {
    rasters: Rasters,
    rev: Option<u64>,
    flat: Option<Raster>,
    dirty: Rect,
    draft: Option<Draft>,
    view: Option<View>,
    screen: Vec<u8>,
    image: Option<Arc<RenderImage>>,
    /// Coin de la toile dans la fenêtre et densité de l’écran.
    at: (Point<Pixels>, f64),
}

/// Image GPUI d’un tampon BVRA.
pub(crate) fn frame(w: usize, h: usize, data: Vec<u8>) -> Option<Arc<RenderImage>> {
    let image = image::RgbaImage::from_raw(w as u32, h as u32, data)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(image)])))
}

impl Art {
    /// Met les calques et l’image fondue à jour pour cette version de la scène.
    pub fn sync(&mut self, scene: &Scene, rev: u64) {
        let (w, h) = (scene.width as usize, scene.height as usize);
        let same = self.flat.as_ref().is_some_and(|f| (f.w, f.h) == (w, h));
        if same && self.rev == Some(rev) {
            return;
        }
        self.rev = Some(rev);
        self.draft = None;
        self.rasters.update(scene);
        let mut flat = self.flat.take().filter(|_| same).unwrap_or_else(|| Raster::new(w, h));
        let full = flat.full();
        self.rasters.compose(scene, None, None, full, &mut flat);
        self.flat = Some(flat);
        self.dirty = full;
    }

    pub fn flat(&self) -> Option<&Raster> {
        self.flat.as_ref()
    }

    pub fn rasters(&self) -> &Rasters {
        &self.rasters
    }

    fn refresh(&mut self, scene: &Scene, zone: Rect) {
        if let Some(flat) = self.flat.as_mut()
            && !zone.is_empty()
        {
            let draft = self.draft.as_ref().map(|d| (d.layer.as_str(), &d.image));
            self.rasters.compose(scene, draft, None, zone, flat);
            self.dirty = self.dirty.union(zone);
        }
    }

    /// Commence un trait sur son calque.
    pub fn start(&mut self, scene: &Scene, rev: u64, edit: &Value, p: (f64, f64)) {
        self.sync(scene, rev);
        let Some(id) = edit["id"].as_str() else { return };
        let Some(image) = self.rasters.layer(id).cloned() else { return };
        let pen = Pen::new(edit, image.w, image.h);
        self.draft = Some(Draft { layer: id.to_owned(), image, pen });
        self.extend(scene, p);
    }

    pub fn extend(&mut self, scene: &Scene, p: (f64, f64)) {
        let Some(d) = self.draft.as_mut() else { return };
        let zone = d.pen.to(&mut d.image, [p.0, p.1, 1.]);
        self.refresh(scene, zone);
    }

    /// Oublie le trait en cours et retrouve la toile enregistrée.
    pub fn cancel(&mut self, scene: &Scene) {
        if self.draft.take().is_some()
            && let Some(full) = self.flat.as_ref().map(Raster::full)
        {
            self.refresh(scene, full);
        }
    }

    /// Place d’un point de la toile dans la fenêtre, pour les essais à la souris.
    #[cfg(test)]
    pub fn spot(&self, x: f64, y: f64) -> Point<Pixels> {
        let (origin, scale) = self.at;
        Place { view: self.view.unwrap(), origin, scale }.at([x, y])
    }

    /// Point de la toile sous ce point de la fenêtre.
    pub fn locate(&self, p: Point<Pixels>) -> Option<(f64, f64)> {
        let view = self.view?;
        let (o, scale) = self.at;
        let [x, y] = view.to_doc(f64::from(f32::from(p.x - o.x)) * scale, f64::from(f32::from(p.y - o.y)) * scale);
        Some((x.clamp(0., view.doc.0), y.clamp(0., view.doc.1)))
    }

    /// Peint la toile dans `bounds` ; rend de quoi placer les repères par-dessus.
    pub fn paint(&mut self, scene: &Scene, rev: u64, look: Look, bounds: Bounds<Pixels>, window: &mut Window) -> Option<Place> {
        self.sync(scene, rev);
        let scale = f64::from(window.scale_factor());
        let size = |p: Pixels| (f64::from(f32::from(p)) * scale).round().clamp(1., 4096.) as usize;
        let (w, h) = (size(bounds.size.width), size(bounds.size.height));
        let doc = (scene.width as f64, scene.height as f64);
        let view = View {
            w,
            h,
            doc,
            scale: (w as f64 / doc.0).min(h as f64 / doc.1) * View::fit(doc.0, doc.1, look.angle),
            angle: look.angle,
            grey: look.grey,
            sharp: look.sharp,
            tile: 8. * scale,
            paper: PAPER,
        };
        self.at = (bounds.origin, scale);
        let flat = self.flat.as_ref()?;
        let mut zone = self.dirty;
        if self.view != Some(view) || self.image.is_none() {
            self.view = Some(view);
            self.screen = vec![0; w * h * 4];
            zone = flat.full();
        }
        if !zone.is_empty() {
            view.paint(flat, zone, &mut self.screen);
            self.dirty = Rect::default();
            if let Some(old) = std::mem::replace(&mut self.image, frame(w, h, self.screen.clone())) {
                let _ = window.drop_image(old);
            }
        }
        let _ = window.paint_image(bounds, bounds, gpui::Corners::default(), self.image.clone()?, 0, false);
        Some(Place { view, origin: bounds.origin, scale })
    }
}

/// Passage de la toile à la fenêtre, pour les repères.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    view: View,
    origin: Point<Pixels>,
    scale: f64,
}

impl Place {
    pub fn at(&self, [x, y]: [f64; 2]) -> Point<Pixels> {
        let [x, y] = self.view.to_screen(x, y);
        gpui::point(self.origin.x + gpui::px((x / self.scale) as f32), self.origin.y + gpui::px((y / self.scale) as f32))
    }

    /// Part d’un segment qui reste dans la toile.
    pub fn clip(&self, a: [f64; 2], b: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
        let (mut t0, mut t1) = (0f64, 1f64);
        let d = [b[0] - a[0], b[1] - a[1]];
        for (k, max) in [self.view.doc.0, self.view.doc.1].into_iter().enumerate() {
            for (p, q) in [(-d[k], a[k]), (d[k], max - a[k])] {
                if p == 0. {
                    if q < 0. {
                        return None;
                    }
                } else if p < 0. {
                    t0 = t0.max(q / p);
                } else {
                    t1 = t1.min(q / p);
                }
            }
        }
        let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
        (t0 < t1).then(|| (at(t0), at(t1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guides_stop_at_the_edge_of_the_canvas() {
        let view = View { w: 200, h: 100, doc: (100., 50.), scale: 2., angle: 0., grey: false, sharp: false, tile: 8., paper: PAPER };
        let place = Place { view, origin: gpui::point(gpui::px(10.), gpui::px(20.)), scale: 2. };
        assert_eq!(place.clip([-100., 25.], [200., 25.]), Some(([0., 25.], [100., 25.])));
        assert_eq!(place.clip([-10., -10.], [200., -10.]), None);
        assert_eq!(place.at([100., 50.]), gpui::point(gpui::px(110.), gpui::px(70.)));
    }
}
