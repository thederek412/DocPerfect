# DocPerfect

DocPerfect is a portable, character-mode word processor for the desktop,
rebuilt in the spirit of WordPerfect for UNIX. One window, ordinary files, no
account and no cloud: copy the executable to a computer, run it, and type.

This is an independent clean-room rebuild. It does not contain code or data
from the original program.

New to the project? [app/HANDOFF.md](app/HANDOFF.md) explains how to put it on
each computer, what is built, what is not, and where to make changes.

## Screenshots

### Startup Splash Screen

![DocPerfect startup splash screen with version and OS badge](app/shots/splash.png)

### Classic WordPerfect Blue Screen & Menus

| Classic WordPerfect Blue Screen | Deduplicated Menus (`Alt+letter`) |
| --- | --- |
| ![DocPerfect classic WordPerfect Blue editing screen](app/shots/now.png) | ![DocPerfect File dropdown menu](app/shots/menu.png) |

### Print Preview (Full Justification, Mixed Styles & Tables)

![DocPerfect Print Preview with full justification and a formatted table](app/shots/justify_preview.png)

### Base Font Chooser (URW Base 35)

![DocPerfect Base Font chooser listing all 35 URW faces](app/shots/fonts.png)

### Table Editor & Reveal Codes

| Table Editor (`Alt+F7` / `Ctrl+F7`) | Reveal Codes (`Alt+F3`) |
| --- | --- |
| ![DocPerfect Table Editor](app/shots/table.png) | ![DocPerfect Reveal Codes](app/shots/reveal_codes.png) |

### Inline Spell Check (`Ctrl+F2` / Left Click) & About

| Inline Spell Check (`Ctrl+F2`) | About DocPerfect |
| --- | --- |
| ![DocPerfect inline spell check popup](app/shots/spellfix.png) | ![DocPerfect About dialog with rounded-square icon](app/shots/about.png) |

## What it does

- **Classic WordPerfect Blue writing view**: white letters on VGA blue (`0, 0, 170`)
  framed by classic grey program chrome with crimson menu accelerators
  (`File Edit View Search Layout Tools Font Table Help`), right-aligned
  `Doc / Pg / Ln / Pos` status bar, and block cursor. Terminal, Tokyo Night,
  Amber, Mono, and Paper themes are under **File > Setup**; toggle the optional
  function-key bar under **View > Function Key Bar**.
- **Base Font Chooser (`Ctrl+F8` / `Font > Base Font`)**: searchable list of all
  35 faces from the URW Base 35 set (Courier, Helvetica, Helvetica Narrow, New
  Century Schoolbook, Symbol, Times Roman, URW Bookman, URW Chancery, URW Gothic,
  and URW Palatino), in the same alphabetical order and display names as
  WordPerfect's Base Font screen. All TrueType faces embed cleanly in exported
  PDFs and use exact TrueType advance metrics.
- **Full Formatting & Justification**: word-wrapped text with bold, underline,
  **double underline (`Ctrl+Shift+D`)**, italic, **superscript (`Ctrl+.`),
  subscript (`Ctrl+,`), strikeout (`Ctrl+K`), small caps (`Ctrl+Shift+K`),
  redline (`Ctrl+Shift+R`), and Print Color (`Font > Print Color...`)**,
  centred, flush-right, and **Layout > Justify Full** paragraphs (persisting
  across `Enter` with a `Justify` status indicator), indents (`F4` /
  **double indent `Shift+F4`** / `Shift+Tab`), **Paragraph Format...** (left/right/
  hanging indent, space after, keep together, keep with next, center current
  page), **Block Protect**, line spacing, hard page breaks, and **real tab
  stops** (`Layout > Tab Set...`: Left, Center, Right, Decimal with Dots,
  Dashes, or Underline leaders). **Tools > Insert** provides Date, Time,
  **Special Character... (`Ctrl+Shift+U`)** (7-category Unicode picker + hex
  code entry), **Dingbat...** (Zapf Dingbats glyph picker), **Non-Breaking Space
  (`Ctrl+Shift+Space`)**, and **Soft Hyphen (`Ctrl+-`)**. Typed ASCII fractions
  like `1/3` auto-convert to `⅓` on delimiters (toggle under **File > Setup**).
- **Hyphenation & Mid-Document Section Layout**: **Auto Hyphenation**
  (`Layout > Tabs & Pages > Auto Hyphenation`, Bringhurst rules with 3-line
  ladder cap and monospace guard), explicit soft hyphens, **Center Current
  Page**, and mid-document **Section Layout...** overrides (paper size,
  orientation, margins, line spacing, columns, vertical rules, vertical page
  centering) preserved across Print Preview, PDF export, `.wpd`, and `.odt`.
- **Headers, Footers & Page Numbering**: Header/Footer A & B (Every, Odd, or
  Even pages, `^B` / `{page}` / `{pages}` placeholders, Page 1 suppression) and
  configurable Page Numbering (9 positions including Alternating Top/Bottom,
  Arabic / Roman / Alpha numerals, starting page, and custom formats).
