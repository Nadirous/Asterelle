//! « Unity et Unreal » (chunk `engine-project` de la 0.8.2) : prépare un projet de moteur
//! à partir des niveaux 2D ou de la scène 3D, sans conversion des notes.

use crate::levels::Level;
use crate::scene3d_view::Stage;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Unity,
    Unreal,
}

/// Fichiers d’un projet : chemin relatif et contenu.
pub type Files = Vec<(String, Vec<u8>)>;

pub const ENGINES: [Engine; 2] = [Engine::Unity, Engine::Unreal];
pub const BAD_ENGINE: &str = "Choisis Unity ou Unreal Engine.";
pub const NOTHING: &str = "Ajoute un niveau ou une scène à exporter.";
pub const TITLE: &str = "Ouvrir dans un moteur de jeu";
pub const EMPTY: &str = "Crée un niveau dans l’Atelier 2D ou ajoute un décor dans Scène 3D pour préparer un projet.";

impl Engine {
    pub fn key(self) -> &'static str {
        match self {
            Self::Unity => "unity",
            Self::Unreal => "unreal",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        ENGINES.into_iter().find(|e| e.key() == key)
    }

    /// `h`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Unity => "Unity",
            Self::Unreal => "Unreal Engine",
        }
    }

    /// `_`.
    pub fn version(self) -> &'static str {
        match self {
            Self::Unity => "Unity 6 LTS",
            Self::Unreal => "Unreal Engine 5.6",
        }
    }

    /// Texte d’aide sous le formulaire, selon le contenu choisi.
    pub fn info(self, scene: bool) -> String {
        let head = match self {
            Self::Unity => "Ouvre le dossier exporté dans Unity Hub.",
            Self::Unreal => "Ouvre AsterelleGame.uproject avec Unreal Engine et le compilateur C++ installé.",
        };
        let content = if scene {
            "Le décor, le point de départ et l’éclairage sont repris pour explorer la scène."
        } else {
            "Les déplacements, les obstacles, les interrupteurs, les cristaux et les sorties sont prêts à reprendre."
        };
        format!("{head} {content}")
    }

    /// Décor de la scène 3D dans le projet.
    pub fn decor(self) -> &'static str {
        match self {
            Self::Unity => "Assets/Asterelle/Decor.glb",
            Self::Unreal => "Content/AsterelleData/Decor.glb",
        }
    }

    /// Nom de l’exécutable à choisir, comme `checkedEngineExecutable`.
    pub fn executable_ok(self, path: &std::path::Path) -> bool {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let base = match self {
            Self::Unity => "Unity",
            Self::Unreal => "UnrealEditor",
        };
        name == base || name.eq_ignore_ascii_case(&format!("{base}.exe"))
    }
}

const LEVEL_CS: &str = include_str!("engine/AsterelleLevel.cs");
const WALK_CS: &str = include_str!("engine/AsterelleWalk.cs");
const IMPORT_CS: &str = include_str!("engine/AsterelleImport.cs");
const BUILD_CS: &str = include_str!("engine/AsterelleGame.Build.cs");
const TARGET_CS: &str = include_str!("engine/AsterelleGame.Target.cs");
const EDITOR_TARGET_CS: &str = include_str!("engine/AsterelleGameEditor.Target.cs");
const MODE_H: &str = include_str!("engine/AsterelleGameMode.h");
const MODE_CPP: &str = include_str!("engine/AsterelleGameMode.cpp");
const INIT_PY: &str = include_str!("engine/init_unreal.py");

/// `m` : `JSON.stringify(e, null, 2) + "\n"`.
fn pretty(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    s
}

/// `v` : nom du dossier du projet.
pub fn name(title: &str, engine: Engine) -> String {
    let plain: String = title.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect();
    let mut out = String::new();
    let mut dash = false;
    for c in plain.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash {
            out.push('-');
            dash = true;
        }
    }
    let trimmed: String = out.trim_matches('-').chars().take(68).collect();
    format!("{trimmed}-{}", if engine == Engine::Unity { "Unity" } else { "Unreal" })
}

/// Scène 3D à exporter : note vérifiée et maillages.
pub type Scene<'a> = (&'a Value, &'a Stage);

