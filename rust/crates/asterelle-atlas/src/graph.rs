//! Outils de graphe de l’Atlas, portés de `src/atlas-graph.mjs` (0.8.3) : tri naturel,
//! requêtes, voisinage, repères de lecture et disposition par forces (Barnes-Hut, déterministe).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use asterelle_core::tags::{fold, note_tags};
use asterelle_core::{NoteId, Vault};

/// Tri naturel à la française : sans casse ni accents, les nombres par valeur (« Note 2 » < « Note 10 »).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (fold(a), fold(b));
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        s.push(c);
                        it.next();
                    }
                    s
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(c), Some(d)) => {
                // Les signes passent avant les lettres et les chiffres, comme dans Intl.Collator.
                let rank = |c: char| (!c.is_alphanumeric(), c);
                let order = rank(d).0.cmp(&rank(c).0).then(c.cmp(&d));
                if order != Ordering::Equal {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Dossier complet d’un chemin (`folderOf()`), « Racine » à la racine.
pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("Racine", |(f, _)| f)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Tag,
    Path,
    Title,
    Links,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub field: Field,
    pub negate: bool,
    pub value: String,
    pub op: Op,
    pub count: usize,
}

/// Alternatives (OU) de conditions (ET).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query(pub Vec<Vec<Term>>);

fn field(name: &str) -> Option<Field> {
    Some(match fold(name).as_str() {
        "tag" | "etiquette" => Field::Tag,
        "dossier" | "chemin" | "path" | "folder" => Field::Path,
        "titre" | "title" | "file" | "fichier" => Field::Title,
        "liens" | "links" => Field::Links,
        "texte" | "text" => Field::Text,
        _ => return None,
    })
}

/// Découpe `A OU B` / `A OR B` (mots entourés d’espaces, en majuscules).
fn alternatives(source: &str) -> Vec<String> {
    let words: Vec<&str> = source.split_whitespace().collect();
    let mut parts = vec![Vec::new()];
    for (i, w) in words.iter().enumerate() {
        if (*w == "OU" || *w == "OR") && i > 0 && i + 1 < words.len() {
            parts.push(Vec::new());
        } else if let Some(last) = parts.last_mut() {
            last.push(*w);
        }
    }
    parts.into_iter().map(|p| p.join(" ")).collect()
}

/// Un terme brut : signe, champ éventuel et valeur (entre guillemets ou non).
fn raw_terms(part: &str) -> Vec<(bool, Option<String>, String)> {
    let chars: Vec<char> = part.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let negate = chars[i] == '-' && i + 1 < chars.len() && !chars[i + 1].is_whitespace();
        if negate {
            i += 1;
        }
        // Champ : lettres suivies de « : ».
        let mut j = i;
        while j < chars.len() && chars[j].is_alphabetic() {
            j += 1;
        }
        let name = (j > i && j < chars.len() && chars[j] == ':').then(|| chars[i..j].iter().collect::<String>());
        if name.is_some() {
            i = j + 1;
        }
        let value: String = if i < chars.len() && chars[i] == '"' {
            let end = chars[i + 1..].iter().position(|c| *c == '"').map(|k| i + 1 + k);
            match end {
                Some(end) => {
                    let v = chars[i + 1..end].iter().collect();
                    i = end + 1;
                    v
                }
                None => {
                    let start = i;
                    while i < chars.len() && !chars[i].is_whitespace() {
                        i += 1;
                    }
                    chars[start..i].iter().collect()
                }
            }
        } else {
            let start = i;
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            chars[start..i].iter().collect()
        };
        out.push((negate, name, value));
    }
    out
}

