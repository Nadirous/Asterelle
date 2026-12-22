//! Fiches de l’atelier de dessin : calques, groupes, export PNG, références, cadrages et tailles.

use asterelle_studios::drawing::{self, Crop, Drawing, Expected, GROUP, Layer, MAX_REFS, Reference, Scene};
use asterelle_studios::levels::fresh_id;
use serde_json::json;

use crate::forms::{Choice, Kind};

const NAME: &str = "Choisis un nom de 80 caractères maximum.";
pub(crate) const GROUP_GONE: &str = "Ce groupe n’existe plus.";
const LAYER_GONE: &str = "Ce calque n’existe plus.";
const BAD_CROP: &str = "Le cadrage doit tenir dans la toile. Dix cadrages peuvent être comparés.";
pub(crate) const MANY_REFS: &str = "Dix références sont déjà présentes.";

/// Ce que l’envoi d’une fiche demande.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Toile modifiée, message et calque à choisir.
    Canvas { drawing: Box<Drawing>, done: &'static str, layer: Option<String> },
    /// Export PNG de tous les calques visibles, ou d’un groupe.
    Png(Option<String>),
}

/// `file` : image déjà préparée d’une référence ; `boards` : toiles du projet (chemin, nom).
pub fn form(op: &'static str, d: &Drawing, layer: Option<&Layer>, file: Option<String>, boards: &[(String, String)], here: &str) -> Kind {
    let v = |k: &str, label: &str, value: String| (k.to_owned(), label.to_owned(), value, false);
    let scene = d.scene(d.cursor);
    let groups = |first: Option<(&str, &str)>, chosen: &str| {
        let mut options: Vec<(String, String)> = first.iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect();
        options.extend(scene.groups.iter().map(|g| (g.id.clone(), g.name.clone())));
        let selected = options.iter().position(|o| o.0 == chosen).unwrap_or(0);
        Choice { title: if first.is_some() { "Contenu" } else { "Groupe" }.to_owned(), options, selected }
    };
    let mut choices = Vec::new();
    let mut notes = Vec::new();
    let (title, values, confirm) = match op {
        "new-layer" => {
            choices.push(("group".to_owned(), groups(None, layer.map_or(GROUP, |l| &l.group))));
            ("Nouveau calque", vec![v("name", "Nom", format!("Calque {}", scene.layers.len() + 1))], "Enregistrer")
        }
        "edit-layer" => {
            choices.push(("group".to_owned(), groups(None, layer.map_or(GROUP, |l| &l.group))));
            ("Réglages du calque", vec![v("name", "Nom", layer.map(|l| l.name.clone()).unwrap_or_default())], "Enregistrer")
        }
        "new-group" => ("Nouveau groupe", vec![v("name", "Nom", String::new())], "Enregistrer"),
        "export" => {
            choices.push(("group".to_owned(), groups(Some(("", "Tous les calques visibles")), "")));
            notes.push("Le fond transparent et la résolution de la toile sont conservés.".to_owned());
            ("Exporter en PNG", vec![], "Choisir le fichier")
        }
        "reference" => ("Garder une référence", vec![v("name", "Nom de la référence", String::new()), v("angle", "Angle de vue (°)", "0".into())], "Garder la référence"),
        "crop" => {
            let values = vec![
                v("name", "Nom du cadrage", String::new()),
                v("x", "X (px)", "0".into()),
                v("y", "Y (px)", "0".into()),
                v("w", "Largeur (px)", d.width.to_string()),
                v("h", "Hauteur (px)", d.height.to_string()),
            ];
            ("Essai de cadrage", values, "Garder le cadrage")
        }
        _ => {
            let selected = boards.iter().position(|b| b.0 == here).unwrap_or(0);
            choices.push(("target".to_owned(), Choice { title: "Toile attendue".into(), options: boards.to_vec(), selected }));
            let values =
                vec![v("name", "Nom du livrable", String::new()), v("w", "Largeur attendue (px)", d.width.to_string()), v("h", "Hauteur attendue (px)", d.height.to_string())];
            ("Livrable attendu", values, "Ajouter au rapport")
        }
    };
    let layer = layer.filter(|_| op == "edit-layer").map(|l| l.id.clone()).unwrap_or_default();
    Kind::Drawing { op, id: layer, title: title.to_owned(), values, choices, notes, confirm, file, base: Box::new(d.clone()) }
}

