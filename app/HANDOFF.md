# DocPerfect — handoff

**What this is:** a word processor for the desktop that works like the classic
WordPerfect terminal program. One window, plain files, no account and no
internet. It is written in Rust with eframe/egui and is an independent
clean-room rebuild: it contains no code or data from the original.

**Where it stands:** complete for everyday typing, editing, tables, finding,
checking spelling, saving, page setup, print previewing, printing to a printer,
and exporting to PDF. On a Mac it installs as an ordinary application. The
window starts on the classic empty dark screen shown
in `shots/now.png` with a default document font of **Times Roman 12pt**. The
release build passes with zero warnings, all 130 unit tests pass, and the
startup, table, table preview, table Reveal Codes, Create Table, Table Edit,
spelling correction list, Reveal Codes, Font chooser, Print Preview, Print,
About, Page Setup, outline/column/macro dialogs have been visually verified.

**New in this round: Hyphenation, mid-document sections, paragraph flow controls, print attributes, endnotes, special characters, auto-fractions, printer options, and Courier slash weight.**

- **Automatic and soft hyphenation** (`src/hyphen.rs`, `Layout > Paragraph > Auto Hyphenation`, `Tools > Insert > Soft Hyphen` / `Ctrl+-`): pure-Rust English hyphenator with exception table, prefix/suffix rules, VC-CV/V-CV syllabification protecting digraphs/onsets, 3-consecutive-line cap, skipped in monospace/`Code`, plus explicit soft hyphens (`\u{00AD}`) and non-breaking spaces (`\u{00A0}`, `Ctrl+Shift+Space`).
- **Mid-document section breaks** (`Layout > Tabs & Pages > Section Layout...`): change paper size, orientation, margins, line spacing, columns (1-4), vertical column rule, and vertical page centering mid-document (`\#SECTION` in `.wpd`; per-section page layouts/master pages in `.odt`).
- **Paragraph and page-flow controls**: `Layout > Paragraph > Format...` (`space_after`, left/right/hanging indent, keep together, keep with next, center current page), Double Indent (`Shift+F4`), Block Protect, and Center Current Page.
- **Extra attributes & special characters**: Double Underline (`Ctrl+Shift+D`), Redline (`Ctrl+Shift+R`), 12-ink Print Color (`Font > Print Color...`), Endnotes (`Ctrl+Shift+E`, `Layout > Styles & Notes > Endnotes & Options...`), and the Unicode/WP special character picker (`Ctrl+Shift+U`, 7 categories, 12-column grid, `U+XXXX` lookup).
- **Auto-fractions while typing**: converts `1/3` -> `⅓`, `1/2` -> `½`, etc. on delimiters (19 fractions, skips `Code`/Courier/alphanumeric contexts), with an opt-out toggle in `File > Setup...` (`auto_fractions=1/0`).
- **Print dialog printer options**: queries CUPS `lpoptions -l` for Duplex and Paper source (`-o key=val` on `lp`/`lpr`), resetting cleanly per printer and showing "Not offered by printer" when unavailable.
- **Courier fraction slash stroke weight**: composed fractions on all 4 Courier mono faces now draw a vector slash line matched to each face's `-` stroke weight so small preview zooms match native `½` weight while preserving literal `⅓` PDF `/ActualText`.

**Previous round: Outline numbering, Table of Contents, Newspaper columns, and Keystroke macros.**

- **Outline numbering** (`Layout > Outline 1/2/3/Clear`): paragraph-level
  auto-numbering (`1.`, `a.`, `i.`) with automatic renumbering, Enter
  continuation, Reveal Codes `[Outline N]`, editor/Preview/PDF labels, and
  exact metadata round-tripping in `.wpd` and `.odt`.
- **Table of Contents** (`Layout > Table of Contents...`): generated from
  Heading 1-3 and outline paragraphs with a right-margin dotted tab stop and
  page numbers taken from the measured Preview layout; re-running updates the
  existing entries in place and entries remain editable text.
- **Newspaper columns** (`Layout > Columns...`, 1-4 columns, optional vertical
  rule; `Layout > Column Break` / `Ctrl+Shift+Enter`): column flow in Print
  Preview and PDF export (including tables inside columns), Reveal Codes
  `[Cols:N]`/`[Col Break]`, `.wpd` `\#COLUMNS`, and ODF `style:columns`
  export plus metadata round-trip.
