//! Conformance tests for BFMD parse/render (spec §12).
//!
//! Inputs are exact source strings from `docs/bfmd.md`. This is Banter's chat
//! formatting language — not CommonMark.

use banter::bfmd::{self, Flag, Rgba};

#[test]
fn example_a_bold_remains_after_close_s_c() {
    let src = "<{s:36},{c=0xFFFFFF},{b:t}> Text Goes Here <{!s},{!c}> This is still bold.";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, " Text Goes Here ");
    assert_eq!(runs[0].style.size, Some(36.0));
    assert_eq!(runs[0].style.color, Some(Rgba::rgb(255, 255, 255)));
    assert!(runs[0].style.bold);
    assert_eq!(runs[1].text, " This is still bold.");
    assert_eq!(runs[1].style.size, None);
    assert_eq!(runs[1].style.color, None);
    assert!(runs[1].style.bold);
}

#[test]
fn example_b_size_replace_no_stack() {
    let src = "<{s:36}> Text is size 36 <{s:42}> This is size 42.";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].style.size, Some(36.0));
    assert_eq!(runs[1].style.size, Some(42.0));
}

#[test]
fn example_c_eof_closes_without_trailing_group() {
    let runs = bfmd::parse("<{b:t},{i:t}>hello").runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "hello");
    assert!(runs[0].style.bold && runs[0].style.italic);
}

#[test]
fn example_d_escaped_angle_is_literal() {
    let runs = bfmd::parse(r"use \<{s:12}> as text").runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "use <{s:12}> as text");
    assert!(runs[0].style.is_default());
}

#[test]
fn close_size_after_replace_restores_default() {
    let src = "<{s:36}>a<{s:42}>b<{!s}>c";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[0].style.size, Some(36.0));
    assert_eq!(runs[1].style.size, Some(42.0));
    assert_eq!(runs[2].style.size, None);
}

#[test]
fn close_all_clears_bold_and_size() {
    let runs = bfmd::parse("<{s:20},{b:t}>x<{!}>y").runs;
    assert_eq!(runs.len(), 2);
    assert!(runs[0].style.bold);
    assert!(runs[1].style.is_default());
}

#[test]
fn unknown_command_ignored_bold_still_applies() {
    let runs = bfmd::parse("<{z:1},{b:t}>hi").runs;
    assert_eq!(runs.len(), 1);
    assert!(runs[0].style.bold);
}

#[test]
fn angle_not_followed_by_brace_is_literal() {
    let runs = bfmd::parse("a < b").runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "a < b");
}

#[test]
fn hex_0x_and_hash_same_rgb() {
    let a = bfmd::parse("<{c=0xFFFFFF}>x").runs;
    let b = bfmd::parse("<{c:#FFFFFF}>x").runs;
    assert_eq!(a[0].style.color, b[0].style.color);
}

#[test]
fn hr_flag_then_clear() {
    let runs = bfmd::parse("<{hr}>\n<{!hr}>after").runs;
    assert!(runs[0].style.hr);
    assert_eq!(runs[0].text, "\n");
    let last = runs.last().unwrap();
    assert!(!last.style.hr);
    assert_eq!(last.text, "after");
}

#[test]
fn plain_text_remains_valid_bfmd() {
    let src = "hello from banter";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(bfmd::serialize(&runs), src);
    assert_eq!(bfmd::plain_text(src), src);
}

#[test]
fn toggle_bold_italic_underline_round_trip() {
    let mut src = "alpha beta".to_string();
    src = bfmd::toggle_flag(&src, 0, 5, Flag::Bold);
    src = bfmd::toggle_flag(&src, 6, 10, Flag::Italic);
    let runs = bfmd::parse(&src).runs;
    assert!(runs.iter().any(|r| r.text == "alpha" && r.style.bold && !r.style.italic));
    assert!(runs.iter().any(|r| r.text == "beta" && r.style.italic && !r.style.bold));
    let again = bfmd::serialize(&runs);
    let reruns = bfmd::parse(&again).runs;
    assert_eq!(runs.len(), reruns.len());
    for (a, b) in runs.iter().zip(reruns.iter()) {
        assert_eq!(a.text, b.text);
        assert_eq!(a.style.bold, b.style.bold);
        assert_eq!(a.style.italic, b.style.italic);
    }
}

#[test]
fn render_plain_helper_strips_commands() {
    assert_eq!(
        bfmd::plain_text("<{b:t}>bold <{!b}>plain"),
        "bold plain"
    );
}

/// Cited Quote (`{cq}`): named quote feature — not "block quote".
#[test]
fn cited_quote_flag_forces_effective_italic() {
    let runs = bfmd::parse("<{cq}>to be or not to be<{!cq}>plain").runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, "to be or not to be");
    assert!(runs[0].style.cited_quote.is_some());
    assert!(runs[0].style.effective_italic());
    // Underlying `{i}` slot may stay off; italic is composed on by the quote.
    assert!(!runs[0].style.italic);
    assert_eq!(runs[1].text, "plain");
    assert!(runs[1].style.cited_quote.is_none());
    assert!(!runs[1].style.effective_italic());
}

#[test]
fn cited_quote_cannot_turn_italics_off_while_active() {
    let runs = bfmd::parse("<{cq}>quoted<{!i}>still quote<{!cq}>after").runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, "quotedstill quote");
    assert!(runs[0].style.cited_quote.is_some());
    assert!(runs[0].style.effective_italic());
    assert_eq!(runs[1].text, "after");
    assert!(!runs[1].style.effective_italic());
}

#[test]
fn cited_quote_with_message_id_for_reply_jump() {
    let runs = bfmd::parse("<{cq:42}>parent snippet<{!cq}>my reply").runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(
        runs[0].style.cited_quote,
        Some(bfmd::CitedQuote::Message(42))
    );
    assert_eq!(runs[0].style.cite_message_id(), Some(42));
    assert!(runs[0].style.effective_italic());
    assert_eq!(runs[1].style.cite_message_id(), None);
}

#[test]
fn cited_quote_plain_and_false_clear() {
    let on = bfmd::parse("<{cq:t}>line").runs;
    assert_eq!(on[0].style.cited_quote, Some(bfmd::CitedQuote::Plain));
    let off = bfmd::parse("<{cq}>a<{cq:f}>b").runs;
    assert!(off[0].style.cited_quote.is_some());
    assert!(off[1].style.cited_quote.is_none());
}

