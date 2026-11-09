//! ImGui drawing helpers for BFMD runs in chat message rows.

use std::collections::HashSet;

use dear_imgui_rs::{fonts::FontId, Ui};

use chrono::Local;

use crate::bfmd::{self, Block, ListKind, Run, Style};
use crate::skin;
use crate::theme::{
    BLURPLE, BLURPLE_TEXT, CODE_BLOCK_BG, CODE_BLOCK_BORDER, CODE_BLOCK_HEADER, CONTROL_HOVER,
    DIVIDER, INPUT_BG, LINK, MUTED, TEXT_NORMAL, TEXT_SECONDARY,
};

const LINE_GAP: f32 = 4.0;
const MENTION_PAD_X: f32 = 4.0;
/// Horizontal step per list nesting level (`{ld}`).
const LIST_INDENT: f32 = 20.0;
const BLOCK_PAD: f32 = 8.0;
const BLOCK_HEADER_H: f32 = 22.0;
const BLOCK_RADIUS: f32 = 6.0;
const BLOCK_FONT_PT: f32 = 14.0;
/// Left bar + indent for Cited Quote runs (Banter/ImGui theme).
const CITED_QUOTE_INDENT: f32 = 12.0;
const CITED_QUOTE_BAR_W: f32 = 3.0;

/// Session reveal state for spoilers in a message body.
///
/// Key is `(message_id, spoiler_index)` where `spoiler_index` counts spoiler
/// runs — inline text, `{cb}`, and `{tb}` — in document order (0-based).
pub struct SpoilerInteraction<'a> {
    pub message_id: i64,
    pub revealed: &'a mut HashSet<(i64, u32)>,
}

/// Fonts available for BFMD runs. Missing italic falls back to body; bold to bold_font.
#[derive(Clone, Copy)]
pub struct Fonts {
    pub body: Option<FontId>,
    pub bold: Option<FontId>,
    pub italic: Option<FontId>,
    pub bold_italic: Option<FontId>,
    /// Optional monospace face for `{cb}` / `{tb}` bodies.
    pub mono: Option<FontId>,
}

impl Fonts {
    fn pick(self, style: &Style) -> Option<FontId> {
        if style.block.is_some() {
            return self.mono.or(self.body);
        }
        // Cited Quote forces italic composition even when `{i}` is off.
        let italic = style.effective_italic();
        match (style.bold, italic) {
            (true, true) => self.bold_italic.or(self.bold).or(self.italic).or(self.body),
            (true, false) => self.bold.or(self.body),
            (false, true) => self.italic.or(self.body),
            (false, false) => self.body,
        }
    }
}

/// Result of painting a BFMD body. A clicked masked link never opens here —
/// the caller **must** show a confirm popup with the real URL first.
#[derive(Clone, Debug, Default)]
pub struct DrawResult {
    pub height: f32,
    /// Clipboard text when a code block's Copy button was clicked this frame.
    pub copy: Option<String>,
    /// Destination URL when the user clicked a masked-link run this frame.
    pub clicked_link: Option<String>,
}

/// Optional game-profile mention paint: resolve display names + click → open profile.
///
/// Extensible later for other mention kinds without changing the Discord token form.
pub struct GameProfilePaint<'a> {
    pub resolve_name: &'a dyn Fn(i64) -> Option<String>,
    /// Set to `(game_id, screen_anchor)` when a mention chip is clicked.
    pub open: &'a mut Option<(i64, [f32; 2])>,
}

/// Height of wrapped BFMD body (no "(edited)" suffix).
pub fn measure(
    ui: &Ui,
    fonts: Fonts,
    source: &str,
    wrap_w: f32,
    resolve_game: Option<&dyn Fn(i64) -> Option<String>>,
) -> f32 {
    let runs = bfmd::parse(source).runs;
    if runs.is_empty() {
        return 0.0;
    }
    layout(ui, fonts, &runs, wrap_w, None, 0, None, None, resolve_game, None).height
}