- **Insert Dingbat** (`Tools > Insert Dingbat...`): modal glyph picker over
  the font's own 201 printable Zapf Dingbats slots (14-column grid with arrows
  and mouse clicks), live large preview, and a manual single-character code
  field; inserts the chosen glyph with the Zapf Dingbats font override, shown
  in the editor, Reveal Codes (`[Dingbat:0x61 'a']`), Preview, and PDF export.
- **Macros** (`Ctrl+F10` record/stop, `Ctrl+F11` play, Tools menu):
  plain-text `.mac` files in `macros/` under the settings folder storing typed
  text, pasted text, keys, and menu commands; replay drives the same keyboard
  and command paths as live input. Implemented in `src/macros.rs` with unit
  tests for format round-trip, name validation, key mapping, and disk storage.

**Earlier round: a Mac application for the Applications folder.**

- **One command makes the app.** `pack/macos.sh` compiles and assembles
  `dist/DocPerfect.app`. `--install` copies it into `/Applications` and registers
  it with Finder, `--cli` writes a `docperfect` command into a bin folder so
  `docperfect study.wpd` works, `--dmg` writes a disk image to carry to another
  Mac, `--universal` combines Apple Silicon and Intel code into one binary, and
  `--no-build` reuses what is already compiled. Nothing is fetched at run time and
  no files sit beside the app, because the fonts, word lists and thesaurus are
  compiled into the executable.
- **It behaves like an app rather than a terminal program.** `pack/Info.plist`
  supplies the name DocPerfect, the identifier `com.docperfect.DocPerfect`, the
  productivity app category, the folder-access notes macOS asks for, and the
  Retina flag; the icon is drawn from code by `pack/make_icon.py` (Python with
  Pillow) so it can be retuned without an image editor. The bundle is ad-hoc
  signed, which is what a computer you built it on expects. It is not notarised:
  a copy carried to another Mac over a network download will be held by
  Gatekeeper until it is moved in from the disk image or cleared with
  `xattr -dr com.apple.quarantine`.
- **Checked here on Apple Silicon, macOS 27.** Zero-warning build, 130 tests
  passing, headless PDF export, all eight `--show-*` modes rendering the blue
  screen and the paper page, and the installed bundle launching under the name
  DocPerfect. The test counts in this file formerly read 45 and 37; they were
  stale.
- **What the bundle still does not do.** Double-clicking a `.wpd` in Finder
  starts the app but drops the file: macOS delivers it as an `odoc` Apple event,
  and winit 0.30/eframe 0.32 never surface it to the program, so the document
  types are commented out in `pack/Info.plist` rather than promised and broken.
  Dropping a file on the Dock tile is the same story. Open with **File > Open**
  or name the file to the `docperfect` command meanwhile. Screenshots taken on a
  Retina screen also come out 1952x1176 where `shots/` holds 976x588, so
  regenerating them from a Mac needs a resize.

**Previous round: Simple Table Editor.**

- **Creating and navigating tables.** **Layout > Create Table...** (`Alt+F7`
  or `Ctrl+F7` outside a table) opens a dialog to choose columns (`1`–`10`),
  rows (`1`–`50`), grid lines, and a double header rule. Inside a table, `Tab`
  and `Shift+Tab` move between cells; `Tab` in the bottom-right cell appends a
  new row inheriting column alignments. Arrow keys, `Home`/`End`, `Enter`
  (multiline cell content), mouse clicks, and block selection work inside cells,
  and the status line reports the active cell (`Cell B2  (Alt+F7 to edit)`).
- **Editing table structure and styling.** **Layout > Table Edit...**
  (`Alt+F7` or `Ctrl+F7` inside a table) lets you insert or delete rows and
  columns, adjust column width percentages (`Column Width` / `Equalize Columns`),
  set per-cell alignment (`Left` / `Center` / `Right`), toggle borders
  (`Grid + Header` / `Grid only` / `No borders`), or delete the table, all with
  full Undo/Redo (`Ctrl+Z` / `Ctrl+Y`).
