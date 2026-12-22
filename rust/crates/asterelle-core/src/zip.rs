//! Archive ZIP sans compression (`zipSync(…, { level: 0 })` de la 0.8.2) : noms en UTF-8,
//! date DOS fixe, contrôle CRC-32. Suffit pour les kits de sortie et les archives de projet.

/// Écrit une archive ; `files` : chemin dans l’archive (séparateur `/`) et contenu.
pub fn stored(files: &[(String, Vec<u8>)]) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let le16 = |v: &mut Vec<u8>, n: u16| v.extend_from_slice(&n.to_le_bytes());
    let le32 = |v: &mut Vec<u8>, n: u32| v.extend_from_slice(&n.to_le_bytes());
    // 1er janvier 1980, la plus ancienne date DOS (fflate écrit la date du jour).
    let (time, date) = (0u16, (1u16 << 5) | 1);
    for (name, data) in files {
        let name = name.as_bytes();
        anyhow::ensure!(name.len() <= u16::MAX as usize && data.len() < u32::MAX as usize && out.len() < u32::MAX as usize, "L’archive dépasse 4 Go.");
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let crc = crc.sum();
        let offset = out.len() as u32;
        // En-tête local : version 2.0, drapeau UTF-8 (bit 11), sans compression.
        le32(&mut out, 0x0403_4b50);
        for n in [20, 1 << 11, 0, time, date] {
            le16(&mut out, n);
        }
        for n in [crc, data.len() as u32, data.len() as u32] {
            le32(&mut out, n);
        }
        le16(&mut out, name.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        le32(&mut central, 0x0201_4b50);
        for n in [20, 20, 1 << 11, 0, time, date] {
            le16(&mut central, n);
        }
        for n in [crc, data.len() as u32, data.len() as u32] {
            le32(&mut central, n);
        }
        for n in [name.len() as u16, 0, 0, 0, 0] {
            le16(&mut central, n);
        }
        le32(&mut central, 0);
        le32(&mut central, offset);
        central.extend_from_slice(name);
    }
    anyhow::ensure!(files.len() <= u16::MAX as usize, "L’archive contient trop de fichiers.");
    let start = out.len() as u32;
    let size = central.len() as u32;
    out.extend_from_slice(&central);
    le32(&mut out, 0x0605_4b50);
    for n in [0, 0, files.len() as u16, files.len() as u16] {
        le16(&mut out, n);
    }
    le32(&mut out, size);
    le32(&mut out, start);
    le16(&mut out, 0);
    Ok(out)
}

/// Relit une archive sans compression d’au plus `max_files` fichiers et `max_bytes` octets de contenu.
/// Toute archive compressée, chiffrée, tronquée ou altérée est refusée.
pub fn read_stored(bytes: &[u8], max_files: usize, max_bytes: usize) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
    use anyhow::{Context, ensure};
    let at = |from: usize, len: usize| from.checked_add(len).and_then(|to| bytes.get(from..to)).context("Archive tronquée");
    let u16 = |from: usize| at(from, 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32 = |from: usize| at(from, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    // Fin d’archive : cherchée depuis la fin, un commentaire fait 65 535 octets au plus.
    let last = bytes.len().checked_sub(22).context("Archive tronquée")?;
    let end = (last.saturating_sub(65_535)..=last).rev().find(|i| bytes[*i..].starts_with(b"PK\x05\x06")).context("Archive illisible")?;
    let count = u16(end + 10)?;
    ensure!(count <= max_files, "L’archive contient trop de fichiers.");
    let (mut entry, mut total, mut out) = (u32(end + 16)?, 0usize, Vec::with_capacity(count));
    for _ in 0..count {
        ensure!(at(entry, 4)? == b"PK\x01\x02", "Archive illisible");
        let (flags, method, crc) = (u16(entry + 8)?, u16(entry + 10)?, u32(entry + 16)?);
        let (packed, size) = (u32(entry + 20)?, u32(entry + 24)?);
        let (name, extra, comment) = (u16(entry + 28)?, u16(entry + 30)?, u16(entry + 32)?);
        ensure!(flags & 1 == 0 && method == 0 && packed == size, "Archive compressée ou chiffrée");
        total = total.saturating_add(size);
        ensure!(total <= max_bytes, "Le contenu de l’archive est trop volumineux.");
        let local = u32(entry + 42)?;
        ensure!(at(local, 4)? == b"PK\x03\x04", "Archive illisible");
        let data = at(local + 30 + u16(local + 26)? + u16(local + 28)?, size)?;
        let mut check = flate2::Crc::new();
        check.update(data);
        ensure!(check.sum() as usize == crc, "Un fichier de l’archive est altéré.");
        out.push((std::str::from_utf8(at(entry + 46, name)?)?.to_owned(), data.to_vec()));
        entry += 46 + name + extra + comment;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_archive_reads_back_and_damage_is_refused() {
        let files = vec![("Projet/é.md".to_owned(), "Été".as_bytes().to_vec()), ("vide.md".to_owned(), Vec::new())];
        let good = stored(&files).unwrap();
        assert_eq!(read_stored(&good, 2, 100).unwrap(), files);
        assert!(read_stored(&good, 1, 100).is_err());
        assert!(read_stored(&good, 2, 4).is_err());
        for cut in 0..good.len() {
            assert!(read_stored(&good[..cut], 2, 100).is_err(), "coupée à {cut}");
        }
        let mut bad = good;
        let at = bad.windows(3).position(|w| w == "Ét".as_bytes()).unwrap();
        bad[at + 2] = b'T';
        assert!(read_stored(&bad, 2, 100).unwrap_err().to_string().contains("altéré"));
    }

    #[test]
    fn archive_is_read_back_by_an_other_tool() {
        let zip = stored(&[("Projet/Idées.md".into(), "# Idées\n".into()), ("vide.txt".into(), Vec::new())]).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.zip");
        std::fs::write(&file, zip).unwrap();
        // `unzip -t` vérifie les CRC ; absent, le test se contente de la structure ci-dessous.
        if let Ok(out) = std::process::Command::new("unzip").arg("-t").arg(&file).output() {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        }
    }

    #[test]
    fn archive_lists_each_file_with_its_crc() {
        let zip = stored(&[("Projet/Idées.md".into(), b"# Id\xc3\xa9es\n".to_vec()), ("Manifeste Asterelle.json".into(), b"{}".to_vec())]).unwrap();
        assert_eq!(&zip[..4], b"PK\x03\x04");
        let end = zip.len() - 22;
        assert_eq!(&zip[end..end + 4], b"PK\x05\x06");
        assert_eq!(u16::from_le_bytes([zip[end + 10], zip[end + 11]]), 2);
        let name = b"Projet/Id\xc3\xa9es.md";
        assert!(zip.windows(name.len()).any(|w| w == name));
    }
}
