# rustCast - build brief

rustCast is an ORIGINAL keyboard-first launcher for macOS 13+ (Apple Silicon first), written in Rust.
Main goal: be much lighter than comparable launchers. All code, names, icons, copy and layout are our own.
Do not copy any other launcher's branding, artwork, text, screen layout or extension store, do not read
other launchers' files, and do not screenshot them for reference.

## Weight budgets (measure in release mode and report real numbers)
- App bundle under 25 MB; idle memory under 80 MB; idle CPU about 0%
- Hotkey to visible window under 100 ms; search update under 16 ms for 5,000 items
- No Electron, Node, web view or bundled browser. No telemetry, account or network by default.

## Stack
- Rust workspace: `core` (pure, tested logic), `platform` (macOS APIs), `app` (UI).
- Native Rust UI: prefer GPUI. If it cannot build with Command Line Tools only (no full Xcode),
  use another native Rust toolkit and record why in docs/DECISIONS.md.
- SQLite for local data. Do not install system-wide software.

## Features, in order. Each must really work; no stub may look finished.
1. Menu-bar agent, configurable global hotkey (default Option+Space), Escape goes back/closes
2. App index and launch; fuzzy search ranked by match, frequency and recency; aliases
3. Action panel for the selected item, with a shortcut for each action
4. Calculator, units, percentages, date arithmetic (currency only as opt-in, needs network)
5. Clipboard history: text, links, images, files; search, pin, delete, retention limit;
   skip concealed/transient pasteboard types; per-app ignore list; pause
6. File search through Spotlight metadata: open, reveal, copy path, preview
7. Snippets with placeholders (date, time, clipboard, cursor); keyword expansion is opt-in
8. Quicklinks with a query argument
9. Window management: halves, quarters, thirds, maximize, center, next display, restore
10. System commands: lock, sleep, empty trash, restart, etc.; confirm destructive ones
11. Script commands: run executable scripts from a user-chosen folder, show output
12. Emoji/symbol picker, floating notes, calendar agenda (read only), color picker
13. Settings: hotkeys, theme, launch at login, per-feature toggles, data export/import, clear data
Later, not in this build: AI chat, cloud sync, third-party extension runtime, translation.

Ask for Accessibility, Calendar etc. only when a feature first needs it, explain why, and keep
everything else working when refused.

## Visual design (from the ui-ux-pro-max lookup: minimal Swiss style, dense, low motion)
- Own identity: teal = focus/selection, orange = primary action. New icon with an original shape.
- Tokens, light: background #F0FDFA, card #FFFFFF, text #134E4A, muted text #475569,
  border #99F6E4, focus #0D9488, action #EA580C, danger #DC2626
- Tokens, dark: background #0B1615, card #11211F, text #E6FFFA, muted text #94B8B3,
  border #24433F, focus #2DD4BF, action #FB923C, danger #F87171
- Layout: a compact window with a slim category rail on the left, search on top, results in the
  middle, and a detail pane that opens only when the item has something to show.
- System font, 13-15 pt; 4/8 px spacing; one outline icon set; no emoji as interface icons.
- Text contrast at least 4.5:1 in both themes; selection shown by shape as well as color;
  visible focus; virtualized lists; motion at most 150 ms and off with Reduce Motion.
- Every screen has empty, loading and error states. Every action works from the keyboard.

## Done means
- `cargo test --workspace` and `cargo clippy --workspace -- -D warnings` pass
- A script builds an ad-hoc-signed rustCast.app
- docs/STATUS.md lists every feature as working, partial or missing, with measured budgets