/// Draw BFMD body at `origin`; returns height, clipboard text if Copy was clicked,
/// and any masked-link click.
///
/// `interaction_id` namespaces invisible hit buttons (use the message id).
/// Clicking a link only reports `clicked_link` — it does **not** navigate.
///
/// When `spoilers` is provided, `{sp}` runs stay hidden until clicked; the click
/// inserts `(message_id, spoiler_index)` into `revealed` for the rest of the session.
/// When a Cited Quote with a message id is clicked, `quote_jump` is set to that id
/// so the chat list can scroll to the cited message (Discord-style reply jump).
pub fn draw(
    ui: &Ui,
    fonts: Fonts,
    source: &str,
    origin: [f32; 2],
    wrap_w: f32,
    edited_suffix: &str,
    interaction_id: i64,
    spoilers: Option<SpoilerInteraction<'_>>,
    quote_jump: &mut Option<i64>,
    games: Option<GameProfilePaint<'_>>,
) -> DrawResult {
    let mut runs = bfmd::parse(source).runs;
    if !edited_suffix.is_empty() {
        if let Some(last) = runs.last_mut() {
            last.text.push_str(edited_suffix);
        } else {
            runs.push(Run {
                text: edited_suffix.to_string(),
                style: Style::default(),
                timestamp: None,
            });
        }
    }
    if runs.is_empty() {
        return DrawResult::default();
    }
    match games {
        Some(g) => layout(
            ui,
            fonts,
            &runs,
            wrap_w,
            Some(origin),
            interaction_id,
            spoilers,
            Some(quote_jump),
            Some(g.resolve_name),
            Some(g.open),
        ),
        None => layout(
            ui,
            fonts,
            &runs,
            wrap_w,
            Some(origin),
            interaction_id,
            spoilers,
            Some(quote_jump),
            None,
            None,
        ),
    }
}

