#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

/// The process allocator: rusty_alloc (Remade With Rust), pure Rust. A double free aborts instead
/// of handing one block to two owners.
#[global_allocator]
static ALLOC: rusty_alloc_api::RustyAlloc = rusty_alloc_api::RustyAlloc;

fn main() {
    // A copy of this program started to read or write a DWG file does only that.
    if let Some(code) = cadcraft_io::dwg_worker::serve_if_asked() {
        std::process::exit(code);
    }
    cadcraft_io::dwg_worker::use_own_worker();
    // FH-21: the CLI reads no startup LISP and opens no .lsp, but its engine starts off too.
    cadcraft_engine::lisp::auto::start_with_lisp_off();
    // `args_os`, not `args`: a non-Unicode argument (a Latin-1 file name on Linux) must be
    // reported as an error, not panic before anything is printed.
    let code = cadcraft_cli::run(std::env::args_os().skip(1), &mut std::io::stdout(), &mut std::io::stderr());
    std::process::exit(code);
}