fn free(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

fn whole(text: &str, low: i64, high: i64) -> Option<i64> {
    text.trim().parse::<i64>().ok().filter(|n| (low..=high).contains(n))
}

/// Toile modifiée par la fiche envoyée, ou le message à montrer.
pub fn build(op: &str, base: &Drawing, id: &str, file: Option<&str>, f: &[(String, String)]) -> Result<Outcome, String> {
    let g = |k: &str| f.iter().find(|x| x.0 == k).map_or("", |x| x.1.trim());
    let scene: Scene = base.scene(base.cursor);
    let mut d = base.clone();
    let mut chosen = None;
    let label = || Some(drawing::ref_name(g("name"))).filter(|n| !n.is_empty()).ok_or_else(|| "Donne un nom.".to_owned());
    let done = match op {
        "export" => {
            let group = Some(g("group")).filter(|x| !x.is_empty());
            if group.is_some_and(|id| scene.groups.iter().all(|x| x.id != id)) {
                return Err(GROUP_GONE.into());
            }
            return Ok(Outcome::Png(group.map(str::to_owned)));
        }
        "new-layer" | "edit-layer" | "new-group" => {
            let name = g("name");
            if name.is_empty() || name.encode_utf16().count() > 80 {
                return Err(NAME.into());
            }
            if op == "new-group" {
                d.push(json!({ "type": "group", "id": fresh_id(), "name": name, "visible": true }))?;
                "Groupe ajouté"
            } else {
                if scene.groups.iter().all(|x| x.id != g("group")) {
                    return Err(GROUP_GONE.into());
                }
                let mut layer = if op == "edit-layer" { scene.layers.iter().find(|l| l.id == id).cloned().ok_or(LAYER_GONE)? } else { Layer::new(&fresh_id(), name, GROUP) };
                g("name").clone_into(&mut layer.name);
                g("group").clone_into(&mut layer.group);
                d.push(layer.edit())?;
                chosen = Some(layer.id);
                if op == "edit-layer" { "Calque modifié" } else { "Calque ajouté" }
            }
        }
        "reference" => {
            let refs = d.references.get_or_insert_default();
            if refs.refs.len() >= MAX_REFS {
                return Err(MANY_REFS.into());
            }
            let source = file.filter(|s| drawing::ref_source(s)).ok_or("Choisis une référence plus légère.")?.to_owned();
            let angle = whole(g("angle"), -180, 180).ok_or("L’angle va de −180 à 180 degrés.")?;
            refs.refs.push(Reference { id: fresh_id(), source, name: label()?, angle });
            "Référence gardée"
        }
        "crop" => {
            let n = |k: &str| free(g(k)).unwrap_or(f64::NAN);
            let crop = Crop { id: fresh_id(), name: label()?, x: n("x"), y: n("y"), w: n("w"), h: n("h") };
            let (w, h) = (d.width, d.height);
            let refs = d.references.get_or_insert_default();
            if refs.crops.len() >= MAX_REFS || !crop.fits(w, h) {
                return Err(BAD_CROP.into());
            }
            refs.crops.push(crop);
            "Cadrage gardé"
        }
        _ => {
            let refs = d.references.get_or_insert_default();
            if refs.sizes.len() >= MAX_REFS {
                return Err("Dix livrables sont déjà suivis.".into());
            }
            let side = |k: &str| whole(g(k), 1, 10_000).ok_or("Les dimensions vont de 1 à 10 000 px.");
            refs.sizes.push(Expected { id: fresh_id(), name: label()?, target: g("target").to_owned(), w: side("w")?, h: side("h")? });
            "Livrable ajouté"
        }
    };
    Ok(Outcome::Canvas { drawing: Box::new(d), done, layer: chosen })
}

/// `slices` : tranches d’une toile, en lignes puis colonnes (nom, x, y, largeur, hauteur).
pub fn slices(width: i64, height: i64, columns: i64, rows: i64) -> Vec<(String, [usize; 4])> {
    if !(1..=8).contains(&columns) || !(1..=8).contains(&rows) {
        return Vec::new();
    }
    (0..rows * columns)
        .map(|i| {
            let (a, o) = (i % columns, i / columns);
            let (x, y) = (a * width / columns, o * height / rows);
            let size = [x, y, (a + 1) * width / columns - x, (o + 1) * height / rows - y];
            (format!("ligne-{}-colonne-{}.png", o + 1, a + 1), size.map(|v| v as usize))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_cover_the_canvas_without_gap() {
        let all = slices(100, 50, 3, 2);
        assert_eq!(all.len(), 6);
        assert_eq!(all[1], ("ligne-1-colonne-2.png".to_owned(), [33, 0, 33, 25]));
        assert_eq!(all.iter().map(|s| s.1[2] * s.1[3]).sum::<usize>(), 5000);
        assert!(slices(100, 50, 0, 2).is_empty() && slices(100, 50, 3, 9).is_empty());
    }

    #[test]
    fn sheets_refuse_what_the_0_8_2_refuses() {
        let d = Drawing::new(200, 100, 96).unwrap();
        let f = |list: &[(&str, &str)]| list.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect::<Vec<_>>();
        assert_eq!(build("new-layer", &d, "", None, &f(&[("name", ""), ("group", GROUP)])), Err(NAME.into()));
        assert_eq!(build("new-layer", &d, "", None, &f(&[("name", "Ciel"), ("group", "perdu")])), Err(GROUP_GONE.into()));
        let crop = |w: &str| build("crop", &d, "", None, &f(&[("name", "Carré"), ("x", "10"), ("y", "0"), ("w", w), ("h", "100")]));
        assert_eq!(crop("191"), Err(BAD_CROP.into()));
        let Ok(Outcome::Canvas { drawing, .. }) = crop("190") else { panic!("cadrage refusé") };
        assert_eq!(drawing.references.unwrap().crops[0].w, 190.);
        assert!(build("reference", &d, "", Some("data:text/plain;base64,AAAA"), &f(&[("name", "Vue"), ("angle", "0")])).is_err());
    }
}
