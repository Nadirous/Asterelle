//! Aperçu de la « Scène 3D » (chunk `game-scene-view` de la 0.8.2) : maillages des volumes et des
//! modèles glTF, caméras, mesures, accrochage, export GLB et image calculée par le processeur.
//!
//! Les formes, l’encombrement (`setFromObject`), les mesures (`Fr`) et l’accrochage (`snap`) suivent
//! Three.js tel que la 0.8.2 l’emploie ; l’éclairage reprend le soleil et la lumière d’ambiance.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use base64::Engine;
use serde_json::{Value, json};

pub const BAD_MODEL: &str = "Impossible d’afficher ce modèle.";
pub const LOST_PART: &str = "Une pièce importée a disparu du modèle.";
pub const SNAP_OTHER: &str = "Choisis un autre objet de la scène.";
pub const SNAP_EMPTY: &str = "Une des formes ne contient aucun maillage.";
pub const SNAP_FAR: &str = "Cet accrochage placerait le volume au-delà de la zone de travail.";
/// Au-delà, les volumes restants sont dessinés par leur boîte pour garder l’aperçu fluide.
const DRAW_LIMIT: usize = 1_500_000;
const FAR: f64 = 200_000.;

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V3) -> V3 {
    let n = length(a);
    if n > 1e-12 { mul(a, 1. / n) } else { [0., 1., 0.] }
}
fn wide(a: [f32; 3]) -> V3 {
    a.map(f64::from)
}
fn thin(a: V3) -> [f32; 3] {
    a.map(|x| x as f32)
}

/// Triangle d’un maillage, dans le repère de la forme.
#[derive(Clone, Debug)]
pub struct Triangle {
    pub at: [[f32; 3]; 3],
    pub normals: [[f32; 3]; 3],
    pub uv: [[f32; 2]; 3],
    pub material: u16,
}

/// Image d’une matière : pixels pour l’aperçu et fichier d’origine pour l’export.
#[derive(Clone, Debug)]
pub struct Texture {
    pub pixels: image::RgbaImage,
    kind: &'static str,
    file: Vec<u8>,
}

/// Couleur linéaire et image éventuelle d’une matière.
#[derive(Clone, Debug, Default)]
pub struct Material {
    pub color: [f32; 3],
    pub image: Option<Arc<Texture>>,
    /// Matière glTF d’origine d’un modèle importé, reprise par l’export.
    source: Value,
}

impl Material {
    /// Matière glTF exportée ; `texture` désigne l’image déjà écrite.
    fn document(&self, texture: Option<usize>) -> Value {
        let c = self.color;
        let from = &self.source["pbrMetallicRoughness"];
        // Un modèle importé garde les valeurs implicites de glTF ; les volumes ont une matière mate.
        let default = if self.source.is_null() { [0., 0.72] } else { [1., 1.] };
        let mut pbr = json!({
            "baseColorFactor": [c[0], c[1], c[2], from["baseColorFactor"][3].as_f64().unwrap_or(1.)],
            "metallicFactor": from["metallicFactor"].as_f64().unwrap_or(default[0]),
            "roughnessFactor": from["roughnessFactor"].as_f64().unwrap_or(default[1]),
        });
        if let Some(i) = texture {
            pbr["baseColorTexture"] = json!({ "index": i });
        }
        let mut out = json!({ "pbrMetallicRoughness": pbr });
        for key in ["name", "alphaMode", "alphaCutoff", "doubleSided", "emissiveFactor"] {
            if let Some(v) = self.source.get(key) {
                out[key] = v.clone();
            }
        }
        out
    }
}

/// Maillage d’une forme.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub triangles: Vec<Triangle>,
    pub materials: Vec<Material>,
    /// Coins des boîtes de chaque maillage (la boîte d’un objet tourné part d’eux, comme Three.js).
    corners: Vec<V3>,
    /// Mémoire graphique estimée des tampons et des textures.
    pub bytes: u64,
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

static SRGB: LazyLock<Vec<u8>> = LazyLock::new(|| {
    (0..4096)
        .map(|i| {
            let c = i as f32 / 4095.;
            let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1. / 2.4) - 0.055 };
            (s * 255.).round() as u8
        })
        .collect()
});

static LINEAR: LazyLock<Vec<f32>> = LazyLock::new(|| (0..256).map(|i| linear(i as f32 / 255.)).collect());

fn encode(c: f32) -> u8 {
    SRGB[(c.clamp(0., 1.) * 4095.) as usize]
}

/// `#rrggbb` en couleur linéaire.
pub fn hex(s: &str) -> [f32; 3] {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    [(n >> 16) & 255, (n >> 8) & 255, n & 255].map(|b| LINEAR[b as usize])
}

/// Triangles d’une forme simple, comme les géométries de Three.js.
fn shape(kind: &str, sides: usize) -> (Vec<Triangle>, u64) {
    let mut out = Vec::new();
    let mut face = |p: [V3; 3], n: [V3; 3]| out.push(Triangle { at: p.map(thin), normals: n.map(thin), uv: [[0.; 2]; 3], material: 0 });
    let flat = |p: [V3; 3]| [unit(cross(sub(p[1], p[0]), sub(p[2], p[0]))); 3];
    let bytes: usize = match kind {
        "sphere" => {
            let (w, h) = (24usize, 16usize);
            let at = |x: usize, y: usize| {
                let (u, v) = (x as f64 / w as f64 * std::f64::consts::TAU, y as f64 / h as f64 * std::f64::consts::PI);
                [-0.5 * u.cos() * v.sin(), 0.5 * v.cos(), 0.5 * u.sin() * v.sin()]
            };
            for y in 0..h {
                for x in 0..w {
                    let (a, b, c, d) = (at(x + 1, y), at(x, y), at(x, y + 1), at(x + 1, y + 1));
                    if y != 0 {
                        face([a, b, d], [a, b, d].map(unit));
                    }
                    if y != h - 1 {
                        face([b, c, d], [b, c, d].map(unit));
                    }
                }
            }
            (w + 1) * (h + 1) * 32 + out.len() * 6
        }
        "column" => {
            let at = |i: usize, y: f64| {
                let a = i as f64 / sides as f64 * std::f64::consts::TAU;
                [0.5 * a.sin(), y, 0.5 * a.cos()]
            };
            for i in 0..sides {
                let (a, b, c, d) = (at(i, 0.5), at(i, -0.5), at(i + 1, -0.5), at(i + 1, 0.5));
                let n = |p: V3| unit([p[0], 0., p[2]]);
                face([a, b, d], [n(a), n(b), n(d)]);
                face([b, c, d], [n(b), n(c), n(d)]);
            }
            for i in 0..sides {
                face([at(i, 0.5), at(i + 1, 0.5), [0., 0.5, 0.]], [[0., 1., 0.]; 3]);
                face([at(i + 1, -0.5), at(i, -0.5), [0., -0.5, 0.]], [[0., -1., 0.]; 3]);
            }
            (6 * sides + 4) * 32 + out.len() * 6
        }
        "ramp" => {
            let p = |i: usize, z: f64| [[-0.5, -0.5, z], [0.5, -0.5, z], [0.5, 0.5, z]][i];
            let mut push = |t: [V3; 3]| face(t, flat(t));
            push([p(0, 0.5), p(1, 0.5), p(2, 0.5)]);
            push([p(2, -0.5), p(1, -0.5), p(0, -0.5)]);
            for i in 0..3 {
                let j = (i + 1) % 3;
                push([p(i, -0.5), p(j, -0.5), p(j, 0.5)]);
                push([p(i, -0.5), p(j, 0.5), p(i, 0.5)]);
            }
            out.len() * 3 * 32
        }
        _ => {
            for axis in 0..3 {
                for s in [1., -1.] {
                    let corner = |u: f64, v: f64| {
                        let mut p = [0.; 3];
                        p[axis] = 0.5 * s;
                        p[(axis + 1) % 3] = 0.5 * u * s;
                        p[(axis + 2) % 3] = 0.5 * v;
                        p
                    };
                    let (a, b, c, d) = (corner(-1., -1.), corner(1., -1.), corner(1., 1.), corner(-1., 1.));
                    face([a, b, c], flat([a, b, c]));
                    face([a, c, d], flat([a, c, d]));
                }
            }
            24 * 32 + 72
        }
    };
    (out, bytes as u64)
}

