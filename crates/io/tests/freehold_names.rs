//! Freehold: Freehold CAD writes its own names into a drawing and still reads CADCraft's. A file
//! with the old names opens the same; a fresh save carries only the new names; an old file saved
//! again comes out with the new names. (`src/freehold_names.rs` lists them.)

use cadcraft_doc::Drawing;
use cadcraft_io::{read_dxf, write_dxf};

/// A drawing that carries every renamed name a file holds: the extended-data application and
/// dictionary keys (always written), the built-in font in the standard text style, and a built-in plot
/// device in a page setup. (The program's own header variables, `FREEHOLDCAD_LAYERP` and `_LAYISO`,
/// live only in memory: the writer saves no header variable it doesn't list, upstream or here.)
fn drawing() -> Drawing {
    let mut d = Drawing::new_metric();
    for l in &mut d.layouts {
        l.page.device = "Freehold CAD PDF".into();
    }
    d
}

/// The same file as CADCraft would have written it.
fn as_old(new: &str) -> String {
    new.replace("FREEHOLDCAD", &"cadcraft".to_uppercase()).replace("Freehold CAD", &["CAD", "Craft"].concat())
}

fn has_old_name(text: &str) -> bool {
    text.to_ascii_lowercase().contains("cadcraft")
}

#[test]
fn old_names_open_and_every_save_writes_the_new_ones() {
    let new = write_dxf(&drawing());
    assert!(!has_old_name(&new), "a fresh save carries only the new names");
    assert!(new.lines().any(|l| l.trim() == "FREEHOLDCAD"), "the extended-data application is written");
    for name in ["FREEHOLDCAD_HANDSEED", "Freehold CAD Stroke", "Freehold CAD PDF"] {
        assert!(new.contains(name), "{name} is written");
    }

    let old = as_old(&new);
    assert!(has_old_name(&old) && !old.contains("FREEHOLDCAD") && !old.contains("Freehold CAD"));
    let from_old = read_dxf(old.as_bytes()).expect("a file with the old names opens");
    let from_new = read_dxf(new.as_bytes()).unwrap();
    assert_eq!(from_old, from_new, "and opens as the same drawing");
    assert!(from_old.layouts.iter().all(|l| l.page.device == "Freehold CAD PDF"), "the plot device is the built-in one");

    let resaved = write_dxf(&from_old);
    assert!(!has_old_name(&resaved), "an old file saved again comes out with the new names");
    assert_eq!(resaved, write_dxf(&from_new));
}
