# BFMD (Better Formatted Markdown)

**Source:** Sickle (native text-note format). Banter adapts this same BFMD language for chat/message text formatting (Owl, 2026-11-04). When bold/italic and related styles leave deferred, implement against this spec — not CommonMark.

### 1. Status and goals

- **Native storage** for Sickle text notes (and Banter messages when formatting lands). Not markdown, not RTF, not HTML. The name is **Better Formatted Markdown**; the on-disk language is the command format in this spec, not CommonMark.
- **Export later** to `.md` and `.docx` (mapping in §11). Export is not required for v1 of the app.
- Formatting is a **style state machine**: command groups mutate active properties; following text uses that state until a property is replaced, closed, or the file ends.

### 2. File identity

| Field | Value |
| --- | --- |
| Extension | `.bfmd` |
| Encoding | UTF-8. BOM tolerated on read; **do not write a BOM**. |
| Newlines | LF canonical. CRLF accepted on read; rewrite as LF on save. |
| Version | Format version **1**. Optional first command `{v:1}`. Missing `{v}` means version 1. |
| Media hint | `text/x-bfmd` |

A file is a sequence of **text** and **command groups**. There is no required header, trailer, or closing tag. **Every still-open command is implicitly closed at EOF.**

### 3. Model (not HTML)

`<>` does **not** wrap a region the way `<b>...</b>` does. A group is an **inline control** that updates a map of active style slots. Text after the group is rendered with the current map.

```
<{s:36},{c=0xFFFFFF},{b:t}> Text Goes Here <{!s},{!c}> This is still bold.
```

- After the first group: size 36, color white, bold on.
- After the second group: size and color revert to document defaults; **bold stays on**.
- EOF closes bold even if `{!b}` was never written.

```
<{s:36}> Text is size 36 <{s:42}> This is size 42.
```

- `{s:42}` **replaces** the active `s` slot. The previous size is closed automatically. There is no stack of sizes to pop.

Active style is a **map** (`name → value`), not a nestable stack.

```mermaid
stateDiagram-v2
  direction LR
  defaults: DocumentDefaults
  styled: ActiveMap
  defaults --> styled: set_command
  styled --> styled: set_same_name_replaces
  styled --> styled: close_removes_slot
  styled --> defaults: EOF_closes_all
```

### 4. Lexical grammar

```
document     = { item }
item         = text | group | escape
group        = '<' ws command_list ws '>'
command_list = command { ws ',' ws command }
command      = set | close | close_all
set          = '{' name assign value '}'
close        = '{!' name '}'
close_all    = '{!}' | '{!*}'
assign       = ':' | '='
name         = [a-z] [a-z0-9]*
value        = number | bool | hex | hashhex | ident | quoted
number       = [0-9]+ { '.' [0-9]+ }
bool         = 't' | 'f' | 'true' | 'false' | '1' | '0'
hex          = '0x' hexdigit{6} | '0x' hexdigit{8}
hashhex      = '#' hexdigit{6} | '#' hexdigit{8}
ident        = [A-Za-z0-9_\-]+
quoted       = '"' { char_or_escape } '"'
ws           = { ' ' | '\t' }
```

**Group start rule**: `<` begins a group only when it is followed by optional whitespace and then `{`. Otherwise `<` is literal text.

**`:` and `=` are equivalent.** Both assign. Canonical write form is in §9.

**No spaces inside `{...}`** on write. Spaces around commas and inside `<>` outside braces are allowed on read.

Names are **case-sensitive and lowercase**. `{S:36}` is unknown (see §8).

Boolean values are case-insensitive (`T`, `True` ok).

### 5. Escapes

