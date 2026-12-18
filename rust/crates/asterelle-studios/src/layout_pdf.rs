//! PDF imprimable d'une mise en page (`printableLayout` de 0.8.2).
//!
//! Une page par plan, aux dimensions du plan (1 px = 0,75 pt) plus le fond perdu,
//! avec TrimBox et BleedBox. Les polices Liberation sont intégrées en entier
//! (CIDFontType2, Identity-H) avec une table ToUnicode pour garder le texte copiable.

use crate::layout::{self, Book, Flow, Style};
use ab_glyph::{Font, FontRef, GlyphId};
use flate2::{Compression, write::ZlibEncoder};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::LazyLock;

pub const SANS: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
pub const SERIF: &[u8] = include_bytes!("../fonts/LiberationSerif-Regular.ttf");
pub const MONO: &[u8] = include_bytes!("../fonts/LiberationMono-Regular.ttf");
pub const IMAGE_ERROR: &str = "Une image liée n’a pas pu être ouverte.";
const PT: f64 = 0.75;

static FACES: LazyLock<[FontRef<'static>; 3]> =
    LazyLock::new(|| [SANS, SERIF, MONO].map(|b| FontRef::try_from_slice(b).expect("police Liberation intégrée")));

fn slot(key: &str) -> usize {
    match key {
        "serif" => 1,
        "mono" => 2,
        _ => 0,
    }
}

pub fn font_bytes(key: &str) -> &'static [u8] {
    [SANS, SERIF, MONO][slot(key)]
}

pub fn face(key: &str) -> &'static FontRef<'static> {
    &FACES[slot(key)]
}

/// Largeur d'un texte au corps `size` (avance et crénage, comme `widthOfTextAtSize`).
pub fn width(key: &str, text: &str, size: f64) -> f64 {
    let f = face(key);
    let upem = f64::from(f.units_per_em().unwrap_or(2048.));
    let mut total = 0.;
    let mut prev: Option<GlyphId> = None;
    for c in text.chars() {
        let g = f.glyph_id(c);
        if let Some(p) = prev {
            total += f64::from(f.kern_unscaled(p, g));
        }
        total += f64::from(f.h_advance_unscaled(g));
        prev = Some(g);
    }
    total / upem * size
}

/// Mesure commune à l'aperçu et au PDF.
pub fn measure(text: &str, st: &Style) -> f64 {
    width(&st.font, text, st.size)
}

/// Le placement des textes avec les vraies polices.
pub fn flow(b: &Book) -> Flow {
    layout::flow(b, &measure)
}

fn n(v: f64) -> String {
    let r = (v * 10000.).round() / 10000.;
    if r == 0. { "0".into() } else { layout::js(r) }
}

fn rgb(hex: &str) -> String {
    let c = |i: usize| f64::from(u8::from_str_radix(hex.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0)) / 255.;
    format!("{} {} {}", n(c(1)), n(c(3)), n(c(5)))
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(data).ok();
    z.finish().unwrap_or_default()
}

struct Writer {
    objects: Vec<Option<Vec<u8>>>,
}

impl Writer {
    fn reserve(&mut self) -> usize {
        self.objects.push(None);
        self.objects.len()
    }

    fn set(&mut self, id: usize, body: impl Into<Vec<u8>>) {
        self.objects[id - 1] = Some(body.into());
    }

    fn add(&mut self, body: impl Into<Vec<u8>>) -> usize {
        let id = self.reserve();
        self.set(id, body);
        id
    }

    fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\nendstream");
        self.add(body)
    }

    fn finish(self, root: usize, info: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = vec![];
        for (i, o) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o.as_deref().unwrap_or(b"null"));
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        let mut t = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
        for o in offsets {
            let _ = writeln!(t, "{o:010} 00000 n ");
        }
        let _ = write!(t, "trailer\n<< /Size {} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n", self.objects.len() + 1);
        out.extend_from_slice(t.as_bytes());
        out
    }
}

