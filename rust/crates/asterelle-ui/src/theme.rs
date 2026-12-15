//! Jetons uniques de l’interface. Aucun écran n’a de couleur en dur : tout passe par [`Theme`].

use gpui::{App, Global, Hsla, Rgba, Pixels, px, rgb, rgba};

/// Les deux matières : nuit (observatoire) et papier (rosé, encre).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter {
    Nuit,
    Papier,
}

/// Jeu de jetons. Les thèmes de la 0.8.3 (Signature, Forest, Ice, Gold, Mono, Obsidian,
/// Midnight, Pearl, Aurora, Velours) deviennent d’autres valeurs de cette même structure.
#[derive(Clone, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub matter: Matter,
    /// Fond le plus profond (derrière l’Atlas, sous le dock).
    pub deep: Hsla,
    /// Fond de page.
    pub page: Hsla,
    /// Carte posée sur la page.
    pub card: Hsla,
    /// Surface relevée : ligne active, champ, bouton secondaire.
    pub raised: Hsla,
    /// Surface encore un cran au-dessus (survol d’une surface relevée).
    pub raised_hover: Hsla,
    /// Filet : texte principal à 8 %.
    pub hairline: Hsla,
    /// Filet plus marqué (6–10 % : 10 %) pour séparer des groupes.
    pub hairline_strong: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    /// Seul accent : pêche.
    pub accent: Hsla,
    /// Texte posé sur l’accent.
    pub on_accent: Hsla,
    /// Accent utilisé comme encre (liens, sélection en texte) : contraste AA sur `page`.
    pub accent_ink: Hsla,
    /// Fond de sélection de texte.
    pub selection: Hsla,
    /// Voile du verre dépoli, posé sur la scène floutée.
    pub glass_tint: Hsla,
    /// Voile derrière une feuille modale.
    pub scrim: Hsla,
    pub positive: Hsla,
    pub negative: Hsla,
    /// Couleurs des familles de notes : réservées aux moments (Atlas, scène).
    pub constellations: [Hsla; 8],
}

fn c(v: u32) -> Hsla {
    rgb(v).into()
}
fn ca(v: u32) -> Hsla {
    rgba(v).into()
}
fn with_alpha(mut h: Hsla, a: f32) -> Hsla {
    h.a = a;
    h
}

impl Theme {
    /// Nuit prune : la matière du Bureau 0.9.0-rc.1, sublimée.
    pub fn nuit() -> Self {
        let text = c(0xf4eaec);
        Self {
            name: "Signature nuit",
            matter: Matter::Nuit,
            deep: c(0x0e0a10),
            page: c(0x151017),
            card: c(0x1c151f),
            raised: c(0x261d29),
            raised_hover: c(0x2f2533),
            hairline: with_alpha(text, 0.08),
            hairline_strong: with_alpha(text, 0.10),
            text,
            text_secondary: c(0xc3b1b9),
            text_muted: c(0x9a8791),
            accent: c(0xffc4a3),
            on_accent: c(0x2b1219),
            accent_ink: c(0xffc4a3),
            selection: ca(0xffc4a347),
            glass_tint: ca(0x1a111b9e),
            scrim: ca(0x0a060cb3),
            positive: c(0x7fd0a0),
            negative: c(0xf0847a),
            constellations: [
                c(0xffc4a3), c(0xf08a8a), c(0xb9a6ff), c(0x8fd3e8), c(0xf3d68b), c(0x9fe0b8), c(0xe7a3d6), c(0xd7c2b0),
            ],
        }
    }

    /// Papier rosé et encre.
    pub fn papier() -> Self {
        let text = c(0x24131b);
        Self {
            name: "Signature papier",
            matter: Matter::Papier,
            deep: c(0xeee2df),
            page: c(0xf7efec),
            card: c(0xfffaf8),
            raised: c(0xefe3e0),
            raised_hover: c(0xe7d8d4),
            hairline: with_alpha(text, 0.08),
            hairline_strong: with_alpha(text, 0.10),
            text,
            text_secondary: c(0x5c4550),
            text_muted: c(0x735c66),
            accent: c(0xf2a37f),
            on_accent: c(0x2b1219),
            accent_ink: c(0x9a3f22),
            selection: ca(0xf2a37f59),
            glass_tint: ca(0xfff6f3b8),
            scrim: ca(0x24131b66),
            positive: c(0x1f7a4a),
            negative: c(0xb4362c),
            constellations: [
                c(0xc0532d), c(0xb43a52), c(0x6a4fc4), c(0x2a7d99), c(0x9c7414), c(0x2f8a5a), c(0xa23f86), c(0x7c5f49),
            ],
        }
    }

