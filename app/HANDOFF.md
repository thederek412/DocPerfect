# DocPerfect — handoff

**What this is:** a word processor for the desktop that works like the classic
WordPerfect terminal program. One window, plain files, no account and no
internet. It is written in Rust with eframe/egui and is an independent
clean-room rebuild: it contains no code or data from the original.

**Where it stands:** complete for everyday typing, editing, finding, checking
spelling, saving, page setup, print previewing, and exporting to PDF. The
window starts on the classic empty dark screen shown in `shots/now.png` with a
default document font of **Times Roman 12pt**. The release build passes, all
16 unit tests pass, and the startup, Reveal Codes, Font chooser, Print Preview,
About, and Page Setup screens have been visually verified.

The one known visual difference from the original reference is the lettering:
the original uses a bitmap terminal font, while this rebuild draws with the
Terminus font at a matching character-cell size. The window frame is painted by
the program rather than by the operating system, so it looks the same
everywhere.

---

## 1. Start here

- **Just want to use it?** See “Put it on a computer” below.
- **Want to know the keys?** The full table is in `README.md`. The short
  version: `Esc` then `=` (or `Alt+=`) opens the menus, `F1` cancels, `F2`
  finds, `F7` exits, `F10` saves, `Ctrl+O` / `F5` / `Shift+F10` opens a file.
- **Want to pick a font or size?** `Font > Base Font...` (`Ctrl+F8`) lists all
  35 classic faces with a live sample, and `Larger Text` / `Smaller Text` set
  output point sizes (inline or on a selected block), visible in Reveal Codes
  (`Alt+F3` or `Ctrl+F3`).
- **Want to configure page layout or export PDF?** `File > Page Setup...` (or
  `Graphics > Page Setup...`) configures paper size, orientation, and margins.
  `Shift+F7` opens Print Preview (press `P` to export PDF), or use
  `File > Export to PDF...` / `--export-pdf <out.pdf>`.

## Put it on a computer

The source builds on Windows, macOS and Linux, so the same project gives you a
program on every computer you own. You only need Rust installed once on each
computer (from <https://rustup.rs>).

1. Copy the whole `app` folder to the computer.
2. Open a terminal in that folder and run:

   ```sh
   cargo build --release
   ```

3. The program is created at:

   - Linux / macOS: `target/release/docperfect`
   - Windows: `target\release\docperfect.exe`

4. Copy that single file anywhere you like — for example the desktop, or a
   folder kept in sync between your computers. It has no installer and needs
   no other files beside it. Double-click it (or run it) to start.

Your documents and settings are kept in your own user folder, not next to the
program:

- Linux: `~/.config/docperfect/`
- Windows: `%APPDATA%\docperfect\`
- macOS: `~/.config/docperfect/`

Documents are ordinary UTF-8 text with short headers (`\#WPD1`, `\#FONT`,
`\#SIZE`, and optional `\#PAGE`). A plain `.txt` or `.md` file opens without
conversion, and `Text Out` writes a clean plain-text copy.

## What is built

- The terminal writing screen with the **File / Edit / Layout / Mark / Tools /
  Font / Graphics / Help** menu bar, the block cursor, and the right-aligned
  `Doc / Pg / Ln / Pos` status line.
- Menus that open with `Esc` `=` or `Alt+=`, work with arrow keys and mouse,
  and display bold key-press shortcuts across menus, legends, buttons, and
  dialog footers.
- Five colour schemes (Terminal, Blue, Amber, Mono, Paper) and an optional
  function-key guide, under `File > Setup...` (`Shift+F1`).
- Typing, wrapping, Insert/Typeover, tabs, indents, line spacing (`100%`,
  `150%`, `200%`), bold, underline, italic, centring, flush right, and hard page
  breaks (`Alt+Enter` / `Ctrl+Enter`).
- Default base font **Times Roman 12pt** plus per-block and inline font/point
  size formatting (`\F{...}` and `\S{...}`), editable and removable in Reveal
  Codes (`Alt+F3` / `Ctrl+F3`).
- Desktop-friendly `Ctrl` fallbacks alongside classic `Alt+F*` hotkeys (`Ctrl+F1`
  Thesaurus, `Ctrl+H` Replace, `Ctrl+F3` Reveal Codes, `Ctrl+F4` /
  `Ctrl+Shift+F4` Block, `Ctrl+F6` Flush Right, `Ctrl+O` Open).
