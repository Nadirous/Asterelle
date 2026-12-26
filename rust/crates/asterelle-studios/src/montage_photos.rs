//! Album photo d’un projet vidéo (`photos` du carnet de montage de la 0.8.2) : tri, recadrage,
//! balance des blancs, exposition du ciel, versions gardées, netteté comparée et planche PNG.

use image::{Rgba, RgbaImage, imageops};
use serde_json::{Value, json};

pub const TOO_MANY: &str = "Cet album dépasse 150 annotations.";
pub const NO_REFERENCE: &str = "Une photo a une référence illisible.";
pub const TWICE: &str = "Une photo figure deux fois dans l’album.";
/// Une planche tient 60 photos de 30 Mo au plus.
pub const ALBUM: usize = 60;
pub const FILE_BYTES: u64 = 30_000_000;

pub const FLAGS: [(&str, &str); 4] = [("none", "Aucune couleur"), ("keep", "Retenue"), ("review", "À revoir"), ("reject", "À écarter")];
pub const RATIOS: [(&str, &str); 4] = [("original", "Image entière"), ("square", "Carré · 1:1"), ("portrait", "Vertical · 4:5"), ("landscape", "Paysage · 16:9")];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub ratio: &'static str,
    /// Centre du cadre, en pour cent de l’image.
    pub x: i64,
    pub y: i64,
    /// Taille du cadre, en pour cent du plus grand cadre possible.
    pub size: i64,
    /// Gain de chaque canal, en pour cent.
    pub white: [i64; 3],
    pub sky: i64,
    pub horizon: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { ratio: "original", x: 50, y: 50, size: 100, white: [100; 3], sky: 0, horizon: 52 }
    }
}

fn whole(v: &Value, or: i64, min: i64, max: i64) -> i64 {
    match v {
        Value::Null => or,
        _ => v.as_f64().filter(|n| n.is_finite()).map_or(or, |n| n.clamp(min as f64, max as f64).round() as i64),
    }
}

