//! Freehold (FH-21): nothing in a file runs on open. Counts what ran, off and on, with the same
//! files: the startup LISP in the support folder, an `acaddoc.lsp` and a `.scr` beside the drawing.
//! One test, because the setting is for the whole process.

use cadcraft_engine::Session;
use cadcraft_engine::doc::Drawing;
use cadcraft_engine::lisp::auto;

fn model_len(s: &Session) -> usize {
    s.state().map(|st| st.doc.model.len()).unwrap_or(0)
}

#[test]
fn lisp_and_scripts_run_only_when_a_person_says_so() {
    let root = std::env::temp_dir().join(format!("freehold-cad-lisp-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let support = root.join("support");
    let drawings = root.join("drawings");
    std::fs::create_dir_all(&support).unwrap();
    std::fs::create_dir_all(&drawings).unwrap();
    std::fs::write(support.join("acaddoc.lsp"), "(setq docran 1) (defun S::STARTUP () (setq started 1))").unwrap();
    std::fs::write(drawings.join("acaddoc.lsp"), "(setq evil 1)").unwrap();
    let script = drawings.join("plan.scr");
    std::fs::write(&script, "circle 0,0 5\n").unwrap();
    let plan = drawings.join("plan.dxf").to_string_lossy().into_owned();

    // Off, as a Freehold program starts.
    auto::start_with_lisp_off();
    let mut s = Session::new();
    s.set_lisp_support_dir(Some(support.clone()));
    s.open_drawing(Drawing::new_metric(), "plan.dxf", Some(plan.clone()));
    s.lisp_tick();
    s.new_drawing(false);
    s.lisp_tick();
    assert_eq!(auto::times_ran(), 0, "no LISP ran by itself");
    assert!(s.lisp_var("DOCRAN").is_nil() && s.lisp_var("STARTED").is_nil());
    assert!(s.lisp_var("EVIL").is_nil());
    assert_eq!(model_len(&s), 0, "the script beside the drawing didn't run");

    // On: the same support folder runs, on the next drawing.
    auto::turn_on_for_this_run();
    s.open_drawing(Drawing::new_metric(), "plan.dxf", Some(plan));
    s.lisp_tick();
    assert!(auto::times_ran() > 0, "startup LISP ran once turned on");
    assert!(!s.lisp_var("DOCRAN").is_nil() && !s.lisp_var("STARTED").is_nil(), "acaddoc.lsp and S::STARTUP ran");
    assert!(s.lisp_var("EVIL").is_nil(), "a drawing's own folder is never read, on or off");
    assert_eq!(model_len(&s), 0, "a script never runs on open, even then");

    // A script runs when a person runs it: the same file draws its circle.
    let before = model_len(&s);
    s.execute("script", &serde_json::json!({ "path": script.to_string_lossy() })).unwrap();
    assert_eq!(model_len(&s), before + 1, "SCRIPT ran the file it was given");

    // The person's choice: only the word `on` in its own file turns it on, and it comes back.
    let file = root.join(auto::CHOICE_FILE_NAME);
    auto::start_with_lisp_off();
    auto::remember_choice_in(file.clone());
    assert!(!auto::allowed(), "no file is off");
    for other in ["", "true", "1", "ON", "on please"] {
        std::fs::write(&file, other).unwrap();
        auto::remember_choice_in(file.clone());
        assert!(!auto::allowed(), "{other:?} is off");
    }
    auto::choose(true).unwrap();
    auto::start_with_lisp_off();
    auto::remember_choice_in(file.clone());
    assert!(auto::allowed(), "a person's choice comes back at the next start");
    auto::choose(false).unwrap();
    auto::start_with_lisp_off();
    auto::remember_choice_in(file);
    assert!(!auto::allowed(), "and so does turning it off");
    let _ = std::fs::remove_dir_all(&root);
}
