//! Coffre de démonstration, identique à `desktop/demo.mjs` de la 0.8.3.

use crate::{Note, Vault, date::days_from_civil};

const GROUPS: [(&str, &[&str]); 5] = [
    ("Études", &["Optique", "Interférences", "Spectrométrie", "Trigonométrie", "Cartes mémoire", "Révisions", "Projet photonique", "Lecture scientifique", "Méthode Feynman", "Bibliographie"]),
    ("Alternance", &["Point hebdomadaire", "Veille technique", "Protocole de test", "Retour utilisateur", "Carnet de bord", "Plan de formation", "Architecture", "Présentation", "Objectifs du mois"]),
    ("Création", &["Atelier lumière", "Nuanciers", "Studio sonore", "Direction artistique", "Constellations", "Ambiance nocturne", "Carnet de croquis", "Palette minérale", "Poésie visuelle", "Prises de vue", "Voix et rythme"]),
    ("Montage", &["Montage nocturne", "Storyboard", "Plans de coupe", "Piste sonore", "Dérushage", "Étalonnage", "Transitions", "Sous-titrage", "Export final"]),
    ("Journal", &["Boussole", "Notes du matin", "Rituel du soir", "Balade nocturne", "À relire", "Idées au réveil", "Semaine lente", "Ce qui avance", "Prochain pas"]),
];

const LEADS: [(&str, &str); 5] = [
    ("Atelier lumière", "Une étude de la lumière diffuse et des ombres colorées. Relier les observations de Spectrométrie aux idées du Montage nocturne."),
    ("Optique", "Expérimenter avec une source ponctuelle et deux surfaces réfléchissantes. Relever les variations de couleur selon la distance."),
    ("Montage nocturne", "Monter une séquence de trente secondes où le rythme laisse le temps de voir les changements de lumière."),
    ("Boussole", "Garder du temps pour les projets longs et consigner une observation utile chaque jour."),
    ("Point hebdomadaire", "Faire le point sur le protocole, les retours du terrain et les prochaines étapes."),
];

/// Les notes de démonstration, dans l’ordre de `demoNotes`.
pub fn notes() -> Vec<Note> {
    let mut notes = Vec::new();
    for (group, (folder, names)) in GROUPS.iter().enumerate() {
        for (i, name) in names.iter().enumerate() {
            let mut links: Vec<&str> = Vec::new();
            let mut push = |l: &'static str| {
                if !links.contains(&l) {
                    links.push(l);
                }
            };
            push(names[(i + 1) % names.len()]);
            push(names[(i + 3) % names.len()]);
            if i % 3 == 0 {
                push(GROUPS[(group + 1) % 5].1[i % 8]);
            }
            let next = if i == 0 {
                "\n## À faire\n\n- [ ] Préparer la prochaine séance\n- [x] Consigner les premières idées\n"
            } else if *name == "Cartes mémoire" {
                "\n## Cartes mémoire\n\n### Indice de réfraction\n\nn = c / v, le rapport de deux vitesses\n\n### Loi de Snell-Descartes\n\nn₁ sin i₁ = n₂ sin i₂\n\n### Interfrange\n\ni = λD / a\n"
            } else {
                ""
            };
            let lead = LEADS.iter().find(|(n, _)| n == name).map(|(_, l)| (*l).to_owned()).unwrap_or_else(|| {
                format!(
                    "Piste de travail pour {}. Reprendre les observations à la prochaine séance et compléter les liens utiles.",
                    name.to_lowercase()
                )
            });
            let list: Vec<String> = links.iter().map(|l| format!("- [[{l}]]")).collect();
            let text = format!("# {name}\n\n{lead}\n\n## Pistes liées\n\n{}\n{next}", list.join("\n"));
            let day = days_from_civil(2025, 10, 3 + group as i64 * 3 + i as i64);
            notes.push(Note::new(format!("{folder}/{name}.md"), text, day));
        }
    }
    notes
}

/// Fichiers du coffre de démonstration sur disque : chemin, texte, création et
/// modification en millisecondes, comme `Date.UTC` dans `demo.mjs`.
pub fn files() -> Vec<(String, String, f64, f64)> {
    notes()
        .into_iter()
        .map(|n| {
            let ms = n.modified as f64 * 86_400_000.0;
            (n.path, n.text, ms, ms)
        })
        .collect()
}

/// Dates de création d’origine des notes de démonstration.
pub fn created() -> std::collections::HashMap<String, f64> {
    files().into_iter().map(|(p, _, c, _)| (p, c)).collect()
}

pub fn vault() -> Vault {
    Vault::new(notes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NoteId;

    #[test]
    fn matches_the_electron_demo() {
        let vault = vault();
        assert_eq!(vault.len(), 48);
        assert_eq!(vault.folders(), ["Études", "Alternance", "Création", "Montage", "Journal"]);
        let optique = vault.note(NoteId(0));
        assert_eq!(optique.path, "Études/Optique.md");
        assert!(optique.text.starts_with("# Optique\n\nExpérimenter avec une source ponctuelle"));
        assert!(optique.text.contains("- [[Interférences]]\n- [[Trigonométrie]]\n- [[Point hebdomadaire]]\n"));
        // « piste de travail pour cartes mémoire » : minuscule comme toLocaleLowerCase('fr').
        assert!(vault.note(NoteId(4)).text.contains("Piste de travail pour cartes mémoire."));
        assert_eq!(vault.tasks().len(), 10);
        assert!(vault.edges().count() > 100);
    }
}