- Block selection, copy, cut, paste, undo and redo.
- New, Open (`Ctrl+O` / `F5` / `Shift+F10`), Save (`F10`), Save As, Text Out,
  and automatic crash-recovery copies.
- Find, find next, find backwards, and find & replace.
- Spell check with suggestions and a personal dictionary; a built-in thesaurus.
- Reveal Codes, Document Summary, **Page Setup** (Letter / Legal / A4,
  Portrait / Landscape, and 0.25"-step Top/Bottom/Left/Right margins), and
  Print Preview (`Shift+F7`) with **1.2×** baseline-to-baseline line leading.
- Vector **PDF Export** (`File > Export to PDF...`, `P` in Print Preview, or
  headless CLI `docperfect [input.wpd] --export-pdf <output.pdf>`).
- Up to four documents open at once, switched with `Shift+F3`.
- All 35 URW base faces, with WordPerfect's display names and the PostScript
  name shown beside the sample.
- Headless screenshot & inspection flags (`--screenshot <file.png>`,
  `--show-fonts`, `--show-preview`, `--show-codes`, `--show-about`,
  `--show-page-setup`).

## What is not built

These were named by the public documentation of the original but are outside
this edition. Nothing here is hidden in the program:

- Macros and mail merge.
- Tables, columns, footnotes and styles.
- The equation and graphics editors.
- Printing straight to a physical printer driver (use Export to PDF or Print
  Preview).
- Online collaboration or cloud storage.

The spelling dictionary is a general English word list. Proper nouns and words
written in all capitals are deliberately not flagged.

## If you want to change it

The code lives in `src/`:

| File | What it holds |
| --- | --- |
| `main.rs` | command line (`--screenshot`, `--export-pdf`, `--show-*`), window setup |
| `app.rs` | menus, dialogs, Page Setup, Reveal Codes, keyboard handling, editor |
| `model.rs` | document model, fonts/sizes/page setup, editing ops, `.wpd` format |
| `preview.rs` | run measurement, wrapping, 1.2× leading, page layout & preview drawing |
| `pdf.rs` | pure-Rust PDF generator (`printpdf`) matching preview layout & fonts |
| `theme.rs` | the 35 URW faces, colour palettes, and Terminus character-cell look |
| `chrome.rs` | the painted title bar and window border |
| `dict.rs` | spelling and thesaurus data |

Useful commands, run from `app/`:

```sh
cargo build --release                                      # build
cargo test --release                                       # run all 16 tests
cargo run --release                                        # start GUI
cargo run -- --export-pdf=out.pdf                          # headless PDF export
xvfb-run -a -s "-screen 0 1280x800x24" cargo run -- --screenshot=shots/now.png
```

Rebuild screenshots after layout changes using `--screenshot` with `--show-fonts`,
`--show-preview`, `--show-codes`, `--show-about`, or `--show-page-setup`.

## How it was checked

- `cargo build --release` compiles cleanly with zero warnings.
- `cargo test --release` passes all 16 unit tests covering `.wpd` markup round
  trips (base font, inline font/size, Page Setup), Reveal Codes deletion,
  wrapping, Typeover, all 35 URW faces, dictionary checks, and PDF generation
  (header/EOF, multi-page formatting, custom A4 landscape layout validated via
  `lopdf`, `pdfinfo`, `pdftotext`, and `pdftoppm`).
- Visual screenshot checks verified for startup (`shots/now.png`), Base Font
  (`shots/fonts.png`), Print Preview (`shots/preview.png`), Reveal Codes
  (`shots/reveal_codes.png`), About DocPerfect, and Page Setup.

## A note on clean room

The original installed on this computer was never opened, read, listed, run
or decompiled. Everything here was rebuilt from the supplied reference
picture and public documentation of how WordPerfect worked. The URW fonts and
the Terminus font are included under their own licences; see `README.md` and
the licence files in `assets/fonts/`.

## Ideas for a next round

- System printer integration / print dialog to send PDFs or pages directly to a
  printer.
- A simple table editor, since tables are the most noticeable missing feature
  for everyday documents.
- Remembering recent documents on the File menu.
