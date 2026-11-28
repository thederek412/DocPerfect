# DocPerfect

DocPerfect is a portable, character-mode word processor for the desktop,
rebuilt in the spirit of WordPerfect for UNIX. One window, ordinary files, no
account and no cloud: copy the executable to a computer, run it, and type.
The window title is `wp`, as in the original; the program itself is DocPerfect.

This is an independent clean-room rebuild. It does not contain code or data
from the original program.

New to the project? `HANDOFF.md` explains how to put it on each computer,
what is built, what is not, and where to make changes.

## What it does

- The classic near-black terminal writing view with the menu bar,
  right-aligned document position and a block cursor. Blue, amber, mono and
  paper colour schemes, and an optional function-key guide, are under Setup.
- A base font chooser with all 35 faces from the URW Base 35 set
  (Courier, Helvetica, Helvetica Narrow, New Century Schoolbook, Symbol,
  Times Roman, URW Bookman, URW Chancery, URW Gothic and URW Palatino), in the
  same alphabetical order and under the same display names as WordPerfect's
  Base Font screen. The PostScript name sits beside the sample. The chosen
  face is remembered with the document and used for the printed page and
  preview.
- Word-wrapped text with bold, underline, italic, centred and flush-right
  paragraphs, indents, line spacing, hard page breaks and tabs.
- Block selection, copy/cut/paste, undo and redo.
- Save and retrieve in a small readable text format; Text Out writes a clean
  plain-text copy. Automatic recovery copies while you work.
- Find, find next, and find & replace.
- Spell check with suggestions and a personal dictionary; a small thesaurus.
- Reveal Codes, document summary and a printed-page preview on letter paper.
- Up to four documents at once, switched with Shift+F3.
- `--screenshot <file.png>` saves a picture of the window and exits.

## Base fonts and page wrapping

The default font for all documents is **Times Roman 12pt**.

Press Ctrl+F8, or choose Font > Base Font, to see the 35 faces. The list uses
the names the installed WordPerfect shows, such as `Times Roman`, `Helvetica
Bold` and `URW Gothic Book`, with the PostScript name (`Times-Roman`,
`Helvetica-Bold`, `AvantGarde-Book`) shown beside the sample. Type a letter to
jump to the first matching face.

Applying a face sets the font at the cursor, or formats a selected block if one
is selected. Choosing **Larger Text** or **Smaller Text** (under Font or Layout)
steps the point size of the block or typing without changing the app's terminal
display. Font and size changes appear directly as codes like `[Font:Times Roman 12pt]`,
`[Font:Helvetica 14pt]`, or `[Font:Times Roman 18pt]` in Reveal Codes (`Alt+F3`).
You can click on codes in Reveal Codes, change them, or delete them with Backspace
or Delete to revert to the preceding font or size. The initial face and size are
saved in the document header and inline changes are preserved in the markup; bold
and italic use the matching family variation when one exists. Each section is
measured and wrapped in its active face and size during Print Preview and Print to
Text File.

The editing screen stays on the terminal's fixed character cells, as the
character-mode original did. The printed page is different: every word is
measured in the selected face and a line breaks when the next word would pass
the right margin. Public WordPerfect 5.1 documentation describes proportional
fonts as a printing feature and says that a proportional font on the
character-mode screen made text run past the right edge rather than reflowing.
This rebuild keeps the screen character-based and gives the page the font's own
measured wrapping.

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

## Keys

| Key | Action |
| --- | --- |
| Esc then =, or Alt+= | open the menu bar |
| F1 | cancel / clear a block |
| F2, Shift+F2 | find forward / backward |
| F3 | help (F3 three times for About) |
| F4 | indent the paragraph |
| F5, Shift+F10, Ctrl+O | open file |
| F6, F8 | bold, underline |
| F7 | exit |
| F10 | save |
| Shift+F1 | setup |
| Shift+F6, Alt+F6 | centre, flush right |
| Shift+F7 | print preview |
| Alt+F2 | find and replace |
| Alt+F3 | reveal codes |
| Alt+F4 or Ctrl+Shift+F4 | start a block |
| Alt+Enter | hard page break |
| Alt+F1 | thesaurus |
| Ctrl+F2 | spell check (also under Tools) |
| Ctrl+F8 | choose the document's base font |
| Insert | switch between Insert and Typeover; Typeover shows at the left of the status line |
| Ctrl+Z / Ctrl+Y | undo / redo |
| Ctrl+C / Ctrl+X / Ctrl+V | copy / cut / paste |
| Ctrl+S, Ctrl+P, Ctrl+N | save, preview, new document |

A block stays on until Esc; arrow keys extend it, and Home, End or a mouse
click clear it. F6/F8 apply to the block when one is selected.

## Files

Documents are UTF-8 text. A short `\#WPD1` header marks the format, an
optional `\#FONT Times-Roman` line records the base font, and formatting is
written with short backslash codes: `\B` for bold on, `\b` for
bold off, `\C` for a centred paragraph, `\P` for a page break and `\\` for a
literal backslash. Files without the header (including ordinary `.txt` and
`.md` files) are opened as plain text. Because the format is text, it can be read, backed
up, searched and moved with any other tool.

The default look is the dark terminal screen (the original Unix program is
not blue). File > Setup > Display colours offers a blue screen, amber, mono
and paper as well. The function-key guide at the foot of the screen is off by
default; turn it on in Setup.

Settings, the personal dictionary and the crash-recovery copy live in:

- Linux: `~/.config/docperfect/`
- Windows: `%APPDATA%\docperfect\`
- macOS and others: `~/.config/docperfect/`

Set the document folder under File > Setup > Document folder.

## Limits of this edition

Macros, mail merge, tables and columns, footnotes, styles, the equation and
graphics editors, and printing directly to a printer are not included. Print
preview (with Page Setup for paper size, orientation, and margins) and Export
to PDF are provided instead of a printer driver.
Spelling uses a general-purpose English word list; proper nouns and words in
all capitals are deliberately not flagged.

The terminal screen uses the Terminus font (SIL Open Font License; see
`assets/fonts/TERMINUS-LICENSE.txt`) on a character cell. The printable base
fonts are the URW Base 35 set, included with their own licence under
`assets/fonts/urw/` (GNU Affero GPL with the font-embedding exception; see
`LICENSE-URW.txt` and `COPYING-URW.txt`). The DejaVu serif fonts kept for
compatibility are under their free licence in `FONT-LICENSE.txt`. The origin
of the spelling word lists is in `assets/WORDLIST-NOTICE.txt`.

The window is drawn without native decorations: the grey CDE-style title bar
and bevels are painted by the program itself, so the screen looks the same on
every computer. Drag the title bar to move the window, drag any border to
resize it, double-click the title bar to maximise or restore, and use the small
left and right title-bar buttons to minimise and maximise.