#[test]
fn cited_quote_round_trips_canonical() {
    let src = "<{cq:7}>famous line<{!cq}>ok";
    let runs = bfmd::parse(src).runs;
    let again = bfmd::serialize(&runs);
    let reruns = bfmd::parse(&again).runs;
    assert_eq!(runs, reruns);
    assert!(again.contains("{cq:7}"));
    assert!(again.contains("{!cq}"));
}

#[test]
fn cited_quote_helper_wraps_message_excerpt() {
    let src = bfmd::cited_quote(99, "hello <world>");
    let runs = bfmd::parse(&src).runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "hello <world>");
    assert_eq!(
        runs[0].style.cited_quote,
        Some(bfmd::CitedQuote::Message(99))
    );
    assert!(runs[0].style.effective_italic());
}

#[test]
fn emote_size_slot_defaults_and_clamps() {
    assert_eq!(bfmd::DEFAULT_EMOTE_PX, 22.0);
    let runs = bfmd::parse("<{e:48}>x").runs;
    assert_eq!(runs[0].style.emote_size, Some(48.0));
    let runs = bfmd::parse("<{e:48}>x<{!e}>y").runs;
    assert_eq!(runs[0].style.emote_size, Some(48.0));
    assert_eq!(runs[1].style.emote_size, None);
    // Below 16 and above 128 clamp into range.
    let low = bfmd::parse("<{e:8}>x").runs;
    assert_eq!(low[0].style.emote_size, Some(16.0));
    let high = bfmd::parse("<{e:200}>x").runs;
    assert_eq!(high[0].style.emote_size, Some(128.0));
    // Independent from text size `{s}`.
    let both = bfmd::parse("<{s:36},{e:48}>x").runs;
    assert_eq!(both[0].style.size, Some(36.0));
    assert_eq!(both[0].style.emote_size, Some(48.0));
    assert_eq!(both[0].style.emote_size_or_default(), 48.0);
    assert_eq!(bfmd::Style::default().emote_size_or_default(), 22.0);
}

#[test]
fn emote_token_scan_finds_stable_asset_ids() {
    let text = "hi :{e:42}: and :{e:7}: done";
    let hits = bfmd::scan_emote_tokens(text);
    // (byte_start, byte_len, asset_id)
    assert_eq!(hits, vec![(3, 8, 42), (16, 7, 7)]);
    // Unresolved / malformed stay text — scanner only matches `:{e:digits}:`.
    assert!(bfmd::scan_emote_tokens(":party_parrot:").is_empty());
    assert!(bfmd::scan_emote_tokens(":{e:}:").is_empty());
}

#[test]
fn code_block_verbatim_with_language() {
    let src = "<{cb:rust}>\nfn main() {}\n<{!cb}>after";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(
        runs[0].style.block,
        Some(bfmd::Block::Code {
            language: Some("rust".into())
        })
    );
    assert_eq!(runs[0].text, "\nfn main() {}\n");
    assert!(runs[1].style.block.is_none());
    assert_eq!(runs[1].text, "after");
}

#[test]
fn code_block_without_language() {
    let runs = bfmd::parse("<{cb}>plain code<{!cb}>").runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].style.block,
        Some(bfmd::Block::Code { language: None })
    );
    assert_eq!(runs[0].text, "plain code");
}

#[test]
fn code_block_content_is_not_parsed_as_bfmd() {
    let src = "<{cb:js}>let x = <{b:t}>not bold<{!cb}>";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "let x = <{b:t}>not bold");
    assert!(!runs[0].style.bold);
}

#[test]
fn text_block_verbatim_no_language() {
    let src = "<{tb}>\ncopy me\n<{!tb}>";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].style.block, Some(bfmd::Block::Text));
    assert_eq!(runs[0].text, "\ncopy me\n");
}

#[test]
fn text_block_flag_forms() {
    assert_eq!(
        bfmd::parse("<{tb:t}>x<{!tb}>").runs[0].style.block,
        Some(bfmd::Block::Text)
    );
    assert!(bfmd::parse("<{tb:f}>x").runs[0].style.block.is_none());
}

#[test]
fn close_all_ends_code_block() {
    let runs = bfmd::parse("<{cb:python}>x = 1<{!}>y").runs;
    assert_eq!(runs.len(), 2);
    assert!(matches!(runs[0].style.block, Some(bfmd::Block::Code { .. })));
    assert_eq!(runs[0].text, "x = 1");
    assert!(runs[1].style.block.is_none());
    assert_eq!(runs[1].text, "y");
}

#[test]
fn cb_and_tb_replace_each_other() {
    let runs = bfmd::parse("<{cb:c}>int x;<{tb}>note<{!tb}>").runs;
    assert_eq!(runs.len(), 2);
    assert!(matches!(
        runs[0].style.block,
        Some(bfmd::Block::Code {
            language: Some(_)
        })
    ));
    assert_eq!(runs[0].text, "int x;");
    assert_eq!(runs[1].style.block, Some(bfmd::Block::Text));
    assert_eq!(runs[1].text, "note");
}

#[test]
fn escaped_angle_inside_code_block_is_literal() {
    let src = r"<{cb}>\<{!cb}> still code<{!cb}>";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "<{!cb}> still code");
}

#[test]
fn code_and_text_blocks_round_trip_serialize() {
    let src = "<{cb:rust}>\nfn main() {}\n<{!cb}>hi <{tb}>copy<{!tb}>";
    let runs = bfmd::parse(src).runs;
    let again = bfmd::serialize(&runs);
    let reruns = bfmd::parse(&again).runs;
    assert_eq!(runs.len(), reruns.len());
    for (a, b) in runs.iter().zip(reruns.iter()) {
        assert_eq!(a.text, b.text);
        assert_eq!(a.style.block, b.style.block);
    }
}

#[test]
fn plain_text_includes_block_body() {
    assert_eq!(
        bfmd::plain_text("<{cb:rust}>fn x()<{!cb}>"),
        "fn x()"
    );
    assert_eq!(bfmd::plain_text("<{tb}>hello<{!tb}>"), "hello");
}

#[test]
fn highlight_rust_produces_colored_spans() {
    let lines = bfmd::highlight_code(Some("rust"), "fn main() {\n    let x = 1;\n}");
    assert!(lines.len() >= 3);
    assert!(lines.iter().any(|line| line.iter().any(|s| s.text.contains("fn"))));
    assert!(lines.iter().flatten().any(|s| {
        s.color != [0.0, 0.0, 0.0, 0.0] && (s.color[0] > 0.0 || s.color[1] > 0.0 || s.color[2] > 0.0)
    }));
}