/// Syntaxe : mots (ET implicite), "expression exacte", -exclusion, #tag, tag:x, dossier:x,
/// titre:x, liens:0, liens:>3, A OU B.
pub fn parse_query(text: &str) -> Option<Query> {
    let source = text.trim();
    if source.is_empty() {
        return None;
    }
    let alts: Vec<Vec<Term>> = alternatives(source)
        .iter()
        .map(|part| {
            let mut terms = Vec::new();
            for (negate, name, mut value) in raw_terms(part) {
                let mut f = name.as_deref().map_or(Some(Field::Text), field);
                if f.is_none() {
                    f = Some(Field::Text);
                    value = format!("{}:{value}", name.unwrap_or_default());
                }
                let mut f = f.unwrap_or(Field::Text);
                if f == Field::Text && value.starts_with('#') && value.chars().count() > 1 {
                    f = Field::Tag;
                }
                if f == Field::Tag {
                    value = value.trim_start_matches('#').to_owned();
                }
                if f == Field::Links {
                    let v = value.trim();
                    let (op, digits) = [(">=", Op::Ge), ("<=", Op::Le), (">", Op::Gt), ("<", Op::Lt), ("=", Op::Eq)]
                        .iter()
                        .find_map(|(p, op)| v.strip_prefix(p).map(|d| (*op, d)))
                        .unwrap_or((Op::Eq, v));
                    if !digits.is_empty()
                        && digits.bytes().all(|b| b.is_ascii_digit())
                        && let Ok(count) = digits.parse::<usize>()
                    {
                        terms.push(Term { field: f, negate, value: String::new(), op, count });
                    }
                    continue;
                }
                let value = fold(&value);
                if !value.is_empty() {
                    terms.push(Term { field: f, negate, value, op: Op::Eq, count: 0 });
                }
            }
            terms
        })
        .filter(|t| !t.is_empty())
        .collect();
    (!alts.is_empty()).then_some(Query(alts))
}

/// Filtre d’une carte gardée ; une partie vide ne filtre rien.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapFilter {
    pub text: String,
    pub tag: String,
    pub folder: String,
}

/// Ce qu’une requête lit d’une note, calculé une fois par coffre.
pub struct Facts {
    tags: Vec<Vec<String>>,
    folders: Vec<String>,
    titles: Vec<String>,
    texts: Vec<String>,
    pub degree: Vec<usize>,
}

impl Facts {
    pub fn new(vault: &Vault) -> Self {
        let notes = vault.notes();
        Self {
            tags: notes.iter().map(|n| note_tags(&n.text).iter().map(|t| fold(t)).collect()).collect(),
            folders: notes.iter().map(|n| fold(folder_of(&n.path))).collect(),
            titles: notes.iter().map(|n| fold(&n.title)).collect(),
            texts: notes.iter().map(|n| fold(&format!("{}\n{}", n.path, n.text))).collect(),
            degree: degrees(vault),
        }
    }

    fn term(&self, term: &Term, i: usize) -> bool {
        match term.field {
            Field::Tag => self.tags[i].iter().any(|t| *t == term.value || t.strip_prefix(&term.value).is_some_and(|r| r.starts_with('/'))),
            Field::Path => self.folders[i].contains(&term.value),
            Field::Title => self.titles[i].contains(&term.value),
            Field::Links => {
                let n = self.degree[i];
                match term.op {
                    Op::Gt => n > term.count,
                    Op::Ge => n >= term.count,
                    Op::Lt => n < term.count,
                    Op::Le => n <= term.count,
                    Op::Eq => n == term.count,
                }
            }
            Field::Text => self.texts[i].contains(&term.value),
        }
    }

    pub fn matches(&self, note: NoteId, query: Option<&Query>) -> bool {
        query.is_none_or(|q| q.0.iter().any(|terms| terms.iter().all(|t| self.term(t, note.0) != t.negate)))
    }

    /// Notes d’une carte gardée (`notesByFilter`) : dossier ou sous-dossiers, étiquette exacte et
    /// tous les mots.
    pub fn map(&self, filter: &MapFilter) -> Vec<bool> {
        let (text, tag, folder) = (fold(&filter.text), fold(filter.tag.trim()), fold(&filter.folder));
        let tag = tag.trim_start_matches('#');
        (0..self.degree.len())
            .map(|i| {
                let place = &self.folders[i];
                (folder.is_empty() || place.strip_prefix(folder.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('/')))
                    && (tag.is_empty() || self.tags[i].iter().any(|t| t == tag))
                    && text.split_whitespace().all(|word| self.texts[i].contains(word))
            })
            .collect()
    }