/// Glyphes utilisés par police (pour les largeurs et la table ToUnicode).
#[derive(Default)]
struct Used(BTreeMap<String, BTreeMap<u16, char>>);

impl Used {
    fn encode(&mut self, key: &str, text: &str) -> String {
        let f = face(key);
        let map = self.0.entry(key.to_owned()).or_default();
        let mut hex = String::with_capacity(text.len() * 4);
        for c in text.chars() {
            let g = f.glyph_id(c).0;
            map.entry(g).or_insert(c);
            let _ = write!(hex, "{g:04X}");
        }
        hex
    }
}

struct Page {
    ops: String,
    trim: f64,
    height: f64,
}

impl Page {
    fn x(&self, v: f64) -> f64 {
        self.trim + v * PT
    }

    fn y(&self, v: f64, h: f64) -> f64 {
        self.trim + self.height - (v + h) * PT
    }
}

struct Graphics {
    states: Vec<(String, f64)>,
}

impl Graphics {
    fn alpha(&mut self, a: f64) -> String {
        let key = n(a);
        if let Some(i) = self.states.iter().position(|(k, _)| *k == key) {
            return format!("/GS{i} gs ");
        }
        self.states.push((key, a));
        format!("/GS{} gs ", self.states.len() - 1)
    }
}

struct Picture {
    id: usize,
}

fn embed_image(w: &mut Writer, source: &str) -> Result<usize, String> {
    let bytes = layout::asset_bytes(source);
    let img = image::load_from_memory(&bytes).map_err(|_| IMAGE_ERROR.to_owned())?;
    let (width, height) = (img.width(), img.height());
    if source.starts_with("data:image/jpeg") {
        let space = if img.color().channel_count() == 1 { "/DeviceGray" } else { "/DeviceRGB" };
        if img.color().channel_count() <= 3 {
            let dict = format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace {space} /BitsPerComponent 8 /Filter /DCTDecode");
            return Ok(w.stream(&dict, &bytes));
        }
    }
    let rgba = img.to_rgba8();
    let rgb: Vec<u8> = rgba.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let alpha: Vec<u8> = rgba.pixels().map(|p| p[3]).collect();
    let mask = if alpha.iter().any(|a| *a < 255) {
        let dict = format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode");
        format!(" /SMask {} 0 R", w.stream(&dict, &deflate(&alpha)))
    } else {
        String::new()
    };
    let dict = format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode{mask}");
    Ok(w.stream(&dict, &deflate(&rgb)))
}

const KAPPA: f64 = 0.5522847498307936;

fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> String {
    let (ox, oy) = (rx * KAPPA, ry * KAPPA);
    format!(
        "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c f\n",
        n(cx - rx),
        n(cy),
        n(cx - rx),
        n(cy + oy),
        n(cx - ox),
        n(cy + ry),
        n(cx),
        n(cy + ry),
        n(cx + ox),
        n(cy + ry),
        n(cx + rx),
        n(cy + oy),
        n(cx + rx),
        n(cy),
        n(cx + rx),
        n(cy - oy),
        n(cx + ox),
        n(cy - ry),
        n(cx),
        n(cy - ry),
        n(cx - ox),
        n(cy - ry),
        n(cx - rx),
        n(cy - oy),
        n(cx - rx),
        n(cy)
    )
}

