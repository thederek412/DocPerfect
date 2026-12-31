# DocPerfect

DocPerfect is a portable, character-mode word processor for the desktop,
rebuilt in the spirit of WordPerfect for UNIX. One window, ordinary files, no
account and no cloud: copy the executable to a computer, run it, and type.

This is an independent clean-room rebuild. It does not contain code or data
from the original program.

New to the project? [HANDOFF.md](HANDOFF.md) explains how to put it on each computer,
what is built, what is not, and where to make changes.

## Screenshots

### Startup Splash Screen

![DocPerfect startup splash screen with version and OS badge](shots/splash.png)

### Classic WordPerfect Blue Screen & Menus

| Classic WordPerfect Blue Screen | Deduplicated Menus (`Alt+letter`) |
| --- | --- |
| ![DocPerfect classic WordPerfect Blue editing screen](shots/now.png) | ![DocPerfect File dropdown menu](shots/menu.png) |

### Print Preview (Full Justification, Mixed Styles & Tables)

![DocPerfect Print Preview with full justification and a formatted table](shots/justify_preview.png)

### Base Font Chooser (URW Base 35)

![DocPerfect Base Font chooser listing all 35 URW faces](shots/fonts.png)

| Table Editor (`Alt+F7` / `Ctrl+F7`) | Reveal Codes (`Alt+F3`) |
| --- | --- |
| ![DocPerfect Table Editor](shots/table.png) | ![DocPerfect Reveal Codes](shots/reveal_codes.png) |

| Spell Check (`Ctrl+F2`) | Page Setup |
| --- | --- |
| ![DocPerfect Spell Check](shots/spellfix.png) | ![DocPerfect Page Setup](shots/page_setup.png) |

## What it does

- The classic WordPerfect writing view: white letters on VGA blue, with the
  menu bar, the right-aligned document position line along the bottom and a
  block cursor. Terminal, Tokyo Night, amber, mono and paper colour schemes, and
  an optional function-key guide, are under Setup.
- A font chooser with a searchable list of all 35 faces from the URW Base 35
  set (Courier, Helvetica, Helvetica Narrow, New Century Schoolbook, Symbol,
  Times Roman, URW Bookman, URW Chancery, URW Gothic and URW Palatino), in the
  same alphabetical order and under the same display names as WordPerfect's
  Base Font screen. Each row carries a small sample in its own face when there
  is room, the large preview sits on a paper card, and point-size chips sit
  below it. Click a face to use it at once; there is no separate Apply button.
  The chosen face and size are remembered with the document and used for the
  printed page and preview.
- Word-wrapped text with bold, underline, double underline (`Ctrl+Shift+D`),
  italic, superscript, subscript, strikeout, redline (`Ctrl+Shift+R`), small
  caps, 12 print ink colours (`Font > Print Color...`), centred, flush-right
  and fully justified paragraphs, indents (`F4` / `Shift+Tab`), double indent
  (`Shift+F4`), paragraph format (`space_after`, left/right/hanging indent, keep
  together, keep with next, center current page), block protect, line spacing,
  automatic and soft hyphenation (`Ctrl+-`), non-breaking spaces
  (`Ctrl+Shift+Space`), hard page breaks, mid-document section breaks (paper
  size, orientation, margins, spacing, columns, column rule, page centering),
  real tab stops (Left, Center, Right, Decimal with dot/dash/underline leaders),
  headers and footers (A/B, odd/even, page 1 suppression), configurable page
  numbering (Arabic, Roman, Alpha, custom format, 9 positions), auto-numbered
  footnotes (`Ctrl+Shift+F`) and endnotes (`Ctrl+Shift+E`), live-linked
  paragraph styles (`Alt+F8`), simple tables (`Alt+F7` / `Ctrl+F7`), automatic
  outline numbering (`Layout > Outline 1/2/3`), generated tables of contents
  (`Layout > Table of Contents...`), newspaper columns (`Layout > Columns...`,
  1-4 columns with an optional vertical rule and `Column Break`), a Unicode
  special-character picker (`Ctrl+Shift+U`), a Zapf Dingbats glyph picker
  (`Tools > Insert > Dingbat...`), auto-fractions while typing (`1/3` → `⅓`,
  toggleable in `File > Setup...`), and recordable/replayable keystroke macros
  (`Ctrl+F10` / `Ctrl+F11`).
- Block selection by word, sentence, paragraph or whole document, case
  conversion, copy/cut/paste, undo and redo.
- Save and retrieve in a small readable text format; Text Out writes a clean
  plain-text copy. Automatic recovery copies while you work.
- Print directly to any printer your computer already has, with copies and a
  page range, or save the same job as a PDF file.
- Find, find next and previous, go to page, and find & replace.
- Spell check with suggestions and a personal dictionary; unknown words get a
  dashed underline as you type, and a left click or Ctrl+F2 opens a numbered
  correction list that can be driven entirely from the keyboard. A small
  thesaurus is included too.