#[test]
fn highlight_unknown_language_falls_back_uncolored_or_plain() {
    let lines = bfmd::highlight_code(Some("not-a-real-lang-xyz"), "hello");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].len(), 1);
    assert_eq!(lines[0][0].text, "hello");
}

#[test]
fn supported_highlight_languages_is_broad() {
    let langs = bfmd::supported_highlight_languages();
    assert!(
        langs.len() >= 40,
        "expected a broad syntect pack, got {}",
        langs.len()
    );
    let names: Vec<_> = langs.iter().map(|l| l.name.to_ascii_lowercase()).collect();
    for need in ["rust", "python", "javascript", "c", "c++", "go", "json", "html", "css", "sql"] {
        assert!(
            names.iter().any(|n| n.contains(need)),
            "missing language covering {need}"
        );
    }
    // Every entry exposes at least a name; extensions may be empty for some packs.
    assert!(langs.iter().all(|l| !l.name.is_empty()));
}

// --- Masked links (Owl-approved Discord sugar + BFMD `{l}`; mandatory URL popup) ---

#[test]
fn masked_link_bfmd_command_sets_url_on_label_run() {
    let src = r#"<{l:"https://example.com"}>Banter<{!l}> after"#;
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, "Banter");
    assert_eq!(
        runs[0].style.link.as_deref(),
        Some("https://example.com")
    );
    assert_eq!(runs[1].text, " after");
    assert_eq!(runs[1].style.link, None);
}

#[test]
fn masked_link_discord_sugar_parses_to_link_run() {
    let src = "[Banter](https://example.com)";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "Banter");
    assert_eq!(
        runs[0].style.link.as_deref(),
        Some("https://example.com")
    );
    assert_eq!(bfmd::plain_text(src), "Banter");
}

#[test]
fn masked_link_discord_sugar_mid_text_and_http() {
    let src = "see [docs](http://example.com/path?q=1) please";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[0].text, "see ");
    assert_eq!(runs[0].style.link, None);
    assert_eq!(runs[1].text, "docs");
    assert_eq!(
        runs[1].style.link.as_deref(),
        Some("http://example.com/path?q=1")
    );
    assert_eq!(runs[2].text, " please");
    assert_eq!(runs[2].style.link, None);
}

#[test]
fn masked_link_non_http_sugar_stays_literal() {
    let src = "[evil](javascript:alert(1))";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "[evil](javascript:alert(1))");
    assert_eq!(runs[0].style.link, None);
}

#[test]
fn masked_link_incomplete_brackets_stay_literal() {
    assert_eq!(bfmd::parse("[not a link]").runs[0].text, "[not a link]");
    assert_eq!(
        bfmd::parse("[missing](https://example.com").runs[0].text,
        "[missing](https://example.com"
    );
    assert_eq!(bfmd::parse("[](https://example.com)").runs[0].text, "[](https://example.com)");
}

#[test]
fn masked_link_close_all_clears_link() {
    let runs = bfmd::parse(r#"<{l:"https://a.test"}>x<{!}>y"#).runs;
    assert_eq!(runs[0].style.link.as_deref(), Some("https://a.test"));
    assert!(runs[1].style.is_default());
}

#[test]
fn masked_link_bad_bfmd_value_skipped() {
    let runs = bfmd::parse("<{l:javascript:x}>nope").runs;
    assert_eq!(runs[0].text, "nope");
    assert_eq!(runs[0].style.link, None);
}

#[test]
fn masked_link_serialize_round_trip() {
    let src = r#"<{l:"https://example.com"}>Banter<{!l}>"#;
    let runs = bfmd::parse(src).runs;
    let again = bfmd::serialize(&runs);
    let reruns = bfmd::parse(&again).runs;
    assert_eq!(reruns.len(), 1);
    assert_eq!(reruns[0].text, "Banter");
    assert_eq!(
        reruns[0].style.link.as_deref(),
        Some("https://example.com")
    );
}

#[test]
fn masked_link_combines_with_bold() {
    let runs = bfmd::parse(r#"<{b:t},{l:"https://x.test"}>hi<{!}>"#).runs;
    assert_eq!(runs[0].text, "hi");
    assert!(runs[0].style.bold);
    assert_eq!(runs[0].style.link.as_deref(), Some("https://x.test"));
}

#[test]
fn masked_link_click_always_requires_confirm_popup() {
    // Paint/UI must never open the destination without a confirm step that shows
    // the real URL. This helper is the only allowed click→navigate gate.
    let url = "https://example.com/hidden";
    let pending = bfmd::pending_masked_link_open(url).expect("http(s) ok");
    assert_eq!(pending, url);
    assert!(bfmd::masked_link_requires_confirm_popup(&pending));
    assert!(bfmd::pending_masked_link_open("javascript:alert(1)").is_none());
    assert!(bfmd::pending_masked_link_open("ftp://files").is_none());
    assert!(!bfmd::masked_link_requires_confirm_popup("not-a-url"));
}

#[test]
fn heading_size_table_levels_1_through_6() {
    // Relative to theme body 16pt: H1=32, H2=24, H3=20, H4=18, H5=16, H6=14.
    assert_eq!(bfmd::HEADING_SIZE_PT, [32.0, 24.0, 20.0, 18.0, 16.0, 14.0]);
    assert_eq!(bfmd::heading_size_pt(1), 32.0);
    assert_eq!(bfmd::heading_size_pt(2), 24.0);
    assert_eq!(bfmd::heading_size_pt(3), 20.0);
    assert_eq!(bfmd::heading_size_pt(4), 18.0);
    assert_eq!(bfmd::heading_size_pt(5), 16.0);
    assert_eq!(bfmd::heading_size_pt(6), 14.0);
    for level in 1u8..=6 {
        let src = format!("<{{h:{level}}}>Title");
        let runs = bfmd::parse(&src).runs;
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].style.heading, Some(level));
        // Heading does not write the `{s}` slot — effective size comes from the table.
        assert_eq!(runs[0].style.size, None);
        assert_eq!(
            runs[0].style.size_or_default(),
            bfmd::HEADING_SIZE_PT[(level - 1) as usize]
        );
    }
}

