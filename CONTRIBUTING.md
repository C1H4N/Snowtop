# Contributing to Snowtop

Thanks for helping! Bug reports, lighting device reports, translations and code are all welcome.

## Reporting

- **Bugs:** [open an issue](https://github.com/C1H4N/Snowtop/issues/new?template=bug_report.yml). The file
  `%LOCALAPPDATA%\Snowtop\status.txt` shows what Snowtop sees (displays, lighting devices, snow); please attach it.
- **Lighting devices:** run `Snowtop.exe --lamp-info` and [send the report](https://github.com/C1H4N/Snowtop/issues/new?template=lighting_device.yml),
  whether your device works or not. That is how the list of tested devices grows.
- **Security issues:** see [SECURITY.md](SECURITY.md); please don't open a public issue.

## Building

Windows, [Rust](https://rustup.rs) stable with the MSVC toolchain. The Windows SDK's `rc.exe` (Visual Studio Build Tools)
embeds the icon; without it the build still works.

```powershell
cargo build --release
.\target\release\Snowtop.exe
```

Before sending a pull request:

```powershell
cargo fmt
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo build --release
```

CI runs the same on `windows-latest`.

Only one copy runs at a time. To test a build, quit the installed Snowtop first (tray menu → Quit, or
`taskkill /im Snowtop.exe`, which quits cleanly).

## A tour of the code

| File | What it does |
| --- | --- |
| `src/main.rs` | Startup, one overlay window per display, tray menu, the frame loop, pause rules (games, lock screen, battery) |
| `src/scene.rs` | Everything you see: snowfall, snow piles, window caps and icicles, fireplace, tree, snowman, Santa, keyboard colours |
| `src/comp.rs` | Direct3D / Direct2D / DirectComposition setup on the low-power GPU |
| `src/winscan.rs` | Finds normal windows and their positions (for snow on windows) |
| `src/kb.rs` | Keyboard and RGB lighting over HID LampArray, on a worker thread; `--lamp-info` report |
| `src/settings.rs` | Settings in `HKCU\Software\Snowtop`, autostart, data folder |
| `src/lang.rs` | Menu text (English, Turkish) |
| `src/icon.rs` | The tray icon, drawn in code |
| `build.rs`, `tools/make_icon.py` | App icon and version info in the exe |

How drawing works: each element (flake sprites, the snow pile, each window's snow cap, the fireplace, Santa) is its own
small DirectComposition surface. Flakes are drawn once and only moved; surfaces are redrawn only when they change, at
their own rate (the pile at 12 fps, the snowman at 15). That is what keeps CPU and memory low.

## Design rules

The look follows a few rules:

- "Warm postcard": soft snow whites, warm reds and golds only on small things, gentle glows on lights.
- Snow piles are always uneven, wind-swept drifts, never a flat strip.
- Never block clicks. Never put snow on maximized windows. Never draw during games or full-screen apps.
- One big moment: Santa's flight. Everything else stays calm; no fast blinking or constant spinning.
- Keep resource use minimal: small surfaces, no per-frame full-screen redraws, respect the fps and battery settings.

If a change alters how Snowtop looks, describe it with a screenshot or GIF in the pull request.
**Screenshots must not show private content** (chats, browser tabs, file names): use a clean test desktop.

## Translations

Menu text lives in [`src/lang.rs`](src/lang.rs). To add a language:

1. Copy the `EN` block, rename it (for example `DE`), translate every string. Radio groups keep the same number of entries.
2. Add its Windows primary language id to `get()` (for example `0x07 => &DE` for German).
3. Build and check the menu: start Snowtop with `SNOWTOP_LANG` set (for example `$env:SNOWTOP_LANG = "tr"` in PowerShell), or switch the Windows display language. Add your language code to the `SNOWTOP_LANG` match too.

## Commit messages

Snowtop follows [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<optional scope>): <summary>

<optional body: what changed and why, wrapped at 72 columns>
```

- **type:** `feat` (new feature), `fix` (bug fix), `perf`, `refactor`, `docs`, `style` (formatting only),
  `test`, `build`, `ci`, `chore`.
- **scope** (optional): `scene`, `lighting`, `displays`, `settings`, `tray`, `i18n`, `release`.
- **summary:** imperative and lower case, no full stop, at most 72 characters,
  for example `fix(displays): keep snow off full-screen windows on other displays`.

`git config commit.template .gitmessage` loads a reminder into your editor.

## Pull requests

- Keep them focused: one fix or feature per pull request.
- Describe what you tested and on which hardware (display setup, lighting device if relevant).
- By contributing you agree that your contribution is licensed under the [Apache License 2.0](LICENSE).