    /// Notes retenues par le texte d’un filtre (toutes si le filtre est vide).
    pub fn filter(&self, text: &str) -> Vec<bool> {
        let query = parse_query(text);
        (0..self.degree.len()).map(|i| self.matches(NoteId(i), query.as_ref())).collect()
    }
}

/// Nombre de voisins distincts de chaque note (liens sortants et entrants réunis).
pub fn degrees(vault: &Vault) -> Vec<usize> {
    adjacency(vault).iter().map(HashSet::len).collect()
}

fn adjacency(vault: &Vault) -> Vec<HashSet<usize>> {
    let mut graph = vec![HashSet::new(); vault.len()];
    for (a, b) in vault.edges() {
        if a != b {
            graph[a.0].insert(b.0);
            graph[b.0].insert(a.0);
        }
    }
    graph
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Both,
    Out,
    In,
}

/// Distance (en nombre de liens) de chaque note à l’origine, jusqu’à `depth` liens.
pub fn neighbourhood(vault: &Vault, origin: NoteId, depth: u32, direction: Direction) -> HashMap<NoteId, u32> {
    let mut distance = HashMap::from([(origin, 0)]);
    let mut frontier = vec![origin];
    for level in 1..=depth {
        if frontier.is_empty() {
            break;
        }
        let mut following = Vec::new();
        for id in frontier {
            let out = if direction != Direction::In { vault.links(id) } else { &[] };
            let back = if direction != Direction::Out { vault.backlinks(id) } else { &[] };
            for other in out.iter().chain(back) {
                if *other != id
                    && let std::collections::hash_map::Entry::Vacant(e) = distance.entry(*other)
                {
                    e.insert(level);
                    following.push(*other);
                }
            }
        }
        frontier = following;
    }
    distance
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub note: NoteId,
    pub degree: usize,
    pub reach: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Insights {
    /// Notes pivots : les plus liées.
    pub hubs: Vec<Row>,
    /// Ponts entre constellations.
    pub bridges: Vec<Row>,
    /// Notes sans aucun lien.
    pub orphans: Vec<NoteId>,
}

/// Repères de lecture (`atlasInsights`), groupés par constellation.
pub fn insights(vault: &Vault, group_of: impl Fn(NoteId) -> String, limit: usize) -> Insights {
    let graph = adjacency(vault);
    let groups: Vec<String> = (0..vault.len()).map(|i| group_of(NoteId(i))).collect();
    let rows: Vec<Row> = graph
        .iter()
        .enumerate()
        .map(|(i, set)| {
            let reach: HashSet<&str> = set.iter().map(|j| groups[*j].as_str()).filter(|g| *g != groups[i]).collect();
            Row { note: NoteId(i), degree: set.len(), reach: reach.len() }
        })
        .collect();
    let path = |r: &Row| vault.note(r.note).path.as_str();
    let mut hubs: Vec<Row> = rows.iter().filter(|r| r.degree > 0).cloned().collect();
    hubs.sort_by(|a, b| b.degree.cmp(&a.degree).then_with(|| natural_cmp(path(a), path(b))));
    hubs.truncate(limit);
    let mut bridges: Vec<Row> = rows.iter().filter(|r| r.reach >= 2 || r.reach >= 1 && r.degree >= 3).cloned().collect();
    bridges.sort_by(|a, b| b.reach.cmp(&a.reach).then(b.degree.cmp(&a.degree)).then_with(|| natural_cmp(path(a), path(b))));
    bridges.truncate(limit);
    let orphans = rows.iter().filter(|r| r.degree == 0).map(|r| r.note).collect();
    Insights { hubs, bridges, orphans }
}

// ---------- Disposition par forces (ForceAtlas2 simplifié, Barnes-Hut, déterministe) ----------

/// `random()` d’atlas-graph : FNV-1a puis congruentiel, en f64 comme en JavaScript.
struct Random(u32);

impl Random {
    fn new(seed: &str) -> Self {
        let mut v: u32 = 2_166_136_261;
        for unit in seed.encode_utf16() {
            v = (v ^ unit as u32).wrapping_mul(16_777_619);
        }
        Self(v)
    }
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 as f64 / 4_294_967_296.0
    }
}