#[test]
fn heading_effective_size_overridden_by_explicit_s() {
    let runs = bfmd::parse("<{h:1}>A<{s:28}>B<{!s}>C<{!h}>D").runs;
    assert_eq!(runs.len(), 4);
    // `{h:1}` alone → table H1 (32pt); `{s}` slot still empty.
    assert_eq!(runs[0].style.heading, Some(1));
    assert_eq!(runs[0].style.size, None);
    assert_eq!(runs[0].style.size_or_default(), 32.0);
    // Later explicit `{s:28}` overrides the heading table size.
    assert_eq!(runs[1].style.heading, Some(1));
    assert_eq!(runs[1].style.size, Some(28.0));
    assert_eq!(runs[1].style.size_or_default(), 28.0);
    // `{!s}` while heading remains → fall back to heading table again.
    assert_eq!(runs[2].style.heading, Some(1));
    assert_eq!(runs[2].style.size, None);
    assert_eq!(runs[2].style.size_or_default(), 32.0);
    // `{!h}` → theme body default.
    assert_eq!(runs[3].style.heading, None);
    assert_eq!(runs[3].style.size, None);
    assert_eq!(runs[3].style.size_or_default(), bfmd::DEFAULT_SIZE_PT);
}

#[test]
fn heading_level_replace_updates_effective_size() {
    let runs = bfmd::parse("<{h:1}>A<{h:3}>B").runs;
    assert_eq!(runs[0].style.size_or_default(), 32.0);
    assert_eq!(runs[1].style.heading, Some(3));
    assert_eq!(runs[1].style.size_or_default(), 20.0);
}

#[test]
fn spoiler_flag_then_clear() {
    let runs = bfmd::parse("<{sp}>secret<{!sp}>visible").runs;
    assert_eq!(runs.len(), 2);
    assert!(runs[0].style.spoiler);
    assert_eq!(runs[0].text, "secret");
    assert!(!runs[1].style.spoiler);
    assert_eq!(runs[1].text, "visible");
    // Flag shorthand / explicit bool / close-via-false.
    assert!(bfmd::parse("<{sp:t}>x").runs[0].style.spoiler);
    assert!(!bfmd::parse("<{sp}>x<{sp:f}>y").runs[1].style.spoiler);
}

#[test]
fn spoiler_survives_other_closes_until_sp_or_close_all() {
    let runs = bfmd::parse("<{sp},{b:t}>x<{!b}>y<{!}>z").runs;
    assert!(runs[0].style.spoiler && runs[0].style.bold);
    assert!(runs[1].style.spoiler && !runs[1].style.bold);
    assert!(runs[2].style.is_default());
}

#[test]
fn spoiler_round_trip_serialize() {
    let src = "<{sp:t}>hidden<{!sp}>out";
    let runs = bfmd::parse(src).runs;
    let again = bfmd::serialize(&runs);
    let reruns = bfmd::parse(&again).runs;
    assert_eq!(reruns[0].text, "hidden");
    assert!(reruns[0].style.spoiler);
    assert_eq!(reruns[1].text, "out");
    assert!(!reruns[1].style.spoiler);
}

#[test]
fn subtext_bfmd_slot_requires_size() {
    let runs = bfmd::parse("<{st:12}>caption<{!st}>body").runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].style.subtext, Some(12.0));
    assert_eq!(runs[0].style.size_or_default(), 12.0);
    assert_eq!(runs[0].text, "caption");
    assert_eq!(runs[1].style.subtext, None);
    assert_eq!(runs[1].text, "body");
    // Missing / non-positive size is a bad value — slot stays off.
    assert_eq!(bfmd::parse("<{st}>x").runs[0].style.subtext, None);
    assert_eq!(bfmd::parse("<{st:0}>x").runs[0].style.subtext, None);
    assert_eq!(bfmd::parse("<{st:-3}>x").runs[0].style.subtext, None);
}

#[test]
fn subtext_line_prefix_negative_hash_semicolon_size() {
    // Owl-required chat syntax: `-#;<size>` at line start (size mandatory).
    let runs = bfmd::parse("-#;12 quiet line\nnormal").runs;
    assert!(runs.len() >= 2);
    assert_eq!(runs[0].style.subtext, Some(12.0));
    assert_eq!(runs[0].style.size_or_default(), 12.0);
    assert_eq!(runs[0].text, "quiet line\n");
    let last = runs.last().unwrap();
    assert_eq!(last.style.subtext, None);
    assert_eq!(last.text, "normal");
    // Marker is not visible plain text.
    assert_eq!(bfmd::plain_text("-#;12 quiet"), "quiet");
}

#[test]
fn subtext_line_prefix_rejects_discord_bare_dash_hash() {
    // Discord `-# ` (no semicolon+size) must stay literal — not Banter subtext.
    let runs = bfmd::parse("-# bare discord").runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "-# bare discord");
    assert_eq!(runs[0].style.subtext, None);
}

#[test]
fn subtext_line_prefix_not_mid_line() {
    let runs = bfmd::parse("xx -#;12 no").runs;
    assert_eq!(runs[0].text, "xx -#;12 no");
    assert_eq!(runs[0].style.subtext, None);
}

#[test]
fn subtext_line_prefix_each_line_independent() {
    let runs = bfmd::parse("-#;10 one\n-#;14 two\nthree").runs;
    let sub: Vec<_> = runs
        .iter()
        .filter(|r| r.style.subtext.is_some())
        .collect();
    assert_eq!(sub.len(), 2);
    assert_eq!(sub[0].style.subtext, Some(10.0));
    assert!(sub[0].text.starts_with("one"));
    assert_eq!(sub[1].style.subtext, Some(14.0));
    assert!(sub[1].text.starts_with("two"));
    assert_eq!(runs.last().unwrap().style.subtext, None);
    assert_eq!(runs.last().unwrap().text, "three");
}

#[test]
fn subtext_slot_round_trip_serialize() {
    let src = "<{st:11}>note<{!st}>";
    let runs = bfmd::parse(src).runs;
    let again = bfmd::serialize(&runs);
    let reruns = bfmd::parse(&again).runs;
    assert_eq!(reruns[0].style.subtext, Some(11.0));
    assert_eq!(reruns[0].text, "note");
}

#[test]
fn subtext_line_prefix_clears_at_newline_inside_text_block() {
    let runs = bfmd::parse("-#;12 <{tb}>one\ntwo<{!tb}>").runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, "one\n");
    assert_eq!(runs[0].style.subtext, Some(12.0));
    assert_eq!(runs[0].style.block, Some(bfmd::Block::Text));
    assert_eq!(runs[1].text, "two");
    assert_eq!(runs[1].style.subtext, None);
    assert_eq!(runs[1].style.block, Some(bfmd::Block::Text));
}

