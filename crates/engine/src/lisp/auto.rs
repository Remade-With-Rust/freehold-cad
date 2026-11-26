//! Freehold: LISP doesn't run by itself until a person turns that on (FH-21).
//!
//! Upstream runs AutoLISP without being asked in two ways: the startup files (`acad.lsp`,
//! `acaddoc.lsp` and their `S::STARTUP`) on every drawing opened or created, and any `.lsp` file
//! that is opened (named on the command line, dropped on the window, picked in Open, or handed over
//! by a host). Each is a program that runs with this person's rights. So a Freehold program calls
//! [`start_with_lisp_off`] first thing, the startup files and the open path ask [`allowed`], and a
//! person turns it on in Options > Open and Save. APPLOAD, the `lisp` command and SCRIPT still run
//! what a person asks them to, as they always did.
//!
//! The person's choice lives in its own file, not in the interface settings or a profile, because
//! those can be replaced as a whole by a command, the control channel and a saved profile. Nothing
//! but [`choose`] writes it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static OFF: AtomicBool = AtomicBool::new(false);
static RAN: AtomicUsize = AtomicUsize::new(0);
static CHOICE_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// What [`choose`] writes for on. Anything else in the file, or no file, means off.
const ON: &str = "on";

/// The name of the choice file in the settings folder.
pub const CHOICE_FILE_NAME: &str = "lisp-runs-by-itself";

/// Off for this process until a person says otherwise. The first line of a Freehold `main`.
pub fn start_with_lisp_off() {
    OFF.store(true, Ordering::SeqCst);
}

/// Turn it on for this run only. Nothing is saved.
pub fn turn_on_for_this_run() {
    OFF.store(false, Ordering::SeqCst);
}

/// Where the person's choice is kept. Applies what it says, and [`choose`] saves there from now on.
pub fn remember_choice_in(path: PathBuf) {
    let on = read_choice(&path);
    OFF.store(!on, Ordering::SeqCst);
    *CHOICE_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
}

fn read_choice(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.trim() == ON)
}

/// May LISP run without a person asking for it now: the startup files, or a `.lsp` file opened?
pub fn allowed() -> bool {
    !OFF.load(Ordering::SeqCst)
}

/// A person's choice, from Options. Takes effect at once. An error means the choice holds for this
/// run but wasn't saved.
pub fn choose(on: bool) -> std::io::Result<()> {
    OFF.store(!on, Ordering::SeqCst);
    let file = CHOICE_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    match file {
        Some(path) => std::fs::write(path, if on { "on\n" } else { "off\n" }),
        None => Ok(()),
    }
}

/// LISP ran without a person asking for it. For the tests that prove nothing did.
pub fn note_ran() {
    RAN.fetch_add(1, Ordering::SeqCst);
}

/// How many times LISP has run by itself in this process.
pub fn times_ran() -> usize {
    RAN.load(Ordering::SeqCst)
}

/// What a person sees when a `.lsp` file is opened while this is off.
pub fn refused_message(name: &str) -> String {
    format!(
        "{name} is an AutoLISP program, and it wasn't run. Load it with APPLOAD, or turn on \"Run LISP by itself\" in Options > Open and Save."
    )
}

// The tests are in `crates/engine/tests/lisp_stays_off.rs`, a process of their own: this setting is
// for the whole process, and upstream's own startup tests in this crate need its default.