/// `S` : le PDF de tous les plans.
pub fn printable(b: &Book) -> Result<Vec<u8>, String> {
    let fl = flow(b);
    let id = &b.identity;
    let mut w = Writer { objects: vec![] };
    let catalog = w.reserve();
    let pages = w.reserve();
    let resources = w.reserve();
    let mut used = Used::default();
    let mut gfx = Graphics { states: vec![] };
    let mut pictures: HashMap<String, Picture> = HashMap::new();
    let mut kids = vec![];
    let fonts: Vec<String> = {
        let mut f = vec![id.title.clone()];
        if id.body != id.title {
            f.push(id.body.clone());
        }
        f
    };
    let font_ref = |key: &str| format!("/F{}", fonts.iter().position(|f| f == key).unwrap_or(0));
    for (index, bd) in b.boards.iter().enumerate() {
        let (pw, ph, bleed) = (bd.width * PT, bd.height * PT, bd.bleed * PT);
        let mut page = Page { ops: String::new(), trim: bleed, height: ph };
        let _ = writeln!(page.ops, "{} rg 0 0 {} {} re f", rgb(&id.background), n(pw + 2. * bleed), n(ph + 2. * bleed));
        let mut text = |page: &mut Page, gfx: &mut Graphics, s: &str, st: &Style, x: f64, y: f64, color: &str, alpha: f64| {
            let hex = used.encode(&st.font, s);
            let gs = if alpha < 1. { gfx.alpha(alpha) } else { String::new() };
            let _ = writeln!(
                page.ops,
                "q {gs}{} rg BT {} {} Tf 1 0 0 1 {} {} Tm <{hex}> Tj ET Q",
                rgb(color),
                font_ref(&st.font),
                n(st.size * PT),
                n(page.x(x)),
                n(page.y(y, 0.))
            );
        };
        if bd.content == "contents" {
            let title = layout::style(id, "title");
            let body = layout::style(id, "body");
            let (left, right) = layout::margins(bd, index);
            text(&mut page, &mut gfx, "Sommaire", &title, left, id.space + title.size, &id.text, 1.);
            for (i, (name, num)) in layout::contents(&b.boards).into_iter().enumerate() {
                let y = 2. * id.space + title.size + body.size + i as f64 * (body.size + 10.);
                let num = num.to_string();
                text(&mut page, &mut gfx, &name, &body, left, y, &id.text, 1.);
                text(&mut page, &mut gfx, &num, &body, bd.width - right - width(&body.font, &num, body.size), y, &id.text, 1.);
            }
        }
        for el in &bd.elements {
            let color = el.fill(id).to_owned();
            let (x, y, ew, eh, a) = (el.x, el.y, el.w, el.h, el.opacity);
            if a == 0. {
                continue;
            }
            let gs = if a < 1. { gfx.alpha(a) } else { String::new() };
            match el.kind.as_str() {
                "rect" => {
                    let _ = writeln!(page.ops, "q {gs}{} rg {} {} {} {} re f Q", rgb(&color), n(page.x(x)), n(page.y(y, eh)), n(ew * PT), n(eh * PT));
                }
                "ellipse" => {
                    let path = ellipse(page.x(x + ew / 2.), page.y(y + eh / 2., 0.), ew * PT / 2., eh * PT / 2.);
                    let _ = writeln!(page.ops, "q {gs}{} rg {path}Q", rgb(&color));
                }
                "line" => {
                    let _ = writeln!(
                        page.ops,
                        "q {gs}{} RG 2.25 w {} {} m {} {} l S Q",
                        rgb(&color),
                        n(page.x(x)),
                        n(page.y(y, 0.)),
                        n(page.x(x + ew)),
                        n(page.y(y + eh, 0.))
                    );
                }
                "text" => {
                    if let Some(fr) = fl.frame(&el.id) {
                        let st = Style { font: fr.font.clone(), size: fr.size };
                        for (i, line) in fr.lines.iter().enumerate() {
                            text(&mut page, &mut gfx, line, &st, x, y + fr.size + i as f64 * fr.line_height, &color, a);
                        }
                    }
                }
                "image" => {
                    let Some(asset) = b.asset(&el.asset) else { continue };
                    if !pictures.contains_key(&asset.id) {
                        let pid = embed_image(&mut w, &asset.source)?;
                        pictures.insert(asset.id.clone(), Picture { id: pid });
                    }
                    let name = format!("/Im{}", pictures[&asset.id].id);
                    let _ = writeln!(page.ops, "q {gs}{} 0 0 {} {} {} cm {name} Do Q", n(ew * PT), n(eh * PT), n(page.x(x)), n(page.y(y, eh)));
                }
                _ => {}
            }
        }
        let content = w.stream("/Filter /FlateDecode", &deflate(page.ops.as_bytes()));
        let full = (n(pw + 2. * bleed), n(ph + 2. * bleed));
        let page_id = w.add(format!(
            "<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 {a} {b}] /BleedBox [0 0 {a} {b}] /TrimBox [{t} {t} {r} {u}] /Resources {resources} 0 R /Contents {content} 0 R >>",
            a = full.0,
            b = full.1,
            t = n(bleed),
            r = n(bleed + pw),
            u = n(bleed + ph)
        ));
        kids.push(page_id);
    }
    let mut font_dict = String::new();
    for (i, key) in fonts.iter().enumerate() {
        let fid = embed_font(&mut w, key, used.0.get(key));
        let _ = write!(font_dict, "/F{i} {fid} 0 R ");
    }
    let states: String = gfx.states.iter().enumerate().map(|(i, (k, _))| format!("/GS{i} << /Type /ExtGState /ca {k} /CA {k} >> ")).collect();
    let images: String = pictures.values().map(|p| format!("/Im{0} {0} 0 R ", p.id)).collect();
    w.set(resources, format!("<< /ProcSet [/PDF /Text /ImageB /ImageC] /Font << {font_dict}>> /ExtGState << {states}>> /XObject << {images}>> >>"));
    let list: String = kids.iter().map(|k| format!("{k} 0 R ")).collect();
    w.set(pages, format!("<< /Type /Pages /Kids [{list}] /Count {} >>", kids.len()));
    w.set(catalog, format!("<< /Type /Catalog /Pages {pages} 0 R >>"));
    let info = w.add("<< /Producer (Asterelle) /Creator (Asterelle) /Title (Mise en page) >>");
    Ok(w.finish(catalog, info))
}