struct Tree {
    child: Vec<i32>,
    cx: Vec<f64>,
    cy: Vec<f64>,
    cm: Vec<f64>,
    width: Vec<f64>,
    body: Vec<i32>,
}

fn build_tree(x: &[f64], y: &[f64], mass: &[f64]) -> Tree {
    let count = x.len();
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for i in 0..count {
        min_x = min_x.min(x[i]);
        max_x = max_x.max(x[i]);
        min_y = min_y.min(y[i]);
        max_y = max_y.max(y[i]);
    }
    let size = (max_x - min_x).max(max_y - min_y).max(1e-6) * 1.0001;
    let capacity = count * 4 + 8;
    let mut t = Tree {
        child: vec![-1; capacity * 4],
        cx: vec![0.0; capacity],
        cy: vec![0.0; capacity],
        cm: vec![0.0; capacity],
        width: vec![0.0; capacity],
        body: vec![-1; capacity],
    };
    let (mut ox, mut oy) = (vec![0.0; capacity], vec![0.0; capacity]);
    let mut used = 1usize;
    ox[0] = min_x;
    oy[0] = min_y;
    t.width[0] = size;
    let quadrant = |t: &Tree, ox: &[f64], oy: &[f64], node: usize, i: usize| {
        let half = t.width[node] / 2.0;
        usize::from(x[i] >= ox[node] + half) + if y[i] >= oy[node] + half { 2 } else { 0 }
    };
    let leaf = |t: &Tree, node: usize| (0..4).all(|q| t.child[node * 4 + q] < 0);
    for i in 0..count {
        let (mut node, mut depth) = (0usize, 0);
        loop {
            let m = mass[i];
            t.cx[node] = (t.cx[node] * t.cm[node] + x[i] * m) / (t.cm[node] + m);
            t.cy[node] = (t.cy[node] * t.cm[node] + y[i] * m) / (t.cm[node] + m);
            t.cm[node] += m;
            let is_leaf = leaf(&t, node);
            if is_leaf && t.body[node] < 0 && t.cm[node] == m {
                t.body[node] = i as i32;
                break;
            }
            if is_leaf && t.body[node] >= 0 {
                let other = t.body[node] as usize;
                t.body[node] = -1;
                if depth > 40 || used + 2 >= capacity {
                    t.body[node] = other as i32;
                    break;
                }
                let q = quadrant(&t, &ox, &oy, node, other);
                let id = used;
                used += 1;
                let half = t.width[node] / 2.0;
                ox[id] = ox[node] + if q & 1 != 0 { half } else { 0.0 };
                oy[id] = oy[node] + if q & 2 != 0 { half } else { 0.0 };
                t.width[id] = half;
                t.child[node * 4 + q] = id as i32;
                t.body[id] = other as i32;
                t.cx[id] = x[other];
                t.cy[id] = y[other];
                t.cm[id] = mass[other];
            }
            let q = quadrant(&t, &ox, &oy, node, i);
            let next = t.child[node * 4 + q];
            if next < 0 {
                let id = used;
                used += 1;
                let half = t.width[node] / 2.0;
                ox[id] = ox[node] + if q & 1 != 0 { half } else { 0.0 };
                oy[id] = oy[node] + if q & 2 != 0 { half } else { 0.0 };
                t.width[id] = half;
                t.child[node * 4 + q] = id as i32;
                t.cx[id] = x[i];
                t.cy[id] = y[i];
                t.cm[id] = m;
                t.body[id] = i as i32;
                break;
            }
            node = next as usize;
            depth += 1;
        }
    }
    t
}

pub struct ForceOptions<'a> {
    /// Constellation de chaque chemin.
    pub groups: &'a HashMap<String, String>,
    /// Positions brutes d’une disposition précédente, pour garder la carte stable.
    pub previous: &'a HashMap<String, [f64; 2]>,
    pub iterations: Option<usize>,
    pub seed: &'a str,
}

