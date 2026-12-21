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
    /// Mesures choisies dans « Personnaliser Asterelle » : elles voyagent avec les couleurs.
    pub look: Look,
}

/// Ce que l’utilisateur règle en plus des couleurs.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Hauteur des boutons de commande.
    pub control: Pixels,
    /// Côté des boutons à icône seule.
    pub square: Pixels,
    /// Hauteur des lignes de liste.
    pub row: Pixels,
    pub reading: Reading,
    /// Dock sans libellés.
    pub compact_dock: bool,
    /// Trait clair en haut des surfaces en verre, de 0 à 1.
    pub reflection: f32,
    /// Lumière de la scène, de 0 à 1.
    pub lighting: f32,
    /// Formes des repères : en cours, en attente, terminé.
    pub marks: [Mark; 3],
    pub surface: Surface,
}

/// Forme d’un repère d’état.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Circle,
    Diamond,
    Square,
    Triangle,
}

/// État montré par un repère ; l’ordre est celui de `Look::marks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Work,
    Wait,
    Done,
}

/// Fond des espaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Solid,
    Grid,
    Dots,
}

/// Mise en page des notes ouvertes.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub family: &'static str,
    /// Taille du texte courant.
    pub size: f32,
    pub leading: f32,
    /// Largeur du texte, en caractères.
    pub width: f32,
    /// Marge intérieure, en pixels.
    pub margin: f32,
}

impl Default for Reading {
    fn default() -> Self {
        Self { family: font::UI, size: 15., leading: 1.65, width: 75., margin: 24. }
    }
}

impl Reading {
    /// Largeur du texte en pixels : 0,6 cadratin par caractère.
    pub fn measure(&self) -> Pixels {
        px(self.width * self.size * 0.6)
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            control: px(36.),
            square: px(32.),
            row: px(36.),
            reading: Reading::default(),
            compact_dock: false,
            reflection: 0.65,
            lighting: 0.7,
            marks: [Mark::Circle, Mark::Diamond, Mark::Square],
            surface: Surface::Solid,
        }
    }
}

/// Teintes d’une palette de la 0.8.2 : teinte et force des surfaces, accent.
struct Tint {
    hue: f32,
    /// Multiplie la saturation des surfaces de Signature.
    chroma: f32,
    accent: u32,
}

/// `(nuit, jour)` pour chaque palette. Les surfaces restent presque neutres ; c’est
/// l’accent qui porte la couleur.
fn tints(name: &str) -> Option<(Tint, Tint)> {
    let t = |hue: f32, chroma: f32, accent: u32| Tint { hue, chroma, accent };
    Some(match name {
        "Midnight" => (t(240., 1., 0xefb799), t(250., 1., 0x6237b9)),
        "Pearl" => (t(300., 0.8, 0xf1bccd), t(32., 1., 0x8a3553)),
        "Forest" => (t(140., 0.6, 0xb4d6b0), t(50., 0.8, 0x315f49)),
        "Obsidian" => (t(300., 0.2, 0xe4d5e0), t(260., 0.3, 0x57496b)),
        "Aurora" => (t(172., 0.8, 0xa9e8cb), t(150., 0.6, 0x2f644c)),
        "Spectrum" => (t(262., 1., 0xc9b6ea), t(260., 0.8, 0x6237b9)),
        "Mono" => (t(225., 0.5, 0xdce1ed), t(240., 0.15, 0x464452)),
        "Gold" => (t(28., 0.9, 0xf4cd8e), t(40., 1., 0x855124)),
        "Ice" => (t(216., 1., 0xb9d8fa), t(214., 0.8, 0x3a557d)),
        "Velours" => (t(345., 1.3, 0xf6bac8), t(34., 1.2, 0x7a1f35)),
        _ => return None,
    })
}