/// Matrice 4×4 en colonnes (glTF).
type M4 = [f64; 16];
const ID: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

fn product(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[(i / 4) * 4 + k]).sum())
}
fn apply(m: &M4, p: V3) -> V3 {
    std::array::from_fn(|i| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i])
}
/// Normale transformée : cofacteurs de la matrice 3×3.
fn turn(m: &M4, n: V3) -> V3 {
    let c = |i: usize| [m[i * 4], m[i * 4 + 1], m[i * 4 + 2]];
    let (x, y, z) = (c(0), c(1), c(2));
    let (a, b, d) = (cross(y, z), cross(z, x), cross(x, y));
    let sign = if dot(x, a) < 0. { -1. } else { 1. };
    unit(mul(add(add(mul(a, n[0]), mul(b, n[1])), mul(d, n[2])), sign))
}

fn numbers<const N: usize>(v: &Value, default: [f64; N]) -> [f64; N] {
    match v.as_array() {
        Some(a) if a.len() == N => std::array::from_fn(|i| a[i].as_f64().unwrap_or(default[i])),
        _ => default,
    }
}

fn local(node: &Value) -> M4 {
    if node["matrix"].is_array() {
        return numbers(&node["matrix"], ID);
    }
    let t = numbers(&node["translation"], [0.; 3]);
    let [x, y, z, w] = numbers(&node["rotation"], [0., 0., 0., 1.]);
    let s = numbers(&node["scale"], [1.; 3]);
    [
        (1. - 2. * (y * y + z * z)) * s[0],
        2. * (x * y + z * w) * s[0],
        2. * (x * z - y * w) * s[0],
        0.,
        2. * (x * y - z * w) * s[1],
        (1. - 2. * (x * x + z * z)) * s[1],
        2. * (y * z + x * w) * s[1],
        0.,
        2. * (x * z + y * w) * s[2],
        2. * (y * z - x * w) * s[2],
        (1. - 2. * (x * x + y * y)) * s[2],
        0.,
        t[0],
        t[1],
        t[2],
        1.,
    ]
}

/// Fichier glTF ouvert : document et tampons.
struct Gltf {
    doc: Value,
    buffers: Vec<Vec<u8>>,
}

fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let (_, body) = uri.split_once(";base64,")?;
    let body: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(body).ok()
}

impl Gltf {
    fn open(bytes: &[u8], format: &str) -> Option<Self> {
        let u32_at = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        let (doc, bin): (Value, Vec<u8>) = if format == "glb" {
            let len = u32_at(12)?;
            let doc = serde_json::from_slice(bytes.get(20..20usize.checked_add(len)?)?).ok()?;
            let at = 20 + len;
            let bin = u32_at(at).and_then(|n| bytes.get(at + 8..(at + 8).checked_add(n)?)).unwrap_or(&[]);
            (doc, bin.to_vec())
        } else {
            (serde_json::from_slice(bytes).ok()?, Vec::new())
        };
        let known = ["KHR_mesh_quantization", "KHR_materials_unlit", "KHR_texture_transform", "KHR_materials_emissive_strength", "KHR_materials_specular", "KHR_materials_ior"];
        let hard = doc["extensionsRequired"].as_array().is_some_and(|a| a.iter().any(|e| !e.as_str().is_some_and(|s| known.contains(&s))));
        if hard {
            return None;
        }
        let buffers = doc["buffers"]
            .as_array()
            .map(|a| a.iter().map(|b| b["uri"].as_str().map_or_else(|| Some(bin.clone()), data_uri)).collect::<Option<Vec<_>>>())
            .unwrap_or(Some(Vec::new()))?;
        Some(Self { doc, buffers })
    }

    fn view(&self, index: u64) -> Option<(&[u8], usize)> {
        let v = &self.doc["bufferViews"][index as usize];
        let start = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = v["byteLength"].as_u64()? as usize;
        let data = self.buffers.get(v["buffer"].as_u64()? as usize)?.get(start..start.checked_add(len)?)?;
        Some((data, v["byteStride"].as_u64().unwrap_or(0) as usize))
    }

