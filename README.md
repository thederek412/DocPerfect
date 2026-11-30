# DocPerfect

DocPerfect is a portable, character-mode word processor for the desktop,
rebuilt in the spirit of WordPerfect for UNIX. One window, ordinary files, no
account and no cloud: copy the executable to a computer, run it, and type.
The window title is `wp`, as in the original; the program itself is DocPerfect.

This is an independent clean-room rebuild. It does not contain code or data
from the original program.

New to the project? [app/HANDOFF.md](app/HANDOFF.md) explains how to put it on
each computer, what is built, what is not, and where to make changes.

## Screenshots

### Classic WordPerfect Blue Screen

![DocPerfect classic WordPerfect Blue editing screen](app/shots/now.png)

### Print Preview (Full Justification, Mixed Styles & Tables)

![DocPerfect Print Preview with full justification and a formatted table](app/shots/justify_preview.png)

### Base Font Chooser (URW Base 35)

![DocPerfect Base Font chooser listing all 35 URW faces](app/shots/fonts.png)

### Table Editor & Reveal Codes

| Table Editor (`Alt+F7` / `Ctrl+F7`) | Reveal Codes (`Alt+F3`) |
| --- | --- |
| ![DocPerfect Table Editor](app/shots/table.png) | ![DocPerfect Reveal Codes](app/shots/reveal_codes.png) |

### Inline Spell Check (`Ctrl+F2` / Left Click)

![DocPerfect inline spell check popup](app/shots/spellfix.png)

## What it does

- **Classic WordPerfect Blue writing view**: white letters on VGA blue (`0, 0, 170`)
  with the menu bar (`File Edit Search Layout Mark Tools Font Graphics Help`),
  right-aligned `Doc / Pg / Ln / Pos` status line, and block cursor. Terminal,
  Amber, Mono, and Paper themes—plus an optional function-key guide—are under
  **File > Setup**.
- **Base Font Chooser (`Ctrl+F8` / `Font > Base Font`)**: searchable list of all
  35 faces from the URW Base 35 set (Courier, Helvetica, Helvetica Narrow, New
  Century Schoolbook, Symbol, Times Roman, URW Bookman, URW Chancery, URW Gothic,
  and URW Palatino), in the same alphabetical order and display names as
  WordPerfect's Base Font screen. All TrueType faces embed cleanly in exported
  PDFs and use exact TrueType advance metrics.
- **Full Formatting & Justification**: word-wrapped text with bold, underline,
  italic, centred, flush-right, and **Layout > Justify Full** paragraphs
  (persisting across `Enter` with a `Justify` status indicator), indents, line
  spacing, hard page breaks, and tabs.
- **Simple Table Editor (`Alt+F7` / `Ctrl+F7`)**: grid tables inside text
  documents with column resizing/equalizing, row and column insert/delete,
  per-cell Left / Center / Right / Full alignment, and Grid + Header / Grid /
  No-border presets, rendered cleanly in Print Preview and PDF export.
- **Block editing & Recovery**: selection by word, sentence, paragraph, or whole
  document, case conversion, copy/cut/paste, undo/redo, and automatic crash
  recovery.
- **Direct Printing (`Ctrl+P`) & PDF Export**: print directly through CUPS
  (`lp` on Linux/macOS) or the OS PDF handler on Windows, with copy counts and
  page ranges (`1-3,5`), or export PDFs (`Save as PDF file...` / `--export-pdf`)
  honouring **Page Setup** paper size, orientation, and margins.
- **Search, Spell Check & Thesaurus**: Find / Find & Replace, dashed underlines on
  unknown words (left-click or `Ctrl+F2` for numbered suggestions), personal
  dictionary, and built-in thesaurus (`Alt+F1`).
- **Reveal Codes & Print Preview**: inspect and delete inline codes in
  **Alt+F3**, and preview exact printed pages in **Shift+F7** at Full, 100%, or
  Fit zoom.
- **Up to 4 open documents** switched with `Shift+F3`.
- **CLI helpers**: `--screenshot <file.png>`, `--show-spell`, `--show-preview <document>`,
  and `--export-pdf <out.pdf>`.

