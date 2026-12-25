<p align="center">
  <img src="docs/poster-landscape.png" width="900" alt="Dhikr Companion pixel-art poster showing the counter, guided mode, daily hadith, translations, shortcuts, and Hijri calendar">
</p>

<p align="center">
  Count dhikr and read a daily hadith from Fenn's notch and taskbar.
  <br>
  <b>v2.0.1 · Native Rust · x64 Windows</b>
</p>

<p align="center">
  <a href="https://github.com/Dhaanisali/fenn-dhikr-companion/releases/latest"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="#a-quick-look">Features</a>
  &nbsp;·&nbsp;
  <a href="#build-and-test">Build from source</a>
</p>

## Why you'll like it

- **Keep your place.** Counts are saved separately for five dhikr phrases. Each phrase shows its Arabic wording and English meaning.
- **Choose your pace.** Set a goal of 33, 99, or 100, count without a limit, or follow a guided 33–33–34 round. Undo an accidental tap or reset a count.
- **Count from anywhere.** Use the notch, taskbar, or a global shortcut. Change the shortcut and toggle taskbar visibility in the plugin's settings.
- **Read a daily hadith.** A pool of 94 hadith runs for three months before any repeats. See the original Arabic with one of ten translation options from HadeethEnc. Cached readings and bundled excerpts are available offline.
- **See the Hijri date.** The footer shows the local Hijri date and either the Ramadan countdown or the current day of Ramadan.

## A quick look

| Dhikr counter | Hadith of the day | Quick access |
| --- | --- | --- |
| Free Count and guided 33–33–34 share a saved counter across Fenn. | Open the Hadith page to switch translations or visit the original source. | The 2×1 and 2×2 notch tiles, taskbar controls, and shortcut all use the same count. |

The default shortcut is **Ctrl+Alt+J**. Use the gear icon to change the key combination or turn quick-count controls on or off.

## Install

Use **Fenn 0.7 or newer on x64 Windows**. Download the Windows plugin ZIP from the [latest release](https://github.com/Dhaanisali/fenn-dhikr-companion/releases/latest), drop it onto the Fenn notch, and confirm installation. To install from this checkout, build the release executable and put `dhikr-companion.exe` and `plugin.toml` together in `%APPDATA%\Fenn\plugins\dhikr-companion`, then restart Fenn.

When upgrading from an earlier version, keep the existing Fenn plugin data folder so your counts, goals, language, and shortcut carry over.

## Privacy

Fenn stores counts and settings on your computer. HadeethEnc receives the requested hadith ID and translation language. The Hijri footer uses your local date and the Umm al-Qura calendar. Local moon sightings can differ.

## Build and test

<details>
<summary>Windows build instructions and source layout</summary>

Use the stable Rust MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK.

```powershell
cargo build --release --locked
node tests/protocol.cjs
```

The release executable is at `target/release/dhikr-companion.exe`. The protocol test checks the hadith rotation, state migration, the guided round, undo, Fenn views, translations navigation, and saved settings. The optional `node tests/windows-live.cjs` check uses live HTTPS and temporarily registers test shortcuts. Node.js is used for development checks.

| File | Role |
| --- | --- |
| `plugin.toml` | Fenn plugin manifest |
| `src/main.rs` | Counter, settings, state migration, and Fenn message loop |
| `src/views.rs` | Counter and hadith pages, notch tiles, and taskbar views |
| `src/platform.rs` | Windows shortcut registration, HTTPS, and Hijri dates |
| `src/content.json` | Dhikr phrases, goals, and rotating hadith entries |

</details>

## Credits

Made by **Dhaanis Ali**.

Hadith text and translations are quoted from [HadeethEnc.com](https://hadeethenc.com), retrieved 25 December 2026.

[Fenn plugin docs](https://fenn.click/docs) · [HadeethEnc](https://hadeethenc.com/en/home) · [MyTasbih](https://mytasbih.com/)
