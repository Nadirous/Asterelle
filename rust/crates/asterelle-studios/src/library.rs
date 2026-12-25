//! « Documents de référence » (classe `o7` de la 0.8.2) : PDF et scans gardés dans le profil,
//! un dossier par coffre, avec leur texte indexé, leurs étiquettes et leurs annotations.
//! Le fichier importé est copié ; ni l’original ni le coffre ne sont touchés.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use asterelle_core::disk::atomic_write;
use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::hayro_syntax::{Pdf, page::Page};
use hayro::hayro_interpret::{BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, interpret_page};
use hayro::kurbo::{Affine, BezPath, Point};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_BYTES: usize = 38_000_000;
pub const MAX_MARKS: usize = 200;
pub const MAX_INDEXED_PAGES: usize = 160;
/// Texte gardé par page et par document.
const MAX_PAGE_TEXT: usize = 12_000;
const MAX_TEXT: usize = 600_000;
/// Texte d’un scan reconnu.
pub const MAX_SCAN_TEXT: usize = 16_000;
/// Plus grand côté d’une page dessinée, en pixels.
const MAX_SIDE: f32 = 1500.;

pub const BAD_SIZE: &str = "Choisis un document lisible de moins de 38 Mo.";
pub const BAD_KIND: &str = "Choisis un PDF ou un scan PNG, JPG ou WebP.";
pub const BAD_SCAN: &str = "Le scan ne peut pas être ouvert.";
pub const BAD_PDF: &str = "Le PDF ne peut pas être lu. Il est peut-être abîmé ou protégé par un mot de passe.";
pub const BAD_PAGE: &str = "Cette page ne peut pas être affichée.";
pub const TOO_MANY_MARKS: &str = "Ce document contient déjà 200 annotations.";
pub const NOT_SAVED: &str = "Le document n’a pas pu être enregistré.";
pub const GONE: &str = "Le fichier du document est introuvable dans ta bibliothèque.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pdf,
    Scan,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageText {
    pub page: usize,
    pub text: String,
}

/// Annotation posée sur une page, en pour cent de sa largeur et de sa hauteur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub x: u8,
    pub y: u8,
    pub text: String,
    pub page: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub name: String,
    pub title: String,
    pub count: usize,
    #[serde(default)]
    pub pages: Vec<PageText>,
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub tags: String,
}

impl Document {
    pub fn text(&self, page: usize) -> &str {
        self.pages.iter().find(|p| p.page == page).map_or("", |p| p.text.as_str())
    }

    pub fn marks_on(&self, page: usize) -> impl Iterator<Item = &Mark> {
        self.marks.iter().filter(move |m| m.page == page)
    }

    /// « 12 pages » ou « Scan », puis les étiquettes.
    pub fn summary(&self) -> String {
        let what = match self.kind {
            Kind::Pdf if self.count > 1 => format!("{} pages", self.count),
            Kind::Pdf => "1 page".into(),
            Kind::Scan => "Scan".into(),
        };
        if self.tags.is_empty() { what } else { format!("{what} · {}", self.tags) }
    }

    pub fn set_tags(&mut self, tags: &str) {
        self.tags = tags.trim().chars().take(160).collect();
    }

    /// Ajoute une annotation ; un texte vide ne fait rien.
    pub fn annotate(&mut self, page: usize, (x, y): (u8, u8), text: &str) -> Result<bool, String> {
        let text: String = text.trim().chars().take(350).collect();
        if text.is_empty() {
            return Ok(false);
        }
        if self.marks.len() >= MAX_MARKS {
            return Err(TOO_MANY_MARKS.into());
        }
        self.marks.push(Mark { x: x.clamp(2, 98), y: y.clamp(2, 98), text, page });
        Ok(true)
    }

    pub fn set_text(&mut self, page: usize, text: &str) {
        self.pages.retain(|p| p.page != page);
        self.pages.push(PageText { page, text: text.chars().take(MAX_SCAN_TEXT).collect() });
    }