/// Disposition par forces des chemins `paths` (déjà triés), liens `edges` entre chemins.
pub fn force_layout(paths: &[String], edges: &[(String, String)], opts: &ForceOptions) -> Vec<[f64; 2]> {
    let (cohesion, gravity, repulsion) = (0.06, 1.0, 1.4);
    let count = paths.len();
    if count == 0 {
        return Vec::new();
    }
    let at: HashMap<&str, usize> = paths.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
    let mut links = Vec::new();
    for (a, b) in edges {
        if let (Some(&i), Some(&j)) = (at.get(a.as_str()), at.get(b.as_str()))
            && i != j
        {
            links.push((i, j));
        }
    }
    let (mut x, mut y) = (vec![0.0f64; count], vec![0.0f64; count]);
    let mut mass = vec![1.0f64; count];
    for &(a, b) in &links {
        mass[a] += 1.0;
        mass[b] += 1.0;
    }
    let group_name = |p: &str| opts.groups.get(p).cloned().unwrap_or_default();
    let mut names: Vec<String> = paths.iter().map(|p| group_name(p)).collect::<HashSet<_>>().into_iter().collect();
    names.sort_by(|a, b| natural_cmp(a, b).then_with(|| a.cmp(b)));
    let group_id: HashMap<&str, usize> = names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    let group_index: Vec<usize> = paths.iter().map(|p| group_id[group_name(p).as_str()]).collect();
    let spread = (count as f64).sqrt() * 1.6;
    let mut draw = Random::new(&format!("{}:{count}", opts.seed));
    let mut known = 0usize;
    let mut counters = vec![0usize; names.len()];
    for (i, path) in paths.iter().enumerate() {
        if let Some(old) = opts.previous.get(path) {
            x[i] = old[0];
            y[i] = old[1];
            known += 1;
            continue;
        }
        let g = group_index[i];
        let angle = 2.0 * std::f64::consts::PI * g as f64 / names.len().max(1) as f64;
        let anchor = if names.len() > 1 { spread * 0.55 } else { 0.0 };
        let k = counters[g];
        counters[g] += 1;
        let (r, phi) = (((k + 1) as f64).sqrt() * 0.9, k as f64 * 2.399963);
        x[i] = anchor * angle.cos() + r * phi.cos() + (draw.next() - 0.5) * 0.1;
        y[i] = anchor * angle.sin() + r * phi.sin() + (draw.next() - 0.5) * 0.1;
    }
    // Une nouvelle note se place près de ses voisins déjà placés.
    if known > 0 && known < count {
        let mut sum = vec![[0.0f64; 2]; count];
        let mut seen = vec![0usize; count];
        let placed = |i: usize| opts.previous.contains_key(&paths[i]);
        for &(a, b) in &links {
            if placed(b) {
                sum[a][0] += x[b];
                sum[a][1] += y[b];
                seen[a] += 1;
            }
            if placed(a) {
                sum[b][0] += x[a];
                sum[b][1] += y[a];
                seen[b] += 1;
            }
        }
        for i in 0..count {
            if placed(i) || seen[i] == 0 {
                continue;
            }
            x[i] = sum[i][0] / seen[i] as f64 + (draw.next() - 0.5) * 0.8;
            y[i] = sum[i][1] / seen[i] as f64 + (draw.next() - 0.5) * 0.8;
        }
    }
    let warm = known as f64 / count as f64;
    let base: f64 = if count <= 300 {
        320.0
    } else if count <= 1500 {
        180.0
    } else if count <= 4000 {
        110.0
    } else {
        80.0
    };
    let steps = opts.iterations.unwrap_or_else(|| (base * if warm > 0.9 { 0.35 } else if warm > 0.5 { 0.6 } else { 1.0 }).round() as usize);
    let (mut fx, mut fy) = (vec![0.0f64; count], vec![0.0f64; count]);
    let groups_n = names.len();
    let (mut gx, mut gy, mut gn) = (vec![0.0f64; groups_n], vec![0.0f64; groups_n], vec![0.0f64; groups_n]);
    let theta2 = 1.1f64.powi(2);
    let mut temperature = if warm > 0.5 { 0.25 } else { 1.0 } * spread * 0.12;
    let cooling = (0.02 / temperature.max(0.02)).powf(1.0 / steps.max(1) as f64);
    let mut stack = vec![0usize; count * 4 + 8];
    for _ in 0..steps {
        fx.fill(0.0);
        fy.fill(0.0);
        let tree = build_tree(&x, &y, &mass);
        for i in 0..count {
            let mut top = 0;
            stack[top] = 0;
            top += 1;
            let (mi, xi, yi) = (mass[i], x[i], y[i]);
            let (mut ax, mut ay) = (0.0, 0.0);
            while top > 0 {
                top -= 1;
                let node = stack[top];
                if tree.cm[node] == 0.0 || tree.body[node] == i as i32 {
                    continue;
                }
                let (dx, dy) = (xi - tree.cx[node], yi - tree.cy[node]);
                let d2 = dx * dx + dy * dy + 0.01;
                let leaf = (0..4).all(|q| tree.child[node * 4 + q] < 0);
                if leaf || tree.width[node] * tree.width[node] < theta2 * d2 {
                    let f = repulsion * mi * tree.cm[node] / d2;
                    ax += dx * f;
                    ay += dy * f;
                } else {
                    for q in 0..4 {
                        let c = tree.child[node * 4 + q];
                        if c >= 0 {
                            stack[top] = c as usize;
                            top += 1;
                        }
                    }
                }
            }
            fx[i] += ax;
            fy[i] += ay;
        }
        for &(a, b) in &links {
            let (dx, dy) = (x[b] - x[a], y[b] - y[a]);
            fx[a] += dx;
            fy[a] += dy;
            fx[b] -= dx;
            fy[b] -= dy;
        }
        gx.fill(0.0);
        gy.fill(0.0);
        gn.fill(0.0);
        for i in 0..count {
            let g = group_index[i];
            gx[g] += x[i];
            gy[g] += y[i];
            gn[g] += 1.0;
        }
        for i in 0..count {
            let d = x[i].hypot(y[i]);
            let d = if d == 0.0 { 1.0 } else { d };
            fx[i] -= gravity * mass[i] * x[i] / d * 0.35;
            fy[i] -= gravity * mass[i] * y[i] / d * 0.35;
            let g = group_index[i];
            if gn[g] > 1.0 {
                fx[i] += cohesion * mass[i] * (gx[g] / gn[g] - x[i]);
                fy[i] += cohesion * mass[i] * (gy[g] / gn[g] - y[i]);
            }
            let (vx, vy) = (fx[i] / mass[i], fy[i] / mass[i]);
            let length = vx.hypot(vy);
            if length == 0.0 {
                continue;
            }
            let step = (length * 0.12).min(temperature) / length;
            x[i] += vx * step;
            y[i] += vy * step;
        }
        temperature *= cooling;
    }
    x.into_iter().zip(y).map(|(x, y)| [x, y]).collect()
}