fn layout(
    ui: &Ui,
    fonts: Fonts,
    runs: &[Run],
    wrap_w: f32,
    origin: Option<[f32; 2]>,
    interaction_id: i64,
    mut spoilers: Option<SpoilerInteraction<'_>>,
    mut quote_jump: Option<&mut Option<i64>>,
    resolve_game: Option<&dyn Fn(i64) -> Option<String>>,
    mut open: Option<&mut Option<(i64, [f32; 2])>>,
) -> DrawResult {
    let wrap_w = wrap_w.max(8.0);
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut line_h = 0.0f32;
    let mut saw_hr = false;
    let mut copy: Option<String> = None;
    let mut block_id = 0u32;
    let mut clicked_link = None;
    let mut hit_seq = 0u32;
    let mut mention_seq = 0u32;
    let spoiler_ids = bfmd::spoiler_ids(runs);
    let mut at_line_start = true;
    // Ordered item counters keyed by depth 1..=8.
    let mut ordered_counts = [0u32; 9];
    // Open Cited Quote hit box: (message id, top y in window coordinates).
    let mut open_quote: Option<(i64, f32)> = None;
    let mut quote_hits: Vec<(i64, [f32; 2], [f32; 2])> = Vec::new();

    let now_unix = Local::now().timestamp();

    let close_quote = |open: &mut Option<(i64, f32)>,
                       hits: &mut Vec<(i64, [f32; 2], [f32; 2])>,
                       y: f32,
                       line_h: f32| {
        if let (Some((id, top)), Some(origin)) = (open.take(), origin) {
            hits.push((
                id,
                [origin[0], origin[1] + top],
                [origin[0] + wrap_w, origin[1] + y + line_h.max(0.0)],
            ));
        }
    };

    for (run_index, run) in runs.iter().enumerate() {
        let spoiler_id = spoiler_ids[run_index];
        if let Some(block) = &run.style.block {
            close_quote(&mut open_quote, &mut quote_hits, y, line_h);
            if x > 0.0 || line_h > 0.0 {
                y += line_h + LINE_GAP;
                x = 0.0;
                line_h = 0.0;
            }
            let gate = gate_for(&run.style, spoiler_id, spoilers.as_ref());
            let (h, clicked) = layout_block(
                ui,
                fonts,
                block,
                &run.text,
                wrap_w,
                origin.map(|o| [o[0], o[1] + y]),
                block_id,
                gate,
                spoiler_id,
                spoilers.as_mut(),
            );
            block_id = block_id.wrapping_add(1);
            if clicked.is_some() {
                copy = clicked;
            }
            y += h + LINE_GAP;
            saw_hr = false;
            at_line_start = true;
            continue;
        }

        let quoting = run.style.cited_quote.is_some();
        let cite_id = run.style.cite_message_id();
        match (open_quote, cite_id) {
            (Some((open_id, _)), Some(id)) if open_id == id => {}
            _ => {
                close_quote(&mut open_quote, &mut quote_hits, y, line_h);
                if let (Some(_), Some(id)) = (origin, cite_id) {
                    open_quote = Some((id, y));
                }
            }
        }
        let indent = if quoting { CITED_QUOTE_INDENT } else { 0.0 };

        if run.style.hr && !saw_hr {
            // Full-width rule for the paragraph while hr is on.
            if x > 0.0 {
                y += line_h + LINE_GAP;
                x = 0.0;
                line_h = 0.0;
            }
            if let Some(origin) = origin {
                let color = run.style.color.map(|c| c.to_imgui()).unwrap_or(DIVIDER);
                ui.get_window_draw_list()
                    .add_line(
                        [origin[0], origin[1] + y + 8.0],
                        [origin[0] + wrap_w, origin[1] + y + 8.0],
                        color,
                    )
                    .thickness(1.0)
                    .build();
            }
            y += 16.0;
            saw_hr = true;
            at_line_start = true;
        } else if !run.style.hr {
            saw_hr = false;
        }

        let font = fonts.pick(&run.style);
        let size = run.style.size_or_default();
        // Timestamps use muted when no explicit `{c}` is set; Cited Quote
        // stays muted unless `{c}` or a masked link sets the color.
        let color = if run.timestamp.is_some() && run.style.color.is_none() {
            MUTED
        } else if run.style.cited_quote.is_some()
            && run.style.color.is_none()
            && run.style.link.is_none()
        {
            MUTED
        } else {
            run_color(&run.style)
        };
        // A hidden spoiler must not paint the list glyph either.
        let list_marker_hidden = gate_for(&run.style, spoiler_id, spoilers.as_ref()).hidden;

        // Inline timestamp object → format for the reader, then paint as one chunk.
        if let Some(ts) = run.timestamp {
            let label = bfmd::format_timestamp(&ts, now_unix);
            if at_line_start {
                x = begin_line(
                    ui,
                    font,
                    size,
                    color,
                    &run.style,
                    origin,
                    y,
                    &mut ordered_counts,
                    list_marker_hidden,
                );
                at_line_start = false;
            }
            flush_chunk(
                ui,
                font,
                size,
                color,
                &run.style,
                &label,
                origin,
                indent,
                &mut x,
                &mut y,
                &mut line_h,
                interaction_id,
                &mut hit_seq,
                &mut clicked_link,
                spoiler_id,
                spoilers.as_mut(),
            );
            // Discord-ish underline cue. Skip when spoiler-hidden or already underlined.
            if let Some(origin) = origin {
                let hidden = gate_for(&run.style, spoiler_id, spoilers.as_ref()).hidden;
                if !hidden && !run.style.underline && run.style.link.is_none() {
                    let measured = skin::text_size(ui, font, size, &label);
                    let pos = [origin[0] + x - measured[0], origin[1] + y];
                    let uy = pos[1] + measured[1] - 2.0;
                    ui.get_window_draw_list()
                        .add_line([pos[0], uy], [pos[0] + measured[0], uy], color)
                        .thickness(1.0)
                        .build();
                }
            }
            if quoting && line_h > 0.0 {
                if let Some(origin) = origin {
                    draw_cited_quote_bar(ui, origin, y, line_h.max(size));
                }
            }
            continue;
        }


        for piece in split_game_mentions(&run.text) {
            match piece {
                TextPiece::Plain(text) => {
                    // Word-wrap within the run, carrying x across runs on the same line.
                    let mut pending = String::new();
                    let chars: Vec<char> = text.chars().collect();
                    let mut i = 0usize;
                    while i < chars.len() {
                        if at_line_start {
                            if chars[i] == '\n' {
                                // Blank line: no list marker, do not advance ordered counts.
                                if run.style.list_kind.is_none() {
                                    ordered_counts = [0u32; 9];
                                }
                            } else {
                                x = begin_line(
                                    ui,
                                    font,
                                    size,
                                    color,
                                    &run.style,
                                    origin,
                                    y,
                                    &mut ordered_counts,
                                    list_marker_hidden,
                                );
                            }
                            at_line_start = false;
                        }
                        if chars[i] == '\n' {
                            flush_chunk(
                                ui,
                                font,
                                size,
                                color,
                                &run.style,
                                &pending,
                                origin,
                                indent,
                                &mut x,
                                &mut y,
                                &mut line_h,
                                interaction_id,
                                &mut hit_seq,
                                &mut clicked_link,
                                spoiler_id,
                                spoilers.as_mut(),
                            );
                            pending.clear();
                            if quoting {
                                if let Some(origin) = origin {
                                    draw_cited_quote_bar(ui, origin, y, line_h.max(size));
                                }
                            }
                            y += line_h.max(size) + LINE_GAP;
                            x = 0.0;
                            line_h = 0.0;
                            at_line_start = true;
                            i += 1;
                            continue;
                        }
                        // Take next word including leading spaces clustered with it.
                        let start_i = i;
                        if chars[i].is_whitespace() {
                            while i < chars.len() && chars[i].is_whitespace() && chars[i] != '\n' {
                                i += 1;
                            }
                        } else {
                            while i < chars.len() && !chars[i].is_whitespace() {
                                i += 1;
                            }
                        }
                        let word: String = chars[start_i..i].iter().collect();
                        let hang = hanging_indent(&run.style);
                        let candidate = format!("{pending}{word}");
                        let width = skin::text_size(ui, font, size, &candidate)[0];
                        if x > indent + hang
                            && pending.is_empty()
                            && width > (wrap_w - x).max(8.0)
                            && !word.chars().all(|c| c.is_whitespace())
                        {
                            // Word alone does not fit on remainder — new line first.
                            if quoting {
                                if let Some(origin) = origin {
                                    draw_cited_quote_bar(ui, origin, y, line_h.max(size));
                                }
                            }
                            y += line_h.max(size) + LINE_GAP;
                            x = hang;
                            line_h = 0.0;
                        }
                        let width_from_line =
                            skin::text_size(ui, font, size, &format!("{pending}{word}"))[0];
                        let line_used = if x <= 0.0 { 0.0 } else { x - indent };
                        if indent + line_used + width_from_line > wrap_w && !pending.is_empty() {
                            flush_chunk(
                                ui,
                                font,
                                size,
                                color,
                                &run.style,
                                &pending,
                                origin,
                                indent,
                                &mut x,
                                &mut y,
                                &mut line_h,
                                interaction_id,
                                &mut hit_seq,
                                &mut clicked_link,
                                spoiler_id,
                                spoilers.as_mut(),
                            );
                            pending.clear();
                            if quoting {
                                if let Some(origin) = origin {
                                    draw_cited_quote_bar(ui, origin, y, line_h.max(size));
                                }
                            }
                            y += line_h.max(size) + LINE_GAP;
                            x = hang;
                            line_h = 0.0;
                        }
                        pending.push_str(&word);
                    }
                    flush_chunk(
                        ui,
                        font,
                        size,
                        color,
                        &run.style,
                        &pending,
                        origin,
                        indent,
                        &mut x,
                        &mut y,
                        &mut line_h,
                        interaction_id,
                        &mut hit_seq,
                        &mut clicked_link,
                        spoiler_id,
                        spoilers.as_mut(),
                    );
                }
                TextPiece::Game { id } => {
                    paint_game_chip(
                        ui,
                        font,
                        size,
                        color,
                        &run.style,
                        id,
                        origin,
                        wrap_w,
                        indent,
                        &mut x,
                        &mut y,
                        &mut line_h,
                        &mut at_line_start,
                        &mut ordered_counts,
                        list_marker_hidden,
                        quoting,
                        resolve_game,
                        open.as_deref_mut(),
                        &mut mention_seq,
                        interaction_id,
                        spoiler_id,
                        spoilers.as_mut(),
                    );
                }
            }
        }
        if quoting && line_h > 0.0 {
            if let Some(origin) = origin {
                draw_cited_quote_bar(ui, origin, y, line_h.max(size));
            }
        }

    }
    close_quote(&mut open_quote, &mut quote_hits, y, line_h);

    if let Some(origin) = origin {
        for (idx, (id, min, max)) in quote_hits.iter().enumerate() {
            let w = (max[0] - min[0]).max(8.0);
            let h = (max[1] - min[1]).max(8.0);
            ui.set_cursor_screen_pos(*min);
            if ui.invisible_button(format!("cited-quote-{id}-{idx}-{}", origin[0] as i32), [w, h])
            {
                if let Some(jump) = quote_jump.as_mut() {
                    **jump = Some(*id);
                }
            }
        }
    }

    DrawResult {
        height: y + line_h.max(0.0),
        copy,
        clicked_link,
    }
}