- **Integrated across the whole app.** Tables serialize cleanly in `.wpd`
  files (`\#TABLE` / `\#ROW` / `\#ENDTABLE`) and export as tab-separated rows in
  **Text Out**. Reveal Codes (`Alt+F3`) shows `[Tbl Def:RxC]`, `[Row]`,
  `[Cell A1]`, inline styles, and `[Tbl Off]`. Spell check (both live dashed
  marks and `Ctrl+F2`), Search/Replace (`F2` / `Alt+F2`), and Thesaurus
  (`Alt+F1`) all work inside table cells.
- **Measured Print Preview & PDF export.** Print Preview (`Shift+F7`), direct
  printing (`Ctrl+P`), and PDF export (`--export-pdf`) lay out tables with
  measured proportional cell wrapping, column width ratios, crisp grid borders
  and double header rules, and multi-page row pagination with repeated top
  borders on continuation pages. PDF export and direct printing also embed the
  actual bundled URW TrueType fonts (`FontFile2` / `Identity-H`) used by each
  run rather than unembedded Type 1 stubs, so printed output matches Print
  Preview across all 33 TrueType URW faces without printer font substitution.
- **Tests and live checks.** Added 6 unit tests covering table creation, `Tab`
  navigation and auto-row addition, row/column editing with undo, `.wpd`
  markup round-trip, spell check and search inside cells, measured table
  wrapping/pagination in Print Preview, and PDF export via `lopdf`. All 49 unit
  tests pass.

Verified by eye and in Xvfb: `--show-table` renders crisp box borders, header
double rule, right-aligned numeric columns, and `Cell B2` in the status bar
(`shots/table.png`, `shots/table_preview.png`, `shots/table_codes.png`);
headless PDF export validated via `pdftotext` and `pdftoppm`; and a live
`xdotool` session verified Create Table, typing + `Tab` auto-adding Row 3,
Table Edit at both `976x588` and `640x480` without clipping or overlap, column
width adjustment, and Print Preview.

**Previous round: Print Preview shows the printed page, not the typing screen.**

- **The page wraps in its own face.** The person said the preview should not
  follow the position of the typing screen but look like the printed page. The
  page is now laid out again from the document: every word is measured in the
  chosen face and point size, and a line breaks when the next word would pass
  the right margin. On the welcome note, a line now ends after "classic" where
  the 78-column screen ends it after "of". The typing view keeps its fixed
  character cells, as the character-mode original did.
- **A page map finds your place.** Every printed line records the paragraph and
  character range it came from. Shift+F7 opens on the printed page containing
  the cursor, and Go to Page takes you to the first character of the requested
  printed page.
- **Readable sizes stay.** The preview still starts at **100%** (roughly real
  size) with a scroll bar, and has **Full** and **Fit** width buttons (keys
  `1`, `2`, `3`). The mouse wheel and Up/Down scroll; PgUp/PgDn and Left/Right
  change pages. `shots/preview.png` shows the new view.
- **The base point size is honoured.** The page uses the document's own size
  and spacing; an 18pt copy of the 80-line test document grows from 4 to 6
  pages.
- **The whole print path uses one layout.** Pressing P in the preview and
  saving a PDF from the preview use the exact preview object on screen. Print
  from the editor and Export to PDF build the same measured layout fresh.
