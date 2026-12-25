use rustcast_core::theme::{Color, Theme, DARK, LIGHT};

const AA: f64 = 4.5;

fn hexes(t: &Theme) -> [String; 8] {
    [
        t.background, t.card, t.text, t.muted_text, t.border, t.focus, t.action, t.danger,
    ]
    .map(|c| c.to_string())
}

#[test]
fn light_tokens_match_spec() {
    let spec = [
        "#F0FDFA", "#FFFFFF", "#134E4A", "#475569", "#99F6E4", "#0D9488", "#EA580C", "#DC2626",
    ];
    assert_eq!(hexes(&LIGHT), spec);
}

#[test]
fn dark_tokens_match_spec() {
    let spec = [
        "#0B1615", "#11211F", "#E6FFFA", "#94B8B3", "#24433F", "#2DD4BF", "#FB923C", "#F87171",
    ];
    assert_eq!(hexes(&DARK), spec);
}

#[test]
fn contrast_matches_wcag_reference_values() {
    let (black, white, grey) = (Color(0x000000), Color(0xFFFFFF), Color(0x767676));
    assert!((black.contrast(white) - 21.0).abs() < 1e-9);
    assert!((white.contrast(white) - 1.0).abs() < 1e-9);
    // #767676 is the well-known lightest grey that passes AA on white.
    assert!((grey.contrast(white) - 4.54).abs() < 0.01);
    assert_eq!(grey.contrast(white), white.contrast(grey));
}

#[test]
fn every_text_token_passes_aa_on_every_surface() {
    for (name, t) in [("light", LIGHT), ("dark", DARK)] {
        for (token, fg) in [
            ("text", t.text),
            ("muted_text", t.muted_text),
            ("focus_text", t.focus_text),
            ("action_text", t.action_text),
            ("danger_text", t.danger_text),
        ] {
            for (surface, bg) in [("background", t.background), ("card", t.card)] {
                let ratio = fg.contrast(bg);
                println!("{name:5} {token:11} {fg} on {surface:10} {bg}: {ratio:.2}");
                assert!(ratio >= AA, "{name} {token} on {surface}: {ratio:.2}");
            }
        }
    }
}

#[test]
fn labels_on_filled_controls_pass_aa() {
    for (name, t) in [("light", LIGHT), ("dark", DARK)] {
        for (token, fg, bg) in [
            ("on_focus", t.on_focus, t.focus),
            ("on_action", t.on_action, t.action),
            ("on_danger", t.on_danger, t.danger),
        ] {
            let ratio = fg.contrast(bg);
            println!("{name:5} {token:9} {fg} on {bg}: {ratio:.2}");
            assert!(ratio >= AA, "{name} {token}: {ratio:.2}");
        }
    }
}

/// Focus rings and filled controls are non-text UI, for which WCAG asks 3:1.
#[test]
fn accents_pass_non_text_contrast() {
    for (name, t) in [("light", LIGHT), ("dark", DARK)] {
        for (token, fg) in [("focus", t.focus), ("action", t.action), ("danger", t.danger)] {
            for bg in [t.background, t.card] {
                let ratio = fg.contrast(bg);
                println!("{name:5} {token:6} {fg} on {bg}: {ratio:.2}");
                assert!(ratio >= 3.0, "{name} {token} on {bg}: {ratio:.2}");
            }
        }
    }
}

/// Documents why `focus_text` and `action_text` exist.
#[test]
fn light_accents_are_not_safe_as_small_text() {
    for accent in [LIGHT.focus, LIGHT.action] {
        for bg in [LIGHT.background, LIGHT.card] {
            assert!(accent.contrast(bg) < AA);
        }
    }
}

#[test]
fn text_on_the_selected_row_passes_aa() {
    for (name, t) in [("light", LIGHT), ("dark", DARK)] {
        assert_ne!(t.selection_bg, t.card, "{name}: selection must differ from the card");
        for (token, fg) in [
            ("text", t.text),
            ("muted_text", t.muted_text),
            ("focus_text", t.focus_text),
            ("action_text", t.action_text),
        ] {
            let ratio = fg.contrast(t.selection_bg);
            println!("{name:5} {token:11} {fg} on selection_bg {}: {ratio:.2}", t.selection_bg);
            assert!(ratio >= AA, "{name} {token} on selection_bg: {ratio:.2}");
        }
        // The bar marking the selected row is non-text UI.
        let bar = t.focus.contrast(t.selection_bg);
        println!("{name:5} focus bar on selection_bg: {bar:.2}");
        assert!(bar >= 3.0, "{name} focus bar on selection_bg: {bar:.2}");
    }
}