enum TextPiece<'a> {
    Plain(&'a str),
    Game { id: i64 },
}

fn split_game_mentions(text: &str) -> Vec<TextPiece<'_>> {
    let hits = bfmd::scan_game_profile_mentions(text);
    if hits.is_empty() {
        return if text.is_empty() {
            Vec::new()
        } else {
            vec![TextPiece::Plain(text)]
        };
    }
    let mut out = Vec::new();
    let mut cursor = 0usize;
    for (start, len, id) in hits {
        if start > cursor {
            out.push(TextPiece::Plain(&text[cursor..start]));
        }
        out.push(TextPiece::Game { id });
        cursor = start + len;
    }
    if cursor < text.len() {
        out.push(TextPiece::Plain(&text[cursor..]));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn paint_game_chip(
    ui: &Ui,
    font: Option<FontId>,
    size: f32,
    color: [f32; 4],
    style: &Style,
    game_id: i64,
    origin: Option<[f32; 2]>,
    wrap_w: f32,
    indent: f32,
    x: &mut f32,
    y: &mut f32,
    line_h: &mut f32,
    at_line_start: &mut bool,
    ordered_counts: &mut [u32; 9],
    list_marker_hidden: bool,
    quoting: bool,
    resolve_game: Option<&dyn Fn(i64) -> Option<String>>,
    mut open: Option<&mut Option<(i64, [f32; 2])>>,
    mention_seq: &mut u32,
    interaction_id: i64,
    spoiler_id: Option<u32>,
    spoilers: Option<&mut SpoilerInteraction<'_>>,
) {
    if *at_line_start {
        *x = begin_line(
            ui,
            font,
            size,
            color,
            style,
            origin,
            *y,
            ordered_counts,
            list_marker_hidden,
        );
        *at_line_start = false;
    }
    let name = resolve_game.and_then(|resolve| resolve(game_id));
    let label = bfmd::game_profile_display_label(game_id, name.as_deref());
    let measured = skin::text_size(ui, font, size, &label);
    let chip_w = measured[0] + MENTION_PAD_X * 2.0;
    let chip_h = measured[1].max(size);
    let hang = hanging_indent(style);
    if *x > indent + hang && *x + chip_w > wrap_w {
        if quoting {
            if let Some(origin) = origin {
                draw_cited_quote_bar(ui, origin, *y, line_h.max(size));
            }
        }
        *y += line_h.max(size) + LINE_GAP;
        *x = hang;
        *line_h = 0.0;
    }
    if *x <= 0.0 && indent > 0.0 {
        *x = indent;
    }
    *line_h = (*line_h).max(chip_h);
    if let Some(origin) = origin {
        let pos = [origin[0] + *x, origin[1] + *y];
        let max = [pos[0] + chip_w, pos[1] + chip_h];
        let hidden = gate_for(style, spoiler_id, spoilers.as_deref()).hidden;
        if hidden {
            let fill = if pointer_in(ui, pos, max) {
                CONTROL_HOVER
            } else {
                INPUT_BG
            };
            ui.get_window_draw_list()
                .add_rect(pos, max, fill)
                .rounding(3.0)
                .filled(true)
                .build();
            if let (Some(sid), Some(state)) = (spoiler_id, spoilers) {
                ui.set_cursor_screen_pos(pos);
                let hit = format!(
                    "bfmd-spoiler-{}-{}-{}-{}",
                    state.message_id,
                    sid,
                    pos[0] as i32,
                    pos[1] as i32
                );
                if ui.invisible_button(hit, [chip_w.max(8.0), chip_h.max(8.0)]) {
                    state.revealed.insert((state.message_id, sid));
                }
            }
        } else {
            let bg = [BLURPLE[0], BLURPLE[1], BLURPLE[2], 0.28];
            ui.get_window_draw_list()
                .add_rect(pos, max, bg)
                .rounding(3.0)
                .filled(true)
                .build();
            skin::text(
                ui,
                font,
                size,
                [pos[0] + MENTION_PAD_X, pos[1]],
                BLURPLE_TEXT,
                &label,
            );
            *mention_seq = mention_seq.wrapping_add(1);
            let hit_id = format!(
                "bfmd-game-{}-{}-{}-{}",
                interaction_id,
                game_id,
                *mention_seq,
                ((pos[0] * 10.0) as i32).wrapping_add((pos[1] * 10.0) as i32)
            );
            ui.set_cursor_screen_pos(pos);
            if ui.invisible_button(&hit_id, [chip_w.max(8.0), chip_h.max(8.0)]) {
                if let Some(slot) = open.as_mut() {
                    **slot = Some((game_id, [max[0], pos[1]]));
                }
            }
        }
    }
    *x += chip_w;
}


fn hanging_indent(style: &Style) -> f32 {
    let depth = style.list_depth_or_default();
    if depth == 0 {
        0.0
    } else {
        (depth as f32) * LIST_INDENT
    }
}

/// Start a visual line: draw list marker if needed; return text x offset.
fn begin_line(
    ui: &Ui,
    font: Option<FontId>,
    size: f32,
    color: [f32; 4],
    style: &Style,
    origin: Option<[f32; 2]>,
    y: f32,
    ordered_counts: &mut [u32; 9],
    hidden: bool,
) -> f32 {
    let quote = if style.cited_quote.is_some() {
        CITED_QUOTE_INDENT
    } else {
        0.0
    };
    let Some(kind) = style.list_kind else {
        *ordered_counts = [0u32; 9];
        return quote;
    };
    let depth = style.list_depth_or_default().max(1);
    let nest = (depth as f32 - 1.0) * LIST_INDENT;
    let marker = match kind {
        ListKind::Unordered => "• ".to_string(),
        ListKind::Ordered => {
            let d = depth as usize;
            for c in ordered_counts.iter_mut().skip(d + 1) {
                *c = 0;
            }
            ordered_counts[d] = ordered_counts[d].saturating_add(1);
            format!("{}. ", ordered_counts[d])
        }
    };
    let marker_w = skin::text_size(ui, font, size, &marker)[0];
    if let Some(origin) = origin {
        let pos = [origin[0] + nest + quote, origin[1] + y];
        if hidden {
            let h = size.max(8.0);
            ui.get_window_draw_list()
                .add_rect(pos, [pos[0] + marker_w.max(8.0), pos[1] + h], INPUT_BG)
                .rounding(3.0)
                .filled(true)
                .build();
        } else {
            skin::text(ui, font, size, pos, color, &marker);
        }
    }
    nest + marker_w + quote
}

fn draw_cited_quote_bar(ui: &Ui, origin: [f32; 2], y: f32, line_h: f32) {
    let x = origin[0] + 1.0;
    let y0 = origin[1] + y;
    let y1 = y0 + line_h.max(1.0);
    ui.get_window_draw_list()
        .add_rect([x, y0], [x + CITED_QUOTE_BAR_W, y1], DIVIDER)
        .filled(true)
        .rounding(1.0)
        .build();
}

fn layout_block(
    ui: &Ui,
    fonts: Fonts,
    block: &Block,
    text: &str,
    wrap_w: f32,
    origin: Option<[f32; 2]>,
    id: u32,
    gate: bfmd::SpoilerGate,
    spoiler_id: Option<u32>,
    spoilers: Option<&mut SpoilerInteraction<'_>>,
) -> (f32, Option<String>) {
    let font = fonts.mono.or(fonts.body);
    let size = BLOCK_FONT_PT;
    let inner_w = (wrap_w - BLOCK_PAD * 2.0).max(8.0);
    let label = match block {
        Block::Code {
            language: Some(lang),
        } => lang.as_str(),
        Block::Code { language: None } => "code",
        Block::Text => "text",
    };

    let lines: Vec<Vec<(String, [f32; 4])>> = match block {
        Block::Code { language } => bfmd::highlight_code(language.as_deref(), text)
            .into_iter()
            .map(|line| {
                line.into_iter()
                    .map(|s| (s.text, s.color))
                    .collect::<Vec<_>>()
            })
            .collect(),
        Block::Text => text
            .split('\n')
            .map(|line| vec![(line.to_string(), TEXT_NORMAL)])
            .collect(),
    };

    // Soft-wrap each visual line to inner_w while preserving span colors.
    let mut wrapped: Vec<Vec<(String, [f32; 4])>> = Vec::new();
    for line in &lines {
        wrap_spans(ui, font, size, line, inner_w, &mut wrapped);
    }
    if wrapped.is_empty() {
        wrapped.push(vec![(String::new(), TEXT_NORMAL)]);
    }

    let mut body_h = 0.0f32;
    for line in &wrapped {
        let mut lh = size;
        for (t, _) in line {
            if !t.is_empty() {
                lh = lh.max(skin::text_size(ui, font, size, t)[1].max(size));
            }
        }
        body_h += lh + 2.0;
    }
    body_h = body_h.max(size);

    let total_h = BLOCK_PAD + BLOCK_HEADER_H + body_h + BLOCK_PAD;
    let mut copy = None;

    if let Some(origin) = origin {
        let min = origin;
        let max = [origin[0] + wrap_w, origin[1] + total_h];
        if gate.hidden {
            // Spoilered block: cover the whole panel; no body and no Copy until revealed.
            let fill = if pointer_in(ui, min, max) {
                CONTROL_HOVER
            } else {
                INPUT_BG
            };
            ui.get_window_draw_list()
                .add_rect(min, max, fill)
                .rounding(BLOCK_RADIUS)
                .filled(true)
                .build();
            if let (Some(sid), Some(state)) = (spoiler_id, spoilers) {
                ui.set_cursor_screen_pos(min);
                let label = format!("bfmd-spoiler-block-{}-{}-{}", state.message_id, sid, id);
                if ui.invisible_button(label, [max[0] - min[0], max[1] - min[1]]) {
                    state.revealed.insert((state.message_id, sid));
                }
            }
            return (total_h, None);
        }
        let draw = ui.get_window_draw_list();
        draw.add_rect(min, max, CODE_BLOCK_BG)
            .filled(true)
            .rounding(BLOCK_RADIUS)
            .build();
        draw.add_rect(min, max, CODE_BLOCK_BORDER)
            .filled(false)
            .rounding(BLOCK_RADIUS)
            .thickness(1.0)
            .build();
        // Header strip
        draw.add_rect(
            min,
            [max[0], min[1] + BLOCK_PAD + BLOCK_HEADER_H],
            CODE_BLOCK_HEADER,
        )
        .filled(true)
        .rounding(BLOCK_RADIUS)
        .build();

        skin::text(
            ui,
            fonts.body,
            12.0,
            [min[0] + BLOCK_PAD, min[1] + BLOCK_PAD + 2.0],
            MUTED,
            label,
        );

        // Copy button (top-right).
        let btn_label = "Copy";
        let btn_size = skin::text_size(ui, fonts.body, 12.0, btn_label);
        let btn_w = btn_size[0] + 12.0;
        let btn_h = BLOCK_HEADER_H - 2.0;
        let btn_min = [
            max[0] - BLOCK_PAD - btn_w,
            min[1] + BLOCK_PAD + 1.0,
        ];
        let btn_max = [btn_min[0] + btn_w, btn_min[1] + btn_h];
        ui.set_cursor_screen_pos(btn_min);
        let clicked = {
            let _id = ui.push_id(id as i32);
            ui.invisible_button("bfmd-block-copy", [btn_w, btn_h])
        };
        let hovered = ui.is_item_hovered();
        if hovered {
            draw.add_rect(btn_min, btn_max, TEXT_SECONDARY)
                .filled(true)
                .rounding(4.0)
                .build();
        }
        skin::text(
            ui,
            fonts.body,
            12.0,
            [btn_min[0] + 6.0, btn_min[1] + (btn_h - btn_size[1]) * 0.5],
            if hovered { CODE_BLOCK_BG } else { TEXT_SECONDARY },
            btn_label,
        );
        if clicked && gate.copy_enabled {
            copy = Some(text.to_string());
        }

        let mut cy = min[1] + BLOCK_PAD + BLOCK_HEADER_H;
        for line in &wrapped {
            let mut cx = min[0] + BLOCK_PAD;
            let mut lh = size;
            for (t, _) in line {
                if !t.is_empty() {
                    lh = lh.max(skin::text_size(ui, font, size, t)[1].max(size));
                }
            }
            for (t, color) in line {
                if t.is_empty() {
                    continue;
                }
                skin::text(ui, font, size, [cx, cy], *color, t);
                cx += skin::text_size(ui, font, size, t)[0];
            }
            cy += lh + 2.0;
        }
    }

    (total_h, copy)
}

fn wrap_spans(
    ui: &Ui,
    font: Option<FontId>,
    size: f32,
    spans: &[(String, [f32; 4])],
    width: f32,
    out: &mut Vec<Vec<(String, [f32; 4])>>,
) {
    let mut row: Vec<(String, [f32; 4])> = Vec::new();
    let mut row_w = 0.0f32;
    for (text, color) in spans {
        if text.is_empty() {
            continue;
        }
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let mut take = 0usize;
            let mut w = 0.0f32;
            for (i, ch) in rest.char_indices() {
                let cw = skin::text_size(ui, font, size, &ch.to_string())[0];
                if row_w + w + cw > width && (take > 0 || row_w > 0.0) {
                    break;
                }
                take = i + ch.len_utf8();
                w += cw;
            }
            if take == 0 {
                // Single character wider than remaining space — force it.
                let ch = rest.chars().next().unwrap();
                take = ch.len_utf8();
                w = skin::text_size(ui, font, size, &ch.to_string())[0];
            }
            let piece = rest[..take].to_string();
            rest = &rest[take..];
            if row_w > 0.0 && row_w + w > width {
                out.push(std::mem::take(&mut row));
                row_w = 0.0;
            }
            row_w += w;
            if let Some(last) = row.last_mut() {
                if last.1 == *color {
                    last.0.push_str(&piece);
                    continue;
                }
            }
            row.push((piece, *color));
        }
    }
    out.push(row);
}

