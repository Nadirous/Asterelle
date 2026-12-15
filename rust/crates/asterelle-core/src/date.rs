//! Dates civiles sans dépendance, en jours depuis le 1er janvier 1970 (UTC).

/// Jours depuis l’époque Unix pour une date civile (algorithme de H. Hinnant).
/// Le jour peut déborder du mois, comme `Date.UTC` en JavaScript.
pub fn days_from_civil(year: i64, month: u32, day: i64) -> i64 {
    let (y, m) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m as i64 + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + day - 1
}

/// Date civile `(année, mois 1–12, jour)` d’un nombre de jours depuis l’époque.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

const MONTHS: [&str; 12] = [
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre",
    "octobre", "novembre", "décembre",
];

/// « 3 octobre 2025 ».
pub fn long_fr(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{d} {} {y}", MONTHS[m as usize - 1])
}

const WEEKDAYS: [&str; 7] = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"];

/// « Mardi 15 décembre » : jour de la semaine en casse de phrase, sans année.
pub fn day_label_fr(days: i64) -> String {
    let (_, m, d) = civil_from_days(days);
    // Le 1er janvier 1970 était un jeudi.
    let weekday = WEEKDAYS[(days + 3).rem_euclid(7) as usize];
    format!("{weekday} {d} {}", MONTHS[m as usize - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_overflows_like_js() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        // Date.UTC(2025, 9, 35) = 4 novembre 2025
        assert_eq!(civil_from_days(days_from_civil(2025, 10, 35)), (2025, 11, 4));
        assert_eq!(long_fr(days_from_civil(2025, 10, 3)), "3 octobre 2025");
        assert_eq!(day_label_fr(days_from_civil(2026, 12, 15)), "Mardi 15 décembre");
        assert_eq!(day_label_fr(0), "Jeudi 1 janvier");
    }
}