    /// Valeurs d’un accesseur (`N` nombres par élément) et taille de son tampon.
    fn read<const N: usize>(&self, index: u64) -> Option<(Vec<[f64; N]>, u64)> {
        let a = &self.doc["accessors"][index as usize];
        let count = a["count"].as_u64()? as usize;
        let width = match a["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let kind = a["componentType"].as_u64()?;
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return None,
        };
        if width < N || count > 2_000_000 {
            return None;
        }
        let total = (count * width * size) as u64;
        let Some(view) = a["bufferView"].as_u64() else {
            return Some((vec![[0.; N]; count], total));
        };
        let (data, stride) = self.view(view)?;
        let stride = if stride == 0 { width * size } else { stride };
        let start = a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let normalized = a["normalized"].as_bool().unwrap_or(false);
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let row = data.get(start + i * stride..start + i * stride + width * size)?;
            out.push(std::array::from_fn(|k| {
                let b = &row[k * size..];
                match kind {
                    5120 => f64::from(b[0] as i8) / if normalized { 127. } else { 1. },
                    5121 => f64::from(b[0]) / if normalized { 255. } else { 1. },
                    5122 => f64::from(i16::from_le_bytes([b[0], b[1]])) / if normalized { 32767. } else { 1. },
                    5123 => f64::from(u16::from_le_bytes([b[0], b[1]])) / if normalized { 65535. } else { 1. },
                    5125 => f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                    _ => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                }
            }));
        }
        Some((out, total))
    }

    fn image(&self, texture: u64) -> Option<Texture> {
        let source = self.doc["textures"][texture as usize]["source"].as_u64()?;
        let img = &self.doc["images"][source as usize];
        let bytes = match img["uri"].as_str() {
            Some(u) => data_uri(u)?,
            None => self.view(img["bufferView"].as_u64()?)?.0.to_vec(),
        };
        let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(300_000_000);
        reader.limits(limits);
        let format = reader.format()?;
        let pixels = reader.decode().ok()?.to_rgba8();
        // glTF n’accepte que PNG et JPEG : les autres images sont réécrites en PNG.
        let (kind, file) = match format {
            image::ImageFormat::Png => ("image/png", bytes),
            image::ImageFormat::Jpeg => ("image/jpeg", bytes),
            _ => {
                let mut png = std::io::Cursor::new(Vec::new());
                pixels.write_to(&mut png, image::ImageFormat::Png).ok()?;
                ("image/png", png.into_inner())
            }
        };
        Some(Texture { pixels, kind, file })
    }

    fn mesh(&self, part: Option<&[usize]>) -> Result<Mesh, &'static str> {
        let doc = &self.doc;
        let mut out = Mesh { materials: vec![Material { color: [1.; 3], ..Material::default() }], ..Mesh::default() };
        let mut images: HashMap<u64, Option<Arc<Texture>>> = HashMap::new();
        for m in doc["materials"].as_array().into_iter().flatten() {
            let pbr = &m["pbrMetallicRoughness"];
            let c = numbers(&pbr["baseColorFactor"], [1.; 4]);
            let image = pbr["baseColorTexture"]["index"].as_u64().and_then(|i| images.entry(i).or_insert_with(|| self.image(i).map(Arc::new)).clone());
            out.materials.push(Material { color: thin([c[0], c[1], c[2]]), image, source: m.clone() });
        }
        for i in images.values().flatten() {
            out.bytes += (f64::from(i.pixels.width()) * f64::from(i.pixels.height()) * 4. * 4. / 3.).ceil() as u64;
        }
        let scene = doc["scene"].as_u64().unwrap_or(0) as usize;
        let roots: Vec<usize> = doc["scenes"][scene]["nodes"].as_array().into_iter().flatten().filter_map(|n| Some(n.as_u64()? as usize)).collect();
        let mut seen = std::collections::HashSet::new();
        let found = match part {
            Some([]) => return Err(LOST_PART),
            Some(path) => {
                let node = *roots.get(path[0]).ok_or(LOST_PART)?;
                self.walk(node, &ID, Some(&path[1..]), 0, &mut out, &mut seen)
            }
            None => roots.iter().try_for_each(|n| self.walk(*n, &ID, None, 0, &mut out, &mut seen)),
        };
        found.map(|()| out)
    }

    fn walk(
        &self,
        index: usize,
        parent: &M4,
        path: Option<&[usize]>,
        depth: usize,
        out: &mut Mesh,
        seen: &mut std::collections::HashSet<(u64, usize)>,
    ) -> Result<(), &'static str> {
        if depth > 64 || out.triangles.len() > 3_000_000 {
            return Err(BAD_MODEL);
        }
        let node = &self.doc["nodes"][index];
        let m = product(parent, &local(node));
        let mesh = node["mesh"].as_u64();
        let parts = mesh.and_then(|i| self.doc["meshes"][i as usize]["primitives"].as_array()).map_or(0, Vec::len);
        // Un maillage à plusieurs matières devient un groupe : ses morceaux passent avant les enfants.
        let group = if parts > 1 { parts } else { 0 };
        let children: Vec<usize> = node["children"].as_array().into_iter().flatten().filter_map(|n| Some(n.as_u64()? as usize)).collect();
        match path {
            Some([]) if parts == 1 => self.primitive(mesh.unwrap_or(0), 0, &m, out, seen),
            Some([]) => Err("Le chemin de cette pièce ne désigne plus un maillage."),
            Some([p, rest @ ..]) if *p < group => {
                if rest.is_empty() {
                    self.primitive(mesh.unwrap_or(0), *p, &m, out, seen)
                } else {
                    Err(LOST_PART)
                }
            }
            Some([p, rest @ ..]) => {
                let child = *children.get(p - group).ok_or(LOST_PART)?;
                self.walk(child, &m, Some(rest), depth + 1, out, seen)
            }
            None => {
                for p in 0..parts {
                    self.primitive(mesh.unwrap_or(0), p, &m, out, seen)?;
                }
                children.iter().try_for_each(|c| self.walk(*c, &m, None, depth + 1, out, seen))
            }
        }
    }

    fn primitive(&self, mesh: u64, part: usize, m: &M4, out: &mut Mesh, seen: &mut std::collections::HashSet<(u64, usize)>) -> Result<(), &'static str> {
        let p = &self.doc["meshes"][mesh as usize]["primitives"][part];
        let mode = p["mode"].as_u64().unwrap_or(4);
        if !(4..=6).contains(&mode) {
            return Ok(());
        }
        let attribute = |k: &str| p["attributes"][k].as_u64();
        let (points, mut bytes) = attribute("POSITION").and_then(|i| self.read::<3>(i)).ok_or(BAD_MODEL)?;
        let normals = attribute("NORMAL").and_then(|i| self.read::<3>(i));
        let uvs = attribute("TEXCOORD_0").and_then(|i| self.read::<2>(i));
        let indices: Vec<usize> = match p["indices"].as_u64() {
            Some(i) => {
                let (list, n) = self.read::<1>(i).ok_or(BAD_MODEL)?;
                bytes += n;
                list.iter().map(|x| x[0] as usize).collect()
            }
            None => (0..points.len()).collect(),
        };
        bytes += normals.as_ref().map_or(0, |n| n.1) + uvs.as_ref().map_or(0, |n| n.1);
        if seen.insert((mesh, part)) {
            out.bytes += bytes;
        }
        let list: Vec<[usize; 3]> = match mode {
            5 => (2..indices.len()).map(|i| if i % 2 == 0 { [indices[i - 2], indices[i - 1], indices[i]] } else { [indices[i], indices[i - 1], indices[i - 2]] }).collect(),
            6 => (2..indices.len()).map(|i| [indices[i - 1], indices[i], indices[0]]).collect(),
            _ => indices.as_chunks::<3>().0.to_vec(),
        };
        let material = p["material"].as_u64().map_or(0, |i| i as usize + 1);
        let material = if material < out.materials.len() { material as u16 } else { 0 };
        for t in list {
            let at = t.map(|i| points.get(i).copied());
            let [Some(a), Some(b), Some(c)] = at else {
                return Err(BAD_MODEL);
            };
            let at = [a, b, c].map(|p| apply(m, p));
            let flat = turn(m, unit(cross(sub(b, a), sub(c, a))));
            out.triangles.push(Triangle {
                at: at.map(thin),
                normals: t.map(|i| thin(normals.as_ref().and_then(|n| n.0.get(i)).map_or(flat, |n| turn(m, *n)))),
                uv: t.map(|i| uvs.as_ref().and_then(|n| n.0.get(i)).map_or([0.; 2], |u| u.map(|x| x as f32))),
                material,
            });
        }
        if let Some(b) = Bounds::of(points.iter().copied()) {
            out.corners.extend(b.corners().map(|c| apply(m, c)));
        }
        Ok(())
    }
}

/// Maillage d’une forme de la scène (`makeMesh`), réduit à une pièce si demandé.
pub fn mesh(form: &Value, part: Option<&Value>) -> Result<Mesh, &'static str> {
    let kind = form["shape"].as_str().unwrap_or("box");
    if kind == "model" {
        let bytes = form["data"].as_str().and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok()).ok_or(BAD_MODEL)?;
        let path: Option<Vec<usize>> = part.and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.) as usize).collect());
        return Gltf::open(&bytes, form["format"].as_str().unwrap_or("glb")).ok_or(BAD_MODEL)?.mesh(path.as_deref());
    }
    let (triangles, bytes) = shape(kind, form["sides"].as_u64().unwrap_or(16).max(3) as usize);
    let color = hex(form["color"].as_str().unwrap_or("#9b82e8"));
    let corners = Bounds::of(triangles.iter().flat_map(|t| t.at).map(wide)).map(|b| b.corners().to_vec()).unwrap_or_default();
    Ok(Mesh { triangles, materials: vec![Material { color, ..Material::default() }], corners, bytes })
}

/// Boîte alignée sur les axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: V3,
    pub max: V3,
}

impl Bounds {
    fn of(points: impl Iterator<Item = V3>) -> Option<Self> {
        points.fold(None, |b: Option<Self>, p| {
            Some(match b {
                None => Self { min: p, max: p },
                Some(b) => Self { min: std::array::from_fn(|i| b.min[i].min(p[i])), max: std::array::from_fn(|i| b.max[i].max(p[i])) },
            })
        })
    }
    fn corners(&self) -> [V3; 8] {
        std::array::from_fn(|i| std::array::from_fn(|k| if i >> k & 1 == 0 { self.min[k] } else { self.max[k] }))
    }
    pub fn size(&self) -> V3 {
        sub(self.max, self.min)
    }
    pub fn center(&self) -> V3 {
        mul(add(self.min, self.max), 0.5)
    }
}

/// Objet placé : maillage partagé entre les instances et transformation.
#[derive(Clone, Debug)]
pub struct Placed {
    pub id: String,
    pub name: String,
    pub mesh: Arc<Mesh>,
    /// Clé de géométrie et de tampons partagés.
    form: String,
    scale: V3,
    sin: f64,
    cos: f64,
    point: V3,
}

