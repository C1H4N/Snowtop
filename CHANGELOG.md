# Changelog

## 1.5.0

- Keyboard lighting keeps going in full-screen games and videos, where only the snow is hidden. During a film it no longer stops after five minutes without a key press. On by default; to let the game or the keyboard's own effect take over, turn off **Keyboard & RGB lighting → Keep it on in games and videos**.
- The status file says why the snow is hidden and whether the keyboard shows Snowtop's effect or its own.

## 1.4.0

- Snowtop adds itself to the Start menu, so Windows search finds it. The shortcut is made once: delete it and it stays deleted; move the exe and it follows. `--uninstall` removes it.
- Keyboards that aren't Windows Dynamic Lighting devices (many single-zone RGB laptop keyboards): the menu now says so, and `--lamp-info` names the laptop model and its other lighting interfaces, so support can be asked for.
- Fixed: a line of snow across Windows 11's context menu. Menus and popups never get snow, and they now hide the snow of the windows behind them.
- Fixed: the snow pile and decorations could cover the bottom of an open menu, tooltip or the notification-area overflow. Snowtop now stays below them while they are open.
- Fixed: holding Alt+Tab or opening Task View hid the snow for a moment.
- Fixed: with several displays and snow on the main one only, a full-screen video there was missed while another display had the focus.
- Fixed: up to a minute of snow was lost at shutdown or sign-out when "keep the snow" is on.
- Fixed: after a few days of running the animations sped up and then froze.
- Fixed: keyboard lighting stayed off for the session when the device was busy at sign-in or came back after sleep.
- Fixed: `--autostart` did nothing while Snowtop was already running.

## 1.3.0

- Snow on the mouse pointer: rest the mouse for a moment and flakes settle on the pointer, on any pointer shape and size. Move it and the snow falls off.
- Fast moves leave a little trail of snow dust, and a click throws up a small puff of snow.
- Each pointer effect can be turned on or off on its own under **Mouse pointer** in the menu. All three are on by default.
- Fixed: after a click on an always-on-top window, such as the taskbar, the snow could stay hidden behind it for up to two seconds.

## 1.2.0

- Starts with Windows by default on a fresh install; the welcome notice says how to turn it off. Existing settings, including a turned-off autostart, are kept.
- Fixed: the "&" in "Keyboard & RGB lighting" now shows in the English menu.
- `SNOWTOP_LANG=en` or `tr` picks the menu language, for testing translations.
- README: a picture of every feature, and of the menu.

## 1.1.0

- Snow look: round, crystal or mixed flakes; white, icy blue, warm white or pastel snow; transparency from none to 60 %.
- Frost in the top corners of the screen (Decorations menu, off by default).
- Fixed: after a pause, the lock screen or a hidden display, the first mouse move no longer sweeps a long stretch of snow.
- Fixed: hiding the snow for one Store app no longer hides it for every Store app.
- Fixed: the "waiting for December" notice shows once a year instead of at every sign-in.
- Release checksums (SHA256SUMS.txt) use LF line endings, so `sha256sum -c` works on Linux and WSL too.

## 1.0.0

First public release.

- Snow that drifts in the wind and piles up above the taskbar in uneven, wind-swept drifts, at a speed you choose (slowly to very fast).
- Snow and icicles on top of every window that isn't maximized; it follows the window and shakes off when you drag fast.
- Sweep the snow away with a quick sideways swipe of the mouse; the gap fills up again with fresh snow.
- A fireplace with flickering fire, embers and blinking mantel bulbs, a lit tree with a glowing star, a snowman who blinks and waves, and Santa's sleigh flying by now and then.
- Optional keyboard and RGB lighting in sync with the scene, for any Windows Dynamic Lighting (HID LampArray) device. Off by default. Tested on an ASUS ROG Strix G16 (G615JMR).
- Snow on every display; the decorations and Santa stay on the main one. Works with the taskbar on any edge.
- Menu in English and Turkish, following the Windows display language.
- Optionally hidden from screenshots, recordings and screen sharing.
- Win+Alt+S pauses and resumes the snow from anywhere.
- Optionally shows the snow only from December 1 to January 6, so it can stay in autostart all year.
- Hides the snow while apps you choose are in front (Visibility menu).
- Pauses in full-screen games and apps, on the lock screen and while the display is off; draws on the low-power GPU.
- No network access, no telemetry, no admin rights. Start with Windows is opt-in.