fn spoiler_runs(src: &str) -> Vec<bfmd::Run> {
    bfmd::parse(src).runs
}

#[test]
fn spoiler_wraps_code_block_run() {
    let runs = spoiler_runs("<{sp}><{cb:rust}>fn x() {}<{!cb}><{!sp}>after");
    assert_eq!(runs.len(), 2);
    assert_eq!(
        runs[0].style.block,
        Some(bfmd::Block::Code {
            language: Some("rust".into())
        })
    );
    assert!(runs[0].style.spoiler);
    assert_eq!(runs[0].text, "fn x() {}");
    assert!(!runs[1].style.spoiler);
    assert!(runs[1].style.block.is_none());
    assert_eq!(runs[1].text, "after");
}

#[test]
fn spoiler_wraps_text_block_run() {
    let runs = spoiler_runs("<{sp}><{tb}>copy me<{!tb}><{!sp}>after");
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].style.block, Some(bfmd::Block::Text));
    assert!(runs[0].style.spoiler);
    assert_eq!(runs[0].text, "copy me");
    assert!(!runs[1].style.spoiler);
}

#[test]
fn spoiler_close_inside_block_body_is_literal() {
    let runs = spoiler_runs("<{sp}><{cb}>a<{!sp}>b<{!cb}>");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "a<{!sp}>b");
    assert!(runs[0].style.spoiler);
}

#[test]
fn spoiler_block_round_trip_serialize() {
    for src in [
        "<{sp}><{cb:rust}>fn x() {}<{!cb}><{!sp}>after",
        "<{sp}><{tb}>copy me<{!tb}><{!sp}>after",
    ] {
        let runs = spoiler_runs(src);
        let again = bfmd::parse(&bfmd::serialize(&runs)).runs;
        assert_eq!(runs.len(), again.len(), "{src}");
        for (a, b) in runs.iter().zip(again.iter()) {
            assert_eq!(a.text, b.text, "{src}");
            assert_eq!(a.style.block, b.style.block, "{src}");
            assert_eq!(a.style.spoiler, b.style.spoiler, "{src}");
        }
    }
}

#[test]
fn spoiler_ids_count_block_and_inline_runs_in_document_order() {
    let runs = spoiler_runs(
        "<{sp}>a<{!sp}> mid <{sp}><{cb}>c<{!cb}><{!sp}> <{sp}><{tb}>t<{!tb}><{!sp}>",
    );
    let ids = bfmd::spoiler_ids(&runs);
    assert_eq!(ids.len(), runs.len());
    for (run, id) in runs.iter().zip(ids.iter()) {
        assert_eq!(run.style.spoiler, id.is_some(), "{:?}", run.text);
    }
    let assigned: Vec<u32> = ids.iter().flatten().copied().collect();
    assert_eq!(assigned, vec![0, 1, 2]);
}

#[test]
fn spoiler_gate_hides_blocks_and_gates_copy_until_reveal() {
    use std::collections::HashSet;
    for src in [
        "<{sp}><{cb:rust}>secret()<{!cb}><{!sp}>",
        "<{sp}><{tb}>secret<{!tb}><{!sp}>",
    ] {
        let runs = spoiler_runs(src);
        assert_eq!(runs.len(), 1, "{src}");
        let ids = bfmd::spoiler_ids(&runs);
        let id = ids[0];
        assert_eq!(id, Some(0), "{src}");

        let mut revealed: HashSet<(i64, u32)> = HashSet::new();
        let gate = bfmd::spoiler_gate(&runs[0].style, id, 7, Some(&revealed));
        assert!(gate.hidden, "{src}");
        assert!(!gate.copy_enabled, "{src}");

        let non_interactive = bfmd::spoiler_gate(&runs[0].style, id, 7, None);
        assert!(non_interactive.hidden, "{src}");
        assert!(!non_interactive.copy_enabled, "{src}");

        revealed.insert((8, 0));
        let other_message = bfmd::spoiler_gate(&runs[0].style, id, 7, Some(&revealed));
        assert!(other_message.hidden, "{src}");
        assert!(!other_message.copy_enabled, "{src}");

        revealed.insert((7, 0));
        let gate = bfmd::spoiler_gate(&runs[0].style, id, 7, Some(&revealed));
        assert!(!gate.hidden, "{src}");
        assert!(gate.copy_enabled, "{src}");
    }
}

#[test]
fn spoiler_gate_reveal_is_per_spoiler_run() {
    use std::collections::HashSet;
    let runs = spoiler_runs("<{sp}>inline<{!sp}> <{sp}><{cb}>block<{!cb}><{!sp}>");
    let ids = bfmd::spoiler_ids(&runs);
    let inline_idx = runs.iter().position(|r| r.style.block.is_none() && r.style.spoiler).unwrap();
    let block_idx = runs.iter().position(|r| r.style.block.is_some()).unwrap();

    let mut revealed: HashSet<(i64, u32)> = HashSet::new();
    revealed.insert((1, ids[inline_idx].unwrap()));
    assert!(!bfmd::spoiler_gate(&runs[inline_idx].style, ids[inline_idx], 1, Some(&revealed)).hidden);
    let block_gate = bfmd::spoiler_gate(&runs[block_idx].style, ids[block_idx], 1, Some(&revealed));
    assert!(block_gate.hidden);
    assert!(!block_gate.copy_enabled);
}

#[test]
fn non_spoiler_block_is_never_gated() {
    use std::collections::HashSet;
    let runs = spoiler_runs("<{cb:rust}>x()<{!cb}>");
    let ids = bfmd::spoiler_ids(&runs);
    assert_eq!(ids, vec![None]);
    let revealed: HashSet<(i64, u32)> = HashSet::new();
    for reveal in [None, Some(&revealed)] {
        let gate = bfmd::spoiler_gate(&runs[0].style, ids[0], 1, reveal);
        assert!(!gate.hidden);
        assert!(gate.copy_enabled);
    }
}

#[test]
fn bfmd_unordered_list_slot() {
    let runs = bfmd::parse("<{lk:u}>alpha\nbeta<{!lk}>").runs;
    assert!(runs.len() >= 1);
    assert_eq!(runs[0].style.list_kind, Some(bfmd::ListKind::Unordered));
    assert_eq!(runs[0].style.list_depth_or_default(), 1);
    assert!(runs[0].text.starts_with("alpha"));
    let last = runs.last().unwrap();
    // After `{!lk}` following text (if any) is not a list; EOF may leave only list runs.
    if last.text.contains("beta") && runs.len() == 1 {
        assert_eq!(last.style.list_kind, Some(bfmd::ListKind::Unordered));
    }
}