    /// Chaque mot cherché se trouve dans le titre, le fichier, les étiquettes ou le texte (`a7`).
    pub fn matches(&self, query: &str) -> bool {
        let mut all = format!("{} {} {}", self.title, self.name, self.tags);
        for p in &self.pages {
            all.push(' ');
            all.push_str(&p.text);
        }
        let all = plain(&all);
        plain(query.trim()).split_whitespace().all(|w| all.contains(w))
    }

    /// Première page dont le texte contient tous les mots cherchés.
    pub fn page_with(&self, query: &str) -> Option<usize> {
        let query = plain(query.trim());
        if query.is_empty() {
            return None;
        }
        self.pages.iter().filter(|p| query.split_whitespace().all(|w| plain(&p.text).contains(w))).map(|p| p.page).min()
    }

    /// Note créée avec une page : titre du fichier et contenu.
    pub fn note(&self, page: usize) -> (String, String) {
        (format!("{} - page {page}", self.title), format!("# {} · page {page}\n\n{}\n", self.title, self.text(page)))
    }
}

/// Sans accents ni majuscules (`i7`).
fn plain(s: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    s.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// Image d’une page, en RVBA.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Dossier de la bibliothèque d’un coffre, dans le profil.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelf {
    dir: PathBuf,
}

impl Shelf {
    pub fn new(profile: &Path, vault: &str) -> Self {
        let digest = Sha256::digest(vault.as_bytes());
        let name: String = digest.iter().take(12).map(|b| format!("{b:02x}")).collect();
        Self { dir: profile.join("Documents de référence").join(name) }
    }

    fn file(&self, id: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{id}.{ext}"))
    }

    /// Documents classés par titre ; une fiche illisible est laissée en place et ignorée.
    pub fn list(&self) -> Vec<Document> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return vec![] };
        let mut rows: Vec<Document> = entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| {
                let d: Document = serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()?;
                // L’identifiant sert de nom de fichier : il ne vient que d’un UUID.
                (uuid::Uuid::parse_str(&d.id).is_ok() && e.path().file_stem().is_some_and(|s| s == d.id.as_str())).then_some(d)
            })
            .collect();
        sort(&mut rows);
        rows
    }

    pub fn save(&self, d: &Document) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|_| NOT_SAVED)?;
        let raw = serde_json::to_vec(d).map_err(|_| NOT_SAVED)?;
        atomic_write(&self.file(&d.id, "json"), &raw, || Ok(())).map_err(|_| NOT_SAVED.into())
    }

    /// Contenu du document importé.
    pub fn bytes(&self, d: &Document) -> Result<Vec<u8>, String> {
        std::fs::read(self.file(&d.id, "doc")).map_err(|_| GONE.into())
    }

    /// Copie le document puis écrit sa fiche ; `progress(page, total)` suit l’indexation d’un PDF.
    pub fn import(&self, name: &str, bytes: Vec<u8>, progress: &mut dyn FnMut(usize, usize)) -> Result<Document, String> {
        let d = read_document(name, &bytes, progress)?;
        std::fs::create_dir_all(&self.dir).map_err(|_| NOT_SAVED)?;
        let file = self.file(&d.id, "doc");
        atomic_write(&file, &bytes, || Ok(())).map_err(|_| NOT_SAVED)?;
        if let Err(e) = self.save(&d) {
            let _ = std::fs::remove_file(file);
            return Err(e);
        }
        Ok(d)
    }
}

pub fn sort(rows: &mut [Document]) {
    rows.sort_by_cached_key(|d| (plain(&d.title), d.title.clone()));
}