impl Placed {
    fn world(&self, p: V3) -> V3 {
        let p: V3 = std::array::from_fn(|i| p[i] * self.scale[i]);
        add([self.cos * p[0] + self.sin * p[2], p[1], self.cos * p[2] - self.sin * p[0]], self.point)
    }
    fn normal(&self, n: V3) -> V3 {
        let n: V3 = std::array::from_fn(|i| n[i] / self.scale[i]);
        unit([self.cos * n[0] + self.sin * n[2], n[1], self.cos * n[2] - self.sin * n[0]])
    }
    /// `Box3.setFromObject`.
    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::of(self.mesh.corners.iter().map(|c| self.world(*c)))
    }
    /// `Br` : sommet le plus éloigné dans une direction.
    fn furthest(&self, dir: V3) -> Option<V3> {
        let mut best = None;
        let mut far = f64::NEG_INFINITY;
        for t in &self.mesh.triangles {
            for p in t.at {
                let p = self.world(wide(p));
                let d = dot(p, dir);
                if d > far {
                    (far, best) = (d, Some(p));
                }
            }
        }
        best
    }
}

/// Mesures affichées sous « Poids de la scène » (`Fr`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub triangles: u64,
    pub bytes: u64,
    pub copies: Vec<(String, String)>,
}

/// Remarque placée dans la scène.
#[derive(Clone, Debug)]
pub struct Marker {
    pub body: String,
    pub point: V3,
}

/// Scène prête à dessiner.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    pub objects: Vec<Placed>,
    pub notes: Vec<Marker>,
    pub stats: Stats,
    /// Premier modèle impossible à afficher.
    pub error: Option<&'static str>,
    player: (V3, f64),
}

impl Stage {
    /// Maillages et mesures d’une scène vérifiée.
    pub fn new(book: &Value) -> Self {
        let mut made: HashMap<String, Result<Arc<Mesh>, &'static str>> = HashMap::new();
        let mut out = Self::default();
        let empty = Vec::new();
        for o in book["objects"].as_array().unwrap_or(&empty) {
            let Some(form) = crate::scene3d::form_of(book, o) else {
                continue;
            };
            let part = o.get("part");
            let key = format!("{}{}", form["id"], part.map(Value::to_string).unwrap_or_default());
            let mesh = match made.entry(key).or_insert_with(|| mesh(form, part).map(Arc::new)) {
                Ok(m) => m.clone(),
                Err(e) => {
                    out.error.get_or_insert(e);
                    Arc::default()
                }
            };
            let k = o["scale"].as_f64().unwrap_or(1.);
            let base = if form["shape"] == "model" { [1.; 3] } else { numbers(&form["dimensions"], [1.; 3]) };
            let (sin, cos) = o["angle"].as_f64().unwrap_or(0.).to_radians().sin_cos();
            out.objects.push(Placed {
                id: o["id"].as_str().unwrap_or("").into(),
                name: o["name"].as_str().unwrap_or("").into(),
                form: form["id"].as_str().unwrap_or("").into(),
                mesh,
                scale: mul(base, k),
                sin,
                cos,
                point: numbers(&o["point"], [0.; 3]),
            });
        }
        // Géométries comptées une fois par forme ; deux formes de même contenu sont signalées.
        let mut forms: Vec<&str> = Vec::new();
        let mut contents: Vec<(String, String)> = Vec::new();
        for o in &out.objects {
            out.stats.triangles += o.mesh.triangles.len() as u64;
            if forms.contains(&o.form.as_str()) {
                continue;
            }
            forms.push(&o.form);
            out.stats.bytes += o.mesh.bytes;
            let Some(form) = book["forms"].as_array().and_then(|a| a.iter().find(|f| f["id"] == o.form.as_str())) else {
                continue;
            };
            let content = match form["shape"].as_str() {
                Some("column") => format!("column{}", form["sides"]),
                Some("model") => form["data"].to_string(),
                s => s.unwrap_or("box").to_owned(),
            };
            match contents.iter().find(|(c, _)| *c == content) {
                Some((_, first)) => out.stats.copies.push((first.clone(), o.name.clone())),
                None => contents.push((content, o.name.clone())),
            }
        }
        for n in book["notes"].as_array().unwrap_or(&empty) {
            out.notes.push(Marker { body: n["body"].as_str().unwrap_or("").into(), point: numbers(&n["point"], [0.; 3]) });
        }
        out.player = (numbers(&book["player"]["point"], [0., 1.65, 7.]), book["player"]["angle"].as_f64().unwrap_or(0.));
        out
    }

    pub fn object(&self, id: &str) -> Option<&Placed> {
        self.objects.iter().find(|o| o.id == id)
    }

    /// Boîte d’un objet, ou de toute la scène.
    pub fn bounds(&self, id: Option<&str>) -> Option<Bounds> {
        match id.and_then(|i| self.object(i)) {
            Some(o) => o.bounds(),
            None => Bounds::of(self.objects.iter().filter_map(Placed::bounds).flat_map(|b| [b.min, b.max])),
        }
    }