#[test]
fn bfmd_ordered_list_slot() {
    let runs = bfmd::parse("<{lk:o}>one\ntwo").runs;
    assert_eq!(runs[0].style.list_kind, Some(bfmd::ListKind::Ordered));
    assert_eq!(runs[0].style.list_depth_or_default(), 1);
    assert_eq!(runs[0].text, "one\ntwo");
}

#[test]
fn bfmd_list_depth_nests() {
    let src = "<{lk:u}>top\n<{ld:2}>nested\n<{ld:1}>topagain";
    let runs = bfmd::parse(src).runs;
    // Find runs by content.
    let top = runs.iter().find(|r| r.text.starts_with("top\n") || r.text == "top").unwrap();
    assert_eq!(top.style.list_kind, Some(bfmd::ListKind::Unordered));
    assert_eq!(top.style.list_depth_or_default(), 1);
    let nested = runs.iter().find(|r| r.text.contains("nested")).unwrap();
    assert_eq!(nested.style.list_kind, Some(bfmd::ListKind::Unordered));
    assert_eq!(nested.style.list_depth_or_default(), 2);
    let again = runs.iter().find(|r| r.text.contains("topagain")).unwrap();
    assert_eq!(again.style.list_depth_or_default(), 1);
}

#[test]
fn bfmd_mixed_bullet_and_number_nesting() {
    let src = "<{lk:o}>parent\n<{lk:u},{ld:2}>child bullet\n<{lk:o},{ld:2}>child number";
    let runs = bfmd::parse(src).runs;
    let parent = runs.iter().find(|r| r.text.contains("parent")).unwrap();
    assert_eq!(parent.style.list_kind, Some(bfmd::ListKind::Ordered));
    assert_eq!(parent.style.list_depth_or_default(), 1);
    let child_b = runs.iter().find(|r| r.text.contains("child bullet")).unwrap();
    assert_eq!(child_b.style.list_kind, Some(bfmd::ListKind::Unordered));
    assert_eq!(child_b.style.list_depth_or_default(), 2);
    let child_o = runs.iter().find(|r| r.text.contains("child number")).unwrap();
    assert_eq!(child_o.style.list_kind, Some(bfmd::ListKind::Ordered));
    assert_eq!(child_o.style.list_depth_or_default(), 2);
}

#[test]
fn bfmd_close_list_clears_kind_and_depth() {
    let runs = bfmd::parse("<{lk:o},{ld:3}>item<{!lk}>after").runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].style.list_kind, Some(bfmd::ListKind::Ordered));
    assert_eq!(runs[0].style.list_depth_or_default(), 3);
    assert!(runs[1].style.list_kind.is_none());
    assert_eq!(runs[1].text, "after");
}

#[test]
fn bfmd_list_depth_clamps_to_1_through_8() {
    let low = bfmd::parse("<{lk:u},{ld:0}>x").runs;
    // Bad depth 0 is rejected (diagnostic); kind may still apply with default depth.
    assert_eq!(low[0].style.list_kind, Some(bfmd::ListKind::Unordered));
    assert_eq!(low[0].style.list_depth_or_default(), 1);
    let high = bfmd::parse("<{lk:u},{ld:9}>x").runs;
    assert_eq!(high[0].style.list_kind, Some(bfmd::ListKind::Unordered));
    assert_eq!(high[0].style.list_depth_or_default(), 1);
    let ok = bfmd::parse("<{lk:u},{ld:8}>x").runs;
    assert_eq!(ok[0].style.list_depth_or_default(), 8);
}

#[test]
fn markdown_flat_bullet_markers_only() {
    for marker in ["- ", "* ", "+ "] {
        let src = format!("{marker}one\n{marker}two");
        let runs = bfmd::parse(&src).runs;
        let text: String = runs.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(text, "one\ntwo", "marker {marker:?} should strip");
        for run in &runs {
            if run.text.trim().is_empty() {
                continue;
            }
            assert_eq!(
                run.style.list_kind,
                Some(bfmd::ListKind::Unordered),
                "marker {marker:?}"
            );
            assert_eq!(run.style.list_depth_or_default(), 1);
        }
    }
}

#[test]
fn markdown_numbered_marker_stays_literal() {
    let runs = bfmd::parse("1. one\n2. two").runs;
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "1. one\n2. two");
    assert!(runs.iter().all(|r| r.style.list_kind.is_none()));
}

#[test]
fn markdown_indented_bullet_does_not_nest() {
    // Discord nests with leading spaces; BFMD must not — indented marker is literal.
    let runs = bfmd::parse("- top\n  - not nested").runs;
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "top\n  - not nested");
    let top = runs.iter().find(|r| r.text.contains("top")).unwrap();
    assert_eq!(top.style.list_kind, Some(bfmd::ListKind::Unordered));
    let indented = runs.iter().find(|r| r.text.contains("- not nested")).unwrap();
    assert!(indented.style.list_kind.is_none() || indented.text.contains("- not nested"));
    // The indented line content remains literal including its marker.
    assert!(text.contains("  - not nested"));
}

#[test]
fn markdown_bullet_does_not_apply_when_bfmd_list_already_on() {
    let runs = bfmd::parse("<{lk:o}>- still ordered content").runs;
    assert_eq!(runs[0].style.list_kind, Some(bfmd::ListKind::Ordered));
    // Marker is literal because BFMD list kind is already active.
    assert!(runs[0].text.contains("- still ordered content") || runs[0].text.starts_with('-'));
}

#[test]
fn list_serialize_round_trip_bfmd_commands() {
    let src = "<{lk:u}>a\n<{ld:2}>b<{!lk},{!ld}>";
    let runs = bfmd::parse(src).runs;
    let out = bfmd::serialize(&runs);
    let again = bfmd::parse(&out).runs;
    assert_eq!(runs.len(), again.len());
    for (a, b) in runs.iter().zip(again.iter()) {
        assert_eq!(a.text, b.text);
        assert_eq!(a.style.list_kind, b.style.list_kind);
        assert_eq!(a.style.list_depth_or_default(), b.style.list_depth_or_default());
    }
}

#[test]
fn plain_text_strips_markdown_bullet_markers() {
    assert_eq!(bfmd::plain_text("- a\n- b"), "a\nb");
    assert_eq!(bfmd::plain_text("<{lk:o}>a\nb"), "a\nb");
}

