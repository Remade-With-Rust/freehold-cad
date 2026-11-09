//! Freehold: the names this program writes into a drawing are Freehold CAD's, and the names
//! CADCraft wrote are still read. They are renamed here, as a file is read, so a drawing
//! opens the same either way and comes out with the new names when a person saves it. Nothing on
//! disk changes until then.
//!
//! | Where in the DXF | Old | New |
//! |---|---|---|
//! | Extended-data application (group 1001) | `CADCRAFT` | `FREEHOLDCAD` |
//! | Named-object-dictionary keys (group 3) | `CADCRAFT_*` | `FREEHOLDCAD_*` |
//! | Header variables (group 9) | `$CADCRAFT_*` | `$FREEHOLDCAD_*` |
//! | Text style font (group 3, or 1000 in its extended data), the built-in drafting font | `CADCraft Stroke` | `Freehold CAD Stroke` |
//! | Page setup device (group 2), the built-in plot devices | `CADCraft PDF`, `PNG`, `SVG` | `Freehold CAD PDF`, `PNG`, `SVG` |
//!
//! The old names are compared without regard to case and spelled here in lower case, so no upstream
//! name in its own spelling reaches the binary.

use cadcraft_dxf::{Tag, Value};

/// The extended-data application this program writes.
pub(crate) const APP: &str = "FREEHOLDCAD";
/// The prefix of this program's dictionary keys and header variables.
pub(crate) const PREFIX: &str = "FREEHOLDCAD_";
const OLD_APP: &str = "cadcraft";
const OLD_PREFIX: &str = "cadcraft_";
const OLD_FONT: &str = "cadcraft stroke";
const OLD_DEVICE: &str = "cadcraft ";
/// The built-in plot devices' kinds, after the program's name.
const DEVICE_KINDS: [&str; 3] = ["PDF", "PNG", "SVG"];

fn starts_with_ignore_case(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// A dictionary key or header variable this program would write: capitals, digits, underscores.
fn key_like(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// The new name for an old one in group `code`, or `None` to leave it.
pub(crate) fn renamed(code: i32, v: &str) -> Option<String> {
    match code {
        1001 if v.trim().eq_ignore_ascii_case(OLD_APP) => Some(APP.to_string()),
        // A text style's font: its file (group 3), or the name kept in the style's own extended data
        // when the file names a stand-in for other programs (group 1000 after `FONT`).
        3 | 1000 if v.trim().eq_ignore_ascii_case(OLD_FONT) => Some(cadcraft_fonts::BUILTIN_FONT.to_string()),
        3 if starts_with_ignore_case(v, OLD_PREFIX) && key_like(&v[OLD_PREFIX.len()..]) => Some(format!("{PREFIX}{}", &v[OLD_PREFIX.len()..])),
        9 if v.starts_with('$') && starts_with_ignore_case(&v[1..], OLD_PREFIX) => Some(format!("${PREFIX}{}", &v[1 + OLD_PREFIX.len()..])),
        2 if starts_with_ignore_case(v, OLD_DEVICE) => {
            let kind = v[OLD_DEVICE.len()..].trim();
            DEVICE_KINDS.iter().find(|k| k.eq_ignore_ascii_case(kind)).map(|k| format!("Freehold CAD {k}"))
        }
        _ => None,
    }
}

/// Renames every old name in a file's groups, before anything reads them.
pub(crate) fn rename_old(tags: &mut [Tag]) {
    for t in tags {
        let new = match &t.value {
            Value::Str(v) => renamed(t.code, v),
            _ => None,
        };
        if let Some(new) = new {
            t.value = Value::Str(new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_names_become_new_and_nothing_else_moves() {
        let old = |s: &str| s.replace("FREEHOLDCAD", &OLD_APP.to_uppercase());
        assert_eq!(renamed(1001, &old(APP)).as_deref(), Some(APP));
        assert_eq!(renamed(3, &old("FREEHOLDCAD_CONSTRAINTS")).as_deref(), Some("FREEHOLDCAD_CONSTRAINTS"));
        assert_eq!(renamed(9, &old("$FREEHOLDCAD_LAYISO")).as_deref(), Some("$FREEHOLDCAD_LAYISO"));
        assert_eq!(renamed(3, "Cadcraft Stroke").as_deref(), Some(cadcraft_fonts::BUILTIN_FONT));
        assert_eq!(renamed(1000, "CADCRAFT STROKE").as_deref(), Some(cadcraft_fonts::BUILTIN_FONT));
        assert_eq!(renamed(2, "CADCRAFT pdf").as_deref(), Some("Freehold CAD PDF"));
        // A person's own text, names and other programs' data stay as they are.
        for (code, v) in [(1, "CADCRAFT"), (2, "CADCRAFT"), (3, "cadcraft_ said so"), (8, "cadcraft_layer"), (1000, "CADCRAFT"), (2, "cadcraft plotter"), (1001, "ACAD")] {
            assert_eq!(renamed(code, v), None, "{code} {v}");
        }
        // New names are left alone.
        assert_eq!(renamed(1001, APP), None);
        assert_eq!(renamed(3, cadcraft_fonts::BUILTIN_FONT), None);
    }
}
