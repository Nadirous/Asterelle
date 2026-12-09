use std::{collections::HashMap, str::Utf8Error};

pub fn for_editor(raw: &[u8]) -> Result<String, Utf8Error> {
    let source = std::str::from_utf8(raw)?;
    Ok(source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

fn lines_with_endings(source: &str) -> Vec<(&str, &str)> {
    let mut lines = Vec::new();
    let mut start = 0;
    let bytes = source.as_bytes();
    while let Some(offset) = bytes[start..]
        .iter()
        .position(|byte| matches!(byte, b'\r' | b'\n'))
    {
        let ending = start + offset;
        let next = if bytes[ending] == b'\r' && bytes.get(ending + 1) == Some(&b'\n') {
            ending + 2
        } else {
            ending + 1
        };
        lines.push((&source[start..ending], &source[ending..next]));
        start = next;
    }
    lines.push((&source[start..], ""));
    lines
}

pub fn for_disk(old: &[u8], next: &str) -> Result<String, Utf8Error> {
    let old = std::str::from_utf8(old)?;
    let prior = old.strip_prefix('\u{feff}');
    let lines = lines_with_endings(prior.unwrap_or(old));
    let fallback = lines
        .first()
        .map(|(_, ending)| *ending)
        .filter(|ending| !ending.is_empty())
        .unwrap_or("\n");
    let mut endings = HashMap::new();
    for (line, ending) in lines.iter().take(lines.len() - 1) {
        endings
            .entry(*line)
            .and_modify(|saved| {
                if *saved != Some(*ending) {
                    *saved = None;
                }
            })
            .or_insert(Some(*ending));
    }
    let mut output = String::with_capacity(next.len());
    if prior.is_some() {
        output.push('\u{feff}');
    }
    let mut rows = next.split('\n').enumerate().peekable();
    while let Some((index, line)) = rows.next() {
        output.push_str(line);
        if rows.peek().is_none() {
            break;
        }
        let matching = lines
            .get(index)
            .filter(|(prior, ending)| *prior == line && !ending.is_empty())
            .map(|(_, ending)| *ending);
        output.push_str(
            matching
                .or_else(|| endings.get(line).copied().flatten())
                .unwrap_or(fallback),
        );
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_keep_bom_and_mixed_endings() {
        let bytes = "\u{feff}L’été\r\nTâches\rAvant\n".as_bytes();
        assert_eq!(for_editor(bytes).unwrap(), "L’été\nTâches\nAvant\n");
        assert_eq!(
            for_disk(bytes, "L’été\nTâches\nAprès\n").unwrap(),
            "\u{feff}L’été\r\nTâches\rAprès\r\n"
        );
        assert!(for_editor(&[0xFF]).is_err());
    }
}