    pub fn for_matter(matter: Matter) -> Self {
        match matter {
            Matter::Nuit => Self::nuit(),
            Matter::Papier => Self::papier(),
        }
    }
}

impl Global for Theme {}

/// Accès au thème courant depuis n’importe quel contexte.
pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

/// Espacements : grille de 4 px.
pub mod space {
    use super::*;
    pub const S1: Pixels = px(4.);
    pub const S2: Pixels = px(8.);
    pub const S3: Pixels = px(12.);
    pub const S4: Pixels = px(16.);
    pub const S5: Pixels = px(20.);
    pub const S6: Pixels = px(24.);
    pub const S8: Pixels = px(32.);
    pub const S10: Pixels = px(40.);
    pub const S12: Pixels = px(48.);
    pub const S16: Pixels = px(64.);
}

/// Rayons imbriqués : contrôles 8–10, cartes 12–16, panneaux 14–20.
pub mod radius {
    use super::*;
    pub const KEYCAP: Pixels = px(5.);
    pub const CONTROL: Pixels = px(10.);
    pub const ROW: Pixels = px(8.);
    pub const CARD: Pixels = px(16.);
    pub const PANEL: Pixels = px(20.);
    pub const DOCK: Pixels = px(20.);
}

/// Typographie : Manrope (interface), Fraunces (grands titres), JetBrains Mono (chiffres).
pub mod font {
    pub const UI: &str = "Manrope";
    pub const DISPLAY: &str = "Fraunces";
    pub const MONO: &str = "JetBrains Mono";
}

/// Une seule courbe et trois durées.
pub mod motion {
    use std::time::Duration;
    /// `cubic-bezier(0.22, 1, 0.36, 1)`.
    pub fn ease(t: f32) -> f32 {
        super::cubic_bezier(0.22, 1.0, 0.36, 1.0, t)
    }
    pub const FEEDBACK: Duration = Duration::from_millis(160);
    pub const ENTER: Duration = Duration::from_millis(380);
}

/// Courbe de Bézier cubique CSS évaluée en `t` (Newton puis bissection).
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let bx = |s: f32| 3.0 * (1.0 - s).powi(2) * s * x1 + 3.0 * (1.0 - s) * s * s * x2 + s * s * s;
    let by = |s: f32| 3.0 * (1.0 - s).powi(2) * s * y1 + 3.0 * (1.0 - s) * s * s * y2 + s * s * s;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    let mut s = t;
    for _ in 0..24 {
        let x = bx(s);
        if (x - t).abs() < 1e-5 {
            break;
        }
        if x < t { lo = s } else { hi = s }
        s = (lo + hi) / 2.0;
    }
    by(s)
}

/// Contraste WCAG entre deux couleurs opaques.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    fn lum(h: Hsla) -> f32 {
        let c: Rgba = h.into();
        let f = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_roles_meet_aa_on_their_surfaces() {
        for theme in [Theme::nuit(), Theme::papier()] {
            for surface in [theme.page, theme.card, theme.raised] {
                assert!(contrast(theme.text, surface) >= 7.0, "{} texte", theme.name);
                assert!(contrast(theme.text_secondary, surface) >= 4.5, "{} secondaire", theme.name);
                assert!(contrast(theme.text_muted, surface) >= 4.5, "{} discret {}", theme.name, contrast(theme.text_muted, surface));
            }
            assert!(contrast(theme.on_accent, theme.accent) >= 4.5, "{} accent", theme.name);
            assert!(contrast(theme.accent_ink, theme.page) >= 4.5, "{} encre", theme.name);
        }
    }

    #[test]
    fn easing_matches_css_endpoints_and_shape() {
        assert!(motion::ease(0.0).abs() < 1e-4);
        assert!((motion::ease(1.0) - 1.0).abs() < 1e-4);
        // Sortie rapide : à mi-course l’animation a déjà fait plus de 85 % du chemin.
        assert!(motion::ease(0.5) > 0.85);
    }
}
