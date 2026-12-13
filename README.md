# Dhikr Companion for Fenn

Dhikr Companion is a Windows Fenn plugin with a saved counter, a guided 33–33–34 round, and a daily HadeethEnc reading. The Rust edition runs as one Windows executable with a built-in global shortcut listener.

## Install and use

Use Fenn 0.7 or newer on x64 Windows. Drop the release ZIP onto the notch and confirm the install, or copy the folder into the Fenn plugins directory as `dhikr-companion` and restart Fenn. The manifest runs `dhikr-companion.exe` directly. Node.js and a separate shortcut helper are unnecessary at runtime.

The existing plugin ID and save format carry over counts, goals, language, taskbar preferences, and the global shortcut. The counter page, 2×1 and 2×2 notch tiles, and taskbar popup share the same count. The gear opens settings for the taskbar, the quick-count buttons, and the customizable shortcut. The default shortcut is **Ctrl+Alt+J**.

The Hadith page shows the original Arabic with a choice of ten translations. Offline excerpts are available and today's fetched translations are cached. The small footer below the Hadith button uses the local date and the Umm al-Qura calendar. Local moon sightings can differ.

## Build from source

Use the stable Rust MSVC toolchain, the MSVC C++ build tools, and Windows SDK. From this directory, run:

```powershell
cargo build --release --locked
```

Copy `target/release/dhikr-companion.exe` beside `plugin.toml` when preparing a release.

- `src/main.rs` handles state migration and persistence, the Fenn message loop, and counter and settings actions.
- `src/views.rs` emits the Fenn tile, page, bar, preview, and popup.
- `src/platform.rs` handles Windows global shortcut registration, HTTPS with WinHTTP, and the Hijri calendar.
- `src/content.json` contains the five phrases, goal presets, and the four rotating Hadith entries.
- `tests/protocol.cjs` and `tests/windows-live.cjs` are optional Node-based development checks. The latter uses live HTTPS and temporarily registers test shortcuts. Run them from the crate root after building. The plugin itself does not use Node.

HadeethEnc receives only the requested entry ID and language. Fenn stores counts and settings locally in its plugin data directory.

[HadeethEnc](https://hadeethenc.com/en/home) · [MyTasbih](https://mytasbih.com/) · [Fenn plugin docs](https://fenn.click/docs)