/// Ramène une disposition dans le cadre de l’Atlas (environ 14,8 × 9 unités), centrée.
pub fn fit_layout(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let (width, height, quantile) = (7.4, 4.5, 0.985);
    if points.is_empty() {
        return Vec::new();
    }
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p[0]).sum::<f64>() / n;
    let my = points.iter().map(|p| p[1]).sum::<f64>() / n;
    let pick = |mut list: Vec<f64>| {
        list.sort_by(f64::total_cmp);
        let v = list[((list.len() as f64 * quantile).floor() as usize).min(list.len() - 1)];
        if v == 0.0 { 1.0 } else { v }
    };
    let span_x = pick(points.iter().map(|p| (p[0] - mx).abs()).collect());
    let span_y = pick(points.iter().map(|p| (p[1] - my).abs()).collect());
    // Étirement horizontal limité pour occuper l’écran sans déformer la lecture des liens.
    let sx0 = width / span_x.max(1e-6);
    let sy = (height / span_y.max(1e-6)).min(if points.len() < 3 { 1.5 } else { f64::INFINITY });
    let sx = sx0.min(sy * 1.45);
    let sy = sy.min(sx0 * 1.45);
    points.iter().map(|p| [(p[0] - mx) * sx, (p[1] - my) * sy]).collect()
}

