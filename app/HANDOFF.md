# DocPerfect — handoff

**What this is:** a word processor for the desktop that works like the classic
WordPerfect terminal program. One window, plain files, no account and no
internet. It is written in Rust with eframe/egui and is an independent
clean-room rebuild: it contains no code or data from the original.

**Where it stands:** complete for everyday typing, editing, finding, checking
spelling, saving, previewing and printing to a text file. The window starts on
the empty classic dark screen shown in `shots/now.png`. The build passes, the
test suite passes (9 tests), and the automated picture check says the startup
screen looks about 99% like `reference/picture-1.png`.

The one known visual difference is the lettering: the original uses a bitmap
terminal font, while this rebuild draws with the Terminus font at a matching
character-cell size. The window frame is painted by the program rather than by
the operating system, so it looks the same everywhere.

---

## 1. Start here

- **Just want to use it?** See “Put it on a computer” below.
- **Want to know the keys?** The full table is in `README.md`. The short
  version: `Esc` then `=` opens the menus, `F1` cancels, `F2` finds,
  `F7` exits, `F10` saves, `Shift+F10` opens a file.
- **Want to pick a font?** `Font > Base Font` (or `Ctrl+F8`) lists all 35
  classic faces with a live sample. The choice is saved with the document.
- **Want to see the printed page?** `Shift+F7` opens the page preview.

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

Documents are ordinary UTF-8 text with a small header. A plain `.txt` or `.md`
file opens without conversion, and `Text Out` writes a clean plain-text copy.

## What is built

- The terminal writing screen with the File / Edit / Search / Layout / Mark /
  Tools / Font / Graphics / Help menu bar, the block cursor, and the
  right-aligned `Doc / Pg / Ln / Pos` status line.
- Menus that open with `Esc` `=`, work with the arrow keys and the mouse, and
  close with `Esc`.
- Four colour schemes (dark, blue, amber, mono, paper) and an optional
  function-key guide, under `File > Setup`.
- Typing, wrapping, Insert/Typeover, tabs, indents, line spacing, bold,
  underline, italic, centring, flush right, and hard page breaks.
- Block selection, copy, cut, paste, undo and redo.
- Save, Save As, Retrieve, New, Text Out, and automatic recovery copies.
- Find, find next, find backwards, and find & replace.
- Spell check with suggestions and a personal dictionary; a small thesaurus.
- Reveal Codes, document summary, and a printed-page preview on US Letter.
- Up to four documents at once, switched with `Shift+F3`.
- All 35 URW base faces, with WordPerfect's display names and the PostScript
  name shown beside the sample.
- `--screenshot <file.png>` saves a picture of the window and exits. This is
  how the automated checks see the program; it opens the window without
  taking focus.

## What is not built

These were named by the public documentation of the original but are outside
this edition. Nothing here is hidden in the program:

- Macros and mail merge.
- Tables, columns, footnotes and styles.
- The equation and graphics editors.
- Printing straight to a printer. Use Print Preview, or print the Text Out
  file from another program.
- Online collaboration or cloud storage.

The spelling dictionary is a general English word list. Proper nouns and words
written in all capitals are deliberately not flagged.

## If you want to change it

The code lives in `src/`:

| File | What it holds |
| --- | --- |
| `main.rs` | command line, window setup, screenshot mode |
| `app.rs` | menus, dialogs, keyboard handling, the editor screen |
| `model.rs` | the document, editing operations, the file format |
| `preview.rs` | measuring text in the chosen face and laying out the page |
| `theme.rs` | the 35 faces, colours, and the character-cell look |
| `chrome.rs` | the painted title bar and window border |
| `dict.rs` | spelling and thesaurus data |

Useful commands, run from `app/`:

```sh
cargo build --release      # build
cargo test                 # run the 9 tests
cargo run --release        # start it
cargo run --release -- --screenshot shots/now.png   # take a picture
```

Rebuild the picture after any layout change and compare it with
`reference/picture-1.png`. The two extras `--show-fonts` and `--show-preview`
open those screens directly for a screenshot, which is handy when checking
them.

## How it was checked

- `cargo build --release` succeeds.
- `cargo test` passes 9 tests covering the file format, wrapping, Typeover,
  base-font round trips, all 35 faces, and the dictionary.
- The startup screenshot starts and draws at 976×588 and the automated
  comparison reports about 99% likeness to the reference picture.
- The font chooser and page preview were each opened and screenshotted.

## A note on clean room

The original installed on this computer was never opened, read, listed, run
or decompiled. Everything here was rebuilt from the supplied reference
picture and public documentation of how WordPerfect worked. The URW fonts and
the Terminus font are included under their own licences; see `README.md` and
the licence files in `assets/fonts/`.

## Ideas for a next round

- A real page-count and print dialog, so a document can go straight to a
  printer on each computer.
- A simple table editor, since tables are the most noticeable missing feature
  for everyday documents.
- Remembering the last few documents on the File menu.
- PDF export is now implemented (`File > Export to PDF...`, `P` in Print Preview, or CLI `--export-pdf`).