- **Tests.** The suite now covers measured wrapping in the page face (not the
  screen's columns), lines fitting inside the paper, the cursor finding its
  printed page, base size changing the page, and full justification. All 37
  tests pass.

Verified by eye and in Xvfb at 976x588: the welcome note's preview is a clean
white letter page with proportional Times Roman lines; the editor still shows
its blue character screen; the 100% view is legible and the page number, zoom
buttons and PgUp/PgDn controls are present.

One limit: the status line's `Pg` is still estimated from the character-mode
rows, so it can differ by a page from the measured preview on a long document.
Opening the preview and Go to Page use the printed page map exactly.

**Previous round: readable preview sizes and page handling.**

- The preview starts at **100%** with scrolling and Full / Fit buttons.
- The document's base point size drives the page, and the preview opens on the
  page containing the cursor.
- This round's measured wrapping replaces the previous choice of copying the
  typing screen's line breaks.

**Earlier round: spelling that shows up as you type, and corrections
without a right-click.**

- **Dashed underlines while typing.** Every ordinary lower-case word the
  dictionary does not know gets a thin dashed mark in the palette's warning
  colour. Proper nouns, all-capital words, numbers and one- and two-letter
  words are left alone, as before.
- **A numbered list, opened without a right-click.** Clicking a marked word
  with the **left** button opens a small list beside it. Putting the cursor in
  the word and pressing `Ctrl+F2` opens the same list. Right-clicking a marked
  word also works, but nothing depends on it.
- **Choose with one key.** Press `1`-`6` to replace the word with that
  suggestion at once, or use the arrow keys and `Enter`. `I` ignores the word
  for the session, `A` adds it to the personal dictionary, and `Esc` closes.
  The suggestion rows can also be clicked with the left button.
- **The old whole-document check is still there.** `Ctrl+F2` away from a
  marked word runs it, and **Tools > Spell Check Whole Document** always
  does. The full check now also accepts number keys for its suggestions.
- **The status line explains itself.** With the cursor in a marked word it
  reads `Ctrl+F2 fixes "sentance"`.
- **A way to turn the marks off.** **Tools > Mark Misspellings As You Type**
  toggles them, remembers the choice in `settings.txt`, and leaves the manual
  check working. `--show-spell` starts on a sample with the correction list
  open for inspection.

Earlier round:

- **Printing to a real printer.** `Ctrl+P` or `File > Print...` opens a Print
  dialog in the same terminal style. It lists the computer's printers (the
  default is marked), remembers the last one used, and offers copies and a
  page range such as `1-3,5`. Enter or the Print button sends the job; Esc
  cancels. The last row, **Save as PDF file...**, writes a PDF for computers
  without a printer. The dialog opens at once and fills its printer list in
  the background, so a slow print system never freezes the screen.
- **The pages are prepared first.** Copies and the selected page range are
  applied before the job is sent: the chosen pages are rendered as their own
  PDF (keeping their original page numbers) and copied once per requested
  copy. Paper size, orientation and margins come from Page Setup, and the
  printed lines match Print Preview exactly.
- **Print from Print Preview.** Press `P` (or click **P Print**) inside the
  preview; Esc returns to the preview. The preview's `E` key saves the PDF.
  The preview header now fits its title between the close and print controls.
- **The bottom line no longer collides.** A long status message is shortened
  with an ellipsis on narrow windows instead of running into the
  `Doc / Pg / Ln / Pos` block.
- **Printing uses the system's own queue.** Linux and macOS send the PDF
  through CUPS (`lp`, falling back to `lpr`); Windows hands the PDF to the
  installed PDF program's PrintTo command. There is no printer driver inside
  DocPerfect.

This round used the supplied WordPerfect 8 for UNIX User's Guide (`wp8gui.pdf`)
as a feature checklist and walked through the documented editing, search and
layout features. The startup screen is still a pixel-for-pixel match to
`reference/picture-1.png`.

Earlier round: the guide, and the Base Font screen.

- **The Base Font screen was cleaned up.** The face name no longer repeats in
  the title strip; the large preview is the one place that names it. The big
  **Use This Font** button is gone: click a face to apply it immediately and
  keep the chooser open for an optional point size. The size chips apply at
  once as well. Close with the small X in the title strip or Esc; Enter applies
  the highlighted face and closes.
- **Nothing collides on a small window.** The chooser now shrinks its sections
  as one, gives long face names an ellipsis instead of running them under the
  sample, hides preview lines that do not fit, and uses the full footer width
  for its keys. The old 640x480 version had names over samples, preview text
  over its own sample, and the footer running into the Cancel button.
- **Key hints are bold.** The font screen uses the same bold-key footer style
  as the other dialogs, and the key names are brighter than their
  descriptions.

The earlier guide round remains in place: **Layout > Justify Full**, **Edit >
Select Sentence / Select Paragraph**, **Edit > Convert Case to Upper / Lower**,
**Search > Next / Previous** and **Go to Page...**, and opening a document named
on the command line. The font chooser is still deliberately **not** a copy of
the supplied font-screen photograph, which the person called an example of how
bad the old dialog looked. `--show-fonts` opens it on Helvetica Bold with the
list at the top for inspection; normal startup opens on the document's current
face.