    /// « Accrocher à un objet » : nouvelle position de `id` contre `target`.
    pub fn snap(&self, id: &str, target: &str, side: &str, vertex: bool) -> Result<V3, &'static str> {
        let (Some(item), Some(other)) = (self.object(id), self.object(target)) else {
            return Err(SNAP_OTHER);
        };
        let mut signs = side.chars();
        let sign = match signs.next() {
            Some('+') => 1.,
            Some('-') => -1.,
            _ => return Err(SNAP_OTHER),
        };
        let axis = match signs.as_str() {
            "x" => 0,
            "y" => 1,
            "z" => 2,
            _ => return Err(SNAP_OTHER),
        };
        if id == target {
            return Err(SNAP_OTHER);
        }
        let (Some(c), Some(l)) = (other.bounds(), item.bounds()) else {
            return Err(SNAP_EMPTY);
        };
        let shift = if vertex {
            let mut out = [1., 0.7, 0.5];
            let mut back = out;
            out[axis] = sign * 2.;
            back[axis] = -sign * 2.;
            sub(other.furthest(out).ok_or(SNAP_EMPTY)?, item.furthest(back).ok_or(SNAP_EMPTY)?)
        } else {
            let mut d = sub(c.center(), l.center());
            d[axis] = if sign > 0. { c.max[axis] - l.min[axis] } else { c.min[axis] - l.max[axis] };
            d
        };
        let at = add(item.point, shift);
        if at.iter().any(|n| n.abs() > 200.) { Err(SNAP_FAR) } else { Ok(at) }
    }

    /// « Exporter la sélection en GLB » : un nœud par objet, maillages partagés entre instances.
    pub fn export(&self, ids: &[String]) -> Result<Vec<u8>, &'static str> {
        self.glb(&self.objects.iter().filter(|o| ids.contains(&o.id)).collect::<Vec<_>>(), false)
    }

    /// `exportEngineScene` : toute la scène ; `bake` pose les maillages à leur place, pour Unreal.
    pub fn export_all(&self, bake: bool) -> Result<Vec<u8>, &'static str> {
        match self.error {
            Some(e) => Err(e),
            None => self.glb(&self.objects.iter().collect::<Vec<_>>(), bake),
        }
    }

    fn glb(&self, objects: &[&Placed], bake: bool) -> Result<Vec<u8>, &'static str> {
        let picked: Vec<&Placed> = objects.iter().copied().filter(|o| !o.mesh.triangles.is_empty()).collect();
        if picked.is_empty() {
            return Err(SNAP_EMPTY);
        }
        let (mut images, mut textures): (Vec<Value>, Vec<*const Texture>) = (vec![], vec![]);
        let mut bin: Vec<u8> = Vec::new();
        let (mut nodes, mut meshes, mut materials, mut views, mut accessors) = (vec![], vec![], vec![], vec![], vec![]);
        let mut known: Vec<*const Mesh> = Vec::new();
        for o in &picked {
            let key = Arc::as_ptr(&o.mesh);
            let index = known.iter().position(|k| *k == key && !bake).unwrap_or_else(|| {
                known.push(key);
                let mut primitives = Vec::new();
                for (m, material) in o.mesh.materials.iter().enumerate() {
                    let list: Vec<&Triangle> = o.mesh.triangles.iter().filter(|t| usize::from(t.material) == m).collect();
                    let spot = |p: [f32; 3]| if bake { thin(o.world(wide(p))) } else { p };
                    let facing = |n: [f32; 3]| if bake { thin(o.normal(wide(n))) } else { n };
                    let Some(b) = Bounds::of(list.iter().flat_map(|t| t.at).map(|p| wide(spot(p)))) else { continue };
                    let mut buffer = |values: &mut dyn Iterator<Item = [f32; 3]>, bounds: Option<Bounds>| {
                        let start = bin.len();
                        values.for_each(|p| p.iter().for_each(|x| bin.extend(x.to_le_bytes())));
                        views.push(json!({ "buffer": 0, "byteOffset": start, "byteLength": bin.len() - start, "target": 34962 }));
                        let mut a = json!({ "bufferView": views.len() - 1, "componentType": 5126, "count": list.len() * 3, "type": "VEC3" });
                        if let Some(b) = bounds {
                            a["min"] = json!(b.min);
                            a["max"] = json!(b.max);
                        }
                        accessors.push(a);
                        accessors.len() - 1
                    };
                    let position = buffer(&mut list.iter().flat_map(|t| t.at).map(spot), Some(b));
                    let normal = buffer(&mut list.iter().flat_map(|t| t.normals).map(facing), None);
                    let mut attributes = json!({ "POSITION": position, "NORMAL": normal });
                    let texture = material.image.as_ref().map(|image| {
                        let start = bin.len();
                        list.iter().flat_map(|t| t.uv).flatten().for_each(|x| bin.extend(x.to_le_bytes()));
                        views.push(json!({ "buffer": 0, "byteOffset": start, "byteLength": bin.len() - start, "target": 34962 }));
                        accessors.push(json!({ "bufferView": views.len() - 1, "componentType": 5126, "count": list.len() * 3, "type": "VEC2" }));
                        attributes["TEXCOORD_0"] = json!(accessors.len() - 1);
                        let key = Arc::as_ptr(image);
                        textures.iter().position(|k| *k == key).unwrap_or_else(|| {
                            let start = bin.len();
                            bin.extend(&image.file);
                            views.push(json!({ "buffer": 0, "byteOffset": start, "byteLength": image.file.len() }));
                            bin.resize(bin.len().next_multiple_of(4), 0);
                            images.push(json!({ "bufferView": views.len() - 1, "mimeType": image.kind }));
                            textures.push(key);
                            textures.len() - 1
                        })
                    });
                    materials.push(material.document(texture));
                    primitives.push(json!({ "attributes": attributes, "material": materials.len() - 1 }));
                }
                meshes.push(json!({ "primitives": primitives }));
                meshes.len() - 1
            });
            if bake {
                nodes.push(json!({ "name": o.name, "mesh": index }));
                continue;
            }
            let half = o.sin.atan2(o.cos) / 2.;
            nodes.push(json!({ "name": o.name, "mesh": index, "translation": o.point, "rotation": [0., half.sin(), 0., half.cos()], "scale": o.scale }));
        }
        let mut doc = json!({
            "asset": { "version": "2.0", "generator": "Asterelle" }, "scene": 0,
            "scenes": [{ "name": "Scène Asterelle", "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
            "nodes": nodes, "meshes": meshes, "materials": materials, "accessors": accessors, "bufferViews": views,
            "buffers": [{ "byteLength": bin.len() }],
        });
        if !images.is_empty() {
            doc["textures"] = (0..images.len()).map(|i| json!({ "source": i })).collect();
            doc["images"] = Value::Array(images);
        }
        let mut text = doc.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut out = Vec::with_capacity(28 + text.len() + bin.len());
        for n in [0x4654_6c67, 2, (28 + text.len() + bin.len()) as u32, text.len() as u32, 0x4e4f_534a] {
            out.extend(n.to_le_bytes());
        }
        out.extend(&text);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(0x004e_4942u32.to_le_bytes());
        out.extend(&bin);
        Ok(out)
    }
}

/// Vues proposées (`QT`).
pub const VIEWS: [(&str, &str); 6] = [("orbit", "Perspective"), ("top", "Dessus"), ("front", "Face"), ("side", "Profil"), ("player", "Caméra joueur"), ("dual", "Deux caméras")];

/// Caméra d’édition : cible, angles et distance d’`OrbitControls`, demi-hauteur des vues à plat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub target: V3,
    pub theta: f64,
    pub phi: f64,
    pub radius: f64,
    pub half: f64,
}

impl Default for Orbit {
    fn default() -> Self {
        Self::framed(None)
    }
}

impl Orbit {
    /// « Cadrer » (`frame`).
    pub fn framed(bounds: Option<Bounds>) -> Self {
        let r = bounds.map_or(7., |b| length(b.size()).max(3.));
        let offset: V3 = [0.9, 0.65, 1.];
        let far = length(offset);
        Self { target: bounds.map_or([0.; 3], |b| b.center()), theta: offset[0].atan2(offset[2]), phi: (offset[1] / far).acos(), radius: r * far, half: r * 0.62 }
    }
    /// Glisser : un tour complet par hauteur de vue.
    pub fn rotate(&mut self, dx: f64, dy: f64, height: f64) {
        let k = std::f64::consts::TAU / height.max(1.);
        self.theta = (self.theta - dx * k) % std::f64::consts::TAU;
        self.phi = (self.phi - dy * k).clamp(1e-3, std::f64::consts::PI - 1e-3);
    }
    /// Molette, en pixels de défilement (négatif : s’approcher).
    pub fn zoom(&mut self, pixels: f64) {
        let k = 0.95f64.powf(pixels.abs() * 0.01);
        let k = if pixels < 0. { k } else { 1. / k };
        self.radius = (self.radius * k).clamp(0.1, 640.);
        self.half = (self.half * k).clamp(0.1, 400.);
    }
    /// Glisser avec le bouton droit : déplace la cible.
    pub fn pan(&mut self, dx: f64, dy: f64, height: f64) {
        let cam = Camera::orbit(self);
        let k = 2. * self.radius * 22.5f64.to_radians().tan() / height.max(1.);
        self.target = add(self.target, add(mul(cam.right, -dx * k), mul(cam.up, dy * k)));
        self.target = self.target.map(|x| x.clamp(-400., 400.));
    }
}

/// Point de vue calculé.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    eye: V3,
    right: V3,
    up: V3,
    ahead: V3,
    /// Tangente du demi-angle vertical, ou demi-hauteur d’une vue à plat.
    span: f64,
    flat: bool,
}

const NEAR: f64 = 0.05;