/// `y` : données reprises par les scripts du moteur (départ du joueur et éclairage choisi).
pub fn project(title: &str, levels: &[(String, &Level)], scene: Option<&Value>) -> Value {
    let levels: Vec<Value> = levels
        .iter()
        .map(|(t, level)| {
            let raw = level.to_json();
            let mut o = Map::new();
            o.insert("title".into(), json!(t));
            o.insert("id".into(), json!(level.id));
            o.insert("width".into(), json!(level.width));
            o.insert("height".into(), json!(level.height));
            let spawn = level.layers[2].iter().position(|c| *c == Some("spawn")).unwrap_or(0);
            o.insert("spawn".into(), json!(spawn));
            if let Some(Value::Object(layers)) = raw.get("layers") {
                for (k, v) in layers {
                    o.insert(k.clone(), v.clone());
                }
            }
            o.insert("timer".into(), json!(level.timer));
            o.insert("score".into(), raw.get("score").cloned().unwrap_or(Value::Null));
            let exits: Vec<Value> = level.links.iter().map(|(cell, l)| json!({ "cell": cell, "levelId": l.level_id, "entry": l.entry })).collect();
            o.insert("exits".into(), Value::Array(exits));
            let switches = level.extras.get("logic").and_then(|l| l.get("switches")).filter(|s| !matches!(s, Value::Null | Value::Bool(false))).cloned();
            o.insert("switches".into(), switches.unwrap_or_else(|| json!([])));
            Value::Object(o)
        })
        .collect();
    let view = scene.map(|book| {
        let mut out = book["player"].as_object().cloned().unwrap_or_default();
        let light = book["lights"].as_array().and_then(|a| a.iter().find(|l| l["id"] == book["light"]));
        out.extend(light.and_then(Value::as_object).cloned().unwrap_or_default());
        out
    });
    json!({ "title": title, "scene": view, "levels": levels })
}

/// `b` : Lisez-moi en fins de ligne Windows.
pub fn readme(title: &str, engine: Engine, scene: bool) -> String {
    let steps: [&str; 4] = match engine {
        Engine::Unity => [
            "1. Installe Unity 6 LTS dans Unity Hub.",
            "2. Dans Unity Hub, clique sur Ajouter puis Ajouter un projet depuis le disque. Choisis le dossier contenant Assets et ProjectSettings.",
            "3. Attends l’import puis ouvre Assets/Asterelle/Jeu.unity. Si la scène est encore absente, utilise le menu Asterelle, puis Préparer la scène.",
            "4. Clique sur Play. Pour créer un jeu autonome, choisis File puis Build Profiles.",
        ],
        Engine::Unreal => [
            "1. Installe Unreal Engine 5.6 et les outils de compilation C++ pour Unreal Engine.",
            "2. Ouvre AsterelleGame.uproject, puis clique sur Oui pour compiler le module si Unreal le demande.",
            "3. Attends l’import. La carte Jeu apparaît dans Content/Asterelle et s’ouvre automatiquement au premier import.",
            "4. Clique sur Play. Pour une version autonome, utilise Platforms puis Package Project.",
        ],
    };
    let walk = ["Scène 3D : entre dans le jeu pour parcourir le décor à la souris et au clavier."];
    let play = [
        "Niveaux 2D : utilise les flèches, E pour agir sur un interrupteur, Retour arrière pour retrouver un repère et R pour recommencer.",
        "Les règles avancées, les sprites personnalisés, les plateformes et les effets d’Asterelle restent dans le fichier Source Asterelle.json, à adapter dans le moteur.",
    ];
    let head = format!("Projet pour {}", engine.label());
    let mut lines = vec![title, head.as_str(), ""];
    lines.extend(steps);
    lines.push("");
    lines.extend(if scene { walk.as_slice() } else { play.as_slice() });
    lines.join("\r\n") + "\r\n"
}

