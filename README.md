[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![release](https://img.shields.io/github/v/tag/Remade-With-Rust/freehold-cad)](https://github.com/Remade-With-Rust/freehold-cad/tags)
[![pure Rust](https://img.shields.io/badge/pure-Rust-b7410e.svg)](#release-status)
[![remade with rust](https://img.shields.io/badge/remade--with--rust-portfolio-orange.svg)](https://github.com/remade-with-rust)

### In The Wild
> [MATA Network](https://mata.network) ships Freehold CAD as part of its default creative toolkit, providing sovereign resources in a distributed cloud.

Freehold tools run locally and keep files on the user's machine: no account and no upload. Freehold CAD runs as a desktop app, and an agent can drive it over its CLI and its MCP server.

MATA builds Freehold into its tooling. **Download:** Windows and Apple silicon Mac builds, with SHA-256 checksums, are on [mata.network/freehold/#cad](https://mata.network/freehold/#cad) and on this repo's [Releases](https://github.com/Remade-With-Rust/freehold-cad/releases) page.

# Freehold CAD

## 2D drafting, plans and technical drawings.

Freehold CAD is a 2D drafting tool for plans and technical drawings. It is written in pure Rust. It works in DXF and DWG drawings, keeping its own data in DXF, and outputs SVG, PDF, PNG and TIFF.

## On Remade With Rust crates

Round -3 moved CAD's JPEG decoder for attached raster images. The gate linked the old and new reader into one program and ran 2,492 files through `probe` and `decode`.

| component | replaced | gated on | result | trade-off |
|---|---|---|---|---|
| `rusty_jpeg` 0.4.14 | rusty_jpeg 0.4.7 | 2,492 JPEGs, including 98 copied out of six real PDFs | 0 lost, 0 panics; every intact file byte-identical, including all 98 from the PDFs; 52 open only now (arithmetic-coded and damaged files 0.4.7 refused) | missing data in a damaged file is filled grey where 0.4.7 decoded zero bits; bit flips differ by 5-24 levels with no warning in either version. 12-bit JPEGs stay refused (a choice) |

Nothing to move for JBIG2: hayro-jbig2 is not compiled in any CAD build.

## Release status

- **Pre-alpha:** expect rough edges and keep copies of important files. Release builds are not code-signed yet, so Windows SmartScreen and macOS Gatekeeper warn on first launch.
- **Permissive licence:** MIT OR Apache-2.0.
- **Pure Rust:** the app, its CLI and every house crate in the table are written in Rust.
- **Signed releases:** every release is a signed `freehold-cad-*` tag. This one is `freehold-cad-v0.18.0-3`.
- **Built and tested:** `build-freehold -Test` on the tag's commit: 3,616 passed, 0 failed, 28 ignored.
- **Binary scan:** `scan-binary` found no third-party brand names or links in either program.
- **Supply chain:** `cargo audit` on round -2: 614 crates, 0 vulnerabilities, 14 allowed warnings. `cargo deny` advisories, licences and sources: ok.
- **Gated before it moved:** before each crate move, the old build and the new one ran side by side on the same files. Anything the new crate lost is in the table above, with the fallback that was kept or the reason none was.

## Drive it from an agent

Every Freehold CLI has the same shape:

```sh
freehold-cad-cli commands [FILTER]            # every command, its id and its parameters
freehold-cad-cli describe <command-id>        # one command's full parameter schema
freehold-cad-cli run --in plan.dxf --cmd '<command-id>={...}'
freehold-cad-cli script steps.jsonl --in plan.dxf --save plan.dxf
freehold-cad-cli mcp                          # MCP server on stdio, headless
```

Commands are the API: the menu items are thin wrappers over the same command ids. Read `commands` first rather than guessing ids. A headless session's work is lost when the process exits unless you save.

**MCP.** `freehold-cad-cli mcp` serves CAD's commands on stdio, headless by default. Its only network use is as a client of the running app's control port, which is off unless the app is started with `--control PORT`. MCP resources are `freehold-cad://`. Check `freehold-cad-cli mcp --help` for the bridge flag and any file-access roots.

## Build from a tag

Build from the latest `freehold-*` tag. Its `Cargo.toml` takes the craft-libs crates from folders beside it (the `[patch."https://github.com/storytold/craft-libs"]` section, and `[patch.crates-io]` for vendored crates): `../craft-libs` (tag `freehold-craft-libs-c5a1cbf-3`) and `../craft-libs-92d392c` (tag `freehold-craft-libs-92d392c-1`). Each is a tag of [freehold-craft-libs](https://github.com/Remade-With-Rust/freehold-craft-libs); check them out beside the tool before you build.

```sh
git clone https://github.com/Remade-With-Rust/freehold-cad
git -C freehold-cad checkout freehold-cad-v0.18.0-3
git clone https://github.com/Remade-With-Rust/freehold-craft-libs craft-libs
git -C craft-libs checkout freehold-craft-libs-c5a1cbf-3
git clone https://github.com/Remade-With-Rust/freehold-craft-libs craft-libs-92d392c
git -C craft-libs-92d392c checkout freehold-craft-libs-92d392c-1
cd freehold-cad
cargo build --release --locked
```

Official releases also set the optional `CRAFT_FONTS_DIR` build input to a craft-fonts checkout; NOTICE lists the fonts that embeds. LICENSE-MIT, LICENSE-APACHE and NOTICE are on the tag.

## The Remade With Rust ecosystem

<!-- ORG BOILERPLATE — keep identical across repos -->

**Remade With Rust** is an initiative by **[Mata Network](https://www.mata.network/)**
to rebuild essential C and C++ tools in Rust — for the memory safety, the
predictable performance, and the freedom of a permissive license. Each project
keeps the wire protocols and file formats people already use, in Rust code
you can depend on.

We build the core in the open, test it against real files, and open-source it
so the community can extend it. No copyleft. No surprises. Just the tools we rely on, made faster and
safer.

| Project | What it is |
|---|---|
| 🎬 **[remade_ffmpeg_rs](https://github.com/Remade-With-Rust/remade_ffmpeg_rs)** | **Our FFmpeg alternative.** Drop-in `ffmpeg` and `ffprobe` binaries — demux → decode → filter → encode → mux, rebuilt as composable Rust crates with **zero GPL/LGPL**. Apache-2.0. `rusty_h264` is its H.264 codec. |
| 🧠 **[FFAI](https://github.com/Remade-With-Rust/FFAI)** | **Our sister project: media *for* AI.** "The AI media toolkit, remade with rust." Embedded ASR + TTS (**Mercury**), OCR (**Carmenta**) and vision-language captioning (**Argus**) behind an ffmpeg-style, swap-by-name architecture — no Python, no CUDA. MIT OR Apache-2.0. |
| 🌐 **[Mata Network](https://www.mata.network/)** | **The home page.** *"Stop sacrificing your privacy for convenience."* Sovereign, self-hostable privacy infrastructure — wallet & identity, password manager, contact manager, and a browser extension that stops information leaking as you browse. Remade With Rust is its open-source arm. |

→ All projects: **[github.com/Remade-With-Rust](https://github.com/Remade-With-Rust)**

<!-- /ORG BOILERPLATE -->

## License

MIT OR Apache-2.0, at your option ([LICENSE-MIT](https://github.com/Remade-With-Rust/freehold-cad/blob/freehold-cad-v0.18.0-3/LICENSE-MIT), [LICENSE-APACHE](https://github.com/Remade-With-Rust/freehold-cad/blob/freehold-cad-v0.18.0-3/LICENSE-APACHE)).

Copyright notices for all code in this app, including code it builds on, are kept unchanged in the licence files and [NOTICE](https://github.com/Remade-With-Rust/freehold-cad/blob/freehold-cad-v0.18.0-3/NOTICE) on every release tag. Other projects' names and logos were removed from this build.

Third-party material bundled with the program is listed in [NOTICE](NOTICE), with the per-item list in ATTRIBUTION.md. The licence files are on the tag.

## About Mata Network

Freehold CAD is part of the [remade-with-rust](https://github.com/remade-with-rust)
portfolio from [Mata Network](https://www.mata.network/): the default creative
toolkit for MATA's sovereign, distributed cloud.
