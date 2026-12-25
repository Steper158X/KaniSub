//! Telling the number pad's keys from the digits above the letters. Aegisub
//! gives Ctrl with either another meaning; nsh takes them for the same key.
//! Where the host can tell them apart, it hands these four over as keys no
//! keyboard sends with Ctrl. Elsewhere they are what nsh takes them for.

/// The digits on the number pad that Ctrl gives a meaning, each with the
/// function key that stands for it.
pub const STAND_INS: [(u8, u8); 4] = [(2, 13), (8, 14), (4, 15), (6, 16)];

/// `keys` as nsh is asked for them.
pub fn stroke(keys: &str) -> String {
    let stand_in = STAND_INS.iter().find_map(|(digit, key)| {
        let held = keys.strip_suffix(&format!("num{digit}"))?;
        Some(format!("{held}f{key}"))
    });
    stand_in.unwrap_or_else(|| keys.to_owned())
}