impl Camera {
    fn toward(eye: V3, target: V3, up: V3, span: f64, flat: bool) -> Self {
        let ahead = unit(sub(target, eye));
        let right = unit(cross(ahead, up));
        Self { eye, right, up: cross(right, ahead), ahead, span, flat }
    }
    fn orbit(o: &Orbit) -> Self {
        let dir = [o.phi.sin() * o.theta.sin(), o.phi.cos(), o.phi.sin() * o.theta.cos()];
        Self::toward(add(o.target, mul(dir, o.radius)), o.target, [0., 1., 0.], 22.5f64.to_radians().tan(), false)
    }
    /// Caméra d’une vue (`dual` se dessine en deux fois : `orbit` puis `player`).
    pub fn of(view: &str, orbit: &Orbit, stage: &Stage) -> Self {
        let flat = |dir: V3, up: V3| Self::toward(add(orbit.target, mul(dir, 250.)), orbit.target, up, orbit.half, true);
        match view {
            "top" => flat([0., 1., 0.], [0., 0., -1.]),
            "front" => flat([0., 0., 1.], [0., 1., 0.]),
            "side" => flat([1., 0., 0.], [0., 1., 0.]),
            "player" => {
                let (eye, angle) = stage.player;
                let (s, c) = angle.to_radians().sin_cos();
                Self::toward(eye, sub(eye, [s, 0., c]), [0., 1., 0.], 32.5f64.to_radians().tan(), false)
            }
            _ => Self::orbit(orbit),
        }
    }
    /// Caméra des miniatures.
    fn thumbnail(b: &Bounds) -> Self {
        let i = length(b.size()).max(0.12);
        Self::toward(add(b.center(), mul([0.73, 0.63, 0.94], i)), b.center(), [0., 1., 0.], 21f64.to_radians().tan(), false)
    }
    /// Point dans le repère de la caméra : droite, haut, devant.
    fn seen(&self, p: V3) -> V3 {
        let d = sub(p, self.eye);
        [dot(d, self.right), dot(d, self.up), dot(d, self.ahead)]
    }
    /// Position à l’écran et profondeur, plus grande quand c’est plus près.
    fn screen(&self, v: V3, w: f64, h: f64) -> V3 {
        let (k, z) = if self.flat { (h / 2. / self.span, -v[2]) } else { (h / 2. / self.span / v[2], 1. / v[2]) };
        [w / 2. + v[0] * k, h / 2. - v[1] * k, z]
    }
}

/// Ce que l’image montre en plus des volumes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub grid: bool,
    /// Objet entouré.
    pub selected: Option<String>,
    /// Plan de coupe : axe et position gardée en dessous.
    pub cut: Option<(usize, f64)>,
    /// Un seul objet (miniatures).
    pub only: Option<String>,
    /// Sur-échantillonnage (1 pendant un geste, 2 au repos).
    pub samples: usize,
}

/// Image BGRA et position visible de chaque repère.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    /// Point d’ancrage de chaque note, `None` si elle est cachée ou hors champ.
    pub notes: Vec<Option<(f32, f32)>>,
}

#[derive(Clone, Copy)]
struct Corner {
    /// Écran x, y, profondeur.
    at: [f32; 3],
    /// Lumière et texture, divisées par la distance en perspective.
    light: [f32; 3],
    uv: [f32; 2],
    w: f32,
}

struct Flat<'a> {
    corners: [Corner; 3],
    color: [f32; 3],
    image: Option<&'a image::RgbaImage>,
}

struct Line {
    a: [f32; 3],
    b: [f32; 3],
    color: [u8; 3],
    /// Avance vers la caméra pour rester devant la face qui porte le trait.
    lift: f32,
}

/// Coupe un polygone contre un demi-espace.
fn clip<T: Copy>(poly: &mut Vec<T>, side: impl Fn(&T) -> f64, mix: impl Fn(&T, &T, f64) -> T) {
    if poly.iter().all(|p| side(p) >= 0.) {
        return;
    }
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, b) = (&poly[i], &poly[(i + 1) % poly.len()]);
        let (da, db) = (side(a), side(b));
        if da >= 0. {
            out.push(*a);
        }
        if (da >= 0.) != (db >= 0.) {
            out.push(mix(a, b, da / (da - db)));
        }
    }
    *poly = out;
}

/// Lumière active, prête pour l’ombrage.
struct Lamp {
    dir: V3,
    sun: [f32; 3],
    high: [f32; 3],
    low: [f32; 3],
}

impl Lamp {
    fn new(light: &Value) -> Self {
        let n = |k: &str, d: f64| light[k].as_f64().unwrap_or(d);
        let (sa, ca) = n("azimuth", 40.).to_radians().sin_cos();
        let (sh, ch) = n("height", 48.).to_radians().sin_cos();
        let pi = std::f32::consts::PI;
        let (power, fill) = (n("power", 2.) as f32 / pi, n("fill", 1.55) as f32 / pi);
        Self {
            dir: [sa * ch, sh, ca * ch],
            sun: hex(light["color"].as_str().unwrap_or("#ffe7c0")).map(|c| c * power),
            high: hex("#fffaff").map(|c| c * fill),
            low: hex("#514367").map(|c| c * fill),
        }
    }
    fn on(&self, n: V3) -> [f32; 3] {
        let direct = dot(n, self.dir).max(0.) as f32;
        let sky = (0.5 * n[1] + 0.5) as f32;
        std::array::from_fn(|i| self.sun[i] * direct + self.low[i] + (self.high[i] - self.low[i]) * sky)
    }
}

/// Couleurs `sRGB` de la grille et de la sélection de la 0.8.2.
const GRID_AXIS: [u8; 3] = [0x89, 0x77, 0xa7];
const GRID: [u8; 3] = [0x48, 0x40, 0x58];
const PICKED: [u8; 3] = [0xe8, 0xc5, 0xff];