fn embed_font(w: &mut Writer, key: &str, used: Option<&BTreeMap<u16, char>>) -> usize {
    let f = face(key);
    let upem = f64::from(f.units_per_em().unwrap_or(2048.));
    let scale = |v: f32| (f64::from(v) / upem * 1000.).round();
    let ps = layout::font_name(key).replace(' ', "");
    let bytes = font_bytes(key);
    let file = w.stream(&format!("/Filter /FlateDecode /Length1 {}", bytes.len()), &deflate(bytes));
    let flags = if key == "serif" { 34 } else { 32 } | if key == "mono" { 1 } else { 0 };
    let descriptor = w.add(format!(
        "<< /Type /FontDescriptor /FontName /{ps} /Flags {flags} /FontBBox [-1000 -1000 2000 2000] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
        scale(f.ascent_unscaled()),
        scale(f.descent_unscaled()),
        scale(f.ascent_unscaled() * 0.7),
    ));
    let mut widths = String::new();
    let mut cmap = String::new();
    let empty = BTreeMap::new();
    let used = used.unwrap_or(&empty);
    for (g, c) in used {
        let _ = write!(widths, "{g} [{}] ", scale(f.h_advance_unscaled(GlyphId(*g))));
        let mut units = [0u16; 2];
        let hex: String = c.encode_utf16(&mut units).iter().map(|u| format!("{u:04X}")).collect();
        let _ = writeln!(cmap, "<{g:04X}> <{hex}>");
    }
    let to_unicode = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{} beginbfchar\n{cmap}endbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n",
        used.len()
    );
    let uni = w.stream("/Filter /FlateDecode", &deflate(to_unicode.as_bytes()));
    let cid = w.add(format!(
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{ps} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /CIDToGIDMap /Identity /W [{widths}] >>"
    ));
    w.add(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{ps} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {uni} 0 R >>"))
}