/// Éloigne la luminosité de `ink` du fond jusqu’au contraste demandé.
fn readable(mut ink: Hsla, on: Hsla, ratio: f32) -> Hsla {
    let up = on.l < 0.5;
    while contrast(ink, on) < ratio && (0.0..1.0).contains(&ink.l) {
        ink.l = (ink.l + if up { 0.01 } else { -0.01 }).clamp(0.0, 1.0);
    }
    ink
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
            look: Look::default(),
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
            look: Look::default(),
        }
    }

    pub fn for_matter(matter: Matter) -> Self {
        match matter {
            Matter::Nuit => Self::nuit(),
            Matter::Papier => Self::papier(),
        }
    }

    /// Une des onze palettes de la 0.8.2. Même échelle de clartés que Signature, dont le
    /// contraste est vérifié : seules la teinte et la couleur d’accent changent.
    pub fn palette(name: &str, matter: Matter) -> Self {
        let mut t = Self::for_matter(matter);
        let Some((night, day)) = tints(name) else { return t };
        let tint = if matter == Matter::Nuit { night } else { day };
        let turn = |h: Hsla| Hsla { h: tint.hue / 360., s: (h.s * tint.chroma).min(1.), ..h };
        for role in [
            &mut t.deep,
            &mut t.page,
            &mut t.card,
            &mut t.raised,
            &mut t.raised_hover,
            &mut t.hairline,
            &mut t.hairline_strong,
            &mut t.text,
            &mut t.text_secondary,
            &mut t.text_muted,
            &mut t.glass_tint,
            &mut t.scrim,
        ] {
            *role = turn(*role);
        }
        t.text_secondary = readable(t.text_secondary, t.raised, 4.6);
        t.text_muted = readable(t.text_muted, t.raised, 4.6);
        t.set_accent(c(tint.accent));
        t
    }

    /// Accent, encre posée dessus, encre d’accent sur la page et sélection.
    pub fn set_accent(&mut self, accent: Hsla) {
        self.accent = accent;
        let (dark, light) = (c(0x1a1014), c(0xffffff));
        self.on_accent = if contrast(dark, accent) >= contrast(light, accent) { dark } else { light };
        self.accent_ink = readable(readable(accent, self.page, 4.6), self.raised, 4.6);
        self.selection = with_alpha(accent, if self.matter == Matter::Nuit { 0.28 } else { 0.30 });
    }

    /// Encre pour ce qui se pose sur la scène, toujours nocturne.
    pub fn over_scene(&self) -> Self {
        if self.matter == Matter::Nuit { self.clone() } else { Self { look: self.look.clone(), ..Self::nuit() } }
    }

    /// Thème sans teinte (« Niveaux de gris »).
    pub fn is_grey(&self) -> bool {
        self.accent.s < 0.01
    }

    /// Simule une perception des couleurs (`data-vision`) sur tous les jetons.
    pub fn seen_as(mut self, vision: &str) -> Self {
        let Some(m) = vision_matrix(vision) else { return self };
        let see = |h: Hsla| {
            let v: Rgba = h.into();
            let lin = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
            let enc = |x: f32| if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1. / 2.4) - 0.055 };
            let i = [lin(v.r), lin(v.g), lin(v.b)];
            let o = |k: usize| enc((m[k][0] * i[0] + m[k][1] * i[1] + m[k][2] * i[2]).clamp(0., 1.));
            Rgba { r: o(0), g: o(1), b: o(2), a: v.a }.into()
        };
        for role in [
            &mut self.deep,
            &mut self.page,
            &mut self.card,
            &mut self.raised,
            &mut self.raised_hover,
            &mut self.hairline,
            &mut self.hairline_strong,
            &mut self.text,
            &mut self.text_secondary,
            &mut self.text_muted,
            &mut self.accent,
            &mut self.on_accent,
            &mut self.accent_ink,
            &mut self.selection,
            &mut self.glass_tint,
            &mut self.scrim,
            &mut self.positive,
            &mut self.negative,
        ]
        .into_iter()
        .chain(self.constellations.iter_mut())
        {
            *role = see(*role);
        }
        self
    }
}

/// Matrices de Machado, Oliveira et Fernandes (2009), sévérité 1, en RGB linéaire.
fn vision_matrix(vision: &str) -> Option<[[f32; 3]; 3]> {
    Some(match vision {
        "deuter" => [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
        "protan" => [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
        "tritan" => [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
        "mono" => [[0.2126, 0.7152, 0.0722]; 3],
        _ => return None,
    })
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
    fn every_palette_of_0_8_2_stays_readable_day_and_night() {
        let names = ["Signature", "Midnight", "Pearl", "Forest", "Obsidian", "Aurora", "Spectrum", "Mono", "Gold", "Ice", "Velours"];
        let mut accents = std::collections::HashSet::new();
        for name in names {
            for matter in [Matter::Nuit, Matter::Papier] {
                let t = Theme::palette(name, matter);
                for surface in [t.page, t.card, t.raised] {
                    assert!(contrast(t.text, surface) >= 7.0, "{name} {matter:?} texte");
                    for (role, ink) in [("secondaire", t.text_secondary), ("discret", t.text_muted), ("accent en encre", t.accent_ink)] {
                        assert!(contrast(ink, surface) >= 4.5 || name == "Signature" && role == "accent en encre", "{name} {matter:?} {role} {}", contrast(ink, surface));
                    }
                }
                assert!(contrast(t.on_accent, t.accent) >= 4.5, "{name} {matter:?} sur l’accent");
                // Les surfaces restent calmes : l’accent porte la couleur.
                let page: Rgba = t.page.into();
                let spread = page.r.max(page.g).max(page.b) - page.r.min(page.g).min(page.b);
                assert!(spread < 0.09, "{name} {matter:?} page trop colorée {spread}");
                let a: Rgba = t.accent.into();
                accents.insert((matter == Matter::Nuit, (a.r * 255.) as u8, (a.g * 255.) as u8, (a.b * 255.) as u8));
            }
        }
        assert!(accents.len() >= 21, "palettes trop proches : {}", accents.len());
    }

    #[test]
    fn simulated_vision_changes_the_tokens_and_grey_has_no_hue() {
        let t = Theme::nuit();
        assert_eq!(format!("{:?}", t.clone().seen_as("off").accent), format!("{:?}", t.accent));
        assert!(t.clone().seen_as("mono").is_grey() && !t.is_grey() && !t.clone().seen_as("deuter").is_grey());
        let grey: Rgba = t.clone().seen_as("mono").negative.into();
        assert!((grey.r - grey.g).abs() < 0.01 && (grey.g - grey.b).abs() < 0.01);
        // Le rouge et le vert se rapprochent en deutéranopie.
        let gap = |t: &Theme| {
            let (p, n): (Rgba, Rgba) = (t.positive.into(), t.negative.into());
            (p.r - n.r).abs() + (p.g - n.g).abs()
        };
        assert!(gap(&t.clone().seen_as("deuter")) < gap(&t));
    }

    #[test]
    fn easing_matches_css_endpoints_and_shape() {
        assert!(motion::ease(0.0).abs() < 1e-4);
        assert!((motion::ease(1.0) - 1.0).abs() < 1e-4);
        // Sortie rapide : à mi-course l’animation a déjà fait plus de 85 % du chemin.
        assert!(motion::ease(0.5) > 0.85);
    }
}
