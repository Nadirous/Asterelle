//! Numéros de version : `X.Y.Z` pour la version stable, `X.Y.Z-rust.N` pour l’aperçu.

use std::cmp::Ordering;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    /// Numéro de l’aperçu Rust, absent d’une version stable.
    pub rust: Option<u32>,
}

/// Entier sans zéro de tête ni signe.
fn number(s: &str) -> Option<u32> {
    let clean = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'));
    clean.then(|| s.parse().ok()).flatten()
}

impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        let (core, rust) = match s.split_once("-rust.") {
            Some((core, n)) => (core, Some(number(n)?)),
            None => (s, None),
        };
        let mut parts = core.split('.');
        let out = Self { major: number(parts.next()?)?, minor: number(parts.next()?)?, patch: number(parts.next()?)?, rust };
        parts.next().is_none().then_some(out)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        self.rust.map_or(Ok(()), |n| write!(f, "-rust.{n}"))
    }
}

impl Ord for Version {
    /// Un aperçu passe avant la version finale du même numéro.
    fn cmp(&self, o: &Self) -> Ordering {
        let key = |v: &Self| (v.major, v.minor, v.patch, v.rust.unwrap_or(u32::MAX));
        key(self).cmp(&key(o))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_strictly_and_sorted() {
        for bad in ["", "1", "1.2", "1.2.3.4", "01.2.3", "1.2.x", "+1.2.3", "1.2.3-rc.1", "1.2.3-rust.", "1.2.3-rust.01", " 1.2.3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        let mut all: Vec<Version> = ["0.9.0", "0.9.0-rust.10", "0.8.3", "0.9.0-rust.2", "0.10.0"].map(|v| Version::parse(v).unwrap()).into();
        all.sort();
        assert_eq!(all.iter().map(Version::to_string).collect::<Vec<_>>(), ["0.8.3", "0.9.0-rust.2", "0.9.0-rust.10", "0.9.0", "0.10.0"]);
    }
}