fn known(list: &[(&'static str, &str)], v: &Value) -> Option<&'static str> {
    let id = v.as_str()?;
    list.iter().find(|(k, _)| *k == id).map(|(k, _)| *k)
}

impl Settings {
    /// `photoSettings`
    pub fn read(v: &Value) -> Self {
        Self {
            ratio: known(&RATIOS, &v["ratio"]).unwrap_or("original"),
            x: whole(&v["x"], 50, 0, 100),
            y: whole(&v["y"], 50, 0, 100),
            size: whole(&v["size"], 100, 20, 100),
            white: std::array::from_fn(|i| whole(&v["white"][i], 100, 30, 240)),
            sky: whole(&v["sky"], 0, -80, 80),
            horizon: whole(&v["horizon"], 52, 10, 90),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({ "ratio": self.ratio, "x": self.x, "y": self.y, "size": self.size, "white": self.white, "sky": self.sky, "horizon": self.horizon })
    }
}

/// Notes prises sur une photo ; l’image reste dans son fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub id: String,
    pub stars: i64,
    pub flag: &'static str,
    pub settings: Settings,
    pub history: Vec<Settings>,
}

impl Photo {
    pub fn new(id: &str) -> Self {
        Self { id: id.into(), stars: 0, flag: "none", settings: Settings::default(), history: Vec::new() }
    }

    fn to_json(&self) -> Value {
        json!({ "id": self.id, "stars": self.stars, "flag": self.flag, "settings": self.settings.to_json(), "history": self.history.iter().map(Settings::to_json).collect::<Vec<_>>() })
    }
}

/// Référence d’un fichier : nom, taille et date de modification en millisecondes.
pub fn reference(name: &str, size: u64, modified: u64) -> String {
    let short: String = name.chars().take(180).collect();
    format!("{short}|{size}|{modified}")
}

/// `photoBook`
pub fn read(v: Option<&Value>) -> Result<Vec<Photo>, &'static str> {
    let Some(v) = v.filter(|v| !v.is_null()) else { return Ok(Vec::new()) };
    let rows = v.as_array().filter(|a| a.len() <= 150).ok_or(TOO_MANY)?;
    let mut out: Vec<Photo> = Vec::new();
    for row in rows {
        let id: String = row["id"].as_str().unwrap_or("").chars().take(250).collect();
        if id.is_empty() {
            return Err(NO_REFERENCE);
        }
        if out.iter().any(|p| p.id == id) {
            return Err(TWICE);
        }
        out.push(Photo {
            id,
            stars: whole(&row["stars"], 0, 0, 5),
            flag: known(&FLAGS, &row["flag"]).unwrap_or("none"),
            settings: Settings::read(&row["settings"]),
            history: row["history"].as_array().map(|h| h.iter().take(15).map(Settings::read).collect()).unwrap_or_default(),
        });
    }
    Ok(out)
}

pub fn write(photos: &[Photo]) -> Value {
    photos.iter().map(Photo::to_json).collect::<Vec<_>>().into()
}

/// Enregistre une photo ; les anciens réglages passent dans les versions gardées s’ils changent.
pub fn save(photos: &mut Vec<Photo>, id: &str, stars: i64, flag: &'static str, settings: Settings) -> Result<(), &'static str> {
    let mut next = photos.iter().find(|p| p.id == id).cloned().unwrap_or_else(|| Photo::new(id));
    if next.settings != settings {
        next.history.insert(0, std::mem::replace(&mut next.settings, settings));
        next.history.truncate(15);
    }
    (next.stars, next.flag) = (stars.clamp(0, 5), flag);
    photos.retain(|p| p.id != id);
    if photos.len() >= 150 {
        return Err(TOO_MANY);
    }
    photos.push(next);
    Ok(())
}

/// Cadre gardé, en pixels de l’image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Photo lue dans le bon sens, au plus de `max` pixels de côté.
pub fn open(bytes: &[u8], max: u32) -> Option<RgbaImage> {
    use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
    let reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    if !matches!(reader.format()?, ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) {
        return None;
    }
    let mut decoder = reader.into_decoder().ok()?;
    let turn = decoder.orientation().ok()?;
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    if image.width().max(image.height()) > max {
        image = image.thumbnail(max, max);
    }
    image.apply_orientation(turn);
    Some(image.into_rgba8())
}

/// Fichier PNG d’une image.
pub fn png(image: &RgbaImage) -> Option<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// `photoCrop`
pub fn crop(width: u32, height: u32, s: &Settings) -> Frame {
    let (width, height) = (f64::from(width), f64::from(height));
    let ratio = match s.ratio {
        "square" => 1.,
        "portrait" => 0.8,
        "landscape" => 16. / 9.,
        _ => width / height,
    };
    let w = width.min(height * ratio) * s.size as f64 / 100.;
    let h = w / ratio;
    let x = (width * s.x as f64 / 100. - w / 2.).max(0.).min(width - w);
    let y = (height * s.y as f64 / 100. - h / 2.).max(0.).min(height - h);
    Frame { x, y, w, h }
}

/// `whiteGains` : gains qui rendent grise la couleur moyenne donnée.
pub fn white_gains(rgb: [f64; 3]) -> [i64; 3] {
    let mean = rgb.iter().sum::<f64>() / 3.;
    rgb.map(|v| (100. * mean / v.max(8.)).clamp(30., 240.).round() as i64)
}

/// Couleur moyenne d’un carré de 8 pixels autour d’un point de l’image.
pub fn sample(image: &RgbaImage, x: f64, y: f64) -> [f64; 3] {
    let left = (x - 4.).max(0.).min(f64::from(image.width().saturating_sub(8))) as u32;
    let top = (y - 4.).max(0.).min(f64::from(image.height().saturating_sub(8))) as u32;
    let (mut sum, mut n) = ([0.; 3], 0.);
    for py in top..(top + 8).min(image.height()) {
        for px in left..(left + 8).min(image.width()) {
            let p = image.get_pixel(px, py).0;
            for c in 0..3 {
                sum[c] += f64::from(p[c]);
            }
            n += 1.;
        }
    }
    sum.map(|s| s / f64::max(n, 1.))
}

/// `photoPixels` : balance des blancs, puis exposition des bleus au-dessus de l’horizon.
/// `top` et `span` situent le cadre dans l’image entière, entre 0 et 1.
pub fn develop(image: &mut RgbaImage, s: &Settings, top: f64, span: f64) {
    let (cutoff, height) = (s.horizon as f64 / 100., f64::from(image.height()));
    let white = s.white.map(|w| w as f64 / 100.);
    for (_, y, px) in image.enumerate_pixels_mut() {
        let within = top + f64::from(y) / height * span;
        let region = if within < cutoff { ((cutoff - within) * 12.).min(1.) } else { 0. };
        let [r, g, b] = [px.0[0], px.0[1], px.0[2]].map(f64::from);
        let mask = if s.sky == 0 { 0. } else { ((b - r - 5.) / 48.).clamp(0., 1.) * ((b - g + 10.) / 36.).clamp(0., 1.) * region };
        let exposure = 1. + s.sky as f64 * mask / 100.;
        for (c, v) in [r, g, b].into_iter().enumerate() {
            px.0[c] = (v * white[c] * exposure).clamp(0., 255.).round_ties_even() as u8;
        }
    }
}

/// Photo recadrée et retouchée, dont le plus grand côté fait au plus `max` pixels.
pub fn render(image: &RgbaImage, s: &Settings, max: u32) -> RgbaImage {
    let f = crop(image.width(), image.height(), s);
    let scale = (f64::from(max) / f.w.max(f.h)).min(1.);
    let (w, h) = (((f.w * scale).round() as u32).max(1), ((f.h * scale).round() as u32).max(1));
    let (x, y) = (f.x.round() as u32, f.y.round() as u32);
    let (cw, ch) = ((f.w.round() as u32).clamp(1, image.width() - x.min(image.width() - 1)), (f.h.round() as u32).clamp(1, image.height() - y.min(image.height() - 1)));
    let view = imageops::crop_imm(image, x, y, cw, ch);
    let mut out = if (w, h) == (cw, ch) { view.to_image() } else { imageops::thumbnail(&*view, w, h) };
    if s.sky != 0 || s.white != [100; 3] {
        develop(&mut out, s, f.y / f64::from(image.height()), f.h / f64::from(image.height()));
    }
    out
}

/// `photoSharpness` : variance du laplacien de la luminance.
pub fn sharpness(image: &RgbaImage) -> f64 {
    let (w, h) = image.dimensions();
    let luma: Vec<f64> = image.pixels().map(|p| 0.2126 * f64::from(p.0[0]) + 0.7152 * f64::from(p.0[1]) + 0.0722 * f64::from(p.0[2])).collect();
    let (mut total, mut square, mut count) = (0., 0., 0.);
    let width = w as usize;
    for y in 1..(h as usize).saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let i = y * width + x;
            let v = luma[i - 1] + luma[i + 1] + luma[i - width] + luma[i + width] - 4. * luma[i];
            total += v;
            square += v * v;
            count += 1.;
        }
    }
    if count == 0. { 0. } else { (square / count - (total / count).powi(2)).max(0.) }
}

/// Même zone et même échelle dans deux photos (`compare`) : point en pour cent, zoom de 1 à 7.
pub fn compare(a: &RgbaImage, b: &RgbaImage, x: f64, y: f64, zoom: f64) -> [(RgbaImage, f64); 2] {
    let side = f64::from(a.width().min(a.height()).min(b.width()).min(b.height())) / zoom.clamp(1., 7.);
    [a, b].map(|image| {
        let place = |at: f64, length: u32| (f64::from(length) * at / 100. - side / 2.).min(f64::from(length) - side).max(0.) as u32;
        let size = (side as u32).max(1);
        let view = imageops::crop_imm(image, place(x, image.width()), place(y, image.height()), size, size).to_image();
        let zone = imageops::resize(&view, 210, 210, imageops::FilterType::Triangle);
        let score = sharpness(&zone);
        (zone, score)
    })
}

/// Vignette 16:9 de la planche.
pub fn thumbnail(image: &RgbaImage) -> RgbaImage {
    let f = crop(image.width(), image.height(), &Settings { ratio: "landscape", ..Default::default() });
    let view = imageops::crop_imm(image, f.x as u32, f.y as u32, (f.w as u32).max(1), (f.h as u32).max(1));
    imageops::thumbnail(&*view, 240, 135)
}

/// Une case de la planche exportée.
pub struct Cell<'a> {
    pub thumb: &'a RgbaImage,
    pub name: &'a str,
    pub stars: i64,
    pub flag: &'a str,
}