## Base fonts, justification, and page wrapping

The default font for all documents is **Times Roman 12pt**.

Press **Ctrl+F8**, or choose **Font > Base Font**, to open the font chooser.
Choosing **Larger Text** or **Smaller Text** steps inline point size, and all
font/size changes appear as `[Font:Times Roman 12pt]` codes in **Reveal Codes**
(`Alt+F3`), where they can be clicked or deleted cleanly.

The editing screen stays on fixed character cells (`Terminus`), while Print
Preview, system printing, and PDF export measure every run using the bundled URW
fonts' exact TrueType `hmtx` advance widths so preview layout and exported PDFs
match.

**Layout > Justify Full** stretches inter-word spaces evenly to both margins on
wrapped lines (leaving the final line of each paragraph ragged, preserving
leading tab spaces, keeping underlines continuous across stretched spaces, and
continuing across `Enter` and justified table cells). As in the original, the
character editing screen stays left-aligned while showing `Justify` on the
status line.

## Run it

You need Rust (1.75 or newer). From the repository root:

```sh
cd app
cargo run --release
```

To build a standalone release binary:

```sh
cd app
cargo build --release
```

The executable is written to `app/target/release/docperfect` on Linux and macOS,
or `app\target\release\docperfect.exe` on Windows. You can pass a file directly:

```sh
cargo run --release -- study.wpd
```

## Keys

| Key | Action |
| --- | --- |
| `Esc` then `=`, or `Alt+=` | open the menu bar |
| `F1` | cancel / clear a block |
| `F2`, `Shift+F2` | find forward / backward |
| `F3` | help (`F3` three times for About) |
| `F4` | indent the paragraph |
| `F5`, `Shift+F10`, `Ctrl+O` | open file |
| `F6`, `F8`, `Ctrl+I` | bold, underline, italic |
| `F7` | exit |
| `F10` | save |
| `Shift+F1` | setup |
| `Shift+F6`, `Alt+F6` | centre, flush right |
| `Shift+F7` | print preview |
| `Ctrl+P` | print |
| `Alt+F2` | find and replace |
| `Alt+F3` | reveal codes |
| `Alt+F4` or `Ctrl+Shift+F4` | start a block |
| `Alt+Enter` | hard page break |
| `Alt+F1` | thesaurus |
| `Ctrl+F2` | fix marked word at cursor; elsewhere, check document |
| Left-click dashed word | open numbered spelling suggestions |
| `Ctrl+F8` | choose base font |
| `Layout > Justify Full` | full margin justification for paragraphs |
| `Alt+F7`, `Ctrl+F7` | create table / table edit (`Tab` / `Shift+Tab` moves cells) |
| `Insert` | toggle Insert / Typeover |
| `Ctrl+Z` / `Ctrl+Y` | undo / redo |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | copy / cut / paste |
| `Ctrl+S` / `Ctrl+N` | save / new document |
| In Print Preview: `P`, `E` | print, save PDF |
| In Print Preview: `1`, `2`, `3` | Full, 100%, Fit zoom |

## Files & Storage

Documents are UTF-8 text (`\#WPD1` header, optional `\#FONT Times-Roman`, short
backslash codes such as `\B...\b`, `\C`, `\J`, `\P`, and `\#TABLE ... \#ENDTABLE`).
Plain `.txt` and `.md` files open cleanly as text.

Settings, personal dictionary, and crash recovery files live in:

- **Linux / macOS**: `~/.config/docperfect/`
- **Windows**: `%APPDATA%\docperfect\`

## Limits & Licenses

Macros, mail merge, newspaper columns, footnotes, styles, and the equation and
graphics editors are not included.

The terminal screen uses Terminus (SIL Open Font License;
`app/assets/fonts/TERMINUS-LICENSE.txt`). Printable base fonts use the bundled
URW Base 35 set (`app/assets/fonts/urw/`, GNU Affero GPL with the font-embedding
exception; see `app/LICENSE-URW.txt` and `app/COPYING-URW.txt`).