fn run_color(style: &Style) -> [f32; 4] {
    if let Some(c) = style.color {
        return c.to_imgui();
    }
    if style.link.is_some() {
        return LINK;
    }
    if style.is_subtext() {
        MUTED
    } else {
        TEXT_NORMAL
    }
}

#[allow(clippy::too_many_arguments)]
fn flush_chunk(
    ui: &Ui,
    font: Option<FontId>,
    size: f32,
    color: [f32; 4],
    style: &Style,
    text: &str,
    origin: Option<[f32; 2]>,
    indent: f32,
    x: &mut f32,
    y: &mut f32,
    line_h: &mut f32,
    interaction_id: i64,
    hit_seq: &mut u32,
    clicked_link: &mut Option<String>,
    spoiler_id: Option<u32>,
    spoilers: Option<&mut SpoilerInteraction<'_>>,
) {
    if text.is_empty() {
        return;
    }
    if *x <= 0.0 && indent > 0.0 {
        *x = indent;
    }
    let measured = skin::text_size(ui, font, size, text);
    *line_h = (*line_h).max(measured[1].max(size));
    if let Some(origin) = origin {
        let pos = [origin[0] + *x, origin[1] + *y];
        let hidden = gate_for(style, spoiler_id, spoilers.as_deref()).hidden;
        if hidden {
            let hit_w = measured[0].max(8.0);
            let hit_h = measured[1].max(size);
            let max = [pos[0] + hit_w, pos[1] + hit_h];
            let fill = if pointer_in(ui, pos, max) {
                CONTROL_HOVER
            } else {
                INPUT_BG
            };
            ui.get_window_draw_list()
                .add_rect(pos, max, fill)
                .rounding(3.0)
                .filled(true)
                .build();
            if let (Some(sid), Some(state)) = (spoiler_id, spoilers) {
                // Invisible hit target; click reveals for this session.
                // Pixel position keeps wrapped chunks of one spoiler run unique.
                ui.set_cursor_screen_pos(pos);
                let label = format!(
                    "bfmd-spoiler-{}-{}-{}-{}",
                    state.message_id,
                    sid,
                    pos[0] as i32,
                    pos[1] as i32
                );
                if ui.invisible_button(label, [hit_w, hit_h]) {
                    state.revealed.insert((state.message_id, sid));
                }
            }
        } else {
            if let Some(bg) = style.background {
                ui.get_window_draw_list()
                    .add_rect(
                        pos,
                        [pos[0] + measured[0], pos[1] + measured[1]],
                        bg.to_imgui(),
                    )
                    .filled(true)
                    .build();
            }
            skin::text(ui, font, size, pos, color, text);
            let underline = style.underline || style.link.is_some();
            if underline {
                let uy = pos[1] + measured[1] - 2.0;
                ui.get_window_draw_list()
                    .add_line([pos[0], uy], [pos[0] + measured[0], uy], color)
                    .thickness(1.0)
                    .build();
            }
            if style.strike {
                let sy = pos[1] + measured[1] * 0.5;
                ui.get_window_draw_list()
                    .add_line([pos[0], sy], [pos[0] + measured[0], sy], color)
                    .thickness(1.0)
                    .build();
            }
            if let Some(url) = style.link.as_ref() {
                // Hit target only — never open from paint; UI shows confirm popup first.
                ui.set_cursor_screen_pos(pos);
                let id = format!("##bfmd-link-{interaction_id}-{hit_seq}");
                *hit_seq = hit_seq.saturating_add(1);
                if ui.invisible_button(&id, [measured[0].max(1.0), measured[1].max(1.0)]) {
                    if clicked_link.is_none() {
                        if let Some(pending) = bfmd::pending_masked_link_open(url) {
                            *clicked_link = Some(pending);
                        }
                    }
                }
                skin::item_tooltip(ui, font, url);
            }
        }
    }
    *x += measured[0];
}

fn gate_for(
    style: &Style,
    spoiler_id: Option<u32>,
    spoilers: Option<&SpoilerInteraction<'_>>,
) -> bfmd::SpoilerGate {
    bfmd::spoiler_gate(
        style,
        spoiler_id,
        spoilers.map_or(0, |s| s.message_id),
        spoilers.map(|s| &*s.revealed),
    )
}

fn pointer_in(ui: &Ui, min: [f32; 2], max: [f32; 2]) -> bool {
    let p = ui.io().mouse_pos();
    p[0] >= min[0] && p[0] <= max[0] && p[1] >= min[1] && p[1] <= max[1]
}