/// Planche PNG : cinq colonnes au plus, le nom et la note sous chaque vignette dans la couleur du tri.
pub fn contact(cells: &[Cell], font: &[u8]) -> Option<RgbaImage> {
    let columns = cells.len().min(5) as u32;
    if columns == 0 {
        return None;
    }
    let font = ab_glyph::FontRef::try_from_slice(font).ok()?;
    let mut out = RgbaImage::from_pixel(columns * 220, (cells.len() as u32).div_ceil(columns) * 149 + 12, Rgba([0x25, 0x20, 0x39, 255]));
    for (i, cell) in cells.iter().enumerate() {
        let (x, y) = (i as u32 % columns * 220 + 10, i as u32 / columns * 149 + 12);
        imageops::overlay(&mut out, &imageops::resize(cell.thumb, 200, 112, imageops::FilterType::Triangle), x.into(), y.into());
        let ink = match cell.flag {
            "keep" => [0xa3, 0xef, 0xe1],
            "review" => [0xff, 0xd0, 0x96],
            "reject" => [0xff, 0xac, 0xc7],
            _ => [0xe9, 0xd8, 0xf6],
        };
        caption(&mut out, &font, &format!("{} · {}/5", cell.name, cell.stars), x as f32, y as f32 + 130., 200., ink);
    }
    Some(out)
}

