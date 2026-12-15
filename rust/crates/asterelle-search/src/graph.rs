use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

#[derive(Deserialize)]
pub struct GraphNote {
    path: String,
    links: Vec<Link>,
}

#[derive(Deserialize, Serialize)]
struct Link {
    label: String,
    target: String,
    wiki: bool,
    #[serde(skip_serializing)]
    lookup: Option<String>,
    #[serde(skip_serializing)]
    own_block: bool,
    #[serde(skip_deserializing)]
    to: Option<usize>,
}

#[derive(Serialize)]
pub struct Graph {
    links: Vec<Vec<Link>>,
    edges: Vec<[usize; 2]>,
}

fn key(value: &str) -> String {
    value.nfc().collect::<String>().to_lowercase()
}

fn without_extension(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((base, extension)) if extension.eq_ignore_ascii_case("md") => base,
        _ => path,
    }
}

fn normalize_path(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            value => parts.push(value),
        }
    }
    Some(parts.join("/"))
}

fn add_index(index: &mut HashMap<String, Option<usize>>, name: &str, position: usize) {
    index
        .entry(key(name))
        .and_modify(|value| *value = None)
        .or_insert(Some(position));
}

pub fn build_graph(notes: Vec<GraphNote>) -> Graph {
    let mut paths = HashMap::new();
    let mut titles = HashMap::new();
    for (position, note) in notes.iter().enumerate() {
        let path = without_extension(&note.path);
        add_index(&mut paths, path, position);
        add_index(
            &mut titles,
            path.rsplit('/').next().unwrap_or(path),
            position,
        );
    }
    let exact = |name: &str| paths.get(&key(name)).copied().flatten();
    let mut graph = Graph {
        links: Vec::with_capacity(notes.len()),
        edges: Vec::new(),
    };
    for (position, note) in notes.into_iter().enumerate() {
        let dir = note.path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let resolve = |link: &Link| {
            if link.own_block {
                return exact(without_extension(&note.path));
            }
            let target = link.lookup.as_deref()?;
            if target.starts_with('/') {
                return exact(&normalize_path(target).unwrap_or_default());
            }
            let in_dir = if dir.is_empty() {
                target.to_owned()
            } else {
                format!("{dir}/{target}")
            };
            let relative = || {
                normalize_path(&in_dir)
                    .filter(|path| !path.is_empty())
                    .and_then(|path| exact(&path))
            };
            if !link.wiki || target.starts_with("./") || target.starts_with("../") {
                return relative();
            }
            if target.contains('/') {
                return exact(&normalize_path(target).unwrap_or_default()).or_else(relative);
            }
            if !dir.is_empty()
                && let Some(local) = exact(&in_dir)
            {
                return Some(local);
            }
            titles.get(&key(target)).copied().flatten()
        };
        let mut seen = HashSet::new();
        let links = note
            .links
            .into_iter()
            .map(|mut link| {
                link.to = resolve(&link);
                if let Some(target) = link.to
                    && target != position
                    && seen.insert(target)
                {
                    graph.edges.push([position, target]);
                }
                link
            })
            .collect();
        graph.links.push(links);
    }
    graph
}
