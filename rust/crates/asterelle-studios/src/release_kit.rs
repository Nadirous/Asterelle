//! « Kit de sortie du jeu.zip » (`package` de la 0.8.2) : présentation, miniature et icône en PNG,
//! crédits tirés de Ressources du jeu, note de version et version jouable du dossier.
//!
//! La miniature suit `GC` : image en plein cadre (`full`), titre à gauche sur fond prune (`side`)
//! ou titre en bas sur un dégradé sombre (`low`) ; l’icône est l’image recadrée en 512 × 512.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use anyhow::{Result, bail};
use image::{DynamicImage, Rgb, RgbImage, imageops::FilterType};
use serde_json::Value;

use crate::game_release::availability;

pub const MISSING: &str = "Renseigne le titre, la description, la version jouable, les commandes et la note de version.";
pub const NO_PICTURE: &str = "Choisis une image locale dont les droits sont renseignés dans Ressources du jeu.";
pub const FILE_NAME: &str = "Kit de sortie du jeu.zip";

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

/// `UC` : l’image couvre le rectangle, centrée, le surplus coupé.
fn cover(canvas: &mut RgbImage, picture: &DynamicImage, x: u32, y: u32, w: u32, h: u32) {
    let (iw, ih) = (picture.width().max(1) as f32, picture.height().max(1) as f32);
    let scale = (w as f32 / iw).max(h as f32 / ih);
    let (sw, sh) = (((iw * scale).round() as u32).max(w), ((ih * scale).round() as u32).max(h));
    let resized = picture.resize_exact(sw, sh, FilterType::Triangle).into_rgb8();
    let (ox, oy) = ((sw - w) / 2, (sh - h) / 2);
    for dy in 0..h {
        for dx in 0..w {
            if let (Some(p), true) = (resized.get_pixel_checked(ox + dx, oy + dy), x + dx < canvas.width() && y + dy < canvas.height()) {
                canvas.put_pixel(x + dx, y + dy, *p);
            }
        }
    }
}

fn fill(canvas: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, color: [u8; 3]) {
    for py in y..(y + h).min(canvas.height()) {
        for px in x..(x + w).min(canvas.width()) {
            canvas.put_pixel(px, py, Rgb(color));
        }
    }
}

fn width<F: Font, SF: ScaleFont<F>>(font: &SF, text: &str) -> f32 {
    let mut total = 0.;
    let mut last = None;
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(prev) = last {
            total += font.kern(prev, id);
        }
        total += font.h_advance(id);
        last = Some(id);
    }
    total
}