/// Dessine la scène. `light` : ambiance active (`T9`).
pub fn draw(stage: &Stage, camera: &Camera, light: &Value, options: &Options, width: usize, height: usize) -> Picture {
    let (width, height) = (width.clamp(1, 4096), height.clamp(1, 4096));
    let ss = options.samples.clamp(1, 2);
    let (w, h) = (width * ss, height * ss);
    let (fw, fh) = (w as f64, h as f64);
    let lamp = Lamp::new(light);
    let keep = |p: V3| options.cut.map_or(1., |(axis, at)| at - p[axis]);
    let mut faces: Vec<Flat> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    let line = |a: V3, b: V3, color: [u8; 3], lift: f32, lines: &mut Vec<Line>| {
        let mut ends = [a, b];
        // Un segment se coupe comme un polygone à deux sommets, sans refermer.
        for side in [&keep as &dyn Fn(V3) -> f64, &|p: V3| {
            if camera.flat { 1. } else { camera.seen(p)[2] - NEAR }
        }] {
            let (da, db) = (side(ends[0]), side(ends[1]));
            if da < 0. && db < 0. {
                return;
            }
            let cross = add(ends[0], mul(sub(ends[1], ends[0]), da / (da - db)));
            if da < 0. {
                ends[0] = cross;
            } else if db < 0. {
                ends[1] = cross;
            }
        }
        let [a, b] = [ends[0], ends[1]].map(|p| thin(camera.screen(camera.seen(p), fw, fh)));
        lines.push(Line { a, b, color, lift });
    };
    if options.grid {
        for i in -20..=20 {
            let (x, color) = (f64::from(i), if i == 0 { GRID_AXIS } else { GRID });
            line([x, -0.002, -20.], [x, -0.002, 20.], color, 0., &mut lines);
            line([-20., -0.002, x], [20., -0.002, x], color, 0., &mut lines);
        }
    }
    let mut spent = 0usize;
    for o in stage.objects.iter().filter(|o| options.only.as_ref().is_none_or(|id| *id == o.id)) {
        let bounds = o.bounds();
        spent += o.mesh.triangles.len();
        if spent > DRAW_LIMIT {
            if let Some(b) = bounds {
                edges(&b, |p, q| line(p, q, GRID_AXIS, 0., &mut lines));
            }
            continue;
        }
        for t in &o.mesh.triangles {
            let at = t.at.map(|p| o.world(wide(p)));
            let face = cross(sub(at[1], at[0]), sub(at[2], at[0]));
            let view = if camera.flat { mul(camera.ahead, -1.) } else { sub(camera.eye, at[0]) };
            let flip = if dot(face, view) < 0. { -1. } else { 1. };
            type P = (V3, [f32; 3], [f32; 2]);
            let mut poly: Vec<P> = (0..3).map(|i| (at[i], lamp.on(mul(o.normal(wide(t.normals[i])), flip)), t.uv[i])).collect();
            let mix = |a: &P, b: &P, k: f64| {
                let f = k as f32;
                (add(a.0, mul(sub(b.0, a.0), k)), std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * f), std::array::from_fn(|i| a.2[i] + (b.2[i] - a.2[i]) * f))
            };
            clip(&mut poly, |p| keep(p.0), mix);
            if !camera.flat {
                clip(&mut poly, |p| camera.seen(p.0)[2] - NEAR, mix);
            }
            if poly.len() < 3 {
                continue;
            }
            let m = &o.mesh.materials[usize::from(t.material).min(o.mesh.materials.len() - 1)];
            let corners: Vec<Corner> = poly
                .iter()
                .map(|p| {
                    let v = camera.seen(p.0);
                    let k = if camera.flat { 1. } else { (1. / v[2]) as f32 };
                    Corner { at: thin(camera.screen(v, fw, fh)), light: p.1.map(|x| x * k), uv: p.2.map(|x| x * k), w: k }
                })
                .collect();
            for i in 1..corners.len() - 1 {
                let tri = [corners[0], corners[i], corners[i + 1]];
                let out = |f: &dyn Fn(&Corner) -> bool| tri.iter().all(f);
                if out(&|c| c.at[0] < 0.) || out(&|c| c.at[0] > w as f32) || out(&|c| c.at[1] < 0.) || out(&|c| c.at[1] > h as f32) {
                    continue;
                }
                faces.push(Flat { corners: tri, color: m.color, image: m.image.as_deref().map(|i| &i.pixels) });
            }
        }
    }
    if let Some(b) = options.selected.as_deref().and_then(|id| stage.object(id)).and_then(Placed::bounds) {
        edges(&b, |p, q| line(p, q, PICKED, 1e-3, &mut lines));
    }
    let sky = {
        let n = u32::from_str_radix(light["sky"].as_str().unwrap_or("#272d44").trim_start_matches('#'), 16).unwrap_or(0);
        [(n >> 16) as u8, (n >> 8) as u8, n as u8]
    };
    let mut color = vec![sky; w * h];
    let mut depth = vec![f32::NEG_INFINITY; w * h];
    // Bandes horizontales : chaque fil remplit la sienne.
    let threads = std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 8);
    let band = h.div_ceil(threads);
    std::thread::scope(|s| {
        for (i, (c, d)) in color.chunks_mut(band * w).zip(depth.chunks_mut(band * w)).enumerate() {
            let (faces, lines) = (&faces, &lines);
            s.spawn(move || {
                let rows = i * band..(i * band + c.len() / w);
                for f in faces {
                    fill(f, c, d, w, &rows);
                }
                for l in lines {
                    stroke(l, c, d, w, &rows, ss);
                }
            });
        }
    });
    let notes = stage
        .notes
        .iter()
        .map(|n| {
            let p = add(n.point, [0., 0.38, 0.]);
            let v = camera.seen(p);
            if keep(p) < 0. || (!camera.flat && v[2] < NEAR) {
                return None;
            }
            let [x, y, z] = camera.screen(v, fw, fh);
            if !(0. ..fw).contains(&x) || !(0. ..fh).contains(&y) {
                return None;
            }
            (depth[y as usize * w + x as usize] <= z as f32).then_some(((x / ss as f64) as f32, (y / ss as f64) as f32))
        })
        .collect();
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 3];
            for dy in 0..ss {
                for c in &color[(y * ss + dy) * w + x * ss..][..ss] {
                    for (s, c) in sum.iter_mut().zip(c) {
                        *s += u32::from(*c);
                    }
                }
            }
            let [r, g, b] = sum.map(|s| (s / (ss * ss) as u32) as u8);
            pixels.extend([b, g, r, 255]);
        }
    }
    Picture { width, height, pixels, notes }
}

/// Miniature d’un volume (`thumbnail`).
pub fn thumbnail(stage: &Stage, id: &str, light: &Value, width: usize, height: usize) -> Option<Picture> {
    let camera = Camera::thumbnail(&stage.object(id)?.bounds()?);
    Some(draw(stage, &camera, light, &Options { only: Some(id.into()), samples: 2, ..Options::default() }, width, height))
}

fn edges(b: &Bounds, mut line: impl FnMut(V3, V3)) {
    let c = b.corners();
    for i in 0..8usize {
        for k in 0..3 {
            if i >> k & 1 == 0 {
                line(c[i], c[i | 1 << k]);
            }
        }
    }
}

fn fill(f: &Flat, color: &mut [[u8; 3]], depth: &mut [f32], w: usize, rows: &std::ops::Range<usize>) {
    let [a, b, c] = &f.corners;
    let area = (b.at[0] - a.at[0]) * (c.at[1] - a.at[1]) - (b.at[1] - a.at[1]) * (c.at[0] - a.at[0]);
    if !area.is_normal() {
        return;
    }
    let y = |f: fn(f32, f32) -> f32| f(a.at[1], f(b.at[1], c.at[1]));
    let x = |f: fn(f32, f32) -> f32| f(a.at[0], f(b.at[0], c.at[0]));
    let top = (y(f32::min).floor().max(0.) as usize).max(rows.start);
    let bottom = (y(f32::max).ceil().max(0.) as usize).min(rows.end);
    let left = x(f32::min).floor().max(0.) as usize;
    let right = (x(f32::max).ceil().max(0.) as usize).min(w);
    for py in top..bottom {
        let cy = py as f32 + 0.5;
        let row = (py - rows.start) * w;
        for px in left..right {
            let cx = px as f32 + 0.5;
            let u = ((b.at[0] - cx) * (c.at[1] - cy) - (b.at[1] - cy) * (c.at[0] - cx)) / area;
            let v = ((c.at[0] - cx) * (a.at[1] - cy) - (c.at[1] - cy) * (a.at[0] - cx)) / area;
            let t = 1. - u - v;
            if u < 0. || v < 0. || t < 0. {
                continue;
            }
            let z = a.at[2] * u + b.at[2] * v + c.at[2] * t;
            let at = row + px;
            if z <= depth[at] {
                continue;
            }
            let k = 1. / (a.w * u + b.w * v + c.w * t);
            let mut base = f.color;
            if let Some(img) = f.image {
                let s = (a.uv[0] * u + b.uv[0] * v + c.uv[0] * t) * k;
                let r = (a.uv[1] * u + b.uv[1] * v + c.uv[1] * t) * k;
                let pick = |x: f32, n: u32| ((x.rem_euclid(1.) * n as f32) as u32).min(n - 1);
                let p = img.get_pixel(pick(s, img.width()), pick(r, img.height()));
                if p[3] < 8 {
                    continue;
                }
                base = std::array::from_fn(|i| base[i] * LINEAR[usize::from(p[i])]);
            }
            depth[at] = z;
            color[at] = std::array::from_fn(|i| encode(base[i] * (a.light[i] * u + b.light[i] * v + c.light[i] * t) * k));
        }
    }
}

