//! Freehold (FH-21): a `.lsp` file that is opened (named on the command line, dropped, picked in
//! Open, handed over by a host) doesn't run until a person turns that on. Counts it, off and on, with
//! the same file. One test, because the setting is for the whole process.

use cadcraft_engine::Session;
use cadcraft_engine::lisp::auto;
use cadcraft_ui_egui::{CadApp, Services};

#[test]
fn an_opened_lisp_file_runs_only_when_turned_on() {
    let dir = std::env::temp_dir().join(format!("freehold-cad-open-lsp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tool.lsp");
    let text = "(setq opened (1+ (if opened opened 0)))";
    std::fs::write(&path, text).unwrap();
    let opened = |app: &CadApp| app.session.lisp_var("OPENED");

    auto::start_with_lisp_off();
    let mut app = CadApp::new(Session::new(), Services::default());
    app.open_path(&path);
    app.open_bytes("tool.lsp", text.as_bytes());
    app.session.lisp_tick();
    assert!(opened(&app).is_nil(), "neither the path nor the bytes ran");
    assert!(app.session.log.iter().any(|l| l.contains("APPLOAD")), "the person is told how to load it: {:?}", app.session.log);

    auto::turn_on_for_this_run();
    app.open_path(&path);
    app.session.lisp_tick();
    assert!(!opened(&app).is_nil(), "the same file runs once turned on");
    let _ = std::fs::remove_dir_all(&dir);
}
