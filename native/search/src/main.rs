use asterelle_search::{Entry, Hit, Note, search};
use serde::{Deserialize, Serialize};
use std::io;
use std::time::Instant;

#[derive(Deserialize)]
struct Benchmark {
    notes: Vec<Note>,
    queries: Vec<String>,
}

#[derive(Serialize)]
struct Measurements {
    index_ms: f64,
    query_ms: Vec<f64>,
    results: Vec<Vec<Hit>>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Benchmark { notes, queries } = serde_json::from_reader(io::stdin().lock())?;
    let started = Instant::now();
    let entries: Vec<_> = notes.into_iter().map(Entry::from).collect();
    let index_ms = started.elapsed().as_secs_f64() * 1_000.0;
    let mut measurements = Measurements {
        index_ms,
        query_ms: Vec::new(),
        results: Vec::new(),
    };
    for query in &queries {
        let started = Instant::now();
        let hits = search(&entries, query);
        measurements
            .query_ms
            .push(started.elapsed().as_secs_f64() * 1_000.0);
        measurements.results.push(hits);
    }
    serde_json::to_writer(io::stdout().lock(), &measurements)?;
    Ok(())
}