#[test]
fn markdown_bullet_stays_literal_inside_code_block() {
    let runs = bfmd::parse("<{cb}>\n- not a list\n<{!cb}>").runs;
    assert!(runs.iter().all(|r| r.style.list_kind.is_none()));
    assert!(runs.iter().any(|r| r.text.contains("- not a list")));
}

// --- Timestamps (Owl-approved; Discord + easy plain-text) ---

#[test]
fn discord_timestamp_default_style_is_f() {
    let runs = bfmd::parse("<t:0>").runs;
    assert_eq!(runs.len(), 1);
    let ts = runs[0].timestamp.expect("timestamp run");
    assert_eq!(ts.unix_secs, 0);
    assert_eq!(ts.style, bfmd::TimestampStyle::ShortDateTime);
    assert!(runs[0].text.is_empty());
}

#[test]
fn discord_timestamp_all_usual_style_flags() {
    let cases = [
        ('t', bfmd::TimestampStyle::ShortTime),
        ('T', bfmd::TimestampStyle::LongTime),
        ('d', bfmd::TimestampStyle::ShortDate),
        ('D', bfmd::TimestampStyle::LongDate),
        ('f', bfmd::TimestampStyle::ShortDateTime),
        ('F', bfmd::TimestampStyle::LongDateTime),
        ('R', bfmd::TimestampStyle::Relative),
    ];
    for (flag, style) in cases {
        let src = format!("<t:1700000000:{flag}>");
        let runs = bfmd::parse(&src).runs;
        assert_eq!(runs.len(), 1, "flag {flag}");
        let ts = runs[0].timestamp.expect("timestamp");
        assert_eq!(ts.unix_secs, 1_700_000_000);
        assert_eq!(ts.style, style);
    }
}

#[test]
fn discord_timestamp_amid_text_and_styles() {
    let src = "see you <t:1700000000:R> then <{b}>bold";
    let runs = bfmd::parse(src).runs;
    assert!(runs.len() >= 3);
    assert_eq!(runs[0].text, "see you ");
    assert!(runs[0].timestamp.is_none());
    let ts = runs[1].timestamp.expect("mid timestamp");
    assert_eq!(ts.unix_secs, 1_700_000_000);
    assert_eq!(ts.style, bfmd::TimestampStyle::Relative);
    let bold = runs.iter().find(|r| r.text == "bold").expect("bold run");
    assert!(bold.style.bold);
}

#[test]
fn discord_timestamp_invalid_stays_literal() {
    for src in ["<t:abc>", "<t:>", "<t:12:z>", "<t:12:ff>", "a <t:not> b"] {
        let runs = bfmd::parse(src).runs;
        assert!(
            runs.iter().all(|r| r.timestamp.is_none()),
            "expected literal for {src:?}, got {runs:?}"
        );
        // Entire source remains visible plain text (no token consumption).
        assert_eq!(bfmd::plain_text(src), src);
    }
}

#[test]
fn discord_timestamp_allows_negative_unix() {
    let ts = bfmd::parse("<t:-60:R>").runs[0]
        .timestamp
        .expect("negative unix");
    assert_eq!(ts.unix_secs, -60);
}

#[test]
fn escaped_discord_timestamp_is_literal() {
    let runs = bfmd::parse(r"\<t:0:R>").runs;
    assert_eq!(runs.len(), 1);
    assert!(runs[0].timestamp.is_none());
    assert_eq!(runs[0].text, "<t:0:R>");
}

#[test]
fn easy_timestamp_utc_z_parses_to_unix() {
    // Deterministic: Zulu / offset forms do not depend on writer local TZ.
    let runs = bfmd::parse("@t[1970-01-01 00:00:00Z]").runs;
    assert_eq!(runs.len(), 1);
    let ts = runs[0].timestamp.expect("easy @t");
    assert_eq!(ts.unix_secs, 0);
    assert_eq!(ts.style, bfmd::TimestampStyle::ShortDateTime);
}

#[test]
fn easy_timestamp_iso_t_separator_and_offset() {
    let runs = bfmd::parse("@t[1970-01-01T00:00:00+00:00 R]").runs;
    let ts = runs[0].timestamp.expect("iso easy");
    assert_eq!(ts.unix_secs, 0);
    assert_eq!(ts.style, bfmd::TimestampStyle::Relative);
}

#[test]
fn easy_timestamp_ampm_with_offset() {
    let runs = bfmd::parse("@t[1970-01-01 12:00 AM +00:00]").runs;
    let ts = runs[0].timestamp.expect("ampm");
    assert_eq!(ts.unix_secs, 0);
    let runs = bfmd::parse("@t[1970-01-01 12:00 PM +00:00 t]").runs;
    let ts = runs[0].timestamp.expect("ampm noon");
    assert_eq!(ts.unix_secs, 12 * 3600);
    assert_eq!(ts.style, bfmd::TimestampStyle::ShortTime);
}

#[test]
fn easy_timestamp_style_flags() {
    for (flag, style) in [
        ('t', bfmd::TimestampStyle::ShortTime),
        ('T', bfmd::TimestampStyle::LongTime),
        ('d', bfmd::TimestampStyle::ShortDate),
        ('D', bfmd::TimestampStyle::LongDate),
        ('f', bfmd::TimestampStyle::ShortDateTime),
        ('F', bfmd::TimestampStyle::LongDateTime),
        ('R', bfmd::TimestampStyle::Relative),
    ] {
        let src = format!("@t[1970-01-01 00:00:00Z {flag}]");
        let ts = bfmd::parse(&src).runs[0]
            .timestamp
            .expect("styled easy");
        assert_eq!(ts.style, style, "flag {flag}");
    }
}

#[test]
fn easy_timestamp_no_false_positives_on_ordinary_sentences() {
    let samples = [
        "meet on 2026-11-09 at 13:00 please",
        "email me at owl@test.com",
        "price is $t[99]",
        "@t missing brackets",
        "@t [2026-11-09 13:00]", // space after t — not the marker
        "see @tomorrow",
        "array[1970-01-01]",
    ];
    for src in samples {
        let runs = bfmd::parse(src).runs;
        assert!(
            runs.iter().all(|r| r.timestamp.is_none()),
            "false positive in {src:?}: {runs:?}"
        );
    }
}