The remaining visual difference from the main reference is the lettering: the
original uses a bitmap terminal font, while this rebuild draws with the
Adwaita Mono font at a matching character-cell size. The window title bar,
border, and window controls use the host operating system's native decorations.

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

**On a Mac, as an application.** From the `app` folder:

```sh
./pack/macos.sh --universal --install --cli
```

That leaves `DocPerfect.app` in `/Applications`, starting normally from
Launchpad, Spotlight or the Dock, and a `docperfect` command for opening a file
by name. Leave off `--install` and `--cli` to keep it in `app/dist/` instead,
and add `--dmg` for an image to carry to another computer.

Documents are ordinary UTF-8 text with short headers (`\#WPD1`, `\#FONT`,
`\#SIZE`, and optional `\#PAGE`). A plain `.txt` or `.md` file opens without
conversion, and `Text Out` writes a clean plain-text copy.

## What is built

- The terminal writing screen with the **File / Edit / Search / Layout / Mark /
  Tools / Font / Graphics / Help** menu bar, the block cursor, and the right-aligned
  `Doc / Pg / Ln / Pos` status line. Search holds Forward Search, Backward
  Search, Next, Previous, Replace, and Go to Beginning / End / Page.
- Menus that open with `Esc` `=` or `Alt+=`, work with arrow keys and mouse,
  and display bold key-press shortcuts across menus, legends, buttons, and
  dialog footers.
- Six colour schemes (WordPerfect Blue, Terminal, Amber, Mono, Paper, Tokyo Night) and an
  optional function-key guide, under `File > Setup...` (`Shift+F1`). The
  program opens on WordPerfect Blue: white letters on VGA blue, with the
  `Doc / Pg / Ln / Pos` status line along the bottom.
- Typing, wrapping, Insert/Typeover, tabs, indents, line spacing (`100%`,
  `150%`, `200%`), bold, underline, italic, centring, flush right, full
  justification, hard page breaks (`Alt+Enter` / `Ctrl+Enter`), and **tables**
  (`Alt+F7` / `Ctrl+F7`: create, `Tab`/`Shift+Tab` navigation, auto-add row,
  row/column insert & delete, proportional column widths, cell alignment, grid
  & header borders, `.wpd` round-trip, Reveal Codes, spell check, search/replace,
  Print Preview, and PDF export).
- Default base font **Times Roman 12pt** plus per-block and inline font/point
  size formatting (`\F{...}` and `\S{...}`), editable and removable in Reveal
  Codes (`Alt+F3` / `Ctrl+F3`).
- Desktop-friendly `Ctrl` fallbacks alongside classic `Alt+F*` hotkeys (`Ctrl+F1`
  Thesaurus, `Ctrl+H` Replace, `Ctrl+F3` Reveal Codes, `Ctrl+F4` /
  `Ctrl+Shift+F4` Block, `Ctrl+F6` Flush Right, `Ctrl+O` Open).
- Block selection (by sentence, paragraph or whole document), case conversion,
  copy, cut, paste, undo and redo.
- New, Open (`Ctrl+O` / `F5` / `Shift+F10`), Save (`F10`), Save As, Text Out,
  and automatic crash-recovery copies.
- Find, find next and previous, go to page, and find & replace.
- Spell check with suggestions and a personal dictionary, plus a dashed
  underline under unknown words as you type. A left click or `Ctrl+F2` opens a
  numbered list; `1`-`6` pick a spelling, `I` ignores, `A` adds, `Esc` closes.
  A built-in thesaurus.