/// Ce que la disposition Réseau lit d’un coffre : chemins, constellations et liens (indices).
#[derive(Clone, Debug, Default)]
pub struct GraphInput {
    pub paths: Vec<String>,
    pub groups: Vec<String>,
    pub edges: Vec<(usize, usize)>,
}

impl GraphInput {
    pub fn from_vault(vault: &Vault, group_of: impl Fn(NoteId) -> String) -> Self {
        Self {
            paths: vault.notes().iter().map(|n| n.path.clone()).collect(),
            groups: (0..vault.len()).map(|i| group_of(NoteId(i))).collect(),
            edges: vault.edges().map(|(a, b)| (a.0, b.0)).collect(),
        }
    }
}

/// Disposition Réseau, dans l’ordre des notes, déjà cadrée. `previous` garde la carte stable
/// d’une version du coffre à l’autre (positions brutes par chemin) ; elle est mise à jour.
pub fn network_layout(input: &GraphInput, previous: &mut HashMap<String, [f64; 2]>) -> Vec<[f32; 2]> {
    let mut order: Vec<usize> = (0..input.paths.len()).collect();
    order.sort_by(|a, b| natural_cmp(&input.paths[*a], &input.paths[*b]).then(a.cmp(b)));
    let paths: Vec<String> = order.iter().map(|i| input.paths[*i].clone()).collect();
    let groups: HashMap<String, String> = input.paths.iter().cloned().zip(input.groups.iter().cloned()).collect();
    let edges: Vec<(String, String)> = input.edges.iter().map(|(a, b)| (input.paths[*a].clone(), input.paths[*b].clone())).collect();
    let raw = force_layout(&paths, &edges, &ForceOptions { groups: &groups, previous, iterations: None, seed: "atlas" });
    let fitted = fit_layout(&raw);
    *previous = paths.iter().cloned().zip(raw).collect();
    let mut out = vec![[0.0f32; 2]; input.paths.len()];
    for (k, i) in order.iter().enumerate() {
        out[*i] = [fitted[k][0] as f32, fitted[k][1] as f32];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use asterelle_core::Note;

    fn vault(notes: &[(&str, &str)]) -> Vault {
        Vault::new(notes.iter().map(|(p, t)| Note::new(*p, *t, 0)).collect())
    }

    fn sample() -> Vault {
        vault(&[
            ("Études/Optique.md", "# Optique\n#physique/lumière [[Spectre]] [[Prisme]] [[Atelier]]"),
            ("Études/Spectre.md", "Couleurs du spectre #physique"),
            ("Études/Prisme.md", "Le prisme [[Spectre]]"),
            ("Création/Atelier.md", "Atelier #projet \"lumière diffuse\""),
            ("Journal/Seul.md", "Personne ne me lie"),
        ])
    }

    fn hits(v: &Vault, q: &str) -> Vec<String> {
        let facts = Facts::new(v);
        facts.filter(q).iter().enumerate().filter(|(_, m)| **m).map(|(i, _)| v.note(NoteId(i)).title.clone()).collect()
    }

    #[test]
    fn natural_order_reads_numbers_by_value() {
        assert_eq!(natural_cmp("Note 2", "Note 10"), Ordering::Less);
        assert_eq!(natural_cmp("étoile", "Etoile"), Ordering::Equal);
        assert_eq!(natural_cmp("a", "B"), Ordering::Less);
    }

    #[test]
    fn query_syntax_like_0_8_3() {
        let q = parse_query("lumière -#projet dossier:études OU liens:>2").unwrap();
        assert_eq!(q.0.len(), 2);
        assert_eq!(q.0[0][0], Term { field: Field::Text, negate: false, value: "lumiere".into(), op: Op::Eq, count: 0 });
        assert_eq!(q.0[0][1].field, Field::Tag);
        assert!(q.0[0][1].negate);
        assert_eq!(q.0[0][2].field, Field::Path);
        assert_eq!((q.0[1][0].op, q.0[1][0].count), (Op::Gt, 2));
        // Champ inconnu : reste du texte ; liens mal écrits : ignorés ; vide : pas de filtre.
        assert_eq!(parse_query("auteur:moi").unwrap().0[0][0].value, "auteur:moi");
        assert_eq!(parse_query("liens:beaucoup"), None);
        assert_eq!(parse_query("   "), None);
        // « OU » en minuscules reste un mot.
        assert_eq!(parse_query("a ou b").unwrap().0.len(), 1);
    }

    #[test]
    fn filters_select_the_right_notes() {
        let v = sample();
        assert_eq!(hits(&v, "#physique"), ["Optique", "Spectre"]);
        assert_eq!(hits(&v, "tag:physique/lumiere"), ["Optique"]);
        assert_eq!(hits(&v, "dossier:etudes -titre:prisme"), ["Optique", "Spectre"]);
        assert_eq!(hits(&v, "\"lumière diffuse\""), ["Atelier"]);
        assert_eq!(hits(&v, "liens:0"), ["Seul"]);
        assert_eq!(hits(&v, "liens:>=3"), ["Optique"]);
        assert_eq!(hits(&v, "titre:seul OU #projet"), ["Atelier", "Seul"]);
        assert_eq!(hits(&v, "").len(), 5);
    }

    #[test]
    fn neighbourhood_follows_directions_and_depth() {
        let v = sample();
        let prisme = NoteId(2);
        let both = neighbourhood(&v, prisme, 1, Direction::Both);
        assert_eq!(both.len(), 3);
        assert_eq!(both[&NoteId(1)], 1);
        let out = neighbourhood(&v, prisme, 1, Direction::Out);
        assert_eq!(out.keys().copied().collect::<HashSet<_>>(), HashSet::from([prisme, NoteId(1)]));
        let deep = neighbourhood(&v, prisme, 2, Direction::Both);
        assert_eq!(deep[&NoteId(3)], 2);
    }

    #[test]
    fn insights_find_hubs_bridges_and_orphans() {
        let v = sample();
        let i = insights(&v, |id| v.note(id).folder.clone(), 5);
        assert_eq!(i.hubs[0].note, NoteId(0));
        assert_eq!(i.hubs[0].degree, 3);
        assert_eq!(i.bridges.iter().map(|r| r.note).collect::<Vec<_>>(), [NoteId(0)]);
        assert_eq!(i.orphans, [NoteId(4)]);
    }

    #[test]
    fn force_layout_is_deterministic_separates_groups_and_fits_the_frame() {
        let v = asterelle_core::demo::vault();
        let mut memory = HashMap::new();
        let a = network_layout(&GraphInput::from_vault(&v, |id| v.note(id).folder.clone()), &mut memory);
        let b = network_layout(&GraphInput::from_vault(&v, |id| v.note(id).folder.clone()), &mut HashMap::new());
        assert_eq!(a, b);
        assert!(a.iter().all(|p| p[0].abs() < 12.0 && p[1].abs() < 8.0));
        let span = a.iter().map(|p| p[0].abs()).fold(0.0f32, f32::max);
        assert!(span > 5.0, "la carte doit occuper le cadre : {span}");
        // Les notes liées sont plus proches que la moyenne.
        let d = |i: NoteId, j: NoteId| (a[i.0][0] - a[j.0][0]).hypot(a[i.0][1] - a[j.0][1]);
        let linked: Vec<f32> = v.edges().map(|(i, j)| d(i, j)).collect();
        let mean_linked = linked.iter().sum::<f32>() / linked.len() as f32;
        let mut all = 0.0;
        let mut n = 0;
        for i in 0..v.len() {
            for j in i + 1..v.len() {
                all += d(NoteId(i), NoteId(j));
                n += 1;
            }
        }
        assert!(mean_linked < all / n as f32 * 0.8, "{mean_linked} contre {}", all / n as f32);
        // Une seconde passe repart de la mémoire et reste stable.
        let c = network_layout(&GraphInput::from_vault(&v, |id| v.note(id).folder.clone()), &mut memory);
        let moved = a.iter().zip(&c).map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0.0f32, f32::max);
        assert!(moved < 2.5, "la carte bouge trop : {moved}");
    }
}