/// Contrôle et indexe un document sans rien écrire.
pub fn read_document(name: &str, bytes: &[u8], progress: &mut dyn FnMut(usize, usize)) -> Result<Document, String> {
    if bytes.len() > MAX_BYTES || bytes.len() < 24 {
        return Err(BAD_SIZE.into());
    }
    let pdf = bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-");
    let scan = image::guess_format(bytes).is_ok_and(|f| matches!(f, image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP));
    let title = Path::new(name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| name.to_owned());
    let mut d = Document {
        id: uuid::Uuid::new_v4().to_string(),
        kind: if pdf { Kind::Pdf } else { Kind::Scan },
        name: name.to_owned(),
        title,
        count: 1,
        pages: vec![],
        marks: vec![],
        tags: String::new(),
    };
    if pdf {
        let file = PdfFile::open(bytes.to_vec())?;
        d.count = file.count();
        let total = d.count.min(MAX_INDEXED_PAGES);
        let mut left = MAX_TEXT;
        for page in 1..=total {
            let text: String = file.text(page).chars().take(left.min(MAX_PAGE_TEXT)).collect();
            left -= text.chars().count();
            if !text.is_empty() {
                d.pages.push(PageText { page, text });
            }
            progress(page, total);
            if left == 0 {
                break;
            }
        }
    } else if scan {
        decode_scan(bytes)?;
    } else {
        return Err(BAD_KIND.into());
    }
    Ok(d)
}

fn decode_scan(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|_| BAD_SCAN)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|_| BAD_SCAN.into())
}

/// Page d’un document prête à afficher. À appeler hors du fil de l’interface.
pub fn picture(kind: Kind, bytes: Vec<u8>, page: usize) -> Result<Picture, String> {
    match kind {
        Kind::Pdf => PdfFile::open(bytes)?.render(page),
        Kind::Scan => {
            let image = decode_scan(&bytes)?;
            let side = image.width().max(image.height());
            let max = MAX_SIDE as u32;
            let image = if side > max { image.resize(max, max, image::imageops::FilterType::Triangle) } else { image };
            let rgba = image.to_rgba8();
            Ok(Picture { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() })
        }
    }
}

/// PDF ouvert. Un fichier abîmé donne une erreur, jamais un arrêt de l’application.
struct PdfFile(Pdf);

impl PdfFile {
    fn open(bytes: Vec<u8>) -> Result<Self, String> {
        let pdf = catch_unwind(AssertUnwindSafe(|| Pdf::new(Arc::new(bytes)).ok().filter(|p| !p.pages().is_empty()))).ok().flatten();
        pdf.map(Self).ok_or_else(|| BAD_PDF.into())
    }

    fn count(&self) -> usize {
        self.0.pages().len()
    }

    /// Texte de la page, une ligne par ligne imprimée.
    fn text(&self, page: usize) -> String {
        catch_unwind(AssertUnwindSafe(|| self.0.pages().get(page - 1).map(page_text).unwrap_or_default())).unwrap_or_default()
    }

    fn render(&self, page: usize) -> Result<Picture, String> {
        let drawn = catch_unwind(AssertUnwindSafe(|| {
            let page = self.0.pages().get(page.checked_sub(1)?)?;
            let (w, h) = page.render_dimensions();
            let side = w.max(h);
            if !(side.is_finite() && w > 0. && h > 0.) {
                return None;
            }
            let scale = (MAX_SIDE / side).min(3.);
            if w * scale < 1. || h * scale < 1. {
                return None;
            }
            let map = hayro::render(
                page,
                &RenderCache::new(),
                &InterpreterSettings::default(),
                &RenderSettings::default(),
                &PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE },
            );
            let (width, height) = (u32::from(map.width()), u32::from(map.height()));
            Some(Picture { width, height, rgba: map.data_as_u8_slice().to_vec() })
        }));
        drawn.ok().flatten().ok_or_else(|| BAD_PAGE.into())
    }
}

fn page_text<'a>(page: &'a Page<'a>) -> String {
    let transform = page.initial_transform(true);
    let (w, h) = page.render_dimensions();
    let transform = Affine::new(transform.as_coeffs());
    let bounds = hayro::kurbo::Rect::new(0., 0., f64::from(w), f64::from(h));
    let cache = InterpreterCache::new();
    let mut context = Context::new(transform, bounds, &cache, page.xref(), InterpreterSettings::default());
    let mut reader = TextReader::default();
    interpret_page(page, &mut context, &mut reader);
    reader.out.lines().map(str::trim).collect::<Vec<_>>().join("\n").trim().to_owned()
}