- Reveal Codes, Document Summary, **Page Setup** (Letter / Legal / A4,
  Portrait / Landscape, and 0.25"-step Top/Bottom/Left/Right margins, with a
  0.75" default), and
  Print Preview (`Shift+F7`) with **1.2×** baseline-to-baseline line leading,
  measured wrapping in the chosen face, 100% / Full / Fit-width views and
  scrolling.
- Vector **PDF Export** (`File > Export to PDF...`, `E` in Print Preview, or
  headless CLI `docperfect [input.wpd] --export-pdf <output.pdf>`).
- **Direct printing** (`Ctrl+P` / `File > Print...`): system printer list with
  the default marked, remembered last printer, copies, page range, a clear
  error line, and a Save as PDF file row as the no-printer fallback. Linux and
  macOS use CUPS; Windows uses the installed PDF program's PrintTo verb.
- Up to four documents open at once, switched with `Shift+F3`.
- All 35 URW base faces, with WordPerfect's display names, a sample in each
  face, a searchable list, a large paper preview, and point-size chips. Click a
  face to apply it; the X or Esc closes the chooser.
- Headless screenshot & inspection flags (`--screenshot <file.png>`,
  `--show-fonts`, `--show-preview`, `--show-codes`, `--show-about`,
  `--show-page-setup`, `--show-spell`, `--show-table`).

## What is not built

These were named by the public documentation of the original but are outside
this edition. Nothing here is hidden in the program:

- Mail merge and parallel (side-by-side) columns.
- The equation and graphics editors.
- A printer driver of its own. DocPerfect uses the printers and drivers
  already installed on the computer; Windows direct printing needs a PDF
  program that offers a Print command.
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
| `preview.rs` | screen-matched line breaks, font measurement, 1.2× leading, hyphenation, section breaks, page layout, zoomed preview drawing |
| `hyphen.rs` | pure-Rust English hyphenation (exceptions, prefixes/suffixes, syllabification) |
| `pdf.rs` | pure-Rust PDF generator (`printpdf`) matching preview layout & fonts |
| `printing.rs` | system printer list, `lpoptions -l` capability probing, page-range parsing, and the CUPS/Windows print commands |
| `macros.rs` | keystroke macro storage, parsing, and key-name mapping |
| `theme.rs` | the 35 URW faces, colour palettes, and Adwaita Mono character-cell look |
| `dict.rs` | spelling and thesaurus data |
| `pack/macos.sh` | builds, signs, installs and images the Mac application |
| `pack/Info.plist` | the bundle's name, version, icon and permissions text |
| `pack/make_icon.py` | draws `assets/icon/icon_1024.png`, the icon's master |

Useful commands, run from `app/`:

```sh
cargo build --release                                      # build
cargo test --release                                       # run all 130 tests
cargo run --release                                        # start GUI
cargo run -- --export-pdf=out.pdf                          # headless PDF export
./pack/macos.sh --universal --install --cli                 # Mac application
xvfb-run -a -s "-screen 0 1280x800x24" cargo run -- --screenshot=shots/now.png
```

Rebuild screenshots after layout changes using `--screenshot` with `--show-fonts`,
`--show-preview`, `--show-codes`, `--show-about`, `--show-page-setup`,
`--show-print`, `--show-spell`, or `--show-table`.

The print command can be pointed at a different program for testing:
`DOCPERFECT_LP=/path/to/fake-lp` is read on Linux and macOS only.

## How it was checked

- `cargo build --release` compiles cleanly with zero warnings.
- `cargo test --release` passes all 49 unit tests covering `.wpd` markup round
  trips (base font, inline font/size, Page Setup, full justification), Reveal
  Codes deletion, wrapping, Typeover, sentence/paragraph blocks, case
  conversion, go-to-page, all 35 URW faces, font search filtering, the offered
  point sizes, dictionary checks, wrapping search, measured page wrapping,
  the printed page map, and PDF generation (header/EOF, multi-page formatting,
  custom A4 landscape layout validated via `lopdf`, `pdfinfo`, `pdftotext`, and
  `pdftoppm`).
- Visual screenshot checks verified for startup (`shots/now.png`), the new
  font chooser (`shots/fonts.png`), Print Preview at 100% (`shots/preview.png`),
  an 18pt document in Print Preview (`shots/preview_18.png`), Reveal Codes
  (`shots/reveal_codes.png`), About DocPerfect, Page Setup, and the correction
  list (`shots/spellfix.png`).
- The printed page is laid out from the document, not from the screen's
  columns. A rendered welcome preview (`shots/preview.png`) shows proportional
  Times Roman wrapping that ends a line after "classic"; the 78-column typing
  screen ends the same line after "of". The page map test places a cursor at
  the end of a long document on its last printed page. PgUp/PgDn and
  Left/Right change pages; the wheel and Up/Down scroll; the Full, 100% and
  Fit buttons and the `1`/`2`/`3` keys all change the view. The 18pt copy of
  the sample grows from 4 pages to 6 pages, while the 12pt copy stays at 4.
- Spelling was driven in two real Xvfb sessions with no right-click:
  `This sentance has a mistake in it.` showed the dashed mark, a **left**
  click on the word opened the list, `1` replaced it with `sentence` and
  closed the popup; then ` and teh` + `Ctrl+F2` + `1` produced `the`. In the
  second session `I` ignored `wrold` for the session (mark and status
  confirmed), `A` added the word through the full check, and Tools > Mark
  Misspellings As You Type turned the marks off with the status
  `Misspelling marks are off`. A fourth session left-clicked the second
  suggestion row (`enhance`) and confirmed it replaced the word at once.
  Screenshots are `shots/live_*.png`.
- The font chooser was driven in a real Xvfb session: Ctrl+F8 opened it, typing
  `narrow` filtered 35 faces to 4, and Enter applied Helvetica Narrow 12pt and
  closed the chooser. Clicking a face applied it at once and left the chooser
  open; clicking the 36pt chip then changed the size to 36pt. It was also
  resized to 640x480 to confirm the long names elide, the preview drops lines
  that do not fit, and the footer no longer touches a button. Screenshots are in
  `shots/font_search.png`, `shots/font_applied.png`, `shots/fonts.png` and
  `shots/fonts_small.png`.
- The new commands were driven in Xvfb sessions: typing a paragraph and choosing
  Layout > Justify Full produced lines flush to both margins in Print Preview
  with a ragged last line; Edit > Select Sentence blocked exactly one sentence;
  Edit > Convert Case to Upper changed the word at the cursor; Search > Go to
  Page jumped to page 3 of a three-page file; and `docperfect pages.wpd` opened
  that file in the window. The justified PDF was rendered with `pdftoppm` to
  confirm even word spacing and right-aligned line ends.
- The font chooser is intentionally different from the supplied font-screen
  picture at the person's request, so that comparison is not a likeness
  target. The startup screen is the likeness target.
- The printing path was driven in a real Xvfb session with a stand-in `lp`
  that recorded its arguments: Ctrl+P opened the dialog after the printer list
  arrived, Enter sent the PDF, and the status line said
  `Sent 1 page to HP_M130nw`. Copies were changed to 2 (the command gained
  `-n 2`), and a three-page document printed as `2-3` produced a two-page PDF
  with the original page numbers. Esc from a print opened in Print Preview
  returned to the preview. No real printer was used for these tests.
- The Print dialog was inspected at 976x588 and resized to 640x480; the
  printer list, PDF row, copies control, page box, note and footer all fit.
- The automatic check reports the build passes and the startup screen still
  matches `reference/picture-1.png`.
- The Mac bundle was built on Apple Silicon and installed to `/Applications`:
  `lipo -archs` reports `x86_64 arm64` with `--universal`, `codesign -dv` reports
  an ad-hoc signed app bundle, `plutil -lint` accepts the `Info.plist`, the
  `.icns` carries all ten sizes, the disk image passes `hdiutil verify`, and the
  installed app starts as its own process under `com.docperfect.DocPerfect`. Its
  executable was then run directly to export a PDF and each screenshot mode, and
  all of them render the same output as the plain build.
- The clean-room rule was kept: the installed original was not opened, read,
  listed, run or decompiled.

## A note on clean room

The original installed on this computer was never opened, read, listed, run
or decompiled. Everything here was rebuilt from the supplied reference
picture and public documentation of how WordPerfect worked. The URW fonts and
the Adwaita Mono font are included under their own licences; see `README.md` and
the licence files in `assets/fonts/`.

## Ideas for a next round

- Remembering recent documents on the File menu.
- Choosing a paper source or duplex option in the Print dialog for printers
  that offer them.
- Letting a Mac hand a double-clicked document to the app. Either an `odoc`
  Apple event handler, or egui's `dropped_files`, which also covers dragging a
  file onto the window on every system.
- Making the status line's `Pg` use the printed page map instead of counting
  character rows, so it cannot disagree with Print Preview.