fn stroke(l: &Line, color: &mut [[u8; 3]], depth: &mut [f32], w: usize, rows: &std::ops::Range<usize>, size: usize) {
    let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
    let steep = d[1].abs() > d[0].abs();
    let (main, other, limit) = if steep { (1, 0, rows.end as f32) } else { (0, 1, w as f32) };
    if d[main].abs() < 1e-6 || !(l.a[main].is_finite() && l.b[main].is_finite()) || d[main].abs() as f64 > FAR * 1e3 {
        return;
    }
    let (from, to) = (l.a[main].min(l.b[main]).max(if steep { rows.start as f32 } else { 0. }), l.a[main].max(l.b[main]).min(limit));
    let mut p = from.floor();
    while p < to {
        let k = ((p + 0.5 - l.a[main]) / d[main]).clamp(0., 1.);
        let q = l.a[other] + d[other] * k;
        let z = l.a[2] + d[2] * k;
        let z = z + z.abs() * l.lift;
        for extra in 0..size {
            let q = (q - size as f32 / 2.).round() + extra as f32;
            let (x, y) = if steep { (q, p) } else { (p, q) };
            if x < 0. || y < rows.start as f32 || x >= w as f32 || y >= rows.end as f32 {
                continue;
            }
            let at = (y as usize - rows.start) * w + x as usize;
            if z > depth[at] {
                color[at] = l.color;
            }
        }
        p += 1.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene3d;

    fn stage(objects: Value, forms: Value) -> (Stage, Value) {
        let mut book = scene3d::fresh();
        book["objects"] = objects;
        book["forms"] = forms;
        let book = scene3d::check(&book).unwrap();
        (Stage::new(&book), book["lights"][0].clone())
    }
    fn pixel(p: &Picture, x: usize, y: usize) -> [u8; 3] {
        let i = (y * p.width + x) * 4;
        [p.pixels[i + 2], p.pixels[i + 1], p.pixels[i]]
    }
    const SKY: [u8; 3] = [0x27, 0x2d, 0x44];

    #[test]
    fn nearer_volumes_hide_farther_ones_and_the_cut_opens_them() {
        // Vue de face : la caméra regarde vers −Z, le vert est devant le rouge.
        let (s, light) = stage(
            json!([{ "id": "r", "form": "r", "name": "Rouge", "point": [0, 0, -3] }, { "id": "g", "form": "g", "name": "Vert", "point": [0, 0, 3] }]),
            json!([{ "id": "r", "color": "#ff0000", "dimensions": [4, 4, 1] }, { "id": "g", "color": "#00ff00", "dimensions": [2, 2, 1] }]),
        );
        let orbit = Orbit { half: 4., target: [0.; 3], ..Orbit::default() };
        for view in ["front", "orbit"] {
            let orbit = Orbit { theta: 0., phi: std::f64::consts::FRAC_PI_2, radius: 14., ..orbit };
            let cam = Camera::of(view, &orbit, &s);
            let mut options = Options { samples: 1, ..Options::default() };
            let p = draw(&s, &cam, &light, &options, 80, 80);
            let (c, side) = (pixel(&p, 40, 40), pixel(&p, 40, 29));
            assert!(c[1] > 60 && c[0] == 0, "{view} {c:?}");
            assert!(side[0] > 60 && side[1] == 0, "{view} {side:?}");
            assert_eq!(pixel(&p, 1, 1), SKY);
            options.cut = Some((2, 0.));
            let c = pixel(&draw(&s, &cam, &light, &options, 80, 80), 40, 40);
            assert!(c[0] > 60 && c[1] == 0, "la coupe retire le volume de devant : {c:?}");
        }
        let top = Camera::of("top", &orbit, &s);
        let p = draw(&s, &top, &light, &Options { samples: 2, ..Options::default() }, 80, 80);
        assert!(pixel(&p, 40, 70)[1] > 60, "vu de dessus, +Z est en bas");
        assert!(pixel(&p, 40, 10)[0] > 60);
    }

    #[test]
    fn notes_disappear_behind_volumes() {
        let (mut s, light) = stage(json!([{ "id": "a", "form": "a", "name": "Mur" }]), json!([{ "id": "a", "dimensions": [4, 4, 1] }]));
        s.notes = vec![Marker { body: "devant".into(), point: [0., 0., 3.] }, Marker { body: "derrière".into(), point: [0., 0., -3.] }];
        let cam = Camera::of("front", &Orbit { half: 4., target: [0.; 3], ..Orbit::default() }, &s);
        let p = draw(&s, &cam, &light, &Options::default(), 80, 80);
        assert!(p.notes[0].is_some() && p.notes[1].is_none());
    }

    #[test]
    fn a_textured_model_keeps_its_image_and_its_matter() {
        let b64 = base64::engine::general_purpose::STANDARD;
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_fn(2, 1, |x, _| if x == 0 { image::Rgba([250, 10, 10, 255]) } else { image::Rgba([10, 250, 10, 255]) })
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let floats = [0f32, 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1.];
        let bin: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        let doc = json!({
            "asset": { "version": "2.0" }, "scene": 0, "scenes": [{ "nodes": [0] }], "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "TEXCOORD_0": 1 }, "material": 0 }] }],
            "materials": [{ "name": "Bois", "doubleSided": true, "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 }, "roughnessFactor": 0.4 } }],
            "textures": [{ "source": 0 }], "images": [{ "uri": format!("data:image/png;base64,{}", b64.encode(png.get_ref())) }],
            "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }, { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2" }],
            "bufferViews": [{ "buffer": 0, "byteLength": 36 }, { "buffer": 0, "byteOffset": 36, "byteLength": 24 }],
            "buffers": [{ "byteLength": bin.len(), "uri": format!("data:application/octet-stream;base64,{}", b64.encode(&bin)) }],
        });
        let place = |data: String, format: &str| {
            stage(
                json!([{ "id": "a", "form": "a", "name": "Caisse" }, { "id": "b", "form": "a", "name": "Caisse 2", "point": [3, 0, 0] }]),
                json!([{ "id": "a", "shape": "model", "format": format, "data": data }]),
            )
            .0
        };
        let first = place(b64.encode(doc.to_string()), "gltf");
        for bake in [false, true] {
            let glb = first.export_all(bake).unwrap();
            assert_eq!(glb.windows(8).filter(|w| *w == b"\x89PNG\r\n\x1a\n").count(), 1, "une image partagée est écrite une fois");
            let again = place(scene3d::model(&glb, "glb").unwrap(), "glb");
            assert_eq!(again.error, None);
            let mesh = &again.objects[0].mesh;
            let material = &mesh.materials[usize::from(mesh.triangles[0].material)];
            assert_eq!(material.image.as_ref().unwrap().pixels, first.objects[0].mesh.materials[1].image.as_ref().unwrap().pixels);
            assert_eq!((&material.source["name"], &material.source["doubleSided"]), (&json!("Bois"), &json!(true)));
            assert_eq!(material.source["pbrMetallicRoughness"]["roughnessFactor"], 0.4);
            assert_eq!(mesh.triangles[0].uv, [[0., 0.], [1., 0.], [0., 1.]]);
        }
    }

    #[test]
    fn exported_volumes_come_back_with_the_same_size() {
        let (s, _) = stage(
            json!([{ "id": "a", "form": "a", "name": "Tour", "point": [2, 1, 0], "angle": 30, "scale": 2 }, { "id": "b", "form": "a", "name": "Tour 2" }]),
            json!([{ "id": "a", "shape": "column", "sides": 6, "dimensions": [1, 3, 2] }]),
        );
        let glb = s.export(&["a".into(), "b".into()]).unwrap();
        let data = scene3d::model(&glb, "glb").unwrap();
        let back = mesh(&json!({ "shape": "model", "format": "glb", "data": data }), None).unwrap();
        assert_eq!(back.triangles.len(), 48);
        let got = Bounds::of(back.triangles.iter().flat_map(|t| t.at).map(wide)).unwrap();
        let want = Bounds::of(s.objects.iter().flat_map(|o| o.mesh.triangles.iter().flat_map(|t| t.at).map(|p| o.world(wide(p))))).unwrap();
        for i in 0..3 {
            assert!((got.min[i] - want.min[i]).abs() < 1e-5 && (got.max[i] - want.max[i]).abs() < 1e-5, "{got:?} {want:?}");
        }
        assert_eq!(s.export(&["zzz".into()]), Err(SNAP_EMPTY));
    }
}
