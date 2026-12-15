//! L’étoile à quatre branches d’Asterelle : la marque, et l’indicateur d’activité d’un
//! agent (scintillement doux). Elle n’apparaît nulle part ailleurs.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled, Window, canvas, point, px,
};

/// Contour de l’étoile inscrite dans `bounds`. `pinch` règle la finesse des branches.
pub fn star_path(bounds: Bounds<Pixels>, pinch: f32) -> Option<gpui::Path> {
    let c = bounds.center();
    let r = bounds.size.width.min(bounds.size.height) / 2.0;
    let k = r * pinch;
    let mut pb = PathBuilder::fill();
    pb.move_to(point(c.x, c.y - r));
    pb.curve_to(point(c.x + r, c.y), point(c.x + k, c.y - k));
    pb.curve_to(point(c.x, c.y + r), point(c.x + k, c.y + k));
    pb.curve_to(point(c.x - r, c.y), point(c.x - k, c.y + k));
    pb.curve_to(point(c.x, c.y - r), point(c.x - k, c.y - k));
    pb.close();
    pb.build().ok()
}

fn paint_star(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    if let Some(path) = star_path(bounds, 0.16) {
        window.paint_path(path, color);
    }
}

/// Étoile fixe de `size` px.
pub fn star(size: f32, color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, _| paint_star(bounds, color, window)).size(px(size))
}

/// Étoile qui scintille doucement : un agent travaille. Rien ne bouge si `reduced` est vrai.
pub fn working_star(id: &'static str, size: f32, color: Hsla, reduced: bool) -> impl IntoElement {
    let base = canvas(|_, _, _| (), move |bounds, _, window, _| paint_star(bounds, color, window)).size(px(size));
    let anim = Animation::new(Duration::from_millis(1800)).repeat();
    base.with_animation(id, anim, move |el, t| {
        if reduced {
            return el;
        }
        let pulse = 0.55 + 0.45 * (0.5 - 0.5 * (t * std::f32::consts::TAU).cos());
        el.opacity(pulse)
    })
}