- **Footnotes, Endnotes & Named Styles**: auto-numbered inline **Footnotes**
  (`Ctrl+Shift+F`, `Layout > Styles & Notes > Footnotes & Options...`) laid out
  at the bottom of each page with a Short (2"), Full, or None separator rule and
  optional per-page renumbering; auto-numbered **Endnotes** (`Ctrl+Shift+E`,
  `Layout > Styles & Notes > Endnotes & Options...`) with configurable heading,
  numbering style, and new-page placement; plus live-linked **Styles**
  (`Alt+F8`) with 7 built-in styles and custom create/edit/rename/delete.
- **Outline & Paragraph Numbering** (`Layout > Outline 1 / 2 / 3 / Clear`):
  auto-numbered hierarchical outlines (`1.`, `a.`, `i.`) that renumber as
  paragraphs are added, removed, or split; pressing `Enter` on a numbered
  paragraph continues the sequence, and labels appear in the editor, Reveal
  Codes (`[Outline 1]`), Print Preview, PDF export, and `.odt` heading levels.
- **Table of Contents** (`Layout > Table of Contents...`): builds a dotted-leader
  contents list from Heading 1-3 and outline paragraphs, with right-aligned page
  numbers measured from the actual printed layout. Running it again updates the
  existing table in place, and entries stay ordinary editable paragraphs.
- **Newspaper Columns** (`Layout > Columns...`): 1-4 equal-width columns with an
  optional vertical rule, flowing top-to-bottom and left-to-right on each page
  in Print Preview and PDF export, plus `Layout > Column Break`
  (`Ctrl+Shift+Enter`) to start the next column. Columns are preserved in `.wpd`
  and `.odt` files.
- **Keystroke Macros** (`Ctrl+F10` record/stop, `Ctrl+F11` play, or
  `Tools > Record Macro... / Stop Recording / Play Macro...`): records typing,
  pasted text, editing keys, and menu commands; saves named `.mac` files under
  the settings folder; and replays them in order with status feedback.
- **Simple Table Editor (`Alt+F7` / `Ctrl+F7`)**: grid tables inside text
  documents with column resizing/equalizing, row and column insert/delete,
  per-cell Left / Center / Right / Full alignment, and Grid + Header / Grid /
  No-border presets, rendered cleanly in Print Preview and PDF export.
- **Block editing & Recovery**: selection by word, sentence, paragraph, or whole
  document, case conversion, copy/cut/paste, undo/redo, and automatic crash
  recovery.
- **Direct Printing (`Ctrl+P`) & PDF Export**: print directly through CUPS
  (`lp` on Linux/macOS) or the OS PDF handler on Windows, with copy counts,
  page ranges (`1-3,5`), and **Duplex / Paper source** selection when offered by
  the printer, or export PDFs (`Save as PDF file...` / `--export-pdf`)
  honouring **Page Setup** and per-section paper size, orientation, and margins.
- **Search, Spell Check & Thesaurus**: Find / Find & Replace, dashed underlines on
  unknown words (left-click or `Ctrl+F2` for numbered suggestions), personal
  dictionary, and built-in thesaurus (`Alt+F1`).
- **Reveal Codes & Print Preview**: inspect and delete inline codes in
  **Alt+F3**, and preview exact printed pages in **Shift+F7** at Full, 100%, or
  Fit zoom.
- **Up to 4 open documents** switched with `Shift+F3`.
- **CLI helpers**: `--screenshot <file.png>`, `--show-splash`, `--show-spell`,
  `--show-preview <document>`, and `--export-pdf <out.pdf>`.

## Base fonts, justification, and page wrapping

The default font for all documents is **Times Roman 12pt**.

Press **Ctrl+F8**, or choose **Font > Base Font**, to open the font chooser.
Choosing **Larger Text** or **Smaller Text** steps inline point size, and all
font/size changes appear as `[Font:Times Roman 12pt]` codes in **Reveal Codes**
(`Alt+F3`), where they can be clicked or deleted cleanly.

The editing screen stays on fixed character cells (`Adwaita Mono`), while Print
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

### A Mac application

On macOS, `app/pack/macos.sh` wraps the build in a real `DocPerfect.app` bundle
with its own icon, and can put it in `/Applications` for you:

```sh
cd app
./pack/macos.sh --universal --install --cli
```

Launch it from Launchpad, Spotlight or the Dock like any other app. `--universal`
bundles Apple Silicon and Intel code in one file, `--dmg` writes a disk image to
copy to another Mac, and `--cli` adds a `docperfect` command that opens a file by
name. The bundle is as self-contained as the bare executable: the fonts, the
word list and the thesaurus are already inside the binary.

## Keys

| Key | Action |
| --- | --- |
| `Esc` then `=`, `Alt+=`, or `Alt+letter` | open the menu bar |
| `F1` | cancel / clear a block |
| `F2`, `Shift+F2` | find forward / backward |
| `F3` | help (`F3` three times for About) |
| `F4`, `Shift+F4`, `Shift+Tab` | indent, double-indent, outdent |
| `F5`, `Shift+F10`, `Ctrl+O` | open file |
| `F6`, `F8`, `Ctrl+Shift+D`, `Ctrl+I` | bold, underline, double underline, italic |
| `Ctrl+.`, `Ctrl+,` | superscript, subscript |
| `Ctrl+K`, `Ctrl+Shift+K`, `Ctrl+Shift+R` | strikeout, small caps, redline |
| `Font > Print Color...` | apply a print ink color |
| `F7` | exit |
| `F10` | save |
| `Shift+F1` | setup |
| `Shift+F6`, `Alt+F6` | centre, flush right |
| `Shift+F7` | print preview |
| `Ctrl+P` | print |
| `Alt+F2` | find and replace |
| `Alt+F3` | reveal codes |
| `Alt+F4` or `Ctrl+Shift+F4` | start a block |
| `Alt+F8` | styles manager & editor |
| `Ctrl+Shift+F`, `Ctrl+Shift+E` | insert / edit footnote, endnote |
| `Ctrl+Shift+U` | insert special character (category picker / hex) |
| `Ctrl+Shift+Space`, `Ctrl+-` | non-breaking space, soft hyphen |
| `Alt+Enter` | hard page break |
| `Alt+F1` | thesaurus |
| `Ctrl+F2` | fix marked word at cursor; elsewhere, check document |
| Left-click dashed word | open numbered spelling suggestions |
| `Ctrl+F8` | choose base font |
| `Layout > Paragraph > ...` | justify, spacing, Paragraph Format, Double Indent, Block Protect |
| `Layout > Outline > 1 / 2 / 3 / Clear` | apply or clear automatic outline numbering |
| `Layout > Columns > Columns...` | set newspaper column count (1-4) and vertical rule |
| `Ctrl+Shift+Enter` | insert a column break (also `Layout > Columns > Column Break`) |
| `Layout > Styles & Notes > Table of Contents...` | insert or update a generated table of contents |
| `Ctrl+F10` | record a macro / stop and save the current recording |
| `Ctrl+F11` | play a saved macro (also selectable in `Tools > Play Macro...`) |
| `Tools > Insert > Dingbat...` | pick or type a single Zapf Dingbats character and insert it |
| `Layout > Tabs & Pages > Tab Set...` | configure Left/Center/Right/Decimal tabs & leaders |
| `Layout > Tabs & Pages > Headers / Footers...` | Header/Footer A & B, odd/even, suppress P1 |
| `Layout > Tabs & Pages > Page Numbering...` | position, Roman/Alpha/Arabic, start #, format |
| `Layout > Tabs & Pages > Section Layout...` | mid-document paper, orientation, margins, columns |
| `Layout > Tabs & Pages > Center Current Page` | vertically center the current page |
| `Layout > Tabs & Pages > Auto Hyphenation` | automatic English hyphenation on Print Preview / PDF |
| `Layout > Styles & Notes > Footnotes / Endnotes` | list/jump/delete notes, numbering & options |
| `Table > Create Table... / Table Edit...` (`Alt+F7`, `Ctrl+F7`) | create table / table edit (`Tab` / `Shift+Tab` moves cells) |
| `Insert` | toggle Insert / Typeover |
| `Ctrl+Z` / `Ctrl+Y` | undo / redo |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | copy / cut / paste |
| `Ctrl+S` / `Ctrl+N` | save / new document |
| In Print Preview: `P`, `E` | print, save PDF |
| In Print Preview: `1`, `2`, `3` | Full, 100%, Fit zoom |

## Files & Storage

Documents save by default as **OpenDocument Text (`.odt`)**, an ISO-standard
ZIP/XML format that opens natively in LibreOffice Writer, Microsoft Word, Google
Docs, and Apple Pages (keeping formatting, fonts, page setup, headers/footers,
page numbering, tab stops & leaders, footnotes, styles, and tables).

Existing legacy `\#WPD1` `.wpd` files (readable UTF-8 text with short backslash
codes) still open and save transparently when using the `.wpd` / `.wp` extension.
Plain `.txt` and `.md` files open cleanly as text. When opening an external
`.odt` containing unsupported features (such as images, merged table cells, or
comments), DocPerfect warns in the status bar so you can use **Save As** to keep
the original intact.

Settings, personal dictionary, and crash recovery files live in:

- **Linux / macOS**: `~/.config/docperfect/`
- **Windows**: `%APPDATA%\docperfect\`

## Limits & Licenses

Mail merge, parallel (side-by-side) columns, and the equation and graphics
editors are not included.

The terminal screen uses Adwaita Mono (SIL Open Font License 1.1;
`app/assets/fonts/ADWAITA-MONO-LICENSE.txt`). Printable base fonts use the bundled
URW Base 35 set (`app/assets/fonts/urw/`, GNU Affero GPL with the font-embedding
exception; see `app/LICENSE-URW.txt` and `app/COPYING-URW.txt`).