- Outline numbering that renumbers automatically and continues on Enter, a
  generated Table of Contents with dotted leaders and real page numbers,
  multi-column newspaper layout for Print Preview/PDF, and keystroke macros
  saved as `.mac` files in the settings folder.
- Reveal Codes, document summary and a printed-page preview you can read at
  actual size, fit to the window or as a full page.
- Up to four documents at once, switched with Shift+F3.
- `--screenshot <file.png>` saves a picture of the window and exits;
  `--show-spell` starts with a sample and the correction list open, and
`--show-preview <document>` opens that document in Print Preview.

## Base fonts and page wrapping

The default font for all documents is **Times Roman 12pt**.

Press Ctrl+F8, or choose Font > Base Font, to open the font chooser. The list
uses the names the installed WordPerfect shows, such as `Times Roman`,
`Helvetica Bold` and `URW Gothic Book`, with a sample in each face and the
PostScript name (`Times-Roman`, `Helvetica-Bold`, `AvantGarde-Book`) beside the
large preview. Type in the search box to filter by name or style (`bold
narrow` finds the narrow bold faces), or use Up/Down, PageUp/PageDown, Home and
End. Click a face to use it; the chooser stays open so a point size can follow.
The size chips apply at once too. Press Enter to use the highlighted face and
close, or close with the small X in the title strip or Esc. A dot marks the
face the document currently uses. Long names end in an ellipsis on narrow
windows, and the sections shrink together rather than overlap.

Applying a face sets the font at the cursor, or formats a selected block if one
is selected. Choosing **Larger Text** or **Smaller Text** (under Font or Layout)
steps the point size of the block or typing without changing the app's terminal
display. Font and size changes appear directly as codes like `[Font:Times Roman 12pt]`,
`[Font:Helvetica 14pt]`, or `[Font:Times Roman 18pt]` in Reveal Codes (`Alt+F3`).
You can click on codes in Reveal Codes, change them, or delete them with Backspace
or Delete to revert to the preceding font or size. The initial face and size are
saved in the document header and inline changes are preserved in the markup; bold
and italic use the matching family variation when one exists. Each section is
measured in its active face and size for Print Preview, printing and PDF export.

The editing screen stays on the terminal's fixed character cells, as the
character-mode original did. The printed page is laid out separately: every
word is measured in the chosen face at its point size (using the bundled URW
TrueType font metrics that are embedded directly into exported PDFs), and a line
breaks when the next word would pass the right margin. A proportional face
therefore prints with its own natural spacing and line lengths, not the typing
screen's columns. Print Preview, the PDF and the printer all use that same
measured page; the character screen remains the place where you type.

The page width comes from the paper and margins: letter paper with the standard
0.75-inch margins gives about 84 characters in Times Roman 12pt, but the exact
number of words on a line depends on the face and size. Changing the paper,
margins, base point size or line spacing changes the page, and the preview is
the authority on where its lines end. The window can stay any size without
changing the printed page.

**Layout > Justify Full** evens both margins on the printed page by widening
inter-word spaces cleanly across mixed fonts, point sizes, continuous
underlines, leading tabs, new paragraphs created with `Enter`, and table cells
set to **Full** in Table Edit (`Ctrl+F7`), leaving the last line of each
paragraph ragged. As in the original, the character editing screen stays
left-aligned (showing `Justify` on the status bar); Print Preview and the PDF
show the justified result.

## Printing

Press **Ctrl+P**, or choose **File > Print...**, to print the document. The
dialog lists the printers your computer already has, marks the default one,
and remembers the printer you used last. Set the number of copies with the
box or the **-** and **+** buttons, type a page range such as `1-3,5` when
you want only some pages (leave it as `All` for the whole document), and pick
**Duplex** or **Paper source** when the selected printer advertises them
through CUPS (`lpoptions -l`). Press **Enter** or click **Print** to send the
job; **Esc** closes without printing.

The last row, **Save as PDF file...**, writes the formatted pages to a PDF
instead, so the program is still useful on a computer with no printer set up.
The document prints exactly as it appears in Print Preview: paper size,
orientation and margins come from **Page Setup**.

On Linux and macOS the job goes through the system's own print queue (CUPS,
using the standard `lp` command). On Windows the PDF is handed to the PDF
program installed on that computer and printed through its normal Print
command, so a PDF program such as Edge or Acrobat is needed for direct
printing there. No printer driver is built into DocPerfect; it uses the
printers and drivers the computer already has.

## Print Preview