`\` is the escape character in **text** (not inside `{...}` values except quoted strings).

| Sequence | Meaning |
| --- | --- |
| `\<` | literal `<` (even when followed by `{`) |
| `\{` | literal `{` |
| `\>` | literal `>` |
| `\}` | literal `}` |
| `\\` | literal `\` |
| `\n` | newline (optional; raw newlines in text are also newlines) |

Unknown escape: keep the character after `\`, drop the slash (`\q` → `q`), emit a diagnostic.

Inside quoted values, `\"` and `\\` are the only required escapes.

### 6. Commands (v1)

Document defaults (slots empty): theme foreground, theme body size (**16pt**), theme font, not bold/italic/underline/strike, no highlight, align inherit (start), heading none, not spoiler, not subtext, list kind unset, list depth unset, no Cited Quote.

**Flag commands** (`b`, `i`, `u`, `k`, `hr`, `tb`, `sp`, `cq`): omitted value means `t`. `{b}` == `{b:t}`. `{b:f}` turns the slot off (same as `{!b}`).

| Name | Slot | Value | Effect |
| --- | --- | --- | --- |
| `v` | file | integer | Format version. Only meaningful as the first group in the file. Unknown future versions: parse what is recognized, warn. |
| `s` | size | number | Font size in **points**. Must be `> 0`. `{s:36}` → 36pt. |
| `e` | emote size | number | Inline **emote** height in **CSS px** (BA-83). Independent from `{s}`. Default **22** when unset. Values clamp to **16–128**. `{e:48}` → 48px emotes until `{!e}`. |
| `c` | color | hex | Foreground. `{c=0xFFFFFF}` or `{c:#FFFFFF}`. 8-digit form is RGBA. |
| `bg` | background | hex | Highlight / text background. |
| `b` | bold | bool | Bold. `{b:t}` |
| `i` | italic | bool | Italic. |
| `u` | underline | bool | Underline. |
| `k` | strike | bool | Strikethrough. |
| `f` | font | ident or quoted | Family override. Unknown names fall back to theme font. |
| `a` | align | `l` `c` `r` `j` | Paragraph align from this point until next `a` or `{!a}`. Applies to the paragraph containing the command and following paragraphs. |
| `h` | heading | `1`..`6` | Heading level until `{!h}` or another `h`. Used for title, export, and **chat paint size**. Applying `{h}` does **not** write, replace, or close the `{s}` slot. While `{h}` is set and `{s}` is unset, the renderer applies the **heading size table** below (points relative to theme body **16pt**). An explicit `{s}` after `{h}` overrides the table; `{!s}` while `{h}` remains falls back to the table; `{!h}` restores theme body (unless `{s}` is still set). This is **not** Discord `#` / `##` / `###` line-prefix markers. |
| `hr` | rule | bool | Horizontal rule. `{hr}` == `{hr:t}` (flag; omitted value means `t`). `{hr:f}` is the same as `{!hr}`. While the slot is on, the renderer draws a full-width rule for that paragraph (theme `border`, or the active `{c}` if set). Keep the style-map model; this is not HTML `<hr>`. |
| `cb` | block | ident / quoted / omitted | **Code block.** Opens a verbatim region until `{!cb}`, `{!}`, or a replacing `{cb}` / `{tb}`. Optional language token (e.g. `{cb:rust}`, `{cb:js}`) drives syntect highlighting. `{cb}` with no value is a monospace code block with no language. Body text is **not** BFMD-parsed (only `\<` and `\\` escapes apply). Banter draws a boxed panel with a **Copy** control. |
| `tb` | block | bool | **Text block.** Like a code block but **no** language and **no** syntax highlighting — plain copyable text. `{tb}` / `{tb:t}` open; `{!tb}` / `{tb:f}` close. Same verbatim rules and Copy UI as `{cb}`. Setting `cb` replaces `tb` and vice versa (one block slot). |
| `l` | link | quoted URL | **Masked link.** `{l:"https://example.com"}` sets the destination URL for following text until `{!l}` / `{!}` / a replacing `{l}`. The run **text** is the display label; the URL is not shown as the label. Only `http://` and `https://` are accepted (bad values skipped). Canonical write always quotes the URL. |

| `sp` | spoiler | bool | Spoiler / reveal. `{sp}` == `{sp:t}` (flag). `{sp:f}` is the same as `{!sp}`. While the slot is on, message paint **hides** the run behind a clickable cover until the reader reveals it (session-local). A spoiler also covers `{cb}` / `{tb}` blocks (§6.1). Discord’s `\|\|…\|\|` is not accepted as source; use BFMD `{sp}`. |
| `st` | subtext | number | Subtext size in **points**. Must be `> 0`. `{st:12}` → subtext at 12pt (smaller/dimmed in chat paint). Size is **required** — `{st}` with no value is a bad value (skipped). `{!st}` clears subtext. While `{st}` is set, effective paint size is the subtext size (wins over `{s}` until `{!st}`). |

**Heading size table** (effective pt when `{h:n}` is active and both `{s}` and `{st}` are unset):

| Level | Command | Size |
| --- | --- | --- |
| H1 | `{h:1}` | **32pt** |
| H2 | `{h:2}` | **24pt** |
| H3 | `{h:3}` | **20pt** |
| H4 | `{h:4}` | **18pt** |
| H5 | `{h:5}` | **16pt** |
| H6 | `{h:6}` | **14pt** |

| `lk` | list kind | `u` \| `o` | List item kind until `{!lk}` or `{!}`. `u` = unordered (bullet). `o` = ordered (numbered). While set, each non-empty line in the following text is a list item of that kind. Replacing `lk` switches kind for following items. |
| `ld` | list depth | integer `1`..`8` | Nesting depth for list items. When `lk` is set and `ld` is unset, depth is **1**. `{ld:2}` nests under depth-1 items. Changing `ld` does not change `lk`. Bad values (`0`, `9`, …) are skipped with a diagnostic. `{!ld}` restores the default depth (1) while `lk` remains. `{!lk}` clears **both** kind and depth. |

| `cq` | Cited Quote | bool or message id | **Cited Quote** (chosen name — not “block quote”). Marks the following text as a quote of something (a famous line, or another user’s message). `{cq}` / `{cq:t}` opens a plain Cited Quote; `{cq:MESSAGE_ID}` (positive integer) cites that Banter message id for a Discord-style reply jump; `{cq:f}` / `{!cq}` clears. **Forced italicization:** while `{cq}` is active, italics are always composed on for paint (`Style::effective_italic`); `{!i}` / `{i:f}` cannot turn italics off for Cited Quote content. **Visual:** chat paint draws a left bar, indents the run, and uses muted foreground unless `{c}` overrides. **Clickable reply jump:** when the value is a message id, clicking the Cited Quote scrolls the history to that message (expands collapsed Reddit-thread ancestors first). Discord `>` / `>>>` line prefixes are **not** accepted as source; use BFMD `{cq}`. Helper: `bfmd::cited_quote(id, excerpt)`. |

**Close**: `{!s}` removes slot `s` (revert that property to default). `{!e}` restores the 22px emote default. `{!cb}` / `{!tb}` end the active block. `{!l}` clears the masked-link destination. `{!sp}` clears spoiler. `{!st}` clears subtext. `{!lk}` clears list kind and depth. `{!cq}` clears Cited Quote. `{!}` or `{!*}` clears **all** slots.

**Masked-link sugar (Banter chat, Owl-approved):** Discord-style `[label](url)` is accepted in message bodies. Label must be non-empty and single-line; URL must be `http://` or `https://` with no spaces. Example: `[Banter](https://example.com)` → one run with text `Banter` and link `https://example.com`. Incomplete or non-http forms stay literal text. Canonical serialize uses `<{l:"…"}>…<{!l}>`.

**Mandatory URL confirm (product rule):** Clicking a masked link **must not** open the destination immediately. Banter shows a confirm popup that displays the **actual destination URL**, with Cancel / Open. Navigation happens only after Open. This is required for both BFMD `{l}` and Discord sugar forms.

### 6.1 Code / text blocks (verbatim)

While `{cb}` or `{tb}` is active, the parser enters **verbatim mode**:

1. Ordinary BFMD groups such as `<{b:t}>` are **literal text** inside the block (they do not change style).
2. Only a group that sets/closes `cb` or `tb`, or `{!}` / `{!*}`, is treated as a real command.
3. Escapes inside the body: `\<` → `<`, `\\` → `\`. Other `\` sequences drop the slash (with a diagnostic), same recovery spirit as §5.
4. To include a literal close marker in the body, write `\<{!cb}>` (or `\<{!tb}>`).
5. EOF still closes the block (no trailing close required).
6. A spoiler (`{sp}`) that is on when a block opens hides the **whole block panel** (language label, body, and **Copy**) behind a single clickable cover until the reader reveals it (session-local, one reveal per spoiler run). While hidden, Copy is not available; it works again once revealed. Close the spoiler after the block: `<{sp}><{cb:rust}>…<{!cb}><{!sp}>`. A `{!sp}` inside the body is literal text (rule 2); `{!}` closes both.

**Not Discord markdown.** There are no `` ``` `` fences. The only Discord-derived additions are the Owl-approved `{sp}` spoiler, `{st:N}` / `-#;N` subtext, and masked links (`{l}` / `[label](url)`); other Discord features are not implemented.

**Highlighting engine:** [syntect](https://github.com/trishume/syntect) 5.x with the default Sublime Text syntax pack (fancy-regex backend). Banter resolves `{cb:lang}` by token, file extension, or case-insensitive syntax name. Unknown languages render as plain monospace (no colors).

**Supported languages (syntect default pack):** the pack ships **~75** syntaxes. Common tokens / extensions include: `rust`/`rs`, `python`/`py`, `javascript`/`js`, `typescript` (via JS when present), `c`, `c++`/`cpp`, `c#`/`cs`, `go`, `java`, `kotlin` (when present), `swift` (when present), `ruby`/`rb`, `php`, `html`, `css`, `json`, `yaml`/`yml`, `xml`, `sql`, `bash`/`sh`/`zsh`, `makefile`, `lua`, `perl`, `r`, `scala`, `haskell`/`hs`, `erlang`, `clojure`, `lisp`, `ocaml`, `pascal`, `diff`/`patch`, `markdown`/`md`, `latex`/`tex`, `objective-c`, and `Plain Text`. Call `banter::bfmd::supported_highlight_languages()` at runtime for the authoritative name + extension list (unit-tested to stay broad).

### 6.2 Lists (BFMD-native + flat Markdown bullets)

Lists are style-map slots (`lk` / `ld`), not Discord line-prefix nesting.

**BFMD authoring (bullets, numbers, nesting)**

```
<{lk:u}>Milk
Eggs
<{ld:2}>Free-range
<{ld:1},{lk:o}>First
Second
<{lk:u},{ld:2}>Note under second
<{!lk}>
```

- Renderer draws a bullet (`•`) for `{lk:u}` and auto-numbers consecutive `{lk:o}` items **per depth** (restarts when depth or kind changes, or after a non-list line).
- Indentation is `(depth - 1) ×` theme list step (implementation: 20px). Depth max **8**.
- Mixed nesting is allowed: ordered under unordered and the reverse, via `{lk}` + `{ld}` only.
- Blank lines while `lk` is on do not draw a marker and do not advance the ordered counter.

**Flat Markdown bullets (convenience, fixed)**

At **column 0** only (start of document or after `\n`, with **no** leading spaces/tabs), these markers are accepted and stripped from visible text:

| Marker | Result |
| --- | --- |
| `- ` | unordered item, depth 1 |
| `* ` | unordered item, depth 1 |
| `+ ` | unordered item, depth 1 |

Rules:

1. Markdown list syntax produces a **normal bulleted list only**. The bullet style is a fixed default (dot / `-` semantics) and **cannot be changed** via Markdown.
2. Markdown **never** produces a numbered list. A line like `1. item` stays **literal text**. Numbered lists use `{lk:o}` only.
3. Markdown **never** nests. Leading whitespace before `-`/`*`/`+` does **not** create a nested item (unlike Discord’s 2-space indent). Those lines stay literal, including the marker characters.
4. If BFMD `{lk}` is already active on the line, Markdown markers are **literal** (BFMD wins; no double-processing).
   Markers inside `{cb}` / `{tb}` verbatim blocks are always literal.
5. Canonical serialize emits `{lk:u}` / `{lk:o}` / `{ld:N}` for list runs — not Markdown prefixes.
 
 

**Emote tokens (not BFMD commands):** message bodies may include stable `:{e:ASSET_ID}:` tokens for custom library emotes. Display size follows the active `{e}` slot (default 22px). Stickers and GIFs are message media, not BFMD tokens.

**Game profile mentions (not BFMD commands; Owl-approved):** Discord Message Formatting form `<@$GAME_ID>` (digits only). Stored/targeted by game id. When a Banter game profile exists, chat paint shows `@Name`; otherwise `@$GAME_ID`. Clicking the chip opens that game’s profile popout. User (`<@ID>`), role (`<@&ID>`), channel (`<#ID>`), slash-command, and guild-nav mention forms are **not** recognized (stay literal). Create/lookup via `POST|GET /v1/games` / `GET /v1/games/{id}`.

**Subtext line-prefix (Banter chat sugar, Owl):** At the **start of a line** (beginning of the document or immediately after a newline), the marker `-#;<size>` opens subtext for the rest of that line. Exact form:

- `-#;` (ASCII hyphen-minus, hash, semicolon)
- then a BFMD number `size` with `size > 0` (e.g. `12` or `12.5`)
- then optional horizontal whitespace (` ` / tab), which is consumed and not shown
- then the line body

Example source line: `-#;12 this is subtext` → visible text `this is subtext` with `{st:12}` for that line only. The next line is normal unless it also starts with `-#;<size>`. **Discord’s bare `-# ` (no semicolon + size) is not subtext** and stays literal. Mid-line `-#;12` is literal. Canonical serialize of a subtext run uses `<{st:N}>…` groups, not the line-prefix.

### 6.3 Timestamps (inline objects — Owl-approved)

Timestamps are **inline objects**, not style slots. They do not stay “on” for following text. A timestamp run carries an absolute Unix instant plus a display style; paint formats it in the **reader’s** local timezone/locale. Canonical storage/serialize form is always the Discord tag.

#### Discord-style

```
<t:UNIX_SECONDS>
<t:UNIX_SECONDS:STYLE>
```

- `UNIX_SECONDS` is a signed integer (UTC epoch seconds). Negative values (pre-1970) are allowed.
- `STYLE` is one letter. Omitted style means `f`.
- Supported flags (Discord usual set):

| Flag | Name | Render |
| --- | --- | --- |
| `t` | short time | `03:01 PM` |
| `T` | long time | `03:01:00 PM` |
| `d` | short date | `11/09/2026` |
| `D` | long date | `November 09, 2026` |
| `f` | short date + short time (**default**) | `November 09, 2026 03:01 PM` |
| `F` | full date + short time | `Monday, November 09, 2026 03:01 PM` |
| `R` | relative | `in 2 days` / `3 hours ago` |

Malformed tags (`<t:abc>`, unknown style letter, missing `>`) stay **literal text**. Escape with `\<t:…>` to force a literal.

#### Easy plain-text `@t[…]` (Owl)

Designed to be easier to type than Discord tags. **Requires the exact marker `@t[`** (no space between `@t` and `[`) so ordinary sentences never false-match.

```
easy_timestamp = '@t[' datetime [ ws style ] ']'
datetime       = date sep time [ ws offset ]
date           = YYYY '-' MM '-' DD
sep            = ' ' | 'T'
time           = HH ':' MM [ ':' SS ]              ; 24-hour
               | h  ':' MM [ ':' SS ] ws meridiem  ; 12-hour
meridiem       = 'AM' | 'PM' | 'am' | 'pm' | 'A.M.' | 'P.M.'
offset         = 'Z' | ('+'|'-') HH [':' MM] | ('+'|'-') HHMM
style          = 't' | 'T' | 'd' | 'D' | 'f' | 'F' | 'R'
```

**Examples**

| Source | Meaning |
| --- | --- |
| `@t[2026-11-09 13:00]` | 13:00 on that date in the **writer’s local** zone; style `f` |
| `@t[2026-11-09 1:00 PM R]` | 13:00 local, relative display |
| `@t[1970-01-01 00:00:00Z]` | Unix 0 (UTC) |
| `@t[1970-01-01T00:00:00+00:00 t]` | Unix 0, short time |
| `@t[2026-11-09 12:00 AM -05:00]` | midnight Eastern |

**Ambiguity / false-positive rules**

1. Only `@t[`…`]` is recognized. Bare ISO dates, `owl@test.com`, `@t [spaced]`, `$t[…]`, and `array[1970-01-01]` are literal.
2. If the brackets are missing/unclosed, or the interior fails the grammar (bad date, bad time, unknown trailing token that is not a style flag), the whole `@t[…]` (or `@t[` prefix) stays literal.
3. A trailing single-letter token is a style **only** when it is one of `t T d D f F R`. Otherwise the interior is invalid → literal.
4. When **no offset/`Z`** is given, the datetime is interpreted in the **writer’s local timezone at parse time**, then stored as a Unix instant. Canonical serialize always emits `<t:unix:style>` so later readers are unambiguous.

**Replace**: a new `set` for a name that is already active **closes the previous value and applies the new one**. No history of the old value is kept.

**Unknown name**: skip that command, keep parsing the group, record a diagnostic. Do not abort the file.

**Bad value**: skip that command, diagnostic.

### 7. Normative examples

**Example A** — close some slots, leave others:

Source:

```
<{s:36},{c=0xFFFFFF},{b:t}> Text Goes Here <{!s},{!c}> This is still bold.
```

Parsed runs:

1. text ` Text Goes Here ` — `{s:36, c:0xFFFFFF, b:true}`
2. text ` This is still bold.` — `{b:true}` (size and color default)

**Example B** — same command replaces:

Source:

```
<{s:36}> Text is size 36 <{s:42}> This is size 42.
```

Parsed runs:

1. text ` Text is size 36 ` — `{s:36}`
2. text ` This is size 42.` — `{s:42}` (36 is gone; no stack pop)

**Example C** — implicit EOF close (no trailing group required):

Source:

```
<{b:t},{i:t}>hello
```

Runs: `hello` with bold+italic. After EOF, no commands remain open. A writer is not required to emit `{!b},{!i}`.

**Example D** — literal angle bracket:

Source:

```
use \<{s:12}> as text
```

Runs: one text run `use <{s:12}> as text` with default style.

**Example E** — `{b}` shorthand and align (explicit `{s}` overrides heading table):

Source:

```
<{h:1},{s:28}>Title
<{!h},{!s},{a:c},{b}>centered bold
```

Runs: `Title` has heading 1 and size 28 (explicit `{s}` wins over the H1 table 32pt); following line is centered bold at theme body size.

**Example F** — heading size table without `{s}`:

Source:

```
<{h:1}>Big <{h:3}>Mid <{!h}>Body
```

Runs:

1. text `Big ` — heading 1, effective size **32pt** (`{s}` unset)
2. text `Mid ` — heading 3, effective size **20pt**
3. text `Body` — no heading, effective size theme body **16pt**

**Example G** — code block with language (verbatim body):

Source:

```
<{cb:rust}>
fn main() {
    println!("hi");
}
<{!cb}>
```

Parsed runs: one run whose style has `block = Code { language: Some("rust") }` and text equal to the body (including the newlines after the open group). Commands inside the body are not applied.

**Example H** — text block (easy copy, no highlight):

Source:

```
<{tb}>
paste this somewhere
<{!tb}>
```

Parsed runs: one run with `block = Text`.

**Example H** — masked link (BFMD command):

Source:

```
<{l:"https://example.com"}>Banter<{!l}> site
```

Parsed runs:

1. text `Banter` — `{l:"https://example.com"}`
2. text ` site` — default (link off)

**Example I** — masked link (Discord sugar):

Source:

```
see [docs](https://example.com/docs) now
```

Parsed runs:

1. text `see ` — default
2. text `docs` — `{l:"https://example.com/docs"}`
3. text ` now` — default

**Example J** — spoiler flag:

Source:

```
<{sp}>secret<{!sp}>visible
```

Parsed runs:

1. text `secret` — `{sp:true}`
2. text `visible` — default (spoiler off)

**Example K** — subtext BFMD slot:

Source:

```
<{st:12}>caption<{!st}>body
```

Parsed runs:

1. text `caption` — `{st:12}` (effective size 12pt, dimmed in chat paint)
2. text `body` — default

**Example L** — subtext line-prefix `-#;<size>` (Owl; size required):

Source:

```
-#;12 quiet line
normal
```

Parsed runs (line-prefix auto-clears at the newline):

1. text `quiet line\n` — `{st:12}`
2. text `normal` — default

Bare Discord `-# bare` (no `;` + size) is **not** subtext and remains literal text.

**Example M** — spoiler around a code block:

Source:

```
<{sp}><{cb:rust}>fn secret() {}<{!cb}><{!sp}>after
```

Parsed runs:

1. text `fn secret() {}` — `block = Code { language: Some("rust") }`, `{sp:true}` (painted as a cover with no Copy until revealed)
2. text `after` — default

**Example N** — BFMD nested lists (mixed kind):

Source:

```
<{lk:o}>Parent
<{lk:u},{ld:2}>Child bullet
<{lk:o},{ld:2}>Child number
<{!lk}>
```

Runs: three list runs — ordered depth 1, unordered depth 2, ordered depth 2 — then list slots clear at `{!lk}` (EOF also clears).

**Example O** — flat Markdown bullets (depth 1 only):

Source:

```
- Milk
* Eggs
+ Bread
```

Parsed: three unordered depth-1 items; markers stripped from run text (`Milk`, `Eggs`, `Bread`). `1. Flour` would **not** be a list item.

 

**Example P** — Cited Quote (plain + message jump):

Source:

```
<{cq}>to be or not to be<{!cq}>
<{cq:42}>parent snippet<{!cq}>my reply
```

Parsed runs:

1. text `to be or not to be` — `{cq:Plain}` (effective italic on)
2. text `\n` — default (between groups if present) / then
3. text `parent snippet` — `{cq:Message(42)}` (effective italic on; clickable jump to message 42)
4. text `my reply` — default


**Example Q** — Discord timestamp:

Source:

```
see you <t:1700000000:R>
```

Parsed runs: text `see you `, then a timestamp object (unix `1700000000`, style `R`).

**Example R** — easy `@t[…]` (normalizes on serialize):

Source:

```
@t[1970-01-01 00:00:00Z R]
```

Parsed: one timestamp run (unix `0`, style `R`). Canonical serialize: `<t:0:R>`.

### 8. Errors and diagnostics

The editor **must not refuse to open** a note because of parse errors. Recover:

- Unclosed `<{` (EOF before `>`): treat from `<` as literal text; diagnostic.
- Nested `<{` inside a group: close the current group at the inner `<` (as if `>` was inserted), diagnostic, then start the new group.
- Trailing comma in a group: ignore.
- Empty group `<>` or `<{}>`: no-op.

Diagnostics are in-memory (status line / palette), not written back into the file.

### 9. Canonical write form

When the editor serializes `.bfmd`:

1. Emit a group only when the style map **changes**.
2. In a group, emit only slots that changed (sets and closes).
3. Assignment: `:` for numbers, bools, idents, headings, align; `=` for hex colors (matches the examples).
4. Booleans as `t` / `f`.
5. Colors as `0xRRGGBB` or `0xRRGGBBAA` (uppercase hex).
6. No spaces inside `{...}`; `,` with no spaces between commands.
7. Do not emit redundant `{!x}` at EOF.
8. Do not emit `{v:1}` unless the in-memory version is not 1.
9. Preserve user paragraph breaks (raw `\n`).
10. Do not rewrite the file on open if the buffer is not dirty.

Round-trip of Examples A and B must be semantically identical (same runs). Byte-identical round-trip is a goal for files already in canonical form.

### 10. Editor behavior (implements the spec)

- **Source of truth**: the `.bfmd` bytes on disk.
- **In-memory**: `ropey` of source **or** a span model that can serialize to canonical `.bfmd`. Prefer a span/run model plus a serializer so typing does not require the user to edit commands.
- **Display**: WYSIWYG runs. Command groups are not shown in the viewport unless a future “show codes” view is added (out of v1).
- **Typing**: inserts text into the current run; inherits the style of the character/run **immediately before** the caret (not after, not document default). At a run boundary or in empty space after text, that is the preceding run. At the start of the document there is no preceding character, so slots are empty (theme default). Example: after a heading, moving the caret to the end of that heading then typing continues as heading until the user clears it (`{!h}` or Body / Normal).
- **Body / Normal**: editor action that closes heading, size override, alignment, and extra emphasis — `{!h},{!s},{!a}` and typically `{!}` so following text is theme default. Exposed in Format ▾ and the right-click menu (optional shortcut Ctrl+0).
- **Font size**: `{s:N}` is a free point size (any `N > 0`, including fractions such as `13.5`). The UI exposes a numeric field (not only presets). Headings are a separate control: `{h:n}` applies the heading size table for paint when `{s}` is unset; `{s}` still overrides.
- **Format ▾ / shortcuts**: at the caret or selection, emit the equivalent state change (set/replace/close). Selection that crosses runs must split runs and apply the slot to the selected range (close after the selection if the style after the selection should revert — same as “apply then `{!name}` after the range” when the post-selection slot differed).
- **Lazy file create**: do not write `untitled.bfmd` until the buffer is dirty.
- **Title**: first visible text of an `{h:1}` run; else first visible line; else stem.

### 11. Export mapping (specify now, implement later)

Not in the v1 app cut. Exporters must read this table so the native format does not grow features that cannot leave the app.

**Markdown**

- `{h:n}` → `n` times `#` + space at paragraph start; `{!h}` / new `h` ends it.
- `{b:t}` → wrap run in `**` (escape inner `*`).
- `{i:t}` → wrap run in `*` .
- `{u:t}` `{k:t}` `{c}` `{bg}` `{s}` `{f}` → HTML `<span style="...">` / `<u>` / `<s>` inside the `.md` file (lossy-but-faithful). Plain-md mode may drop these.
- `{a:c}` / `{a:r}` / `{a:j}` → HTML align on the paragraph.
- `{hr}` → Markdown `---` / HTML `<hr>` (lossy).
- `{cb:lang}` / `{cb}` → fenced Markdown code block (`` ```lang `` … `` ``` ``); unknown/empty lang → plain fence.
- `{tb}` → fenced plain Markdown code block (no language) or an HTML `<pre>` in HTML-ish md mode.
- `{l:"url"}` → Markdown `[label](url)` using the run text as label (lossy if URL had BFMD escapes).
- `{sp}` → Discord-style `||…||` or HTML spoiler span (lossy).
- `{st:n}` → smaller muted text / HTML `<small>`-like span at `n` pt (lossy). Line-prefix `-#;n` is Banter-only on read.
- `{lk:u}` / depth → Markdown `- ` with 2 spaces × `(depth - 1)` indent on export only (lossy convenience). `{lk:o}` → `1. ` / `2. ` … at that indent. Export indent is **not** the authoring path for nesting in Banter chat.
- `{cq}` / `{cq:id}` → Markdown blockquote (`> ` per line) with italics; message-id jump is Banter-only and drops on export.
- `<t:unix:style>` / `@t[…]` → keep Discord `<t:…>` in Markdown export (or render a static locale string in plain-md mode).
- Command groups themselves are never written to the export.

**DOCX**

- Map slots onto `w:rPr` / `w:pPr`: `b`, `i`, `u`, `strike`, `sz` (half-points = pt×2), `color`, `highlight`/`shd`, `jc`, heading outline via paragraph style `Heading n`.

### 12. Conformance tests (Agent B must implement)

These are **required unit tests**, inputs taken as exact source strings:

1. Example A → two runs, bold remains after close of `s` and `c`.
2. Example B → two runs, sizes 36 then 42, no stacked restore.
3. Example C → one run; parser does not require trailing closes.
4. Example D → no style; text contains `<{s:12}>`.
5. `{s:36}` then `{s:42}` then `{!s}` → third run is default size.
6. `{!}` clears bold+size together.
7. Unknown `{z:1}` is ignored; following `{b:t}` still applies.
8. `<` not followed by `{` is literal.
9. Both `{c=0xFFFFFF}` and `{c:#FFFFFF}` yield the same RGB.
10. `{hr}` / `{hr:t}` then a newline then `{!hr}` → one run whose style has `hr` on; `{!hr}` (or `{hr:f}`) clears the slot for following text.
11. `<{cb:rust}>\nfn main() {}\n<{!cb}>after` → one code-block run (language `rust`) then plain `after`.
12. `<{cb:js}>let x = <{b:t}>not bold<{!cb}>` → body text contains the literal `<{b:t}>`; bold is not applied.
13. `<{tb}>\ncopy me\n<{!tb}>` → one text-block run with no language / no highlighting.
14. `\<{!cb}>` inside an open `{cb}` body is literal `<{!cb}>` and does not close the block.
15. `<{l:"https://example.com"}>Banter<{!l}>` → one link run (`Banter` + URL) then default text after close.
16. `[Banter](https://example.com)` sugar → same link run as (15); `[x](javascript:1)` stays literal.
17. Clicking a masked link requires a confirm popup that shows the real URL before any open (product rule; UI).
18. `{h:1}`…`{h:6}` with `{s}` unset → effective sizes 32 / 24 / 20 / 18 / 16 / 14 pt; `{s}` slot remains empty.
19. `{h:1}` then `{s:28}` then `{!s}` then `{!h}` → effective sizes 32 → 28 → 32 → 16; `{s}` overrides the table and `{!s}` restores the table while heading remains.
20. `{sp}` / `{sp:t}` then `{!sp}` → spoiler on then off; `{sp:f}` clears; `{!}` clears spoiler with other slots.
21. `{st:12}` then `{!st}` → subtext size 12 then default; `{st}` / `{st:0}` are bad values (slot unchanged).
22. Line-prefix `-#;12 quiet\nnormal` → first run subtext 12 with visible `quiet\n`; second run default `normal`. Bare `-# bare` stays literal.
23. `<{sp}><{cb:rust}>x<{!cb}><{!sp}>` and `<{sp}><{tb}>x<{!tb}><{!sp}>` → one block run each with spoiler on, then default text; `<{!sp}>` inside an open block body is literal text.
24. A spoilered block is hidden and its Copy is disabled until its `(message_id, spoiler_index)` is revealed; spoiler indexes count inline and block spoiler runs together in document order (`bfmd::spoiler_ids`, `bfmd::spoiler_gate`). Non-spoiler blocks are never gated.
25. `{lk:u}` / `{lk:o}` / `{ld:N}` set list kind and depth; `{!lk}` clears both; Markdown `- ` / `* ` / `+ ` at column 0 become unordered depth 1; `1. ` stays literal; indented `- ` does not nest.
26. `<{cq}>to be or not to be<{!cq}>plain` → Cited Quote run with `effective_italic`; following `plain` is not a quote.
27. `<{cq:42}>parent snippet<{!cq}>my reply` → Cited Quote with `cite_message_id() == Some(42)`.
28. `<{cq}>quoted<{!i}>still quote<{!cq}>after` → `{!i}` cannot clear italic under `{cq}`; quote text stays one effective-italic Cited Quote run.
29. `<t:0>` → timestamp run, unix 0, style `f`; `<t:1700000000:R>` → relative style.
30. `@t[1970-01-01 00:00:00Z R]` → unix 0, style `R`; serialize → `<t:0:R>`.
31. Ordinary `meet on 2026-11-09 at 13:00` has **no** timestamp runs (no `@t[` marker).

### 13. Out of scope for this format

- Embedded images or board ink (those are **AGWF** documents or future `{img:"..."}` — do not add until specified here).
- Macros, scripts, or arbitrary command execution. `{...}` is a **closed set of style commands**, not a programming language.
- Nested / stacked values for the same slot (a new `{ld:N}` **replaces** depth; there is no depth stack to pop beyond `{!ld}` / `{!lk}`).
- Discord-markdown gap features (`` ``` `` fences, etc.) beyond the approved `{sp}` spoiler, `{st}` subtext, masked links, and BFMD lists (`{lk}` / `{ld}`, plus column-0 `-` / `*` / `+` bullets), unless Owl explicitly approves them.
- Discord list parity: Discord `1.` markers and Discord 2-space indent nesting are **not** BFMD authoring. Numbered lists and nesting use `{lk:o}` and `{ld}`.
- Inline text-document attachment previews (separate feature; not part of `{cb}` / `{tb}`).
- **Timestamps are approved** (Discord `<t:…>` and easy `@t[…]` only); the gap features above stay out of scope.
- Other Discord mention types (user, role, channel, slash command, guild navigation) — game profile `<@$GAME_ID>` only unless separately approved.
