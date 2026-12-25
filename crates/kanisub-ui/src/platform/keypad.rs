//! Telling the number pad's keys from the digits above the letters. Aegisub
//! gives Ctrl with either another meaning; nsh takes them for the same key.
//! Where the host can tell them apart, it hands these over as keys no
//! keyboard sends with Ctrl. Elsewhere they are what nsh takes them for.

/// The keys on the number pad that Ctrl gives a meaning, each with the
/// function key that stands for it.
pub const STAND_INS: [(&str, u8); 6] =
    [("num2", 13), ("num8", 14), ("num4", 15), ("num6", 16), ("numadd", 17), ("numsubtract", 18)];

/// `keys` as nsh is asked for them.
pub fn stroke(keys: &str) -> String {
    let stand_in = STAND_INS.iter().find_map(|(name, key)| {
        let held = keys.strip_suffix(name)?;
        Some(format!("{held}f{key}"))
    });
    stand_in.unwrap_or_else(|| keys.to_owned())
}