/// `C` : fichiers du projet, dans l’ordre de la 0.8.2.
pub fn export(engine: Option<Engine>, title: &str, levels: &[(String, &Level)], scene: Option<Scene>) -> Result<(String, Files), &'static str> {
    let engine = engine.ok_or(BAD_ENGINE)?;
    if levels.is_empty() && scene.is_none() {
        return Err(NOTHING);
    }
    let decor = scene.map(|(_, stage)| stage.export_all(engine == Engine::Unreal)).transpose()?;
    let book = scene.map(|s| s.0);
    let data = pretty(&project(title, levels, book));
    let mut files: Vec<(&str, String)> = match engine {
        Engine::Unity => {
            let mut deps: Map<String, Value> =
                ["physics", "imgui", "audio", "uielements", "jsonserialize"].iter().map(|m| (format!("com.unity.modules.{m}"), json!("1.0.0"))).collect();
            if decor.is_some() {
                deps.insert("com.unity.cloud.gltfast".into(), json!("6.10.3"));
            }
            vec![
                ("ProjectSettings/ProjectVersion.txt", "m_EditorVersion: 6000.0.23f1\n".into()),
                ("Packages/manifest.json", pretty(&json!({ "dependencies": deps }))),
                ("Assets/Asterelle/Projet.json", data),
                ("Assets/Asterelle/AsterelleLevel.cs", LEVEL_CS.into()),
                ("Assets/Asterelle/AsterelleWalk.cs", WALK_CS.into()),
                ("Assets/Editor/AsterelleImport.cs", IMPORT_CS.into()),
            ]
        }
        Engine::Unreal => {
            let plugins: Vec<Value> = ["PythonScriptPlugin", "EditorScriptingUtilities"]
                .into_iter()
                .chain(decor.is_some().then_some("Interchange"))
                .map(|n| json!({ "Name": n, "Enabled": true }))
                .collect();
            vec![
            (
                "AsterelleGame.uproject",
                pretty(&json!({
                    "FileVersion": 3,
                    "EngineAssociation": "5.6",
                    "Category": "Jeu",
                    "Description": title,
                    "Modules": [{ "Name": "AsterelleGame", "Type": "Runtime", "LoadingPhase": "Default" }],
                    "Plugins": plugins,
                })),
            ),
            (
                "Config/DefaultEngine.ini",
                "[/Script/EngineSettings.GameMapsSettings]\nEditorStartupMap=/Game/Asterelle/Jeu\nGameDefaultMap=/Game/Asterelle/Jeu\nGlobalDefaultGameMode=/Script/AsterelleGame.AsterelleGameMode\n\n[/Script/UnrealEd.ProjectPackagingSettings]\n+DirectoriesToAlwaysStageAsUFS=(Path=\"AsterelleData\")\n".into(),
            ),
            ("Source/AsterelleGame.Target.cs", TARGET_CS.into()),
            ("Source/AsterelleGameEditor.Target.cs", EDITOR_TARGET_CS.into()),
            ("Source/AsterelleGame/AsterelleGame.Build.cs", BUILD_CS.into()),
            ("Source/AsterelleGame/AsterelleGameMode.h", MODE_H.into()),
            ("Source/AsterelleGame/AsterelleGameMode.cpp", MODE_CPP.into()),
            ("Content/Python/init_unreal.py", INIT_PY.into()),
            ("Content/AsterelleData/Projet.json", data),
            ]
        }
    };
    files.push(("Lisez-moi.txt", format!("\u{feff}{}", readme(title, engine, scene.is_some()))));
    let source: Vec<Value> = levels.iter().map(|(t, l)| json!({ "title": t, "level": l.to_json() })).collect();
    files.push(("Source Asterelle.json", pretty(&json!({ "title": title, "levels": source, "scene": book }))));
    let mut files: Files = files.into_iter().map(|(p, s)| (p.to_owned(), s.into_bytes())).collect();
    if let Some(glb) = decor {
        files.insert(files.len() - 2, (engine.decor().into(), glb));
    }
    Ok((name(title, engine), files))
}

/// `entriesFor` : nom et fichiers attendus, 85 Mo au plus.
pub fn check(engine: Engine, name: &str, files: &[(String, Vec<u8>)]) -> Result<(), &'static str> {
    if !(5..=90).contains(&name.len()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err("Choisis un projet Unity ou Unreal valide.");
    }
    let required: &[&str] = match engine {
        Engine::Unity => &[
            "ProjectSettings/ProjectVersion.txt",
            "Packages/manifest.json",
            "Assets/Asterelle/Projet.json",
            "Assets/Asterelle/AsterelleLevel.cs",
            "Assets/Asterelle/AsterelleWalk.cs",
            "Assets/Editor/AsterelleImport.cs",
        ],
        Engine::Unreal => &[
            "AsterelleGame.uproject",
            "Config/DefaultEngine.ini",
            "Source/AsterelleGame.Target.cs",
            "Source/AsterelleGameEditor.Target.cs",
            "Source/AsterelleGame/AsterelleGame.Build.cs",
            "Source/AsterelleGame/AsterelleGameMode.h",
            "Source/AsterelleGame/AsterelleGameMode.cpp",
            "Content/Python/init_unreal.py",
            "Content/AsterelleData/Projet.json",
        ],
    };
    let common = ["Lisez-moi.txt", "Source Asterelle.json"];
    let known = |p: &str| required.contains(&p) || common.contains(&p) || p == engine.decor();
    let total: usize = files.iter().map(|(_, b)| b.len()).sum();
    let complete = required.iter().chain(common.iter()).all(|r| files.iter().any(|(p, _)| p == r));
    if !complete || files.iter().any(|(p, b)| !known(p) || b.is_empty()) || total > 85_000_000 {
        return Err("Le projet du moteur est incomplet ou trop volumineux.");
    }
    Ok(())
}

/// `writeEngineProject` : dossier neuf `<nom>-xxxxxx`, fichiers jamais écrasés, retiré en cas d’échec.
pub fn write_project(parent: &std::path::Path, engine: Engine, name: &str, files: &[(String, Vec<u8>)]) -> anyhow::Result<std::path::PathBuf> {
    use std::io::Write;
    if !parent.is_absolute() || !parent.is_dir() {
        anyhow::bail!("Sélectionne un dossier de destination.");
    }
    check(engine, name, files).map_err(anyhow::Error::msg)?;
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let location = loop {
        let mut bytes = [0u8; 6];
        getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
        let tail: String = bytes.iter().map(|b| ALPHABET[*b as usize % ALPHABET.len()] as char).collect();
        let candidate = parent.join(format!("{name}-{tail}"));
        match std::fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    };
    let result = (|| -> anyhow::Result<()> {
        for (path, bytes) in files {
            let target = path.split('/').fold(location.clone(), |acc, part| acc.join(part));
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::OpenOptions::new().write(true).create_new(true).open(&target)?.write_all(bytes)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&location);
        return Err(e);
    }
    Ok(location)
}