Press **Shift+F7** to see the printed page. The preview opens on the page where
the cursor is, so you do not lose your place. It starts at **100%**, the page at
roughly its real size; a scroll bar appears when the page is taller than the
window. The buttons at the foot switch to **Full** (the whole sheet) and **Fit**
(the page width), and `1`, `2` and `3` do the same from the keyboard. Use the
mouse wheel or the Up and Down arrows to scroll, and **PgUp** / **PgDn** (or the
left and right arrows) to change pages. `P` prints, `E` saves a PDF, and **Esc**
returns to the document.

The preview is the printer's page, not a second layout: the line breaks, page
breaks, fonts, margins and page numbers are the ones that will print. If the
window is resized while the preview is open, the preview keeps the layout it is
showing and that is also what the Print button sends.

## Run it

You need Rust (1.75 or newer) on the computer. From this folder:

```sh
cargo run --release
```

To make an executable you can keep:

```sh
cargo build --release
```

The program is then at `target/release/docperfect` on Linux and macOS, or
`target\release\docperfect.exe` on Windows. Build once on each kind of
computer you own; the source is the same everywhere.

You can also open a document straight from the command line:

```sh
cargo run --release -- study.wpd
```

### A Mac application

`pack/macos.sh` turns the build into `dist/DocPerfect.app` — an ordinary
application with an icon, a Dock tile, and its name in the menu bar, ready to be
carried to the Applications folder:

```sh
./pack/macos.sh --universal --install --cli
```

| Flag | What it does |
| --- | --- |
| `--universal` | puts Apple Silicon and Intel code in one binary (needs `rustup target add x86_64-apple-darwin`) |
| `--install` | copies the app to `/Applications` and tells Finder about it |
| `--cli` | writes a `docperfect` command to a bin folder, so `docperfect study.wpd` works |
| `--dmg` | also writes `dist/DocPerfect-0.1.2.dmg` to hand to another Mac |
| `--no-build` | reuses what is already compiled |

The app is not signed with an Apple developer identity, which is only a
question for copies carried between computers by network download: an app built
here, or installed from the disk image made by `--dmg`, opens normally.

Double-clicking a `.wpd` file in Finder is not wired up yet, because macOS
delivers that as an Apple event rather than as a file name the program can read;
`pack/Info.plist` carries the commented-out document types until it is. Open
files with **File &gt; Open**, or name them to the `docperfect` command.

The icon is drawn by `pack/make_icon.py` (Python with Pillow), so it can be
tuned in code and needs no image editor:

```sh
python3 pack/make_icon.py
```

## Keys

| Key | Action |
| --- | --- |
| Esc then =, or Alt+= | open the menu bar |
| F1 | cancel / clear a block |
| F2, Shift+F2 | find forward / backward |
| F3 | help (F3 three times for About) |
| F4, Shift+Tab, Shift+F4 | indent, outdent, or double-indent the paragraph |
| F5, Shift+F10, Ctrl+O | open file |
| F6, F8, Ctrl+I | bold, underline, italic |
| Ctrl+Shift+D, Ctrl+Shift+R | double underline, redline |
| Ctrl+., Ctrl+, | superscript, subscript |
| Ctrl+K, Ctrl+Shift+K | strikeout, small caps |
| Ctrl+Shift+Space, Ctrl+- | non-breaking space, soft hyphen |
| F7 | exit |
| F10 | save |
| Shift+F1 | setup (colours, function-key bar, splash, auto-fractions) |
| Shift+F6, Alt+F6 | centre, flush right |
| Shift+F7 | print preview |
| Ctrl+P | print |
| Alt+F2 | find and replace |
| Alt+F3 | reveal codes |
| Alt+F4 or Ctrl+Shift+F4 | start a block |
| Alt+F8 | styles manager & editor |
| Ctrl+Shift+F, Ctrl+Shift+E | insert or edit footnote / endnote at cursor |
| Alt+Enter | hard page break |
| Alt+F1 | thesaurus |
| Ctrl+F2 | fix the marked word at the cursor; elsewhere, check the whole document |
| Left-click a dashed word | open its numbered correction list (no right-click needed) |
| 1-6 in a correction list | replace the word with that suggestion |
| I / A in a correction list | ignore the word for this session / add it to your dictionary |
| Ctrl+F8 | choose the document's base font |
| Font > Print Color... | choose one of 12 print ink colours |
| Layout > Paragraph > Format... | space after, left/right/hanging indent, keep together, keep with next, center page |
| Layout > Paragraph > Auto Hyphenation | toggle automatic English hyphenation |
| Layout > Tabs & Pages > Section Layout... | mid-document paper, orientation, margins, spacing, and column changes |
| Layout > Outline 1/2/3/Clear | automatic outline numbering for paragraphs |
| Layout > Columns... | newspaper columns (1-4) and optional vertical rule |
| Ctrl+Shift+Enter / Layout > Column Break | start the next newspaper column |
| Layout > Table of Contents... | insert or update a generated table of contents |
| Ctrl+F10 | start / stop recording a keystroke macro |
| Ctrl+F11 | play a saved macro |
| Ctrl+Shift+U / Tools > Insert > Special Character... | pick or look up a Unicode / WordPerfect special character |
| Tools > Insert > Dingbat... | pick or type a single Zapf Dingbats character |
| Edit > Select Sentence / Select Paragraph | block a whole sentence or paragraph |
| Edit > Convert Case | change the block or word to upper or lower case |
| Search > Go to Page | jump to a numbered page |
| Layout > Tab Set... | Left, Center, Right, Decimal tab stops & leaders |
| Layout > Headers / Footers... | Header/Footer A & B, odd/even, suppress page 1 |
| Layout > Page Numbering... | 9 positions, Arabic/Roman/Alpha, start #, format |
| Layout > Footnotes & Options... | manage footnotes, separator rule & renumbering |
| Layout > Justify Full | even both margins on the printed page |
| Table > Create Table / Table Edit (Alt+F7, Ctrl+F7) | create and edit tables; `Tab` / `Shift+Tab` moves between cells |
| Insert | switch between Insert and Typeover; Typeover shows at the left of the status line |
| Ctrl+Z / Ctrl+Y | undo / redo |
| Ctrl+C / Ctrl+X / Ctrl+V | copy / cut / paste |
| Ctrl+S / Ctrl+N | save / new document |
| In Print Preview: P, E | print, save PDF |
| In Print Preview: 1, 2, 3 | full page, 100%, fit width |
| In Print Preview: wheel, Up/Down | scroll the page |

