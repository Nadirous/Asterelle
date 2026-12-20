//! Témoins tirés du vrai bundle 0.8.2 (`b5`, `v5`, `x5`) par `prefs-golden.mjs`.

use asterelle_core::preferences::{combo, normalize, quiet};
use serde_json::Value;

#[test]
fn preferences_normalize_exactly_like_0_8_2() {
    let d: Value = serde_json::from_str(include_str!("fixtures/preferences-0.8.2.json")).unwrap();
    for (case, want) in d["cases"].as_array().unwrap().iter().zip(d["out"].as_array().unwrap()) {
        let got = normalize(case);
        assert_eq!(serde_json::to_string(&got).unwrap(), serde_json::to_string(want).unwrap());
    }
    let inputs = ["Alt+Shift+J", "ctrl+alt+shift+z", "Ctrl+A", "alt + ctrl + q", "Alt+Alt+B", "Ctrl+Shift+1", ""];
    for (i, want) in inputs.iter().zip(d["v"].as_array().unwrap()) {
        assert_eq!(combo(i), want.as_str().unwrap(), "{i}");
    }
    let times = [("22:00", "07:00", "23:30"), ("22:00", "07:00", "12:00"), ("08:00", "12:00", "08:00"), ("08:00", "12:00", "12:00"), ("", "07:00", "03:00"), ("10:00", "10:00", "10:00")];
    for ((from, to, now), want) in times.iter().zip(d["q"].as_array().unwrap()) {
        assert_eq!(quiet(&serde_json::json!({ "quietFrom": from, "quietTo": to }), now), want.as_bool().unwrap());
    }
}