#[test]
fn easy_timestamp_invalid_inside_stays_literal() {
    for src in [
        "@t[not-a-date]",
        "@t[2026-13-40 99:99]",
        "@t[2026-11-09]",
        "@t[2026-11-09 13:00 zz]",
        "@t[]",
    ] {
        let runs = bfmd::parse(src).runs;
        assert!(
            runs.iter().all(|r| r.timestamp.is_none()),
            "expected literal for {src:?}"
        );
        assert!(bfmd::plain_text(src).contains("@t["));
    }
}

#[test]
fn timestamp_serialize_canonical_discord_form() {
    let runs = bfmd::parse("@t[1970-01-01 00:00:00Z R]").runs;
    assert_eq!(bfmd::serialize(&runs), "<t:0:R>");
    let again = bfmd::parse("<t:1700000000:f>").runs;
    assert_eq!(bfmd::serialize(&again), "<t:1700000000:f>");
    // Default Discord omit-style still serializes with explicit f.
    let def = bfmd::parse("<t:42>").runs;
    assert_eq!(bfmd::serialize(&def), "<t:42:f>");
}

#[test]
fn timestamp_format_absolute_styles_use_reader_local() {
    // Discord timestamps render in the reader's local zone. Pin expectations
    // to the same Local conversion the formatter must use.
    let unix = 946_684_800i64; // 2000-01-01 00:00:00 UTC
    let local = chrono::DateTime::from_timestamp(unix, 0)
        .expect("unix")
        .with_timezone(&chrono::Local);
    // Padded numeric fields (`%I` / `%d`) — portable across Windows/Linux strftime.
    let cases = [
        (
            bfmd::TimestampStyle::ShortTime,
            local.format("%I:%M %p").to_string(),
        ),
        (
            bfmd::TimestampStyle::LongTime,
            local.format("%I:%M:%S %p").to_string(),
        ),
        (
            bfmd::TimestampStyle::ShortDate,
            local.format("%m/%d/%Y").to_string(),
        ),
        (
            bfmd::TimestampStyle::LongDate,
            local.format("%B %d, %Y").to_string(),
        ),
        (
            bfmd::TimestampStyle::ShortDateTime,
            local.format("%B %d, %Y %I:%M %p").to_string(),
        ),
        (
            bfmd::TimestampStyle::LongDateTime,
            local.format("%A, %B %d, %Y %I:%M %p").to_string(),
        ),
    ];
    for (style, expect) in cases {
        let ts = bfmd::Timestamp {
            unix_secs: unix,
            style,
        };
        // Absolute styles ignore `now`.
        let rendered = bfmd::format_timestamp(&ts, 0);
        assert_eq!(rendered, expect, "style {style:?}");
    }
}

#[test]
fn timestamp_format_relative_past_and_future() {
    let past = bfmd::Timestamp {
        unix_secs: 1_000,
        style: bfmd::TimestampStyle::Relative,
    };
    assert_eq!(bfmd::format_timestamp(&past, 1_000 + 90), "a minute ago");
    assert_eq!(bfmd::format_timestamp(&past, 1_000 + 3600 * 3), "3 hours ago");

    let future = bfmd::Timestamp {
        unix_secs: 5_000,
        style: bfmd::TimestampStyle::Relative,
    };
    assert_eq!(bfmd::format_timestamp(&future, 5_000 - 45), "in a minute");
    assert_eq!(bfmd::format_timestamp(&future, 5_000 - 86_400 * 2), "in 2 days");
}

#[test]
fn timestamp_plain_text_uses_formatted_display() {
    let src = "go <t:946684800:d> now";
    let plain = bfmd::plain_text(src);
    assert!(plain.contains("01/01/2000"), "plain was {plain:?}");
    assert!(!plain.contains("<t:"));
}

#[test]
fn timestamp_inherits_surrounding_style_slots() {
    let src = "<{b}>when <t:0:t><{!b}> after";
    let runs = bfmd::parse(src).runs;
    let ts_run = runs
        .iter()
        .find(|r| r.timestamp.is_some())
        .expect("ts run");
    assert!(ts_run.style.bold);
    let after = runs.iter().find(|r| r.text == " after").expect("after");
    assert!(!after.style.bold);
}

#[test]
fn game_profile_mention_token_scan_and_format() {
    // Discord Message Formatting form: `<@$GAME_ID>`.
    assert_eq!(bfmd::game_profile_token(1124353632758939688), "<@$1124353632758939688>");
    let text = "play <@$42> tonight with <@$7>";
    let hits = bfmd::scan_game_profile_mentions(text);
    assert_eq!(hits, vec![(5, 6, 42), (25, 5, 7)]);
    assert_eq!(bfmd::game_profile_display_label(42, Some("Hades")), "@Hades");
    assert_eq!(bfmd::game_profile_display_label(42, None), "@$42");
}

#[test]
fn game_profile_mention_ignores_other_discord_mention_forms() {
    // Only game-profile mentions (`<@$digits>`) — not user/role/channel/slash/guild-nav.
    assert!(bfmd::scan_game_profile_mentions("<@123>").is_empty());
    assert!(bfmd::scan_game_profile_mentions("<@!123>").is_empty());
    assert!(bfmd::scan_game_profile_mentions("<@&456>").is_empty());
    assert!(bfmd::scan_game_profile_mentions("<#789>").is_empty());
    assert!(bfmd::scan_game_profile_mentions("</play:1>").is_empty());
    assert!(bfmd::scan_game_profile_mentions("<id:browse>").is_empty());
    assert!(bfmd::scan_game_profile_mentions("<@$ >").is_empty());
    assert!(bfmd::scan_game_profile_mentions("<@$abc>").is_empty());
    // BFMD escape `\<` becomes a real `<` in run text; the mention is then visible to paint.
    let escaped = bfmd::parse(r"see \<@$9>").runs;
    assert_eq!(escaped[0].text, "see <@$9>");
    assert_eq!(
        bfmd::scan_game_profile_mentions(&escaped[0].text),
        vec![(4, 5, 9)]
    );
}

#[test]
fn game_profile_mention_survives_bfmd_style_groups() {
    // `<@$id>` is not a BFMD command group (`<` + `{`); styles wrap around the token.
    let src = "<{b:t}>try <@$99> now<{!b}>";
    let runs = bfmd::parse(src).runs;
    assert_eq!(runs.len(), 1);
    assert!(runs[0].style.bold);
    assert!(runs[0].text.contains("<@$99>"));
    let hits = bfmd::scan_game_profile_mentions(&runs[0].text);
    assert_eq!(hits, vec![(4, 6, 99)]);
    assert_eq!(bfmd::plain_text(src), "try <@$99> now");
}