/// Texte de 12 px sur une ligne, resserré pour tenir dans `max` pixels.
fn caption(out: &mut RgbaImage, font: &ab_glyph::FontRef, text: &str, x: f32, baseline: f32, max: f32, ink: [u8; 3]) {
    use ab_glyph::{Font, PxScale, ScaleFont};
    let width = |scale: PxScale| text.chars().map(|c| font.as_scaled(scale).h_advance(font.glyph_id(c))).sum::<f32>();
    let full = width(PxScale::from(14.));
    let scale = PxScale { x: 14. * (max / full.max(1.)).min(1.), y: 14. };
    let mut at = x;
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(g) = font.outline_glyph(id.with_scale_and_position(scale, ab_glyph::point(at, baseline))) {
            let b = g.px_bounds();
            g.draw(|gx, gy, cover| {
                let (px, py) = (b.min.x as i64 + i64::from(gx), b.min.y as i64 + i64::from(gy));
                if px >= 0 && py >= 0 && (px as u32) < out.width() && (py as u32) < out.height() {
                    let p = out.get_pixel_mut(px as u32, py as u32);
                    for k in 0..3 {
                        p.0[k] = (f32::from(p.0[k]) * (1. - cover) + f32::from(ink[k]) * cover) as u8;
                    }
                }
            });
        }
        at += font.as_scaled(scale).h_advance(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_album_is_read_with_the_reference_limits() {
        let album = read(Some(&json!([{ "id": "a.jpg|10|20", "stars": 9, "flag": "x", "settings": { "ratio": "square", "x": 120, "size": 3, "white": [10, 100, 500] }, "history": [{}] }]))).unwrap();
        let p = &album[0];
        assert_eq!((p.stars, p.flag, p.settings.ratio, p.settings.x, p.settings.size, p.settings.white, p.history.len()), (5, "none", "square", 100, 20, [30, 100, 240], 1));
        assert_eq!(read(Some(&write(&album))).unwrap(), album);
        assert_eq!(read(Some(&json!([{ "id": "a" }, { "id": "a" }]))), Err(TWICE));
        assert_eq!(read(Some(&json!([{}]))), Err(NO_REFERENCE));
        assert_eq!(read(Some(&json!({}))), Err(TOO_MANY));
        assert!(read(None).unwrap().is_empty());
    }

    #[test]
    fn a_changed_retouch_keeps_the_older_versions() {
        let mut album = Vec::new();
        for i in 1..=20 {
            save(&mut album, "a", 3, "keep", Settings { sky: i, ..Default::default() }).unwrap();
        }
        assert_eq!((album[0].history.len(), album[0].history[0].sky, album[0].settings.sky), (15, 19, 20));
        let same = album[0].settings.clone();
        save(&mut album, "a", 4, "review", same).unwrap();
        assert_eq!((album[0].history.len(), album[0].stars, album[0].flag, album.len()), (15, 4, "review", 1));
    }

    #[test]
    fn the_frame_stays_inside_the_picture() {
        let s = |ratio, x, y, size| Settings { ratio, x, y, size, ..Default::default() };
        assert_eq!(crop(1600, 900, &s("square", 50, 50, 100)), Frame { x: 350., y: 0., w: 900., h: 900. });
        assert_eq!(crop(1600, 900, &s("portrait", 100, 0, 50)), Frame { x: 1240., y: 0., w: 360., h: 450. });
        assert_eq!(crop(1000, 500, &s("original", 0, 100, 40)), Frame { x: 0., y: 300., w: 400., h: 200. });
        assert_eq!(render(&RgbaImage::new(1600, 900), &s("landscape", 50, 50, 100), 620).dimensions(), (620, 349));
    }

    #[test]
    fn white_balance_and_sky_change_only_what_they_target() {
        assert_eq!(white_gains([200., 100., 150.]), [75, 150, 100]);
        let mut img = RgbaImage::from_pixel(2, 10, Rgba([200, 100, 150, 255]));
        let white = white_gains(sample(&img, 1., 5.));
        develop(&mut img, &Settings { white, ..Default::default() }, 0., 1.);
        assert_eq!(img.get_pixel(0, 0).0, [150, 150, 150, 255]);
        // Le bleu du haut s’assombrit, le bas et les gris ne bougent pas.
        let mut img = RgbaImage::from_fn(2, 10, |x, _| if x == 0 { Rgba([60, 120, 220, 255]) } else { Rgba([120, 120, 120, 255]) });
        develop(&mut img, &Settings { sky: -50, ..Default::default() }, 0., 1.);
        assert_eq!(img.get_pixel(0, 0).0, [30, 60, 110, 255]);
        assert_eq!((img.get_pixel(1, 0).0[0], img.get_pixel(0, 9).0[2]), (120, 220));
    }

    #[test]
    fn a_blurred_picture_scores_lower_and_the_sheet_holds_every_photo() {
        let sharp = RgbaImage::from_fn(120, 80, |x, y| if (x / 4 + y / 4) % 2 == 0 { Rgba([255; 4]) } else { Rgba([0, 0, 0, 255]) });
        let soft = imageops::blur(&sharp, 2.);
        let [(zone, a), (_, b)] = compare(&sharp, &soft, 50., 50., 3.);
        assert!(a > b * 2. && zone.dimensions() == (210, 210), "{a} {b}");
        assert_eq!(sharpness(&RgbaImage::new(40, 40)), 0.);
        let thumb = thumbnail(&sharp);
        assert_eq!(thumb.dimensions(), (240, 135));
        let cells: Vec<Cell> = (0..7).map(|_| Cell { thumb: &thumb, name: "Une photo au nom vraiment très long.jpg", stars: 3, flag: "keep" }).collect();
        let sheet = contact(&cells, include_bytes!("../../asterelle-ui/assets/fonts/Manrope-Medium.ttf")).unwrap();
        assert_eq!(sheet.dimensions(), (1100, 310));
        assert!(sheet.pixels().any(|p| p.0[1] > 200 && p.0[0] < 200), "légende dans la couleur du tri");
        assert!(contact(&[], &[]).is_none());
    }
}