A block stays on until Esc; arrow keys extend it, and Home, End or a mouse
click clear it. F6/F8 apply to the block when one is selected.

## Files

Documents save by default as **OpenDocument Text (`.odt`)**, so they open
directly in LibreOffice Writer, Microsoft Word, Google Docs, and Apple Pages
with formatting, headers/footers, page numbers, tab stops & leaders, footnotes,
styles, and tables intact.

Legacy `\#WPD1` `.wpd` files (UTF-8 text with backslash codes such as `\B...\b`,
`\C`, `\P`) still open and save cleanly when you pick a `.wpd` or `.wp`
extension, and plain `.txt` / `.md` files open as text. **Text Out** writes a
clean plain-text copy. Internal crash-recovery copies remain fast text snapshots
in `session.wpd`.

The default look is the classic WordPerfect blue screen: white letters on the
standard VGA blue, framed by classic grey chrome (`File Edit View Search Layout
Tools Font Table Help`) with crimson menu hotkeys and a `Doc / Pg / Ln / Pos`
status bar along the bottom edge. File > Setup > Display colours also offers the
dark Terminal screen, Tokyo Night, amber, mono and paper. Toggle the function-key bar under
View > Function Key Bar or Setup, and toggle auto-fractions (`1/3` → `⅓`) under
File > Setup > Auto-fractions. The startup splash screen (with Version and
OS readout) stays visible until clicked or dismissed with Enter/Space/Esc and
can be toggled under File > Setup > Splash screen (or re-opened from Help >
About DocPerfect).

Settings, the personal dictionary, keystroke macros (`macros/*.mac`) and the
crash-recovery copy live in:

- Linux: `~/.config/docperfect/`
- Windows: `%APPDATA%\docperfect\`
- macOS and others: `~/.config/docperfect/`

Set the document folder under File > Setup > Document folder.

## Limits of this edition

Mail merge, parallel (side-by-side) columns, and the equation and graphics
editors are not included. Printing uses the operating system's own printer drivers; DocPerfect does not contain a driver of its own. Print
Preview (with Page Setup for paper size, orientation, and margins), direct
printing and Export to PDF cover the usual printing needs.
Spelling uses a general-purpose English word list; proper nouns and words in
all capitals are deliberately not flagged. Unknown lowercase words get a thin
dashed underline while you type. Click one with the left button, or put the
cursor in it and press Ctrl+F2, then press the number of the right spelling.
Turn the underlines off under Tools > Mark Misspellings As You Type; the
Ctrl+F2 whole-document check still works with them off.

The terminal screen uses the Adwaita Mono font (SIL Open Font License 1.1; see
`assets/fonts/ADWAITA-MONO-LICENSE.txt`) on a character cell. The printable base
fonts are the URW Base 35 set, included with their own licence under
`assets/fonts/urw/` (GNU Affero GPL with the font-embedding exception; see
`LICENSE-URW.txt` and `COPYING-URW.txt`). The DejaVu serif fonts kept for
compatibility are under their free licence in `FONT-LICENSE.txt`. The origin
of the spelling word lists is in `assets/WORDLIST-NOTICE.txt`.

The window uses the host operating system's native decorations: the title bar,
window border, resize grips, and close/minimise/maximise buttons are drawn by
the desktop environment. The character screen fills the content area beneath
it.