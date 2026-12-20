<div align="center">

<img src="assets/snowtop.png" width="96" alt="Snowtop snowflake icon">

# Snowtop

**A cozy Christmas for your Windows 11 desktop.**
Snow falls and piles up on your taskbar and on top of your windows, a fire crackles in the corner,
the tree lights blink, and every now and then Santa's sleigh flies across the screen.

[![CI](https://github.com/C1H4N/Snowtop/actions/workflows/ci.yml/badge.svg)](https://github.com/C1H4N/Snowtop/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/C1H4N/Snowtop)](https://github.com/C1H4N/Snowtop/releases/latest)
[![Platform: Windows 11](https://img.shields.io/badge/platform-Windows%2011-0078D4)](#install)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

[**Download Snowtop.exe**](https://github.com/C1H4N/Snowtop/releases/latest) · [Türkçe](README.tr.md)

<img src="assets/demo.gif" width="820" alt="Snow falling on a desktop, piling up on a window and above the taskbar, with a fireplace, a Christmas tree, a snowman and Santa's sleigh flying by">

</div>

## What it does

<table>
<tr>
<td width="50%" valign="top"><img src="assets/feature-windows.gif" alt="Snow on top of a window follows it while it is dragged slowly and shakes off when it is dragged fast"><br><b>Snow on your windows.</b> It gathers on every window that isn't maximized, grows little icicles, follows the window when you drag it and shakes off when you drag fast.</td>
<td width="50%" valign="top"><img src="assets/demo-fireplace.gif" alt="A fireplace with a flickering fire and blinking bulbs next to a lit Christmas tree"><br><b>A warm corner.</b> A brick fireplace with a flickering fire and rising embers, blinking bulbs on the mantel, a lit tree with a glowing star, and a snowman who blinks and waves.</td>
</tr>
<tr>
<td colspan="2"><img src="assets/feature-sweep.gif" alt="A quick mouse swipe through the snow above the taskbar sends it flying"><br><b>Sweep it away.</b> Swipe the mouse quickly sideways through the snow on the taskbar or on a window and it flies off. The gap fills up again with fresh snow.</td>
</tr>
<tr>
<td colspan="2"><img src="assets/feature-look.png" alt="Three styles side by side: round white flakes, icy blue crystals, mixed pastel flakes"><br><b>Your kind of snow.</b> Round flakes or six-armed crystals; white, icy blue, warm white or pastel; as see-through as you like.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/feature-pointer-snow.png" alt="Close-up: a little heap of snow on the tip of the arrow pointer and on top of the text cursor"><br><b>Snow on your mouse pointer.</b> Leave the mouse still for a moment and snowflakes settle on the pointer, whatever its shape or size. Move it and the snow falls off.</td>
<td width="50%" valign="top"><img src="assets/feature-pointer.gif" alt="The pointer shakes off its snow, leaves a trail of snow dust when moved fast, and throws up a puff of snow when clicking"><br><b>Snow dust and click puffs.</b> A fast move leaves a little trail of snow dust that fades in half a second, and a click throws up a small puff of snow. Each pointer effect can be turned off on its own.</td>
</tr>
<tr>
<td colspan="2" align="center"><img src="assets/feature-frost.png" width="560" alt="Feathery frost growing in from the top corner of the screen"><br><b>Frost on the glass.</b> Optional feathery frost in the top corners of the screen. It is drawn once, so it costs nothing while it sits there.</td>
</tr>
</table>

- **Snow that piles up.** Flakes drift in the wind and settle above the taskbar in soft, wind-swept drifts, at the speed you choose.
- **Santa.** Now and then his sleigh crosses the top of the screen, leaving a trail of sparkles. Or call him from the menu.
- **Keyboard and RGB lighting (optional).** Devices that support Windows Dynamic Lighting can flicker with the fire, twinkle with the tree lights and flash gold when Santa passes. Off by default.
- **Stays out of your way.** Every click goes through to what's underneath. Decorations fade when your mouse is over them. Everything hides in games, full-screen videos, presentations and on the lock screen.

## Light on resources

Measured on a laptop with a Core i7-14650HX and Intel UHD graphics, 2560×1600 at 150 %, 30 fps, normal snowfall, keyboard lighting on:

| | |
| --- | --- |
| CPU (Task Manager) | about 0.5 % |
| Memory (working set) | about 20 MB |
| GPU memory | about 24 MB shared, on the integrated GPU |
| Download | one ~0.5 MB exe, no installer, no runtime |

- It draws on the **low-power GPU**, so a gaming laptop's dedicated GPU stays asleep.
- It **stops drawing** in full-screen games and apps, and **pauses completely** on the lock screen and while the display is off. Only the keyboard lighting keeps going in games and videos, unless you turn that off.
- On battery it can drop to 20 fps or pause (menu → Performance).

## Install

1. Download **Snowtop.exe** from the [latest release](https://github.com/C1H4N/Snowtop/releases/latest).
2. Put it somewhere it can stay, for example `%LOCALAPPDATA%\Programs\Snowtop\`.
3. Run it. A snowflake appears in the notification area (taskbar corner; it may be hidden under the **^** arrow).

From then on Snowtop starts with Windows, and you'll find it in the Start menu and in Windows search. To stop it starting with Windows, click the snowflake and turn off **Start with Windows**.

No admin rights, no installer. The first time, Windows may show a SmartScreen warning because the exe isn't code-signed yet: click **More info → Run anyway** (see the [FAQ](#faq) for how to verify the download).

Requirements: Windows 11, 64-bit. Windows 10 may work but isn't tested.

## Settings

Click the snowflake in the notification area. Running `Snowtop.exe` again also opens the menu. **Win+Alt+S** pauses and resumes the snow from anywhere.

<p align="center"><img src="assets/menu-en.png" width="560" alt="The Snowtop menu with the Snow look submenu open"></p>

| Menu | Options |
| --- | --- |
| Snowfall | off / light / normal / heavy / blizzard, flake size, wind |
| Snow look | round / crystal / mixed flakes; white / icy blue / warm white / pastel; transparency none / 20 / 40 / 60 % |
| Snow pile | on the taskbar, on top of windows, maximum height, how fast it piles up (slowly / normally / fast / very fast), sweep it away with the mouse, keep the snow after closing, melt slowly, clear the snow |
| Mouse pointer | snow settles on the resting pointer, snow dust behind fast moves, snow puff on click |
| Decorations | fireplace, Christmas tree, snowman, frost in the corners, fireplace left or right, size, fade under the mouse |
| Lights | twinkle / chase / alternate / steady, glow |
| Santa | off / rarely / sometimes / often, call Santa now |
| Keyboard & RGB lighting | off / match the scene / fireplace / Christmas lights / snow, brightness, keep it on in games and videos (greyed out when no device is found) |
| Performance | 20 / 30 / 60 fps, on battery: normal / power saving / pause |
| Visibility | hide in screenshots and screen sharing, only from December 1 to January 6, hide while a chosen app is in front |
| | Snow on all displays (with more than one display), Pause (**Win+Alt+S**), Start with Windows, Quit |

The menu follows your Windows display language (English and Turkish so far; [add yours](CONTRIBUTING.md#translations)).

**Several displays:** snow falls on every display; the fireplace, tree, snowman and Santa stay on the main one. **Taskbar on another edge:** the snow piles up at the bottom of the screen and never covers the taskbar.

### Command line

| | |
| --- | --- |
| `Snowtop.exe --autostart` | start and turn on Start with Windows |
| `Snowtop.exe --uninstall` | remove the Start with Windows entry and the Start menu shortcut, and exit |
| `Snowtop.exe --santa` | Santa flies by now (starts Snowtop if it isn't running) |
| `Snowtop.exe --lamp-info` | write a report about your lighting devices and open it |

## Keyboard and RGB lighting

Snowtop speaks the open **HID LampArray** standard behind Windows 11 Dynamic Lighting, so it isn't tied to one brand. Report IDs and the field layout are read from each device's own HID descriptor.

> **Tested on one device so far:** ASUS ROG Strix G16 (G615JMR), 4 keyboard zones and a 12-lamp light bar. Other Dynamic Lighting keyboards, mice and light strips should work; please [tell us how it went](https://github.com/C1H4N/Snowtop/issues/new?template=lighting_device.yml), working or not.

- The effect is off by default. Turn it on in the menu (Keyboard & RGB lighting).
- While Snowtop drives the lights, the device's own effect pauses. It comes back when you quit, pause, play a full-screen game, lock the PC or leave it idle for 5 minutes.
- If the colours flicker between Snowtop and something else, another app (the vendor's software, or Windows Settings → Personalization → Dynamic Lighting) is driving the same device. Let one of them control it.

## Uninstall

1. Click the snowflake → **Remove from startup and quit**.
2. Delete `Snowtop.exe` and its Start menu shortcut (`Snowtop.lnk` in `%APPDATA%\Microsoft\Windows\Start Menu\Programs`).
3. Optional, to remove settings and the saved snow too (PowerShell):

```powershell
Remove-Item -Recurse "$env:LOCALAPPDATA\Snowtop", "HKCU:\Software\Snowtop"
```

## Privacy

- **No network access, no telemetry, no update checks.** Snowtop never connects to anything. (The "About" menu item opens this page in your browser, only when you click it.)
- It writes only to `HKCU\Software\Snowtop` (settings), the `Snowtop` value under `HKCU\...\CurrentVersion\Run` (Start with Windows: on after the first start, off with one click in the menu), a `Snowtop.lnk` shortcut in your Start menu (made once; delete it and it stays deleted) and `%LOCALAPPDATA%\Snowtop` (saved snow and a small status file for bug reports).
- It reads where windows are, to put snow on them. It never reads what's inside a window or its title, and stores nothing about them.
- For the pointer effects it reads the mouse pointer's position and shape and whether the main mouse button is down. It doesn't read the keyboard, and stores or sends nothing about your mouse.

## FAQ

**Windows says "Windows protected your PC".**
The exe isn't code-signed yet (signing costs money; we're looking at [free signing for open-source projects](#roadmap)). Click **More info → Run anyway**. To check that your file is exactly the one GitHub Actions built from this source code, compare its SHA-256 with the one in the release notes (`Get-FileHash .\Snowtop.exe`), or run `gh attestation verify Snowtop.exe --repo C1H4N/Snowtop`.

**I can't find the snowflake icon.**
Click the **^** arrow next to the clock. To keep it visible: Settings → Personalization → Taskbar → Other system tray icons → Snowtop. Or simply start Snowtop again from the Start menu: the menu opens.

**Snowtop isn't in Settings → Apps → Startup.**
That page shows a list Windows keeps on its own, and it may leave Snowtop out. Task Manager → Startup apps shows it as `Snowtop.exe`. Turn starting with Windows on or off from Snowtop's own menu.

**Will it slow down my games?**
No. It hides itself in full-screen games and apps and stops drawing completely. It uses the integrated GPU, not your gaming GPU. Only the keyboard lighting keeps going, with 15 small updates a second; to let your game or the keyboard's own effect take over, turn off **Keyboard & RGB lighting → Keep it on in games and videos**.

**Why is there no snow on my maximized browser?**
On purpose: snow on a maximized window would sit on the tabs and the address bar.

**The snow disappeared when I clicked something.**
It doesn't block clicks; everything you click goes through to the window below. When the mouse is over the snow or the decorations they fade so you can see what's underneath.

**My keyboard lights don't react, or the menu says "no Dynamic Lighting device".**
Snowtop drives keyboards and RGB devices that support Windows Dynamic Lighting: they are listed under Settings → Personalization → Dynamic Lighting. Many laptops with a single-color-zone RGB keyboard (some Monster, Clevo and Tongfang models, for example) are set only through the maker's own app, so Snowtop can't reach them yet. Run `Snowtop.exe --lamp-info` and [open an issue](https://github.com/C1H4N/Snowtop/issues/new?template=lighting_device.yml) with the report: it names your laptop model and its lighting interfaces (vendor and product IDs), nothing personal.

**Does it run on Windows 10?**
It might, but only Windows 11 is tested.

## Build from source

You need [Rust](https://rustup.rs) (stable, MSVC toolchain) on Windows. The Windows SDK's `rc.exe` (comes with the Visual Studio Build Tools) is used to embed the icon; without it the build still works.

```powershell
git clone https://github.com/C1H4N/Snowtop
cd Snowtop
cargo build --release
.\target\release\Snowtop.exe
```

The code is about 4,500 lines of Rust on top of [windows-rs](https://github.com/microsoft/windows-rs): Direct2D draws, DirectComposition composes, and the snow flakes are tiny pre-drawn bitmaps that only move. See [CONTRIBUTING.md](CONTRIBUTING.md) for a tour.

## Roadmap

**Easier, safer install**
- **No more SmartScreen warning.** Windows warns about apps that aren't code-signed. [SignPath Foundation](https://signpath.org/) gives open-source projects a free code-signing certificate; the release workflow would sign `Snowtop.exe` with it.
- **Install with one command.** List Snowtop in [winget](https://learn.microsoft.com/windows/package-manager/winget/), the package manager built into Windows 11 (`winget install Snowtop`), and in [Scoop](https://scoop.sh/), a popular installer for developers (`scoop install snowtop`).

**Ideas under consideration** (seen in similar apps)
- A desktop-only mode: snow behind your windows instead of in front.
- Other seasons: rain, autumn leaves, cherry blossoms.
- Build a snowman or throw snowballs with the mouse; a snowplow that clears the pile now and then.

Also: more menu languages and more tested lighting devices. Ideas and bug reports are welcome in [Issues](https://github.com/C1H4N/Snowtop/issues).

## License

[Apache License 2.0](LICENSE). If you share Snowtop or something built from it, keep the [NOTICE](NOTICE) file with it.
Snowtop was first written as a private project called *NoelKar* ("Christmas snow" in Turkish).