/// `WC` : titre coupé en lignes de `max` pixels au plus, trois lignes, « … » si le titre continue.
#[allow(clippy::too_many_arguments)]
fn title(canvas: &mut RgbImage, font: &FontRef<'_>, text: &str, max: f32, size: f32, line: f32, x: f32, y: f32) {
    let scaled = font.as_scaled(PxScale::from(size));
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && width(&scaled, &format!("{current} {word}")) > max {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    let more = lines.len() > 3;
    for (i, l) in lines.iter().take(3).enumerate() {
        let shown = if i == 2 && more { format!("{l}…") } else { l.clone() };
        // `fillText(…, maxWidth)` resserre le texte trop large : même chose ici.
        let natural = width(&scaled, &shown);
        let squeeze = if natural > max { max / natural } else { 1. };
        let mut pen = x;
        let baseline = y + i as f32 * line + scaled.ascent();
        let mut last = None;
        for c in shown.chars() {
            let id = scaled.glyph_id(c);
            if let Some(prev) = last {
                pen += scaled.kern(prev, id) * squeeze;
            }
            let glyph = id.with_scale_and_position(PxScale { x: size * squeeze, y: size }, ab_glyph::point(pen, baseline));
            pen += scaled.h_advance(id) * squeeze;
            last = Some(id);
            if let Some(outline) = font.outline_glyph(glyph) {
                let b = outline.px_bounds();
                outline.draw(|gx, gy, cov| {
                    let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if px < 0 || py < 0 || px as u32 >= canvas.width() || py as u32 >= canvas.height() {
                        return;
                    }
                    let p = canvas.get_pixel_mut(px as u32, py as u32);
                    let ink: [u8; 3] = [0xff, 0xfb, 0xf5];
                    for k in 0..3 {
                        p.0[k] = (f32::from(p.0[k]) * (1. - cov) + f32::from(ink[k]) * cov).round() as u8;
                    }
                });
            }
        }
    }
}

/// `GC` : miniature (1920 × 1080 par défaut) ou icône (`icon`).
pub fn thumbnail(picture: &DynamicImage, text: &str, mode: &str, w: u32, h: u32, font: &[u8]) -> Result<RgbImage> {
    let font = FontRef::try_from_slice(font).map_err(|_| anyhow::anyhow!("Le rendu des miniatures est indisponible."))?;
    let mut canvas = RgbImage::new(w, h);
    let k = w as f32 / 1920.;
    let (wf, hf) = (w as f32, h as f32);
    match mode {
        "icon" | "full" => cover(&mut canvas, picture, 0, 0, w, h),
        "side" => {
            fill(&mut canvas, 0, 0, w, h, [0x23, 0x1d, 0x38]);
            let left = (wf * 0.43).round() as u32;
            cover(&mut canvas, picture, left, 0, w - left, h);
            fill(
                &mut canvas,
                (wf * 0.07).round() as u32,
                (hf * 0.2).round() as u32,
                (wf * 0.08).round() as u32,
                (hf * 0.008).round().max(1.) as u32,
                [0xe7, 0xe0, 0xfa],
            );
            title(&mut canvas, &font, text, wf * 0.32, 106. * k, 118. * k, wf * 0.07, hf * 0.3);
        }
        _ => {
            cover(&mut canvas, picture, 0, 0, w, h);
            let top = (hf * 0.44).round() as u32;
            let (from, to): (([u8; 3], f32), ([u8; 3], f32)) = (([0x1a, 0x14, 0x24], 0x91 as f32 / 255.), ([0x18, 0x12, 0x22], 1.));
            for y in top..h {
                let t = (y as f32 - hf * 0.44) / (hf * 0.56);
                let alpha = from.1 + (to.1 - from.1) * t;
                let color: Vec<f32> = (0..3).map(|i| f32::from(from.0[i]) + (f32::from(to.0[i]) - f32::from(from.0[i])) * t).collect();
                for x in 0..w {
                    let p = canvas.get_pixel_mut(x, y);
                    for i in 0..3 {
                        p.0[i] = (f32::from(p.0[i]) * (1. - alpha) + color[i] * alpha).round() as u8;
                    }
                }
            }
            title(&mut canvas, &font, text, wf * 0.84, 118. * k, 120. * k, wf * 0.075, hf * 0.55);
        }
    }
    Ok(canvas)
}

pub fn png(image: &RgbImage) -> Result<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

/// Contenu d’un kit prêt à archiver.
pub struct Kit<'a> {
    pub kit: &'a Value,
    pub platforms: &'a [Value],
    /// Ressources du jeu (`items`) pour les crédits.
    pub assets: &'a Value,
    /// Fichiers des images choisies pour la miniature et l’icône.
    pub thumbnail: Option<Vec<u8>>,
    pub icon: Option<Vec<u8>>,
    /// Version jouable du dossier : nom du fichier et contenu.
    pub build: Option<(String, Vec<u8>)>,
}

/// Vérifie la fiche comme `package` avant de lire les images.
pub fn ready(kit: &Value) -> Result<()> {
    let filled = |k| !s(kit, k).is_empty();
    if !(filled("title") && filled("summary") && filled("version") && filled("notes") && filled("commands") && (filled("build") || filled("url"))) {
        bail!(MISSING);
    }
    Ok(())
}