/// Lit les lettres d’une page et retrouve espaces et retours à la ligne d’après leur place.
#[derive(Default)]
struct TextReader {
    out: String,
    /// Dernière lettre : origine et taille du corps.
    last: Option<(Point, f64)>,
}

impl<'a> Device<'a> for TextReader {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        use hayro::hayro_interpret::hayro_cmap::BfString;
        for glyph in run.glyphs() {
            let Some(text) = glyph.as_unicode() else { continue };
            let text = match text {
                BfString::Char(c) => c.to_string(),
                BfString::String(s) => s,
            };
            let place = props.transform * glyph.transform();
            let at = place * Point::ORIGIN;
            // Le corps compte 1000 unités ; le bout de la lettre est inconnu ici, on l’estime à un demi-corps.
            let size = (place * Point::new(0., 1000.) - at).hypot().max(0.1);
            if let Some((from, _)) = self.last {
                if (at.y - from.y).abs() > size * 0.6 || at.x < from.x - size * 2. {
                    self.out.push('\n');
                } else if at.x - from.x > size * 1.1 && !self.out.ends_with(' ') {
                    self.out.push(' ');
                }
            }
            self.out.extend(text.chars().map(|c| if c.is_control() || c == '\u{a0}' { ' ' } else { c }));
            self.last = Some((at, size));
        }
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// PDF simple (Helvetica) pour les essais et la démonstration : une liste de lignes par page,
/// `(corps, texte)`.
pub fn sample_pdf(pages: &[&[(u32, &str)]]) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![];
    let kids: String = (0..pages.len()).map(|i| format!("{} 0 R ", 4 + i * 2)).collect();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).into_bytes());
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    for (i, lines) in pages.iter().enumerate() {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 5 + i * 2).into_bytes());
        let mut stream: Vec<u8> = b"BT\n".to_vec();
        let mut y = 780i32;
        for (size, text) in *lines {
            // L’interligne suit la ligne écrite : un titre ne touche pas la ligne du dessus.
            y -= (*size as i32 * 17) / 10;
            stream.extend(format!("/F1 {size} Tf 1 0 0 1 64 {y} Tm (").bytes());
            for c in text.chars() {
                match c {
                    '(' | ')' | '\\' => stream.extend([b'\\', c as u8]),
                    '’' => stream.push(0x92),
                    'œ' => stream.push(0x9c),
                    c if (c as u32) < 256 => stream.push(c as u32 as u8),
                    _ => stream.push(b'?'),
                }
            }
            stream.extend(b") Tj\n");
        }
        stream.extend(b"ET");
        let mut o = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        o.extend(stream);
        o.extend(b"\nendstream");
        objects.push(o);
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manual() -> Vec<u8> {
        sample_pdf(&[&[(24, "Optique géométrique"), (12, "La lumière se propage en ligne droite.")], &[(12, "Exercice 4 : l’indice du verre vaut 1,5.")]])
    }

    #[test]
    fn a_pdf_is_copied_indexed_searched_and_drawn() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = Shelf::new(dir.path(), "C:\\Notes");
        let mut steps = vec![];
        let mut d = shelf.import("Physique 1re.pdf", manual(), &mut |p, t| steps.push((p, t))).unwrap();
        assert_eq!(steps, [(1, 2), (2, 2)]);
        assert_eq!((d.kind, d.count, d.title.as_str(), d.summary().as_str()), (Kind::Pdf, 2, "Physique 1re", "2 pages"));
        assert_eq!(d.text(1), "Optique géométrique\nLa lumière se propage en ligne droite.");
        assert_eq!(d.text(2), "Exercice 4 : l’indice du verre vaut 1,5.");
        // Recherche sans accent, dans le titre, l’étiquette ou le texte.
        assert!(d.matches("LUMIERE geometrique") && d.matches("physique") && d.matches("") && !d.matches("mitochondrie"));
        assert_eq!((d.page_with("indice verre"), d.page_with("physique"), d.page_with(" ")), (Some(2), None, None));
        d.set_tags("  Première, optique ");
        assert_eq!(d.annotate(2, (40, 0), " Exercice à reprendre "), Ok(true));
        assert_eq!(d.annotate(2, (40, 0), "  "), Ok(false));
        assert_eq!(d.marks, [Mark { x: 40, y: 2, text: "Exercice à reprendre".into(), page: 2 }]);
        shelf.save(&d).unwrap();
        assert_eq!(shelf.list(), [d.clone()]);
        assert!(Shelf::new(dir.path(), "D:\\Autre").list().is_empty(), "un autre coffre a sa propre bibliothèque");
        assert_eq!(d.note(2), ("Physique 1re - page 2".into(), "# Physique 1re · page 2\n\nExercice 4 : l’indice du verre vaut 1,5.\n".into()));
        // La page dessinée porte de l’encre sur du papier blanc.
        let p = picture(d.kind, shelf.bytes(&d).unwrap(), 1).unwrap();
        assert_eq!(p.height, 1500);
        assert_eq!(&p.rgba[..4], &[255, 255, 255, 255]);
        let ink = p.rgba.chunks(4).filter(|c| c[0] < 90).count();
        assert!(ink > 2_000, "{ink} pixels foncés");
        assert_eq!(picture(d.kind, shelf.bytes(&d).unwrap(), 9).err().as_deref(), Some(BAD_PAGE));
    }

    #[test]
    fn scans_are_kept_and_other_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = Shelf::new(dir.path(), "v");
        let mut png = vec![];
        image::RgbaImage::from_pixel(3000, 600, image::Rgba([240, 230, 210, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let mut d = shelf.import("Page 12.png", png.clone(), &mut |_, _| {}).unwrap();
        assert_eq!((d.kind, d.count, d.summary().as_str()), (Kind::Scan, 1, "Scan"));
        let p = picture(d.kind, shelf.bytes(&d).unwrap(), 1).unwrap();
        assert_eq!((p.width, p.height), (1500, 300));
        d.set_text(1, "Texte reconnu");
        d.set_text(1, "Texte corrigé");
        assert_eq!((d.pages.len(), d.text(1)), (1, "Texte corrigé"));
        let refuse = |name: &str, bytes: Vec<u8>| shelf.import(name, bytes, &mut |_, _| {}).unwrap_err();
        assert_eq!(refuse("a.txt", b"un simple texte, pas un document".to_vec()), BAD_KIND);
        assert_eq!(refuse("vide.pdf", vec![]), BAD_SIZE);
        assert_eq!(refuse("coupé.png", png[..60].to_vec()), BAD_SCAN);
        assert_eq!(refuse("faux.pdf", b"%PDF-1.7 rien de lisible dans ce fichier".to_vec()), BAD_PDF);
        assert_eq!(shelf.list().len(), 1, "un refus ne laisse rien");
        assert_eq!(std::fs::read_dir(&shelf.dir).unwrap().count(), 2);
        std::fs::remove_file(shelf.file(&d.id, "doc")).unwrap();
        assert_eq!(shelf.bytes(&d).unwrap_err(), GONE);
    }

    #[test]
    fn damaged_pdfs_never_stop_the_application() {
        let good = manual();
        for step in 1..40 {
            let mut bad = good.clone();
            for i in (step * 7..bad.len()).step_by(step * 11) {
                bad[i] = bad[i].wrapping_add(step as u8);
            }
            if let Ok(d) = read_document("abîmé.pdf", &bad, &mut |_, _| {}) {
                let _ = picture(d.kind, bad, 1);
            }
            let _ = read_document("coupé.pdf", &good[..good.len() * step / 40], &mut |_, _| {});
        }
    }
}