/// Fichiers du kit, dans l’ordre de la 0.8.2.
pub fn files(kit: Kit, font: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let k = kit.kit;
    ready(k)?;
    let (Some(thumb), Some(icon)) = (kit.thumbnail.as_ref(), kit.icon.as_ref()) else { bail!(NO_PICTURE) };
    let decode = |bytes: &[u8]| image::load_from_memory(bytes).map_err(|_| anyhow::anyhow!("L’image choisie n’a pas pu être lue."));
    let (thumb, icon) = (&decode(thumb)?, &decode(icon)?);
    let mode = if s(k, "mode").is_empty() { "full" } else { s(k, "mode") };
    let miniature = png(&thumbnail(thumb, s(k, "title"), mode, 1920, 1080, font)?)?;
    let icone = png(&thumbnail(icon, s(k, "title"), "icon", 512, 512, font)?)?;
    let presentation = [
        availability(k, kit.platforms),
        "## Visuels".to_owned(),
        format!("![ {} ](Miniature.png)", s(k, "alternative")),
        format!("![ {} ](Icône.png)", s(k, "iconAlternative")),
    ]
    .join("\n\n");
    let credits = kit.assets["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let rights = if s(e, "rights").is_empty() { "Licence à renseigner" } else { s(e, "rights") };
            [format!("## {}", s(e, "title")), s(e, "author").to_owned(), rights.to_owned(), s(e, "source").to_owned(), s(e, "proof").to_owned()]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut out = vec![
        ("Présentation.md".to_owned(), presentation.into_bytes()),
        ("Miniature.png".to_owned(), miniature),
        ("Icône.png".to_owned(), icone),
        ("Crédits.md".to_owned(), format!("# Crédits\n\n{credits}").into_bytes()),
        ("Note de version.md".to_owned(), format!("# {}\n\n{}", s(k, "version"), s(k, "notes")).into_bytes()),
    ];
    if let Some((name, data)) = kit.build {
        out.push((format!("Version jouable/{name}"), data));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FONT: &[u8] = include_bytes!("../../asterelle-ui/assets/fonts/Manrope-SemiBold.ttf");

    fn picture(color: [u8; 3]) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_pixel(64, 48, Rgb(color)))
    }

    fn inked(img: &RgbImage, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| img.get_pixel(x, y).0 == [0xff, 0xfb, 0xf5]).count()
    }

    #[test]
    fn thumbnails_follow_the_three_layouts_of_the_canvas() {
        let red = picture([200, 40, 40]);
        let low = thumbnail(&red, "Obby des lucioles", "low", 1920, 1080, FONT).unwrap();
        assert_eq!(low.get_pixel(5, 5).0, [200, 40, 40], "image en haut, sans voile");
        assert_eq!(low.get_pixel(5, 1079).0, [0x18, 0x12, 0x22], "dégradé opaque en bas");
        assert!(inked(&low, 144, 594, 1700, 760) > 2000, "titre posé en bas à gauche");
        let side = thumbnail(&red, "Obby des lucioles", "side", 1920, 1080, FONT).unwrap();
        assert_eq!(side.get_pixel(10, 10).0, [0x23, 0x1d, 0x38]);
        assert_eq!(side.get_pixel(140, 218).0, [0xe7, 0xe0, 0xfa], "trait au-dessus du titre");
        assert_eq!(side.get_pixel(1900, 500).0, [200, 40, 40], "image à droite");
        assert!(inked(&side, 134, 324, 760, 700) > 2000);
        let full = thumbnail(&red, "Obby des lucioles", "full", 1920, 1080, FONT).unwrap();
        assert_eq!(inked(&full, 0, 0, 1920, 1080), 0, "plein cadre sans titre");
        let icon = thumbnail(&red, "", "icon", 512, 512, FONT).unwrap();
        assert_eq!(icon.dimensions(), (512, 512));
        // Un titre trop long s’arrête à trois lignes.
        let long = "Un très long titre de jeu qui ne tient jamais sur trois lignes dans la colonne de gauche de la miniature";
        let side = thumbnail(&red, long, "side", 1920, 1080, FONT).unwrap();
        assert!(inked(&side, 134, 324 + 3 * 118, 760, 1080) == 0);
    }

    #[test]
    fn the_kit_holds_presentation_pictures_credits_notes_and_build() {
        let kit = json!({"title": "Phare", "summary": "Un jeu calme.", "version": "1.0", "notes": "Première version.", "commands": "Flèches",
            "build": "Projets/Jeux/Phare/jeu.html", "mode": "low", "alternative": "Un phare la nuit", "iconAlternative": "Le phare"});
        let assets = json!({"items": [{"title": "Écran titre", "author": "Mira", "rights": "CC BY 4.0"}, {"title": "Musique"}]});
        let make = |kit: &Value, pictures: bool| {
            files(
                Kit {
                    kit,
                    platforms: &[],
                    assets: &assets,
                    thumbnail: pictures.then(|| png(&picture([10, 80, 160]).into_rgb8()).unwrap()),
                    icon: pictures.then(|| png(&picture([10, 80, 160]).into_rgb8()).unwrap()),
                    build: Some(("jeu.html".into(), b"<p>jeu</p>".to_vec())),
                },
                FONT,
            )
        };
        assert_eq!(make(&json!({"title": "Phare"}), true).err().unwrap().to_string(), MISSING);
        assert_eq!(make(&kit, false).err().unwrap().to_string(), NO_PICTURE);
        let out = make(&kit, true).unwrap();
        let names: Vec<&str> = out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Présentation.md", "Miniature.png", "Icône.png", "Crédits.md", "Note de version.md", "Version jouable/jeu.html"]);
        let text = |i: usize| String::from_utf8(out[i].1.clone()).unwrap();
        assert!(text(0).starts_with("# Phare\n\nUn jeu calme."));
        assert!(text(0).ends_with("## Visuels\n\n![ Un phare la nuit ](Miniature.png)\n\n![ Le phare ](Icône.png)"));
        assert_eq!(text(3), "# Crédits\n\n## Écran titre\n\nMira\n\nCC BY 4.0\n\n## Musique\n\nLicence à renseigner");
        assert_eq!(text(4), "# 1.0\n\nPremière version.");
        let mini = image::load_from_memory(&out[1].1).unwrap();
        let icon = image::load_from_memory(&out[2].1).unwrap();
        assert_eq!((mini.width(), mini.height()), (1920, 1080));
        assert_eq!((icon.width(), icon.height()), (512, 512));
    }
}
